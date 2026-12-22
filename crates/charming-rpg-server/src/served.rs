//! Where the server keeps files of pictures and sounds, and how a browser is
//! sent them: by addresses the server signed, on an origin of their own
//! where the operator gives one (see The file store
//! in docs/server/api-server.md).

use std::path::Path;
use std::sync::Arc;

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use charming_rpg_storage::files::{FileHash, Files, FolderFiles};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::links::Links;

/// How the server keeps and serves files, from `charming-rpg serve`'s flags.
#[derive(Default, Clone)]
pub struct FilesConfig {
    /// Where files are kept. `None` is the folder `files` beside the world
    /// files.
    pub store: Option<Arc<dyn Files>>,
    /// What addresses are signed with. `None` is `files.key` beside the
    /// world files, made at random the first time.
    pub key: Option<Vec<u8>>,
    /// An origin of their own, e.g. `https://files.example.org`, with the
    /// server's base path if it is served under one there. `None` serves
    /// them from the page's own.
    pub origin: Option<String>,
    /// Whether links are fetched, and from where.
    pub links: Links,
}

/// The file store, the key and the origin, as the server uses them.
pub struct Served {
    store: Arc<dyn Files>,
    key: Vec<u8>,
    origin: Option<String>,
    /// The origin's host, with its port, as a request to it names it.
    host: Option<String>,
    links: Links,
}

const KEY_FILE: &str = "files.key";
const KEY_BYTES: usize = 32;
/// An hour, in seconds.
const HOUR: u64 = 3600;

impl Served {
    pub fn new(config: FilesConfig, worlds: &Path) -> Result<Self, String> {
        let store = match config.store {
            Some(store) => store,
            None => Arc::new(FolderFiles::new(worlds.join("files")).map_err(|e| e.0)?),
        };
        let key = match config.key {
            Some(key) if key.len() >= 16 => key,
            Some(_) => return Err("the files' key must be at least 16 bytes".into()),
            None => kept_key(&worlds.join(KEY_FILE))?,
        };
        let origin = config
            .origin
            .map(|o| o.trim_end_matches('/').to_string())
            .filter(|o| !o.is_empty());
        let host = match &origin {
            Some(origin) => Some(host_of(origin)?),
            None => None,
        };
        Ok(Served {
            store,
            key,
            origin,
            host,
            links: config.links,
        })
    }

    pub fn store(&self) -> &Arc<dyn Files> {
        &self.store
    }

    /// Whether links are fetched, and from where.
    pub fn links(&self) -> &Links {
        &self.links
    }

    /// The origin files are served from, if it is one of their own.
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// Where the files are kept and served from, in words, for the server
    /// to say as it starts.
    pub fn describe(&self) -> String {
        match &self.origin {
            Some(origin) => format!(
                "Files are kept {}, and served from {origin}.",
                self.store.describe()
            ),
            None => format!(
                "Files are kept {}, and served from the page's own origin, sandboxed. Give them one of their own with --files-origin (see The file store in docs/server/api-server.md).",
                self.store.describe()
            ),
        }
    }

    /// The address of a file for a viewer the server has found may have it,
    /// lasting until the end of the hour after the next.
    pub fn address(&self, hash: &FileHash, ending: &str, now_ms: u64) -> String {
        let name = format!("{}.{ending}", hash.hex());
        let until = (now_ms / 1000 / HOUR + 2) * HOUR;
        let sign = self.signature(&name, until);
        let path = format!("files/{name}?until={until}&sign={sign}");
        match &self.origin {
            Some(origin) => format!("{origin}/{path}"),
            // Relative to the page's `<base>`, as every address is
            None => path,
        }
    }

    fn signature(&self, name: &str, until: u64) -> String {
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&self.key)
            .unwrap_or_else(|_| unreachable!("an HMAC takes a key of any length"));
        mac.update(format!("{name}|{until}").as_bytes());
        let bytes = mac.finalize().into_bytes();
        // 128 bits are plenty for an address which lasts two hours
        crate::secrets::to_hex(&bytes[..16])
    }

    /// Whether an address is one this server signed, and has not ended.
    pub fn signed(&self, name: &str, until: u64, sign: &str, now_ms: u64) -> bool {
        if until.saturating_mul(1000) <= now_ms || until > now_ms / 1000 + 3 * HOUR {
            return false;
        }
        let want = self.signature(name, until);
        // Compared in full whatever differs, so the time says nothing
        want.len() == sign.len()
            && want
                .bytes()
                .zip(sign.bytes())
                .fold(0u8, |d, (a, b)| d | (a ^ b))
                == 0
    }

    /// Whether a request for a file came to where files are served: their
    /// own origin's host, where there is one.
    pub fn is_for_files(&self, headers: &HeaderMap) -> bool {
        match &self.host {
            None => true,
            Some(host) => headers
                .get(header::HOST)
                .and_then(|h| h.to_str().ok())
                .is_some_and(|h| h.eq_ignore_ascii_case(host)),
        }
    }
}

/// The host, and a port which is not its scheme's own, of an origin.
fn host_of(origin: &str) -> Result<String, String> {
    let bad = || {
        format!(
            "--files-origin `{origin}` must be https:// or http:// and a host, e.g. https://files.example.org"
        )
    };
    let (scheme, rest) = origin.split_once("://").ok_or_else(bad)?;
    let host = rest.split('/').next().unwrap_or_default();
    if !matches!(scheme, "https" | "http") || host.is_empty() {
        return Err(bad());
    }
    Ok(match host.rsplit_once(':') {
        Some((name, "443")) if scheme == "https" => name.to_string(),
        Some((name, "80")) if scheme == "http" => name.to_string(),
        _ => host.to_string(),
    })
}

/// The key in `path`, or a new one, kept there, read by its owner alone.
fn kept_key(path: &Path) -> Result<Vec<u8>, String> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let text = text.trim();
        let key: Option<Vec<u8>> = (0..text.len())
            .step_by(2)
            .map(|i| {
                text.get(i..i + 2)
                    .and_then(|p| u8::from_str_radix(p, 16).ok())
            })
            .collect();
        return match key {
            Some(key) if key.len() >= 16 => Ok(key),
            _ => Err(format!(
                "{} is not a key: remove it, and a new one is made",
                path.display()
            )),
        };
    }
    let mut key = vec![0u8; KEY_BYTES];
    getrandom::fill(&mut key).map_err(|e| format!("no key could be made for files: {e}"))?;
    let text = crate::secrets::to_hex(&key);
    crate::secrets::create_private(path, &text)
        .map_err(|e| format!("{} could not be written: {e}", path.display()))?;
    Ok(key)
}

/// A file, as it is served: its own type, sandboxed, kept by the browser
/// while its address lasts, and in part where a range of it is asked for, as
/// a sound which starts part way in asks.
pub fn answer(media: &'static str, bytes: Vec<u8>, keep_s: u64, headers: &HeaderMap) -> Response {
    let mut common = vec![
        (header::CONTENT_TYPE, HeaderValue::from_static(media)),
        (
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("sandbox; default-src 'none'"),
        ),
        (header::ACCEPT_RANGES, HeaderValue::from_static("bytes")),
        (
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ),
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("cross-origin"),
        ),
    ];
    if let Ok(keep) = HeaderValue::from_str(&format!("private, max-age={keep_s}, immutable")) {
        common.push((header::CACHE_CONTROL, keep));
    }
    let total = bytes.len();
    let range = headers
        .get(header::RANGE)
        .and_then(|r| r.to_str().ok())
        .map(|r| range_of(r, total));
    let mut response = match range {
        None => (StatusCode::OK, bytes).into_response(),
        Some(Some((start, end))) => {
            let part = bytes[start..=end].to_vec();
            let mut r = (StatusCode::PARTIAL_CONTENT, part).into_response();
            if let Ok(v) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total}")) {
                r.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            r
        }
        Some(None) => {
            let mut r = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
            if let Ok(v) = HeaderValue::from_str(&format!("bytes */{total}")) {
                r.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            r
        }
    };
    for (name, value) in common {
        response.headers_mut().insert(name, value);
    }
    response
}

/// The first and last byte of one range, `bytes=a-b`, `bytes=a-` or
/// `bytes=-n`, within a file of `total` bytes. Several ranges are answered
/// as their first.
fn range_of(text: &str, total: usize) -> Option<(usize, usize)> {
    let spec = text.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (from, to) = spec.split_once('-')?;
    if total == 0 {
        return None;
    }
    let (start, end) = match (from.trim(), to.trim()) {
        ("", n) => {
            let n: usize = n.parse().ok()?;
            (total.saturating_sub(n), total - 1)
        }
        (a, "") => (a.parse().ok()?, total - 1),
        (a, b) => (a.parse().ok()?, b.parse::<usize>().ok()?.min(total - 1)),
    };
    (start <= end && start < total).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Served files, kept in a folder removed when the folder given with them
    /// is dropped, as the test ends.
    fn served(origin: Option<&str>) -> (tempfile::TempDir, Served) {
        let dir = tempfile::tempdir().unwrap();
        let served = Served::new(
            FilesConfig {
                store: None,
                key: Some(b"a key of sixteen bytes or more".to_vec()),
                origin: origin.map(String::from),
                links: Links::Anywhere,
            },
            dir.path(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        (dir, served)
    }

    fn parts(address: &str) -> (String, u64, String) {
        let (path, query) = address.split_once('?').unwrap_or_default();
        let name = path.rsplit('/').next().unwrap_or_default().to_string();
        let mut until = 0;
        let mut sign = String::new();
        for pair in query.split('&') {
            match pair.split_once('=') {
                Some(("until", v)) => until = v.parse().unwrap_or_default(),
                Some(("sign", v)) => sign = v.to_string(),
                _ => {}
            }
        }
        (name, until, sign)
    }

    #[test]
    fn an_address_works_until_it_ends_and_not_once_changed() {
        let (_dir, s) = served(None);
        let hash = FileHash::of(b"map");
        let now = 1_764_000_000_000;
        let address = s.address(&hash, "png", now);
        assert!(address.starts_with("files/"), "{address}");
        let (name, until, sign) = parts(&address);
        assert!(s.signed(&name, until, &sign, now));
        assert!(s.signed(&name, until, &sign, until * 1000 - 1));
        assert!(!s.signed(&name, until, &sign, until * 1000), "ended");
        let other = format!("{}.png", FileHash::of(b"another").hex());
        assert!(!s.signed(&other, until, &sign, now), "another file");
        assert!(!s.signed(&name, until + 3600, &sign, now), "longer");
        assert!(!s.signed(&name, until, &sign.replace('a', "b"), now));
        // The same for an hour, so a browser keeps it
        assert_eq!(s.address(&hash, "png", now + 1000), address);
    }

    #[test]
    fn an_origin_of_their_own_is_where_addresses_go() {
        let (_dir, s) = served(Some("https://files.example.org:443/"));
        let address = s.address(&FileHash::of(b"map"), "png", 0);
        assert!(
            address.starts_with("https://files.example.org:443/files/"),
            "{address}"
        );
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("files.example.org"));
        assert!(s.is_for_files(&headers));
        headers.insert(
            header::HOST,
            HeaderValue::from_static("charming.example.org"),
        );
        assert!(!s.is_for_files(&headers));
    }

    #[test]
    fn ranges_are_read_as_browsers_send_them() {
        assert_eq!(range_of("bytes=0-", 10), Some((0, 9)));
        assert_eq!(range_of("bytes=2-4", 10), Some((2, 4)));
        assert_eq!(range_of("bytes=2-40", 10), Some((2, 9)));
        assert_eq!(range_of("bytes=-3", 10), Some((7, 9)));
        assert_eq!(range_of("bytes=12-", 10), None);
        assert_eq!(range_of("bytes=5-2", 10), None);
    }
}
