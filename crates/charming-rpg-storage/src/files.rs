//! The file store (see Assets in a world in docs/server/api-server.md): the files of pictures and
//! sounds, each kept once by the SHA-256 of its bytes, apart from worlds and
//! users, in a folder or an S3-compatible object store. A world file and the
//! users' store keep only what they know of each file, and its hash.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::StorageError;

/// The most a file can be, as kept: a sound's limit, the largest.
pub const MAX_FILE: u64 = 32 * 1024 * 1024;

/// What a file's bytes come to, by SHA-256: its name in the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileHash(pub [u8; 32]);

impl FileHash {
    pub fn of(bytes: &[u8]) -> Self {
        FileHash(Sha256::digest(bytes).into())
    }

    /// Its 64 hex digits, in lower case.
    pub fn hex(&self) -> String {
        hex(&self.0)
    }

    /// Reads 64 hex digits, in lower case, as `hex` writes them.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != 64 {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, pair) in text.as_bytes().chunks(2).enumerate() {
            let digit = |c: u8| match c {
                b'0'..=b'9' => Some(c - b'0'),
                b'a'..=b'f' => Some(c - b'a' + 10),
                _ => None,
            };
            out[i] = digit(pair[0])? << 4 | digit(pair[1])?;
        }
        Some(FileHash(out))
    }
}

impl serde::Serialize for FileHash {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.hex())
    }
}

impl std::fmt::Display for FileHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.hex())
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// Where files are kept. A file is put whole or not at all, and is never
/// changed once put, as its name is what it holds.
pub trait Files: Send + Sync {
    /// Keeps a file, whose hash is `hash`. Keeping one already kept does
    /// nothing.
    fn put(&self, hash: &FileHash, bytes: &[u8]) -> Result<(), StorageError>;
    fn get(&self, hash: &FileHash) -> Result<Option<Vec<u8>>, StorageError>;
    fn has(&self, hash: &FileHash) -> Result<bool, StorageError>;
    /// Removes a file; one not there is already removed.
    fn remove(&self, hash: &FileHash) -> Result<(), StorageError>;
    /// Every file kept, in order of hash.
    fn list(&self) -> Result<Vec<FileHash>, StorageError>;
    /// Where they are, in words, for the server to say as it starts.
    fn describe(&self) -> String;
}

/// Files in a folder: `<root>/<first two hex digits>/<hash>`.
pub struct FolderFiles {
    root: PathBuf,
}

/// Told apart, the files being written at once by one server.
static WRITING: AtomicU64 = AtomicU64::new(0);

impl FolderFiles {
    /// The folder, made if it is not there.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let root = root.into();
        std::fs::create_dir_all(&root).map_err(|e| {
            StorageError(format!(
                "the file store's folder {} could not be made: {e}",
                root.display()
            ))
        })?;
        Ok(FolderFiles { root })
    }

    fn path(&self, hash: &FileHash) -> PathBuf {
        let name = hash.hex();
        self.root.join(&name[..2]).join(name)
    }
}

fn io(what: &str, path: &Path, e: std::io::Error) -> StorageError {
    StorageError(format!("{what} {}: {e}", path.display()))
}

impl Files for FolderFiles {
    fn put(&self, hash: &FileHash, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.path(hash);
        if path.exists() {
            return Ok(());
        }
        let dir = path.parent().unwrap_or(&self.root);
        std::fs::create_dir_all(dir).map_err(|e| io("could not make", dir, e))?;
        // Written beside it, then renamed, so a file is whole or not there
        let part = dir.join(format!(
            "{}.{}-{}.part",
            hash.hex(),
            std::process::id(),
            WRITING.fetch_add(1, Ordering::Relaxed)
        ));
        let written = std::fs::File::create(&part)
            .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&part);
            return Err(io("could not write", &part, e));
        }
        std::fs::rename(&part, &path).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            io("could not keep", &path, e)
        })
    }

    fn get(&self, hash: &FileHash) -> Result<Option<Vec<u8>>, StorageError> {
        let path = self.path(hash);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io("could not read", &path, e)),
        }
    }

    fn has(&self, hash: &FileHash) -> Result<bool, StorageError> {
        Ok(self.path(hash).is_file())
    }

    fn remove(&self, hash: &FileHash) -> Result<(), StorageError> {
        let path = self.path(hash);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io("could not remove", &path, e)),
        }
    }

    fn list(&self) -> Result<Vec<FileHash>, StorageError> {
        let mut out = Vec::new();
        let dirs =
            std::fs::read_dir(&self.root).map_err(|e| io("could not read", &self.root, e))?;
        for dir in dirs.flatten() {
            let Ok(files) = std::fs::read_dir(dir.path()) else {
                continue;
            };
            for file in files.flatten() {
                if let Some(hash) = file.file_name().to_str().and_then(FileHash::parse) {
                    out.push(hash);
                }
            }
        }
        out.sort();
        Ok(out)
    }

    fn describe(&self) -> String {
        format!("in the folder {}", self.root.display())
    }
}

/// Where an S3-compatible object store is, and how to sign in to it.
#[derive(Clone, PartialEq, Eq)]
pub struct S3Config {
    /// Its address, e.g. `https://s3.eu-west-2.amazonaws.com` or
    /// `http://minio:9000`, with no path.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    /// What each file's key starts with, e.g. `charming`, or nothing.
    pub prefix: String,
    pub access_key: String,
    pub secret_key: String,
}

impl std::fmt::Debug for S3Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the secret, which a debug print would put in a log
        f.debug_struct("S3Config")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

/// Files in an S3-compatible object store, by path-style addresses, which
/// every such store takes, and signed with AWS Signature Version 4.
pub struct S3Files {
    config: S3Config,
    /// The endpoint's scheme and host, e.g. `http://minio:9000`.
    base: String,
    /// Its host, with a port which is not the scheme's own, as signed.
    host: String,
    agent: ureq::Agent,
}

impl S3Files {
    pub fn new(config: S3Config) -> Result<Self, StorageError> {
        let endpoint = config.endpoint.trim_end_matches('/').to_string();
        let (scheme, rest) = endpoint.split_once("://").ok_or_else(|| {
            StorageError(format!(
                "the object store's endpoint `{endpoint}` needs `https://` or `http://`"
            ))
        })?;
        if !matches!(scheme, "https" | "http") || rest.is_empty() || rest.contains('/') {
            return Err(StorageError(format!(
                "the object store's endpoint `{endpoint}` must be `https://` or `http://` and a host, with no path"
            )));
        }
        let host = match rest.rsplit_once(':') {
            Some((name, "443")) if scheme == "https" => name.to_string(),
            Some((name, "80")) if scheme == "http" => name.to_string(),
            _ => rest.to_string(),
        };
        if config.bucket.is_empty() || config.bucket.contains('/') {
            return Err(StorageError(
                "the object store needs a bucket, with no `/` in it".into(),
            ));
        }
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .redirects(0)
            .build();
        Ok(S3Files {
            base: format!("{scheme}://{rest}"),
            host,
            config,
            agent,
        })
    }

    fn key(&self, hash: &FileHash) -> String {
        let prefix = self.config.prefix.trim_matches('/');
        if prefix.is_empty() {
            hash.hex()
        } else {
            format!("{prefix}/{}", hash.hex())
        }
    }

    /// Sends a request, signed, and gives its answer, or its status for one
    /// which is not a success.
    fn send(
        &self,
        method: &str,
        key: Option<&str>,
        query: &[(&str, &str)],
        body: &[u8],
    ) -> Result<Result<ureq::Response, u16>, StorageError> {
        let path = match key {
            Some(key) => format!("/{}/{}", self.config.bucket, key),
            None => format!("/{}", self.config.bucket),
        };
        let request = Request {
            method,
            path: &path,
            query,
            headers: &[],
            payload: body,
        };
        let signed = sign(
            &self.config,
            &self.host,
            &request,
            &amz_date(std::time::SystemTime::now()),
        );
        let mut url = format!("{}{}", self.base, uri_encode(&path, false));
        if !query.is_empty() {
            url.push('?');
            url.push_str(&canonical_query(query));
        }
        let mut call = self.agent.request(method, &url);
        for (name, value) in &signed {
            call = call.set(name, value);
        }
        let answer = if body.is_empty() && method != "PUT" {
            call.call()
        } else {
            call.send_bytes(body)
        };
        match answer {
            Ok(response) => Ok(Ok(response)),
            Err(ureq::Error::Status(code, response)) => {
                if code == 403 || code >= 500 {
                    let mut said = String::new();
                    let _ = response.into_reader().take(4096).read_to_string(&mut said);
                    return Err(StorageError(format!(
                        "the object store answered {code}{}",
                        s3_said(&said)
                    )));
                }
                Ok(Err(code))
            }
            Err(e) => Err(StorageError(format!(
                "the object store at {} could not be reached: {e}",
                self.base
            ))),
        }
    }
}

/// What an S3 error's body says, as `: <Code>: <Message>`, or nothing.
fn s3_said(body: &str) -> String {
    match (tag(body, "Code"), tag(body, "Message")) {
        (Some(code), Some(message)) => format!(": {code}: {message}"),
        (Some(code), None) => format!(": {code}"),
        _ => String::new(),
    }
}

/// The text of the first `<name>…</name>` in some XML, with its few
/// entities read.
fn tag<'a>(xml: &'a str, name: &str) -> Option<std::borrow::Cow<'a, str>> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = xml.find(&open)? + open.len();
    let end = start + xml[start..].find(&close)?;
    let text = &xml[start..end];
    if text.contains('&') {
        Some(std::borrow::Cow::Owned(
            text.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&"),
        ))
    } else {
        Some(std::borrow::Cow::Borrowed(text))
    }
}

fn read_all(response: ureq::Response, limit: u64) -> Result<Vec<u8>, StorageError> {
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            StorageError(format!(
                "a file could not be read from the object store: {e}"
            ))
        })?;
    if bytes.len() as u64 > limit {
        return Err(StorageError(
            "a file in the object store is larger than any Charming keeps".into(),
        ));
    }
    Ok(bytes)
}

impl Files for S3Files {
    fn put(&self, hash: &FileHash, bytes: &[u8]) -> Result<(), StorageError> {
        match self.send("PUT", Some(&self.key(hash)), &[], bytes)? {
            Ok(_) => Ok(()),
            Err(code) => Err(StorageError(format!(
                "the object store would not keep a file: it answered {code}"
            ))),
        }
    }

    fn get(&self, hash: &FileHash) -> Result<Option<Vec<u8>>, StorageError> {
        match self.send("GET", Some(&self.key(hash)), &[], &[])? {
            Ok(response) => read_all(response, MAX_FILE).map(Some),
            Err(404) => Ok(None),
            Err(code) => Err(StorageError(format!(
                "the object store would not give a file: it answered {code}"
            ))),
        }
    }

    fn has(&self, hash: &FileHash) -> Result<bool, StorageError> {
        match self.send("HEAD", Some(&self.key(hash)), &[], &[])? {
            Ok(_) => Ok(true),
            Err(404) => Ok(false),
            Err(code) => Err(StorageError(format!(
                "the object store would not say whether it has a file: it answered {code}"
            ))),
        }
    }

    fn remove(&self, hash: &FileHash) -> Result<(), StorageError> {
        match self.send("DELETE", Some(&self.key(hash)), &[], &[])? {
            Ok(_) | Err(404) => Ok(()),
            Err(code) => Err(StorageError(format!(
                "the object store would not remove a file: it answered {code}"
            ))),
        }
    }

    fn list(&self) -> Result<Vec<FileHash>, StorageError> {
        let prefix = match self.config.prefix.trim_matches('/') {
            "" => String::new(),
            p => format!("{p}/"),
        };
        let mut out = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut query = vec![("list-type", "2"), ("prefix", prefix.as_str())];
            if let Some(token) = &token {
                query.push(("continuation-token", token.as_str()));
            }
            let response = match self.send("GET", None, &query, &[])? {
                Ok(response) => response,
                Err(code) => {
                    return Err(StorageError(format!(
                        "the object store would not list its files: it answered {code}"
                    )));
                }
            };
            let body = read_all(response, 16 * 1024 * 1024)?;
            let body = String::from_utf8_lossy(&body);
            let mut rest: &str = &body;
            while let Some(at) = rest.find("<Key>") {
                rest = &rest[at..];
                if let Some(key) = tag(rest, "Key")
                    && let Some(hash) = key.strip_prefix(prefix.as_str()).and_then(FileHash::parse)
                {
                    out.push(hash);
                }
                rest = &rest[5..];
            }
            match (
                tag(&body, "IsTruncated").as_deref(),
                tag(&body, "NextContinuationToken"),
            ) {
                (Some("true"), Some(next)) => token = Some(next.into_owned()),
                _ => break,
            }
        }
        out.sort();
        Ok(out)
    }

    fn describe(&self) -> String {
        format!(
            "in the object store at {}, bucket {}{}",
            self.base,
            self.config.bucket,
            match self.config.prefix.trim_matches('/') {
                "" => String::new(),
                p => format!(", under {p}/"),
            }
        )
    }
}

/// A request as it is signed.
pub struct Request<'a> {
    pub method: &'a str,
    /// The path, as written, before it is encoded.
    pub path: &'a str,
    pub query: &'a [(&'a str, &'a str)],
    /// Headers signed beside `host`, `x-amz-content-sha256` and `x-amz-date`,
    /// with their names in lower case.
    pub headers: &'a [(&'a str, &'a str)],
    pub payload: &'a [u8],
}

/// A time as AWS writes it, `20130524T000000Z`, in UTC.
fn amz_date(now: std::time::SystemTime) -> String {
    let seconds = now
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let of_day = seconds % 86_400;
    let (year, month, day) = civil(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

/// The year, month and day of a day counted from 1970-01-01, by Howard
/// Hinnant's `civil_from_days`.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Encodes as AWS asks: every byte but `A-Z a-z 0-9 - _ . ~`, and `/` too
/// unless it is a path.
fn uri_encode(text: &str, slash: bool) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(b));
            }
            b'/' if !slash => out.push('/'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn canonical_query(query: &[(&str, &str)]) -> String {
    let mut pairs: Vec<(String, String)> = query
        .iter()
        .map(|(k, v)| (uri_encode(k, true), uri_encode(v, true)))
        .collect();
    pairs.sort();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

type HmacSha256 = Hmac<Sha256>;

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    // A key of any length is taken, so this cannot fail
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key).unwrap_or_else(|_| {
        <HmacSha256 as Mac>::new_from_slice(&[]).unwrap_or_else(|_| unreachable!())
    });
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// The headers which sign a request, by AWS Signature Version 4: `host`,
/// `x-amz-content-sha256`, `x-amz-date` and `authorization`, beside those
/// the request has of its own.
pub fn sign(config: &S3Config, host: &str, request: &Request, date: &str) -> Vec<(String, String)> {
    let payload = hex(&Sha256::digest(request.payload));
    let mut headers: Vec<(String, String)> = vec![
        ("host".into(), host.into()),
        ("x-amz-content-sha256".into(), payload.clone()),
        ("x-amz-date".into(), date.into()),
    ];
    headers.extend(
        request
            .headers
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_string())),
    );
    headers.sort();
    let signed = headers
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        request.method,
        uri_encode(request.path, false),
        canonical_query(request.query),
        headers
            .iter()
            .map(|(k, v)| format!("{k}:{v}\n"))
            .collect::<String>(),
        signed,
        payload
    );
    let day = &date[..8.min(date.len())];
    let scope = format!("{day}/{}/s3/aws4_request", config.region);
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{date}\n{scope}\n{}",
        hex(&Sha256::digest(canonical.as_bytes()))
    );
    let key = [day, config.region.as_str(), "s3", "aws4_request"]
        .iter()
        .fold(
            format!("AWS4{}", config.secret_key).into_bytes(),
            |key, part| hmac(&key, part.as_bytes()),
        );
    let signature = hex(&hmac(&key, to_sign.as_bytes()));
    headers.push((
        "authorization".into(),
        format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope},SignedHeaders={signed},Signature={signature}",
            config.access_key
        ),
    ));
    // `host` is ureq's to send, from the address
    headers.retain(|(k, _)| k != "host");
    headers
}

/// What a sweep found: the files nothing holds, removed unless only asked,
/// and how many are held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swept {
    pub removed: Vec<FileHash>,
    pub held: usize,
    /// World files which could not be read, which may hold files, so
    /// nothing was removed.
    pub unread: Vec<PathBuf>,
}

/// Every file the world files in `worlds` and the users' libraries hold.
pub fn held(
    worlds: &Path,
    users: Option<&dyn crate::UserStore>,
) -> Result<(std::collections::BTreeSet<FileHash>, Vec<PathBuf>), StorageError> {
    let mut held = std::collections::BTreeSet::new();
    let mut unread = Vec::new();
    let entries = std::fs::read_dir(worlds).map_err(|e| io("could not read", worlds, e))?;
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "db"))
        .collect();
    paths.sort();
    for path in paths {
        let flags =
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let hashes = rusqlite::Connection::open_with_flags(&path, flags).and_then(|conn| {
            let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if version < 7 {
                // Before the file store, a world kept its pictures inside it
                return Ok(Vec::new());
            }
            let mut query = conn.prepare("SELECT hash FROM assets")?;
            let rows = query.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<String>, _>>()
        });
        match hashes {
            Ok(hashes) => held.extend(hashes.iter().filter_map(|h| FileHash::parse(h))),
            Err(_) => unread.push(path),
        }
    }
    if let Some(users) = users {
        let hashes = users.library_hashes().map_err(|e| StorageError(e.0))?;
        held.extend(hashes.iter().filter_map(|h| FileHash::parse(h)));
    }
    Ok((held, unread))
}

/// Removes every file no world and no library holds, or only says which
/// with `only_say`. Run while the server is stopped: a file just uploaded is
/// held by nothing until it is recorded. A world file which cannot be read
/// stops it removing anything.
pub fn sweep(
    files: &dyn Files,
    worlds: &Path,
    users: Option<&dyn crate::UserStore>,
    only_say: bool,
) -> Result<Swept, StorageError> {
    let (held, unread) = held(worlds, users)?;
    let unheld: Vec<FileHash> = files
        .list()?
        .into_iter()
        .filter(|h| !held.contains(h))
        .collect();
    if !only_say && unread.is_empty() {
        for hash in &unheld {
            files.remove(hash)?;
        }
    }
    Ok(Swept {
        removed: unheld,
        held: held.len(),
        unread,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> S3Config {
        S3Config {
            endpoint: "https://examplebucket.s3.amazonaws.com".into(),
            region: "us-east-1".into(),
            bucket: "examplebucket".into(),
            prefix: String::new(),
            access_key: "AKIAIOSFODNN7EXAMPLE".into(),
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        }
    }

    fn authorization(headers: &[(String, String)]) -> String {
        headers
            .iter()
            .find(|(k, _)| k == "authorization")
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    /// AWS's own example of a signed GET, in "Signature Calculations for the
    /// Authorization Header" of the S3 API reference.
    #[test]
    fn signs_aws_example_get() {
        let request = Request {
            method: "GET",
            path: "/test.txt",
            query: &[],
            headers: &[("range", "bytes=0-9")],
            payload: &[],
        };
        let signed = sign(
            &example(),
            "examplebucket.s3.amazonaws.com",
            &request,
            "20130524T000000Z",
        );
        assert_eq!(
            authorization(&signed),
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,SignedHeaders=host;range;x-amz-content-sha256;x-amz-date,Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    /// AWS's example of listing a bucket, whose query is signed sorted.
    #[test]
    fn signs_aws_example_list() {
        let request = Request {
            method: "GET",
            path: "/",
            query: &[("max-keys", "2"), ("prefix", "J")],
            headers: &[],
            payload: &[],
        };
        let signed = sign(
            &example(),
            "examplebucket.s3.amazonaws.com",
            &request,
            "20130524T000000Z",
        );
        assert_eq!(
            authorization(&signed),
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,SignedHeaders=host;x-amz-content-sha256;x-amz-date,Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
        );
    }

    #[test]
    fn dates_are_written_as_aws_writes_them() {
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_369_353_600);
        assert_eq!(amz_date(at), "20130524T000000Z");
        let leap = std::time::UNIX_EPOCH + Duration::from_secs(951_782_399);
        assert_eq!(amz_date(leap), "20000228T235959Z");
        let next = std::time::UNIX_EPOCH + Duration::from_secs(951_782_400);
        assert_eq!(amz_date(next), "20000229T000000Z");
    }

    #[test]
    fn a_hash_reads_back_as_written() {
        let hash = FileHash::of(b"a stone");
        assert_eq!(FileHash::parse(&hash.hex()), Some(hash));
        assert_eq!(FileHash::parse("not a hash"), None);
        assert_eq!(FileHash::parse(&hash.hex().to_uppercase()), None);
    }

    #[test]
    fn a_folder_keeps_and_removes() {
        let dir = tempfile::tempdir().unwrap();
        let files = FolderFiles::new(dir.path()).unwrap();
        let hash = FileHash::of(b"rain");
        assert!(!files.has(&hash).unwrap());
        files.put(&hash, b"rain").unwrap();
        files.put(&hash, b"rain").unwrap();
        assert_eq!(files.get(&hash).unwrap().as_deref(), Some(&b"rain"[..]));
        assert_eq!(files.list().unwrap(), vec![hash]);
        files.remove(&hash).unwrap();
        files.remove(&hash).unwrap();
        assert_eq!(files.get(&hash).unwrap(), None);
    }
}
