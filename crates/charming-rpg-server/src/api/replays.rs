//! Requests sent again (see Requests sent again in docs/API.md). A request
//! which changes something may carry an `Idempotency-Key`, a nonce the client
//! makes. If its answer is lost, e.g. as the network changes, the client sends
//! it again with the same key, and is given the answer the first was given,
//! rather than having it done twice. One still being worked on is waited for.
//!
//! Answers are kept by count, the oldest let go first, and in a file beside
//! the worlds, `kept-answers.sqlite`, so a server which restarts between a
//! send and its retry still gives the answer; those older than an hour are
//! not read back (see `KEPT_FOR`). The file is not in a backup or an archive,
//! as an answer holds what its asker was shown. A key is kept with who sent it and to where, so one person's key is never
//! another's, and with what was sent, so a key sent again with another body
//! is refused rather than told it was done. Only a request with a token is
//! kept, and not one its token did not let in, and each sender has a share
//! of what is kept, so nobody can push out another's answers.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tracing::Instrument as _;

use super::ApiError;
use super::archives::MAX_ARCHIVE;
use super::designs::MAX_UPLOAD;
use crate::files::MAX_SOUND;

/// The header a client sends its nonce in.
pub(super) const IDEMPOTENCY_KEY: &str = "idempotency-key";
/// Said on an answer given again.
const REPLAYED: &str = "idempotent-replayed";
/// How many answers are kept. A client sends again within seconds, so this
/// is far more than enough.
const KEPT: usize = 4096;
/// The most of an answer which is kept. The API's answers are small JSON.
const MAX_ANSWER: usize = 1 << 20;
/// The most of all the answers kept, past which the oldest go first.
const MAX_KEPT_BYTES: usize = 32 << 20;
/// The most answers kept for one sender, and the most of them, past which
/// their own oldest go first.
const KEPT_EACH: usize = 256;
const KEPT_BYTES_EACH: usize = MAX_KEPT_BYTES / 16;
/// The most of a body read to be compared, where a route sets no other
/// limit: axum's own.
const BODY_LIMIT: usize = 2 << 20;
/// The file the answers are kept in, beside the worlds. Not a world's: its
/// name does not end in `.db`, and a backup never copies it.
pub const KEPT_FILE: &str = "kept-answers.sqlite";
/// How long an answer kept in the file is given again, in seconds. A client
/// sends again within seconds, and a restart takes minutes at most.
const KEPT_FOR: i64 = 3600;
const SHORTEST_KEY: usize = 16;
const LONGEST_KEY: usize = 128;

type Key = [u8; 32];
/// Who sent a request, hashed.
type Sender = [u8; 32];
/// What a request sent, hashed: its body, and the seat it names.
type Sent = [u8; 32];

/// An answer as it was given, to give again.
#[derive(Clone)]
struct Kept {
    status: StatusCode,
    headers: Vec<(HeaderName, HeaderValue)>,
    body: Bytes,
}

enum Progress {
    /// Being worked on: whoever sends it again waits for this.
    Running(watch::Receiver<Option<Kept>>),
    Done(Kept),
}

struct Slot {
    sent: Sent,
    state: Progress,
}

/// The answers kept, by key, and the order they came in.
#[derive(Default)]
pub(super) struct Replays {
    store: Mutex<Store>,
}

impl Replays {
    /// The answers kept in `file`, those of the last hour given again, or
    /// none kept past a restart if the file cannot be had: that is said,
    /// and never stops the server.
    pub(super) fn open(file: &Path) -> Replays {
        let mut store = Store::default();
        match Disk::open(file) {
            Ok(disk) => {
                store.disk = Some(disk);
                store.load();
            }
            Err(e) => tracing::warn!(
                "answers to requests sent again are not kept past a restart: {} ({e})",
                file.display()
            ),
        }
        Replays {
            store: Mutex::new(store),
        }
    }
}

/// The file the answers are kept in.
struct Disk(rusqlite::Connection);

/// Seconds since 1970.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Headers as bytes: each name and value, with its length first.
fn pack(headers: &[(HeaderName, HeaderValue)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, value) in headers {
        for part in [name.as_str().as_bytes(), value.as_bytes()] {
            out.extend(u32::try_from(part.len()).unwrap_or(u32::MAX).to_be_bytes());
            out.extend(part);
        }
    }
    out
}

fn unpack(mut bytes: &[u8]) -> Option<Vec<(HeaderName, HeaderValue)>> {
    let mut parts: Vec<&[u8]> = Vec::new();
    while !bytes.is_empty() {
        let (len, rest) = bytes.split_first_chunk::<4>()?;
        let len = u32::from_be_bytes(*len) as usize;
        let part = rest.get(..len)?;
        parts.push(part);
        bytes = &rest[len..];
    }
    parts
        .chunks(2)
        .map(|pair| match pair {
            [name, value] => Some((
                HeaderName::from_bytes(name).ok()?,
                HeaderValue::from_bytes(value).ok()?,
            )),
            _ => None,
        })
        .collect()
}

impl Disk {
    fn open(file: &Path) -> rusqlite::Result<Disk> {
        let conn = rusqlite::Connection::open(file)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS kept (
                seq INTEGER PRIMARY KEY AUTOINCREMENT,
                key BLOB NOT NULL UNIQUE,
                sender BLOB NOT NULL,
                sent BLOB NOT NULL,
                status INTEGER NOT NULL,
                headers BLOB NOT NULL,
                body BLOB NOT NULL,
                at INTEGER NOT NULL
            )",
        )?;
        Ok(Disk(conn))
    }

    fn put(&self, key: &Key, sender: &Sender, sent: &Sent, kept: &Kept) {
        let done = self.0.execute(
            "INSERT OR REPLACE INTO kept (key, sender, sent, status, headers, body, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                &key[..],
                &sender[..],
                &sent[..],
                kept.status.as_u16(),
                pack(&kept.headers),
                kept.body.to_vec(),
                now()
            ],
        );
        if let Err(e) = done {
            tracing::warn!("an answer could not be kept in its file: {e}");
        }
    }

    /// The answers kept in the last hour, oldest first; the rest are let go.
    fn all(&self) -> Vec<(Key, Sender, Sent, Kept)> {
        let cutoff = now().saturating_sub(KEPT_FOR);
        if let Err(e) = self.0.execute("DELETE FROM kept WHERE at < ?1", [cutoff]) {
            tracing::warn!("old answers could not be let go of in their file: {e}");
        }
        let Ok(mut rows) = self
            .0
            .prepare("SELECT key, sender, sent, status, headers, body FROM kept ORDER BY seq")
        else {
            return Vec::new();
        };
        let read = rows.query_map([], |r| {
            Ok((
                r.get::<_, Vec<u8>>(0)?,
                r.get::<_, Vec<u8>>(1)?,
                r.get::<_, Vec<u8>>(2)?,
                r.get::<_, u16>(3)?,
                r.get::<_, Vec<u8>>(4)?,
                r.get::<_, Vec<u8>>(5)?,
            ))
        });
        let Ok(read) = read else {
            return Vec::new();
        };
        read.flatten()
            .filter_map(|(key, sender, sent, status, headers, body)| {
                Some((
                    Key::try_from(key).ok()?,
                    Sender::try_from(sender).ok()?,
                    Sent::try_from(sent).ok()?,
                    Kept {
                        status: StatusCode::from_u16(status).ok()?,
                        headers: unpack(&headers)?,
                        body: body.into(),
                    },
                ))
            })
            .collect()
    }

    fn delete(&self, key: &Key) {
        if let Err(e) = self
            .0
            .execute("DELETE FROM kept WHERE key = ?1", [&key[..]])
        {
            tracing::warn!("an answer could not be let go from its file: {e}");
        }
    }
}

#[derive(Default)]
struct Store {
    /// Where the answers are also kept, if they can be.
    disk: Option<Disk>,
    slots: BTreeMap<Key, Slot>,
    order: VecDeque<(Key, Sender)>,
    /// How many of `order` each sender has, and the size of their answers.
    each: BTreeMap<Sender, Share>,
    /// The size of the answers kept.
    bytes: usize,
}

#[derive(Default)]
struct Share {
    count: usize,
    bytes: usize,
}

impl Share {
    fn over(&self) -> bool {
        self.count > KEPT_EACH || self.bytes > KEPT_BYTES_EACH
    }
}

impl Store {
    /// Takes up the answers kept in the file by an earlier run, the oldest
    /// first, and lets go of those too old to give again.
    fn load(&mut self) {
        let Some(disk) = &self.disk else { return };
        let rows = disk.all();
        let mut senders = Vec::new();
        for (key, sender, sent, kept) in rows {
            let size = kept.body.len();
            self.slots.insert(
                key,
                Slot {
                    sent,
                    state: Progress::Done(kept),
                },
            );
            self.order.push_back((key, sender));
            let share = self.each.entry(sender).or_default();
            share.count += 1;
            share.bytes += size;
            self.bytes += size;
            senders.push(sender);
        }
        // Held to the limits as they are now
        for sender in senders {
            self.trim(sender);
        }
    }

    fn add(&mut self, key: Key, sender: Sender, slot: Slot) {
        self.slots.insert(key, slot);
        self.order.push_back((key, sender));
        self.each.entry(sender).or_default().count += 1;
        self.trim(sender);
    }

    /// Lets go of one, by where it is in `order`.
    fn remove_at(&mut self, at: usize) {
        let Some((key, sender)) = self.order.remove(at) else {
            return;
        };
        let size = match self.slots.remove(&key) {
            Some(Slot {
                state: Progress::Done(kept),
                ..
            }) => {
                if let Some(disk) = &self.disk {
                    disk.delete(&key);
                }
                kept.body.len()
            }
            _ => 0,
        };
        self.bytes = self.bytes.saturating_sub(size);
        if let Some(share) = self.each.get_mut(&sender) {
            share.count -= 1;
            share.bytes = share.bytes.saturating_sub(size);
            if share.count == 0 {
                self.each.remove(&sender);
            }
        }
    }

    /// Keeps the answer to `key`, from `sender`.
    fn done(&mut self, key: &Key, sender: Sender, kept: Kept) {
        let Some(slot) = self.slots.get_mut(key) else {
            return;
        };
        let size = kept.body.len();
        if let Some(disk) = &self.disk {
            disk.put(key, &sender, &slot.sent, &kept);
        }
        slot.state = Progress::Done(kept);
        self.bytes += size;
        self.each.entry(sender).or_default().bytes += size;
        self.trim(sender);
    }

    /// Lets go of `key`, which was not kept after all.
    fn forget(&mut self, key: &Key) {
        if let Some(at) = self.order.iter().position(|(k, _)| k == key) {
            self.remove_at(at);
        }
    }

    /// Lets the oldest answers go: `sender`'s own past their share, then
    /// anyone's past `KEPT` or `MAX_KEPT_BYTES`. One still being worked on is
    /// kept, so it is never done twice.
    fn trim(&mut self, sender: Sender) {
        while self.each.get(&sender).is_some_and(Share::over) {
            let oldest = self.order.iter().position(|(key, s)| {
                *s == sender
                    && matches!(
                        self.slots.get(key),
                        Some(Slot {
                            state: Progress::Done(_),
                            ..
                        })
                    )
            });
            let Some(at) = oldest else { break };
            self.remove_at(at);
        }
        while self.order.len() > KEPT || self.bytes > MAX_KEPT_BYTES {
            let Some((oldest, _)) = self.order.front() else {
                return;
            };
            if matches!(
                self.slots.get(oldest),
                Some(Slot {
                    state: Progress::Running(_),
                    ..
                })
            ) {
                return;
            }
            self.remove_at(0);
        }
    }
}

/// The parts, each with its length, hashed.
fn hash_of(parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.len().to_be_bytes());
        hash.update(part);
    }
    hash.finalize().into()
}

/// Who sent a request, by its token, hashed, so a token is never kept.
fn sender_of(headers: &HeaderMap) -> Sender {
    let who = headers
        .get(AUTHORIZATION)
        .map_or(&[][..], HeaderValue::as_bytes);
    hash_of(&[who])
}

/// What a request's key is kept under: who sent it, how, to where, and the
/// nonce.
fn key_of(headers: &HeaderMap, method: &Method, path: &str, nonce: &str) -> Key {
    hash_of(&[
        &sender_of(headers),
        method.as_str().as_bytes(),
        path.as_bytes(),
        nonce.as_bytes(),
    ])
}

/// What a request sent: its body, and the seat it plays, which changes what
/// it does as much as its body does.
fn sent_of(headers: &HeaderMap, body: &[u8]) -> Sent {
    let seat = headers
        .get(super::NAMED_SEAT)
        .map_or(&[][..], HeaderValue::as_bytes);
    hash_of(&[body, seat])
}

/// The most of a body a path takes, as `routes.rs` sets it, so a body is read
/// to be compared no further than the path would read it.
fn body_limit(path: &str) -> usize {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match parts.as_slice() {
        ["api", "v1", "assets"] | ["api", "v1", "worlds", _, "assets"] => MAX_SOUND + 1,
        ["api", "v1", "designs", "upload"] | ["api", "v1", "designs", _, "upload"] => MAX_UPLOAD,
        // An archive, of a world, its pictures and sounds, may be the largest
        ["api", "v1", "archives"] | ["api", "v1", "archives", "look"] => MAX_ARCHIVE,
        _ => BODY_LIMIT,
    }
}

/// A nonce is 16 to 128 letters, digits, `-` and `_`.
fn good_nonce(nonce: &str) -> bool {
    (SHORTEST_KEY..=LONGEST_KEY).contains(&nonce.len())
        && nonce
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A path and query's path.
fn request_path(path_and_query: &str) -> &str {
    path_and_query
        .split_once('?')
        .map_or(path_and_query, |(path, _)| path)
}

fn answer(kept: &Kept, replayed: bool) -> Response {
    let mut response = Response::new(Body::from(kept.body.clone()));
    *response.status_mut() = kept.status;
    let headers = response.headers_mut();
    for (name, value) in &kept.headers {
        headers.append(name.clone(), value.clone());
    }
    if replayed {
        headers.insert(REPLAYED, HeaderValue::from_static("true"));
    }
    response
}

/// An answer as it is given, and as it is kept: the same, unless it is too
/// long to keep. Read only up to `MAX_ANSWER`; past that, the first sender
/// is still given the whole, passed on as it comes and never held, and one
/// who sends again is told plainly that it was done.
async fn keep(response: Response) -> (Response, Kept) {
    use futures_util::StreamExt as _;
    let (parts, body) = response.into_parts();
    let headers: Vec<_> = parts
        .headers
        .iter()
        .map(|(n, v)| (n.clone(), v.clone()))
        .collect();
    let mut stream = body.into_data_stream();
    let mut read: Vec<Bytes> = Vec::new();
    let mut len = 0usize;
    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(chunk) => {
                len += chunk.len();
                read.push(chunk);
                if len > MAX_ANSWER {
                    // Too long to keep: what is read, then the rest as it comes
                    let whole = futures_util::stream::iter(read.into_iter().map(Ok)).chain(stream);
                    let given = Response::from_parts(parts, Body::from_stream(whole));
                    return (given, too_long_to_keep());
                }
            }
            Err(_) => {
                let kept = too_long_to_keep();
                return (answer(&kept, false), kept);
            }
        }
    }
    let kept = Kept {
        status: parts.status,
        headers,
        body: read.concat().into(),
    };
    (answer(&kept, false), kept)
}

/// What one who sends again is given for an answer too long to keep: `410`.
fn too_long_to_keep() -> Kept {
    Kept {
        status: StatusCode::GONE,
        headers: vec![(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        )],
        body: Bytes::from_static(
            br#"{"error":"this request was done, but its answer was too long to keep, so it cannot be given again; read what it changed instead"}"#,
        ),
    }
}

/// Gives a request sent again the answer its first was given.
pub(super) async fn replay(
    State(replays): State<Arc<Replays>>,
    request: Request,
    next: Next,
) -> Response {
    let reads = [Method::GET, Method::HEAD, Method::OPTIONS];
    // Signing in carries no token, so its key would be the nonce alone, and
    // its answer, the session's tokens, would be given to whoever sent it.
    if request.uri().path().starts_with("/api/v1/auth/") {
        return next.run(request).await;
    }
    let Some(nonce) = request.headers().get(IDEMPOTENCY_KEY) else {
        return next.run(request).await;
    };
    if reads.contains(request.method()) {
        return next.run(request).await;
    }
    let Some(nonce) = nonce.to_str().ok().filter(|n| good_nonce(n)) else {
        return ApiError::bad_request(format!(
            "an `Idempotency-Key` is {SHORTEST_KEY} to {LONGEST_KEY} letters, digits, `-` and `_`"
        ))
        .into_response();
    };
    // With no token there is nobody to keep it for: its key would be the
    // nonce alone, and anyone could fill what is kept
    if !request.headers().contains_key(AUTHORIZATION) {
        return next.run(request).await;
    }
    let path = request
        .uri()
        .path_and_query()
        .map_or("", |p| p.as_str())
        .to_string();
    let key = key_of(request.headers(), request.method(), &path, nonce);
    let who = sender_of(request.headers());
    // Read whole, to be compared with what was sent with the key before
    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, body_limit(request_path(&path))).await else {
        return ApiError::too_large().into_response();
    };
    let sent = sent_of(&parts.headers, &body);
    let request = Request::from_parts(parts, Body::from(body));

    let sender = {
        let mut store = replays.store.lock().unwrap_or_else(PoisonError::into_inner);
        match store.slots.get(&key) {
            Some(slot) if slot.sent != sent => {
                return ApiError::conflict("this `Idempotency-Key` was sent before with another request, so this one was not done; make a new key for each change",
                )
                .into_response();
            }
            Some(Slot {
                state: Progress::Done(kept),
                ..
            }) => return answer(kept, true),
            Some(Slot {
                state: Progress::Running(waiting),
                ..
            }) => Err(waiting.clone()),
            None => {
                let (sender, receiver) = watch::channel(None);
                let slot = Slot {
                    sent,
                    state: Progress::Running(receiver),
                };
                store.add(key, who, slot);
                Ok(sender)
            }
        }
    };
    let sender = match sender {
        Ok(sender) => sender,
        Err(mut waiting) => {
            // Sent again while the first is still being worked on.
            return match waiting.wait_for(Option::is_some).await {
                Ok(kept) => kept.as_ref().map_or_else(
                    || StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    |k| answer(k, true),
                ),
                Err(_) => {
                    ApiError::failed("the first of these requests stopped before it was answered")
                        .into_response()
                }
            };
        }
    };
    // Worked on apart from the connection, so it is finished and kept even
    // if the client has gone, as one whose answer was lost has.
    let worked = tokio::spawn(
        async move { keep(next.run(request).await).await }.instrument(tracing::Span::current()),
    );
    let (given, kept) = match worked.await {
        Ok(both) => both,
        Err(_) => {
            let mut store = replays.store.lock().unwrap_or_else(PoisonError::into_inner);
            store.forget(&key);
            return ApiError::failed("the request stopped before it was answered").into_response();
        }
    };
    {
        let mut store = replays.store.lock().unwrap_or_else(PoisonError::into_inner);
        if given.status() == StatusCode::UNAUTHORIZED {
            // Its token let nobody in, so it is nobody's to keep
            store.forget(&key);
        } else {
            store.done(&key, who, kept.clone());
        }
    }
    // Nobody may be waiting, which is no matter.
    let _ = sender.send(Some(kept));
    given
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Slot {
        Slot {
            sent: [0; 32],
            state: Progress::Running(watch::channel(None).1),
        }
    }

    /// One sender filling what is kept pushes out only their own oldest.
    #[test]
    fn each_sender_has_a_share_of_what_is_kept() {
        let mut store = Store::default();
        let (ann, bob) = ([1; 32], [2; 32]);
        let key = |sender: u8, n: usize| hash_of(&[&[sender], &n.to_be_bytes()]);
        let answer = |body: Vec<u8>| Kept {
            status: StatusCode::OK,
            headers: Vec::new(),
            body: Bytes::from(body),
        };
        store.add(key(2, 0), bob, running());
        store.done(&key(2, 0), bob, answer(b"bob's".to_vec()));
        for n in 0..KEPT * 2 {
            store.add(key(1, n), ann, running());
            store.done(&key(1, n), ann, answer(Vec::new()));
        }
        assert_eq!(store.each[&ann].count, KEPT_EACH);
        assert!(store.slots.contains_key(&key(2, 0)), "bob's is kept");
        assert!(store.slots.contains_key(&key(1, KEPT * 2 - 1)));
        assert!(!store.slots.contains_key(&key(1, 0)));
        assert_eq!(store.slots.len(), store.order.len());

        // Nor by the size of their answers, past which their own go
        for n in 0..64 {
            store.add(key(3, n), ann, running());
            store.done(&key(3, n), ann, answer(vec![0; MAX_ANSWER]));
        }
        assert!(store.each[&ann].bytes <= KEPT_BYTES_EACH);
        assert!(store.slots.contains_key(&key(2, 0)), "bob's is kept");
        store.forget(&key(2, 0));
        assert_eq!(store.each.get(&bob).map(|s| s.count), None);
        assert_eq!(store.bytes, store.each[&ann].bytes);
    }

    /// A body is read to be compared as far as its path takes, as `routes.rs`
    /// sets it.
    #[test]
    fn a_body_is_read_as_far_as_its_path_takes() {
        assert_eq!(body_limit("/api/v1/worlds/bonk/assets"), MAX_SOUND + 1);
        assert_eq!(body_limit("/api/v1/assets"), MAX_SOUND + 1);
        assert_eq!(body_limit("/api/v1/designs/upload"), MAX_UPLOAD);
        assert_eq!(body_limit("/api/v1/designs/d1/upload"), MAX_UPLOAD);
        assert_eq!(body_limit("/api/v1/worlds/bonk/actions"), BODY_LIMIT);
        // A world's archive of a few turns of a fifth edition game was 2.1 MB, and refused
        // by this before the route's own limit was reached (a play-test,
        // 2026-11-30)
        assert_eq!(body_limit("/api/v1/archives"), MAX_ARCHIVE);
        assert_eq!(body_limit("/api/v1/archives/look"), MAX_ARCHIVE);
        assert_eq!(
            request_path("/api/v1/worlds/bonk/assets?kind=picture"),
            "/api/v1/worlds/bonk/assets"
        );
    }

    /// An answer over the most kept is still given whole to its first sender,
    /// passed on rather than held, and a retry is told it was done and was too
    /// long to keep, not `500`.
    #[tokio::test]
    async fn an_answer_too_long_to_keep_is_given_whole_once() {
        let big = "x".repeat(MAX_ANSWER + 1);
        let (given, kept) = keep(big.clone().into_response()).await;
        assert_eq!(given.status(), StatusCode::OK);
        let body = axum::body::to_bytes(given.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body.len(), big.len());
        assert_eq!(kept.status, StatusCode::GONE);
        assert!(
            std::str::from_utf8(&kept.body)
                .unwrap()
                .contains("was done")
        );
        let (given, kept) = keep("small".into_response()).await;
        let body = axum::body::to_bytes(given.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body, kept.body);
        assert_eq!(kept.status, StatusCode::OK);
    }

    /// A runaway answer is not read whole to be kept: a body which never ends
    /// is given on, in chunks, and only what was read past the limit is held.
    #[tokio::test]
    async fn a_runaway_answer_is_not_held_whole() {
        use futures_util::StreamExt as _;
        let chunk = Bytes::from(vec![b'x'; 64 << 10]);
        let endless = futures_util::stream::repeat(chunk).map(Ok::<_, std::io::Error>);
        let response = Response::new(Body::from_stream(endless));
        let (given, kept) = keep(response).await;
        assert_eq!(kept.status, StatusCode::GONE);
        let mut stream = given.into_body().into_data_stream();
        let mut got = 0usize;
        while got < 3 * MAX_ANSWER {
            got += stream.next().await.unwrap().unwrap().len();
        }
    }

    /// An answer's headers are kept and read back as they were.
    #[test]
    fn headers_are_packed_and_unpacked() {
        let headers = vec![
            (
                axum::http::header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            ),
            (
                HeaderName::from_static("charming-build"),
                HeaderValue::from_static("abc"),
            ),
        ];
        assert_eq!(unpack(&pack(&headers)), Some(headers));
        assert_eq!(unpack(&pack(&[])), Some(Vec::new()));
        assert_eq!(unpack(&[0, 0, 0, 9, 1]), None);
    }

    #[test]
    fn a_nonce_is_plain_and_long_enough() {
        assert!(good_nonce("0123456789abcdef"));
        assert!(good_nonce("a-b_c-d_e-f_g-h_i"));
        assert!(!good_nonce("short"));
        assert!(!good_nonce("has spaces in it, too many"));
        assert!(!good_nonce(&"x".repeat(LONGEST_KEY + 1)));
    }

    #[test]
    fn a_key_is_its_senders_own() {
        let mut ann = HeaderMap::new();
        ann.insert(AUTHORIZATION, HeaderValue::from_static("Bearer ann"));
        let mut bob = HeaderMap::new();
        bob.insert(AUTHORIZATION, HeaderValue::from_static("Bearer bob"));
        let nonce = "0123456789abcdef";
        let post = Method::POST;
        assert_ne!(
            key_of(&ann, &post, "/a", nonce),
            key_of(&bob, &post, "/a", nonce)
        );
        assert_ne!(
            key_of(&ann, &post, "/a", nonce),
            key_of(&ann, &post, "/b", nonce)
        );
        assert_eq!(
            key_of(&ann, &post, "/a", nonce),
            key_of(&ann, &post, "/a", nonce)
        );
    }
}
