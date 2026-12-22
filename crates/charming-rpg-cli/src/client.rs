//! A connection to a server's API, and its stream of notices (see Charming
//! API in docs/API.md): what `charming-rpg remote` and `charming-rpg remote play`
//! speak with.

use std::io::{BufRead, BufReader};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use charming_rpg_server::{API_VERSION, VersionInfo};

/// How long to wait before connecting again when notices stop coming, e.g.
/// while the server restarts.
pub(crate) const RECONNECT: Duration = Duration::from_secs(2);

/// How long to wait for the server to take a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to wait for any of an answer, or to send any of a request. The
/// server answers within 60 seconds, and sends the notices' stream a line
/// at least every 15, so a longer wait means it has gone (see Limits in
/// docs/server/api-server.md).
const READ_TIMEOUT: Duration = Duration::from_secs(90);

/// Why a request failed: the server knows nothing of what was asked for, or
/// anything else, each with words to show.
#[derive(Debug, PartialEq)]
pub(crate) enum ClientError {
    NotFound(String),
    Other(String),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::NotFound(m) | ClientError::Other(m) => f.write_str(m),
        }
    }
}

/// A connection to a server's API.
#[derive(Clone)]
pub struct Client {
    /// e.g. `http://127.0.0.1:7878/api/v1`
    base: String,
    token: Option<String>,
    /// Who this client is among those who hold one world token, made up for
    /// each run, so the server tells two apart (see A player's world token
    /// in SERVER.md).
    holder: String,
    agent: ureq::Agent,
}

/// An id for one run of the program: not for any game result.
fn new_holder() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("cli-{}-{nanos:x}", std::process::id())
}

impl Client {
    /// `server` is the server's address, e.g. `http://127.0.0.1:7878`.
    pub fn new(server: &str, token: Option<String>) -> Self {
        Client {
            base: format!("{}/api/v1", server.trim_end_matches('/')),
            token,
            holder: new_holder(),
            agent: ureq::AgentBuilder::new()
                .timeout_connect(CONNECT_TIMEOUT)
                .timeout_read(READ_TIMEOUT)
                .timeout_write(READ_TIMEOUT)
                .build(),
        }
    }

    /// Sends a request, and reads the answer. An HTTP error gives the
    /// server's own explanation.
    pub(crate) fn call<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<T, String> {
        self.send(method, path, query, body)
            .map_err(|e| e.to_string())
    }

    /// As `call`, saying whether the server knew nothing of what was asked.
    pub(crate) fn send<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<T, ClientError> {
        let mut request = self
            .agent
            .request(method, &format!("{}{path}", self.base))
            .set("Charming-Holder", &self.holder);
        for (name, value) in query {
            request = request.query(name, value);
        }
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let answer = match body {
            Some(body) => request.send_json(body),
            None => request.call(),
        };
        match answer {
            // The API's form, as the server answers in it (see
            // `charming_rpg_dsl::wire`).
            Ok(response) => charming_rpg_dsl::wire::wire(|| response.into_json()).map_err(|e| {
                ClientError::Other(format!("the server's answer could not be read: {e}"))
            }),
            Err(ureq::Error::Status(status, response)) => {
                let said = response
                    .into_json::<Value>()
                    .ok()
                    .and_then(|v| v["error"].as_str().map(String::from))
                    .unwrap_or_else(|| format!("the server refused the request ({status})"));
                let said = tokens_off(said);
                Err(match status {
                    404 => ClientError::NotFound(said),
                    _ => ClientError::Other(said),
                })
            }
            Err(e) => Err(ClientError::Other(format!(
                "cannot reach the server at {}: {e}",
                self.base
            ))),
        }
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        self.call("GET", path, &[], None)
    }

    pub fn post<T: DeserializeOwned>(&self, path: &str, body: Value) -> Result<T, String> {
        self.call("POST", path, &[], Some(body))
    }

    /// The server's versions, if it speaks this client's major version of
    /// the API (see Versions in docs/server/versions.md).
    pub fn check_version(&self) -> Result<VersionInfo, String> {
        let server: VersionInfo = self
            .get("/version")
            .map_err(|e| format!("{e}; is it a Charming server?"))?;
        let ours = VersionInfo::this();
        if server.api_major() != ours.api_major() {
            return Err(format!(
                "the server speaks API {}, and this charming-rpg speaks API {API_VERSION}; use a charming-rpg of the same major version",
                server.api
            ));
        }
        Ok(server)
    }
}

/// A notice of a change to the world (see Updates in docs/API.md).
#[derive(Deserialize)]
pub(crate) struct Notice {
    pub last_entry: u64,
    pub changes: Vec<String>,
}

/// What `listen` hears.
pub(crate) enum Heard {
    /// The notices are coming. A client which has missed nothing is sent no
    /// notice when it connects, so this says the connection is up.
    Connected,
    Notice(Notice),
    /// The connection dropped, and will be made again.
    Lost,
    /// The server refused to send the notices, e.g. as the token is no
    /// longer good or the world was removed, in its words. Asking again
    /// would be refused again, so `listen` stops.
    Refused(String),
}

/// Reads the world's notices on its own thread, from after entry `after`,
/// and tells `heard` of each, and of connecting, until `heard` says the
/// client has stopped. If the stream drops, e.g. while the server
/// restarts, it connects again from the last notice it had, so none are
/// missed.
pub(crate) fn listen(
    client: Client,
    path: String,
    after: u64,
    mut heard: impl FnMut(Heard) -> bool + Send + 'static,
) {
    thread::spawn(move || {
        let mut last = after;
        loop {
            let mut request = client
                .agent
                .get(&format!("{}{path}", client.base))
                .set("Accept", "text/event-stream")
                .set("Charming-Holder", &client.holder)
                .set("Last-Event-ID", &last.to_string());
            if let Some(token) = &client.token {
                request = request.set("Authorization", &format!("Bearer {token}"));
            }
            let answer = match request.call() {
                Err(ureq::Error::Status(status, response)) if refused_for_good(status) => {
                    let said = response
                        .into_json::<Value>()
                        .ok()
                        .and_then(|v| v["error"].as_str().map(String::from))
                        .unwrap_or_else(|| format!("the server refused the request ({status})"));
                    heard(Heard::Refused(tokens_off(said)));
                    return;
                }
                answer => answer,
            };
            if let Ok(response) = answer {
                if !heard(Heard::Connected) {
                    return;
                }
                let mut data = None;
                for line in BufReader::new(response.into_reader()).lines() {
                    let Ok(line) = line else { break };
                    if let Some(json) = line.strip_prefix("data: ") {
                        data = serde_json::from_str::<Notice>(json).ok();
                    } else if line.is_empty()
                        && let Some(notice) = data.take()
                    {
                        last = notice.last_entry;
                        if !heard(Heard::Notice(notice)) {
                            return;
                        }
                    }
                }
            }
            // Also finds out whether anyone is still listening.
            if !heard(Heard::Lost) {
                return;
            }
            thread::sleep(RECONNECT);
        }
    });
}

/// What a server which takes no world tokens says, with what to do: `charming
/// remote` cannot sign in yet (see `charming-rpg remote` signing in in
/// BACKLOG.md), so it needs a server started with `--oidc-world-tokens`.
pub(crate) fn tokens_off(said: String) -> String {
    if said.contains("does not take world tokens") {
        format!(
            "{said}. `charming-rpg remote` has no sign-in yet, so it cannot use this server unless its operator starts it with `--oidc-world-tokens` (or CHARMING_OIDC_WORLD_TOKENS=true); use the page instead"
        )
    } else {
        said
    }
}

/// Whether a refusal would be the same if asked again: a request the server
/// will not take, but for one timed out or sent too often.
pub(crate) fn refused_for_good(status: u16) -> bool {
    (400..500).contains(&status) && status != 408 && status != 429
}

#[cfg(test)]
mod tests {
    use super::tokens_off;

    #[test]
    fn a_server_which_takes_no_world_tokens_is_said_so_with_what_to_do() {
        let said = tokens_off(
            "this server does not take world tokens; sign in, and join the world with an invitation"
                .into(),
        );
        assert!(said.contains("--oidc-world-tokens"), "{said}");
        assert!(said.contains("no sign-in yet"), "{said}");
        // Another refusal is as the server said it
        assert_eq!(tokens_off("nope".into()), "nope");
    }
}
