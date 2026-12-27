//! What one user may take of the server, and what the server takes of
//! connections, so one does not spoil it for the rest (see Limits for those
//! signed in in docs/server/api-server.md). It is for one group's server, not a public
//! service: each number is generous, and 0 turns a limit off.

use std::collections::BTreeMap;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use axum_server::accept::Accept;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many worlds one user may make: a table plays a few, and a GM with
/// every game they run, a few dozen.
pub const WORLDS_EACH: usize = 50;

/// How many characters one user may keep in their library: a player has a
/// few, a GM with a party and its allies, a hundred.
pub const CHARACTERS_EACH: usize = 500;

/// How many event streams one user may have open: a page keeps one for its
/// world, so several tabs and a client or two come to a handful.
pub const STREAMS_EACH: usize = 20;

/// How many connections the server takes at once, event streams among them:
/// a stream for each person at several tables, and each browser's six.
pub const CONNECTIONS: usize = 1024;

/// How many worlds, archives and library characters one user may make in a
/// minute: more than anyone does by hand, and fewer than a script which
/// would load the server with them.
pub const MAKES_A_MINUTE: usize = 60;

/// How many characters, library characters and unfinished ones together,
/// someone signed in may keep until they are a member of a world: enough to
/// make one to bring, not to fill the server.
pub const CHARACTERS_BEFORE_A_WORLD: usize = 3;

/// What the server holds one user, and its connections, to. Each is a
/// maximum, and 0 means no maximum. The server's operators are held to none
/// of the first four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Worlds one user made.
    pub worlds_each: usize,
    /// Characters in one user's library.
    pub characters_each: usize,
    /// Event streams one user has open.
    pub streams_each: usize,
    /// Connections open at once.
    pub connections: usize,
    /// Worlds, archives and library characters one user makes in a minute.
    pub makes_a_minute: usize,
    /// Characters and drafts together, for one who has never joined a world
    /// and is not an operator or a GM; they may keep no pictures or sounds
    /// either. 0 turns the lock off.
    pub characters_before_a_world: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            worlds_each: WORLDS_EACH,
            characters_each: CHARACTERS_EACH,
            streams_each: STREAMS_EACH,
            connections: CONNECTIONS,
            makes_a_minute: MAKES_A_MINUTE,
            characters_before_a_world: CHARACTERS_BEFORE_A_WORLD,
        }
    }
}

/// The event streams each user has open now.
#[derive(Default)]
pub(crate) struct Streams(Mutex<BTreeMap<String, usize>>);

/// An event stream's place among its user's, given back when it is dropped.
pub(crate) struct StreamPlace {
    streams: Arc<Streams>,
    user: String,
}

impl Streams {
    /// A place for `user`, unless they have `most` already (0 for no limit).
    pub(crate) fn take(self: &Arc<Self>, user: &str, most: usize) -> Option<StreamPlace> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let now = held.entry(user.to_string()).or_insert(0);
        if most > 0 && *now >= most {
            return None;
        }
        *now += 1;
        Some(StreamPlace {
            streams: Arc::clone(self),
            user: user.to_string(),
        })
    }
}

impl Drop for StreamPlace {
    fn drop(&mut self) {
        let mut held = self
            .streams
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(now) = held.get_mut(&self.user) {
            *now = now.saturating_sub(1);
            if *now == 0 {
                held.remove(&self.user);
            }
        }
    }
}

/// Takes a connection only while fewer than the limit are open: another is
/// closed as it is accepted, before a byte is read, and the client may
/// connect again.
#[derive(Clone)]
pub struct Connections {
    limit: Option<Arc<Semaphore>>,
    /// How many are open, whether there is a limit or not.
    open: Arc<AtomicUsize>,
}

impl Connections {
    /// At most `most` at once; 0 takes them all.
    pub fn new(most: usize) -> Self {
        Connections {
            limit: (most > 0).then(|| Arc::new(Semaphore::new(most))),
            open: Arc::default(),
        }
    }

    /// How many connections are open now (see Traces, logs and metrics in
    /// docs/server/api-server.md).
    pub fn open(&self) -> usize {
        self.open.load(Ordering::Relaxed)
    }
}

/// A connection, holding its place among the open until it is closed.
pub struct Held<I> {
    inner: I,
    _place: Option<OwnedSemaphorePermit>,
    open: Arc<AtomicUsize>,
}

impl<I> Drop for Held<I> {
    fn drop(&mut self) {
        self.open.fetch_sub(1, Ordering::Relaxed);
    }
}

impl<I: AsyncRead + Unpin> AsyncRead for Held<I> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<I: AsyncWrite + Unpin> AsyncWrite for Held<I> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl<S> Accept<TcpStream, S> for Connections {
    type Stream = Held<TcpStream>;
    type Service = S;
    type Future = std::future::Ready<io::Result<(Self::Stream, Self::Service)>>;

    fn accept(&self, stream: TcpStream, service: S) -> Self::Future {
        let place = match &self.limit {
            Some(open) => match Arc::clone(open).try_acquire_owned() {
                Ok(place) => Some(place),
                Err(_) => {
                    tracing::warn!(
                        "A connection was closed unread: the server's limit on open connections is reached"
                    );
                    crate::telemetry::refused(crate::telemetry::Limit::Connections);
                    return std::future::ready(Err(io::Error::other(
                        "too many connections are open",
                    )));
                }
            },
            None => None,
        };
        // An answer is sent as it is written: held back until the client says
        // it has the last part (Nagle's algorithm), the first answer on a new
        // TLS connection waits some 40 ms. One which cannot be told so still
        // works, only later
        let _ = stream.set_nodelay(true);
        self.open.fetch_add(1, Ordering::Relaxed);
        std::future::ready(Ok((
            Held {
                inner: stream,
                _place: place,
                open: Arc::clone(&self.open),
            },
            service,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection taken sends what it is given at once: held back (Nagle's
    /// algorithm), the first answer on a new TLS connection took 43 ms, not 1.
    #[tokio::test]
    async fn a_connection_taken_holds_no_answer_back() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        assert!(!stream.nodelay().unwrap(), "held back until told otherwise");
        let (held, ()) = Connections::new(1).accept(stream, ()).await.unwrap();
        assert!(held.inner.nodelay().unwrap());
    }
}
