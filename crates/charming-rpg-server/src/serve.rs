//! Running the server on a network address, for `charming-rpg serve` (see
//! `charming-rpg serve` in docs/server/command-line.md).

use std::io::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum_server::tls_rustls::{RustlsAcceptor, RustlsConfig};
use hyper_util::rt::{TokioExecutor, TokioTimer};
use hyper_util::server::conn::auto::Builder;
use rustls::ServerConfig;
use rustls::crypto::ring;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::api::router;
use crate::base::under;
use crate::discord::Finished;
use crate::quotas::Connections;
use crate::telemetry::Telemetry;
use crate::worlds::{Config, Worlds};

/// The certificate and key for serving HTTPS (see Certificates in docs/server/stack.md).
#[derive(Clone)]
pub struct Tls {
    /// PEM, with the server's certificate first.
    pub cert: PathBuf,
    /// PEM.
    pub key: PathBuf,
}

/// Reads the certificate and key. A server told to use TLS which cannot does
/// not start, rather than serving plain HTTP.
fn tls_config(tls: &Tls) -> Result<RustlsConfig, String> {
    let bad = |path: &PathBuf, e: &dyn std::fmt::Display| {
        format!("cannot read the TLS file {}: {e}", path.display())
    };
    let certs = CertificateDer::pem_file_iter(&tls.cert)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| bad(&tls.cert, &e))?;
    let key = PrivateKeyDer::from_pem_file(&tls.key).map_err(|e| bad(&tls.key, &e))?;
    let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(|b| b.with_no_client_auth().with_single_cert(certs, key))
        .map_err(|e| format!("cannot use the TLS certificate and key: {e}"))?;
    Ok(RustlsConfig::from_config(Arc::new(config)))
}

/// When the server is told to stop: Ctrl-C, or SIGTERM, which is how
/// `docker stop` asks. A server which cannot listen for them runs on.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// How long a stopping server waits for the requests under way before it
/// cuts them off. `docker stop` waits 10 seconds before it kills, unless told
/// otherwise; `docker-compose.yml` gives the server 30.
const DRAIN: Duration = Duration::from_secs(20);

/// How long a stopping server then gives what is waiting for Discord to be
/// posted, before it leaves the rest for when it starts again.
const POSTING: Duration = Duration::from_secs(5);

/// How long the runtime's own tasks have to end, once the worlds are closed.
const TASKS: Duration = Duration::from_secs(1);

/// How long the users' database's connections have to be given back.
const USERS: Duration = Duration::from_secs(2);

/// How long a client has to send the head of a request, once it has begun
/// one, so a connection which sends it a byte a minute (and one which sends
/// nothing, for HTTP/1) is closed, and does not hold a place for ever.
pub const HEADER_TIME: Duration = Duration::from_secs(10);

/// Closes a connection which is too slow to send a request's head.
fn limit_headers(builder: &mut Builder<TokioExecutor>, time: Duration) {
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(time);
}

/// Serves the worlds in `config` on `listen`, under `base`, e.g. `/charming`,
/// or at the root if it is empty (see `base_path`), until the process is
/// interrupted (Ctrl-C) or terminated (SIGTERM). `ready` is given the
/// address once the server is listening, e.g. to show it, or to find the
/// port when `listen` asks for any free one.
///
/// Stopping is graceful (see `charming-rpg serve` in docs/server/command-line.md): the server stops
/// listening and refuses new requests, event streams end, and the requests
/// under way are finished, for up to [`DRAIN`]. Then, in turn, as each may
/// ask something of the next: what is waiting for Discord is posted, for up
/// to [`POSTING`], every open world is closed, the users' database's
/// connections are closed, and the last traces are sent. Each step is said
/// on standard error, and that it stopped cleanly last, only if it did.
pub fn serve(
    config: Config,
    listen: &str,
    base: &str,
    ready: impl FnOnce(SocketAddr),
) -> Result<(), String> {
    let mut telemetry = Telemetry::start()?;
    let tls = config.tls.clone();
    let connections = Connections::new(config.limits.connections);
    let guarded = config.server_token.is_some() || config.oidc.is_some();
    let worlds = Arc::new(Worlds::new(config).map_err(|e| e.to_string())?);
    telemetry.watch(&worlds, &connections);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start the server: {e}"))?;
    let served = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(listen)
            .await
            .map_err(|e| format!("cannot listen on {listen}: {e}"))?;
        let address = listener
            .local_addr()
            .map_err(|e| format!("cannot listen on {listen}: {e}"))?;
        let app = under(router(Arc::clone(&worlds)), base);
        let tls = tls.as_ref().map(tls_config).transpose()?;
        // Warned of before the address is given, so whatever waits for the
        // address has had the warnings already
        for warning in exposed(address, tls.is_none(), guarded) {
            tracing::warn!("{warning}");
        }
        if let Some(note) = crate::version::modules_note() {
            tracing::warn!("{note}");
        }
        ready(address);
        // Whoever started it may have read all they wanted already, and
        // closed what this is written to
        let _ = writeln!(std::io::stdout(), "{}", worlds.served().describe());
        for said in telemetry.describe() {
            tracing::info!("{said}");
        }
        // The list of content made, and each game system kept with it, as
        // the server starts, not when the first person opens the page:
        // A fifth edition game's take seconds. A request which needs them meanwhile waits
        // for this rather than loading them again.
        let warming = Arc::clone(&worlds);
        tokio::task::spawn_blocking(move || warming.content());
        let stop = {
            let worlds = Arc::clone(&worlds);
            async move {
                stopped().await;
                tracing::info!(
                    "Stopping: no new requests are taken, and those under way have {} seconds to finish.",
                    DRAIN.as_secs()
                );
                worlds.stop_serving();
            }
        };
        let serving = async {
            let handle = axum_server::Handle::new();
            let stopping = handle.clone();
            tokio::spawn(async move {
                stop.await;
                stopping.graceful_shutdown(Some(DRAIN));
            });
            let listener = listener.into_std()?;
            match tls {
                Some(tls) => {
                    let mut server = axum_server::from_tcp(listener)?
                        .acceptor(RustlsAcceptor::new(tls).acceptor(connections));
                    limit_headers(server.http_builder(), HEADER_TIME);
                    server
                        .handle(handle)
                        .serve(app.into_make_service())
                        .await
                }
                None => {
                    let mut server = axum_server::from_tcp(listener)?.acceptor(connections);
                    limit_headers(server.http_builder(), HEADER_TIME);
                    server
                        .handle(handle)
                        .serve(app.into_make_service())
                        .await
                }
            }
        };
        tokio::select! {
            served = serving => served
                .map(|()| true)
                .map_err(|e| format!("the server stopped: {e}")),
            // Each connection is waited for, but not for ever.
            () = async {
                worlds.until_stopping().await;
                tokio::time::sleep(DRAIN).await;
            } => {
                tracing::info!(
                    "Stopping: requests still under way after {} seconds are cut off.",
                    DRAIN.as_secs()
                );
                Ok(false)
            }
        }
    });
    let posted = runtime.block_on(worlds.finish_posting(POSTING));
    let stopping = worlds.is_stopping();
    if stopping && let Some(said) = said_of_posting(posted) {
        tracing::info!("{said}");
    }
    // A request cut off may still be waiting for its world, which answers
    // it before closing, so nothing sent to a world is lost part way.
    worlds.shut_down();
    runtime.shutdown_timeout(TASKS);
    if stopping {
        tracing::info!("Stopping: every world is closed.");
    }
    let users = worlds.close_users(USERS);
    match users {
        Some(true) if stopping => tracing::info!("Stopping: the users' database is closed."),
        Some(false) if stopping => tracing::warn!(
            "Stopping: the users' database was still in use after {} seconds, and closes as the process ends.",
            USERS.as_secs()
        ),
        _ => {}
    }
    drop(worlds);
    match telemetry.finish() {
        Some(true) if stopping => tracing::info!("Stopping: the last traces and metrics are sent."),
        Some(false) if stopping => {
            tracing::warn!("Stopping: the collector did not take the last traces and metrics.");
        }
        _ => {}
    }
    match served {
        Ok(true) if stopping && posted != Finished::CutOff && users != Some(false) => {
            tracing::info!("Charming stopped cleanly.");
        }
        Ok(_) if stopping => tracing::info!("Charming stopped."),
        _ => {}
    }
    served.map(|_| ())
}

/// What is said of what was waiting for Discord as the server stopped, if
/// anything was.
fn said_of_posting(posted: Finished) -> Option<String> {
    match posted {
        Finished::Nothing => None,
        Finished::All => Some("Stopping: everything waiting for Discord is posted.".into()),
        Finished::Waiting => Some(
            "Stopping: Discord did not take every line, and the rest wait until the server starts again."
                .into(),
        ),
        Finished::CutOff => Some(format!(
            "Stopping: Discord had not answered after {} seconds, and lines it did not take wait until the server starts again.",
            POSTING.as_secs()
        )),
    }
}

/// What a server listening at `address` warns of: being reached from other
/// computers over plain HTTP, or by anyone, with no token or sign-in.
fn exposed(address: SocketAddr, plain: bool, guarded: bool) -> Vec<String> {
    let mut said = Vec::new();
    if address.ip().is_loopback() {
        return said;
    }
    if plain {
        said.push(format!(
            "{address} can be reached from other computers over plain HTTP, so tokens, sessions and everything else sent cross the network as they are. Serve HTTPS with --tls-cert and --tls-key, or listen on 127.0.0.1 behind a proxy which serves HTTPS."
        ));
    }
    if !guarded {
        said.push(format!(
            "{address} can be reached from other computers, and there is no server token, so anyone who reaches it can create worlds. Start it with --token, or CHARMING_SERVER_TOKEN."
        ));
    }
    said
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use super::*;

    /// A server reached from other computers warns of what is open, in the
    /// log, where a collector reads it; one on this computer alone does not.
    #[test]
    fn an_address_open_to_others_is_warned_of() {
        let open: SocketAddr = "0.0.0.0:7878".parse().unwrap();
        let here: SocketAddr = "127.0.0.1:7878".parse().unwrap();
        assert!(exposed(here, true, false).is_empty());
        let said = exposed(open, true, false);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].contains("over plain HTTP"), "{said:?}");
        assert!(said[1].contains("no server token"), "{said:?}");
        assert!(exposed(open, false, true).is_empty());
    }

    /// Envoy closes a connection with nothing on it before the server does,
    /// or a request it sends just as the server closes one is answered 503.
    #[test]
    fn envoy_closes_an_idle_connection_before_the_server() {
        for name in ["envoy.yaml", "envoy-observed.yaml"] {
            let path = format!("{}/../../deploy/envoy/{name}", env!("CARGO_MANIFEST_DIR"));
            let said = std::fs::read_to_string(&path).unwrap();
            let cluster = said.split("    - name: charming\n      type:").nth(1);
            let cluster = cluster.unwrap().split("\n    - name:").next().unwrap();
            let idle = cluster
                .split("common_http_protocol_options: { idle_timeout: ")
                .nth(1)
                .and_then(|rest| rest.split('s').next()?.parse().ok())
                .map(Duration::from_secs);
            // Half, so neither a busy proxy nor a busy server closes the gap
            assert!(
                idle.is_some_and(|idle| idle <= HEADER_TIME / 2),
                "{name}: {idle:?}"
            );
        }
    }

    /// Docker gives the server longer to stop than its steps may take, or it
    /// is killed with its worlds open.
    #[test]
    fn docker_waits_longer_than_every_step_of_a_stop() {
        let path = format!("{}/../../docker-compose.yml", env!("CARGO_MANIFEST_DIR"));
        let said = std::fs::read_to_string(&path).unwrap();
        let given = said
            .split("stop_grace_period: ")
            .nth(1)
            .and_then(|rest| rest.split('s').next()?.parse().ok())
            .map(Duration::from_secs)
            .unwrap();
        // Traces, the page's and metrics are each sent, or given up on
        let sending = crate::telemetry::SEND_TIME * 3;
        // And some for closing the worlds, which is not timed
        let closing = Duration::from_secs(10);
        let steps = DRAIN + POSTING + TASKS + USERS + sending + closing;
        assert!(given >= steps, "{given:?} for {steps:?}");
    }

    /// A client which begins a request and does not finish its head is cut
    /// off, and one which sends it whole is answered.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_connection_which_is_slow_to_send_its_head_is_closed() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut server = axum_server::from_tcp(listener).unwrap();
        limit_headers(server.http_builder(), Duration::from_millis(200));
        let app = axum::Router::new().route("/", axum::routing::get(|| async { "hello" }));
        tokio::spawn(async move { server.serve(app.into_make_service()).await });

        let (slow, quick) = tokio::task::spawn_blocking(move || {
            let read = |request: &[u8]| {
                let mut stream = std::net::TcpStream::connect(address).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                stream.write_all(request).unwrap();
                let mut got = Vec::new();
                let ended = stream.read_to_end(&mut got).is_ok();
                (ended, String::from_utf8_lossy(&got).to_string())
            };
            // The second ends by itself, as it asks for the connection closed
            (
                read(b"GET / HT"),
                read(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"),
            )
        })
        .await
        .unwrap();
        assert!(slow.0, "the connection was left open: {slow:?}");
        assert!(quick.1.contains("hello"), "{quick:?}");
    }

    /// Past the limit on connections, another is closed unread, and one is
    /// taken again as soon as an open one closes.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_connection_past_the_limit_is_closed_and_a_place_is_given_back() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let connections = Connections::new(2);
        let mut server = axum_server::from_tcp(listener)
            .unwrap()
            .acceptor(connections.clone());
        limit_headers(server.http_builder(), HEADER_TIME);
        let app = axum::Router::new().route("/", axum::routing::get(|| async { "hello" }));
        tokio::spawn(async move { server.serve(app.into_make_service()).await });

        tokio::task::spawn_blocking(move || {
            let ask = |stream: &mut std::net::TcpStream| {
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                // A closed connection may refuse the write, or answer nothing
                let _ = stream.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n");
                let mut got = [0; 256];
                let read = stream.read(&mut got).unwrap_or(0);
                String::from_utf8_lossy(&got[..read]).to_string()
            };
            let mut first = std::net::TcpStream::connect(address).unwrap();
            let mut second = std::net::TcpStream::connect(address).unwrap();
            assert!(ask(&mut first).contains("hello"));
            assert!(ask(&mut second).contains("hello"));
            assert_eq!(connections.open(), 2);
            // Both are held open, so a third is closed without an answer
            let mut third = std::net::TcpStream::connect(address).unwrap();
            assert_eq!(ask(&mut third), "");
            // The one closed unread was never open
            assert_eq!(connections.open(), 2);
            // One closes, and its place is taken by the next to come
            drop(first);
            let mut fourth = None;
            for _ in 0..50 {
                let mut stream = std::net::TcpStream::connect(address).unwrap();
                if ask(&mut stream).contains("hello") {
                    fourth = Some(stream);
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(fourth.is_some(), "the place was not given back");
            // And as every one closes, none is counted open
            drop((second, third, fourth));
            let mut open = connections.open();
            for _ in 0..100 {
                if open == 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
                open = connections.open();
            }
            assert_eq!(open, 0, "an open connection was not counted closed");
        })
        .await
        .unwrap();
    }
}
