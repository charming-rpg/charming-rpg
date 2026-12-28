//! The web page, a client of the API (see The page and the module in docs/page/module.md). Its files are built into
//! the binary, and need no token: they hold only the program, and everything
//! about a world comes through the API.

use std::sync::{Arc, LazyLock};

use axum::Extension;
use axum::extract::RawQuery;
use axum::http::header::{
    ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING, CONTENT_TYPE, ETAG, HeaderName,
    IF_NONE_MATCH, REFERRER_POLICY, VARY,
};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};

use crate::base::Base;

/// Only this server's own script, style and API; `data:` for pictures a page
/// draws from one, and `'self'` for a map's backgrounds and the icon. `'wasm-unsafe-eval'` lets it run the engine's own module, which
/// is compiled from this server's source, for previews (see Creation in docs/engine/characters.md).
/// Trusted Types keep the page with no HTML sinks: nothing may be put into
/// one as a string, and its one policy, `charming`, makes the address of a
/// worker from the page's own scripts alone (see The page's security policy
/// in docs/page/module.md).
pub const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
                      connect-src 'self'; img-src 'self' data:; base-uri 'self'; \
                      form-action 'none'; frame-ancestors 'none'; \
                      require-trusted-types-for 'script'; trusted-types charming";

const SECURITY_POLICY: HeaderName = HeaderName::from_static("content-security-policy");
const NO_SNIFF: HeaderName = HeaderName::from_static("x-content-type-options");

/// For a file of game content or a picture, opened on its own at its
/// address: nothing in it runs or loads, and it has an origin of its own, so
/// an SVG with a script in it cannot reach the page's tokens (see What
/// players send in BACKLOG.md). Drawn in the page, by `<img>`, `<use>` or a
/// stylesheet, the page's own policy applies, and this changes nothing.
pub const CONTENT_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// What a file holds, in short: the first 16 hex digits of its SHA-256. The
/// same bytes always give the same stamp.
pub fn stamp(bytes: &[u8]) -> String {
    crate::secrets::to_hex(&Sha256::digest(bytes)[..8])
}

const SCRIPT: &str = "text/javascript; charset=utf-8";

/// A script of the page, by its name in `web/`, as `FILES` holds it.
macro_rules! script {
    ($name:literal) => {
        (
            concat!("/", $name, ".js"),
            SCRIPT,
            include_str!(concat!("../web/", $name, ".js")),
        )
    };
}

/// The page's own files: each one's path, type and text. Each is served at
/// its path by `page_file`, and named in the page with its stamp; a new
/// script needs only a line here and its import in `main.js`, as the import
/// map names every one.
pub const FILES: &[(&str, &str, &str)] = &[
    // Joined by `build.rs` from its parts in `web/style/`
    (
        "/style.css",
        "text/css; charset=utf-8",
        include_str!(concat!(env!("OUT_DIR"), "/style.css")),
    ),
    script!("model"),
    script!("measure"),
    script!("picker"),
    script!("sheet"),
    script!("engine"),
    script!("previews"),
    script!("creation"),
    script!("creationstate"),
    script!("creationpreview"),
    script!("creationsend"),
    script!("creationsteps"),
    script!("creationsheet"),
    script!("map"),
    script!("mapaim"),
    script!("mapcells"),
    script!("mapdoors"),
    script!("mapdraw"),
    script!("mapdrawings"),
    script!("mapengine"),
    script!("mapfog"),
    script!("mapgeometry"),
    script!("mapinput"),
    script!("mapkey"),
    script!("mapkeys"),
    script!("maplayers"),
    script!("mapmoving"),
    script!("mapoverlay"),
    script!("mappaint"),
    script!("mappicked"),
    script!("mapsites"),
    script!("mappictures"),
    script!("mapfind"),
    script!("mapnewcomers"),
    script!("mapruler"),
    script!("mapsettings"),
    script!("mapstate"),
    script!("maptiles"),
    script!("maptoolbar"),
    script!("maptray"),
    script!("maptriggers"),
    script!("mapundo"),
    script!("mapview"),
    script!("dice"),
    script!("graph"),
    script!("editor"),
    script!("hcltext"),
    script!("editorkinds"),
    script!("editorrules"),
    script!("editorform"),
    script!("grants"),
    script!("blocks"),
    script!("encounters"),
    script!("encountertext"),
    script!("encountermap"),
    script!("encounterwizard"),
    script!("cards"),
    script!("party"),
    script!("starts"),
    script!("designmap"),
    script!("designmarks"),
    script!("designtext"),
    script!("endings"),
    script!("rewards"),
    script!("conditions"),
    script!("recipes"),
    script!("places"),
    script!("authorplace"),
    script!("designdraw"),
    script!("placestab"),
    script!("whereabouts"),
    script!("guide"),
    script!("problems"),
    script!("workshop"),
    script!("workshopfiles"),
    script!("workshoptests"),
    script!("users"),
    script!("welcome"),
    script!("keys"),
    script!("removal"),
    script!("agreements"),
    script!("gm"),
    script!("app"),
    script!("signin"),
    script!("library"),
    script!("world"),
    script!("actionlist"),
    script!("actions"),
    script!("listen"),
    script!("dialogs"),
    script!("people"),
    script!("discord"),
    script!("safety"),
    script!("seatcards"),
    script!("lists"),
    script!("explain"),
    script!("play"),
    script!("table"),
    script!("entities"),
    script!("asks"),
    script!("askrequests"),
    script!("statuses"),
    script!("fights"),
    script!("panels"),
    script!("phone"),
    script!("media"),
    script!("windows"),
    script!("main"),
    script!("vdom"),
    script!("wentaway"),
    script!("markdown"),
    script!("prose"),
    script!("prosewindow"),
    script!("words"),
    script!("vendor/preact"),
];

/// Others' code the page carries, as it was published, each by the plain name
/// its modules import it by (see `web/vendor/README.md`).
pub const VENDOR: &[(&str, &str)] = &[("preact", "/vendor/preact.js")];

/// The page's scripts which are not modules: the model, which is also its
/// SharedWorker's script, and so cannot import (see The local model in
/// docs/page/module.md), and the worker which works out a step's previews (see Sheets
/// in the module in docs/page/module.md). The page loads the model by its stamp, and
/// each worker by its `meta`.
const CLASSIC: &[&str] = &["/model.js", "/previews.js"];

/// Each of the page's own files, by its path, with its stamp.
static STAMPS: LazyLock<Vec<(&'static str, String)>> = LazyLock::new(|| {
    let mut stamps: Vec<(&'static str, String)> = FILES
        .iter()
        .map(|(path, _, text)| (*path, stamp(text.as_bytes())))
        .collect();
    for (path, _, module) in MODULES {
        if let Some(plain) = module {
            stamps.push((path, stamp(plain)));
        }
    }
    stamps
});

/// What the page is, in short: a stamp of every file's stamp. It is in the
/// page as `<meta name="charming-build">` and in every answer of the API as
/// `Charming-Build`, so a page can tell that the server it asks has been
/// upgraded under it (see Versions in docs/page/module.md).
pub static BUILD: LazyLock<String> = LazyLock::new(|| {
    let all: String = STAMPS
        .iter()
        .map(|(path, stamp)| format!("{path}={stamp};"))
        .collect();
    stamp(all.as_bytes())
});

/// One of the page's own files as the page names it, relative to its
/// `<base>` and with its stamp, e.g. `style.css?v=3f9c…`, for a page the
/// server makes beside the page (see Guides in docs/page/module.md).
pub fn stamped(path: &str) -> String {
    let file = path.trim_start_matches('/');
    match stamp_of(path) {
        Some(stamp) => format!("{file}?v={stamp}"),
        None => file.to_string(),
    }
}

fn stamp_of(path: &str) -> Option<&'static str> {
    STAMPS
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, s)| s.as_str())
}

/// The page, naming each of its files with its stamp, `app.js?v=<stamp>`,
/// so a browser fetches a file again exactly when it has changed, and keeps
/// it otherwise. Each module's address is in a `meta` for `engine.js`. Every
/// address is relative to the page's `<base>`, which `index` gives.
static INDEX: LazyLock<String> = LazyLock::new(|| {
    let mut page = include_str!("../web/index.html").to_string();
    for (path, stamp) in STAMPS.iter() {
        let file = path.trim_start_matches('/');
        page = page.replace(&format!("\"{file}\""), &format!("\"{file}?v={stamp}\""));
    }
    page = page.replacen(
        "<title>",
        &format!(
            "<meta name=\"charming-build\" content=\"{}\">\n  <title>",
            *BUILD
        ),
        1,
    );
    for (path, name, _) in MODULES {
        if let Some(module) = stamp_of(path) {
            let file = path.trim_start_matches('/');
            page = page.replace(
                "<title>",
                &format!("<meta name=\"{name}\" content=\"{file}?v={module}\">\n  <title>"),
            );
        }
    }
    page.replacen(
        "<script type=\"importmap\"></script>",
        &format!("<script type=\"importmap\">{}</script>", *IMPORT_MAP),
        1,
    )
});

/// Where the page's modules import each other from: each as `./app.js`,
/// mapped to its stamp, `./app.js?v=<stamp>`, so a browser keeps it as it
/// keeps the rest, and every module has one address, and so one copy. It is
/// relative to the page's `<base>`, as the modules' own imports are.
static IMPORT_MAP: LazyLock<String> = LazyLock::new(|| {
    let imports: serde_json::Map<String, serde_json::Value> = FILES
        .iter()
        .filter(|(path, kind, _)| *kind == SCRIPT && !CLASSIC.contains(path))
        .map(|(path, _, _)| {
            let name = match VENDOR.iter().find(|(_, p)| p == path) {
                Some((name, _)) => (*name).to_string(),
                None => format!("./{}", path.trim_start_matches('/')),
            };
            (name, format!("./{}", stamped(path)).into())
        })
        .collect();
    serde_json::json!({ "imports": imports }).to_string()
});

/// The import map as the page's policy allows it: an inline script, which
/// runs only as the policy names its hash.
static IMPORT_MAP_HASH: LazyLock<String> = LazyLock::new(|| {
    format!(
        "'sha256-{}'",
        base64(&Sha256::digest(IMPORT_MAP.as_bytes()))
    )
});

/// Bytes as base64, with padding, as a policy's hash is written.
fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                let digit = (n >> (18 - 6 * i)) & 63;
                out.push(char::from(DIGITS[digit as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// How long a file may be kept: for good when asked for by its current
/// stamp, as that name never holds anything else; otherwise it is checked
/// each time, so a new build's file is seen at once.
fn keeping(path: &str, query: Option<&str>) -> &'static str {
    match (stamp_of(path), query.and_then(|q| q.strip_prefix("v="))) {
        (Some(now), Some(asked)) if now == asked => "public, max-age=31536000, immutable",
        _ => "no-cache",
    }
}

/// The answer to a file asked for by a stamp it no longer has: `410`, which
/// no browser keeps. A page from before an upgrade is not given today's file
/// under yesterday's name, which would run old scripts against a new module;
/// what it cannot load it does without, and its model tells it to reload
/// (see Versions in docs/page/module.md). A file asked for with no stamp is as it is now.
fn replaced(path: &str, query: Option<&str>) -> Option<Response> {
    let now = stamp_of(path)?;
    let asked = query?.strip_prefix("v=")?;
    if asked == now {
        return None;
    }
    Some(
        (
            StatusCode::GONE,
            [
                (CONTENT_TYPE, "text/plain; charset=utf-8"),
                (CACHE_CONTROL, "no-store"),
                (NO_SNIFF, "nosniff"),
            ],
            "Charming has been upgraded: reload the page.",
        )
            .into_response(),
    )
}

fn file(kind: &'static str, keep: &'static str, body: impl IntoResponse) -> impl IntoResponse {
    (
        [
            (CONTENT_TYPE, kind),
            (SECURITY_POLICY, POLICY),
            (NO_SNIFF, "nosniff"),
            (REFERRER_POLICY, "no-referrer"),
            (CACHE_CONTROL, keep),
        ],
        body,
    )
}

/// The page's policy, letting pictures and sounds come from the files'
/// origin too, where they have one of their own (see The file store
/// in docs/server/api-server.md).
#[derive(Clone)]
pub struct PagePolicy(pub Arc<str>);

impl PagePolicy {
    pub fn new(files_origin: Option<&str>) -> Self {
        // The origin alone: a policy's source names no path
        let origin = files_origin.map(|o| {
            let (scheme, rest) = o.split_once("://").unwrap_or(("https", o));
            format!(" {scheme}://{}", rest.split('/').next().unwrap_or_default())
        });
        let other = origin.unwrap_or_default();
        let policy = POLICY
            .replace(
                "img-src 'self' data:;",
                &format!("img-src 'self' data:{other}; media-src 'self'{other};"),
            )
            .replace(
                "script-src 'self'",
                &format!("script-src 'self' {}", *IMPORT_MAP_HASH),
            );
        PagePolicy(Arc::from(policy))
    }
}

/// The page, with its `<base>` the path the server is served under, so its
/// files and the API are found there, from any address of the page, such as
/// `/charming/auth/callback`.
pub async fn index(
    base: Option<Extension<Base>>,
    policy: Option<Extension<PagePolicy>>,
) -> impl IntoResponse {
    let page = match base {
        Some(Extension(Base(base))) => {
            INDEX.replacen("<base href=\"/\">", &format!("<base href=\"{base}/\">"), 1)
        }
        None => INDEX.clone(),
    };
    let policy = policy.map_or_else(|| PagePolicy::new(None).0, |Extension(p)| p.0);
    (
        [
            (CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
            (SECURITY_POLICY, policy.to_string()),
            (NO_SNIFF, "nosniff".to_string()),
            (REFERRER_POLICY, "no-referrer".to_string()),
            (CACHE_CONTROL, "no-cache".to_string()),
        ],
        page,
    )
}

/// One of the page's own files, by the path it was asked for, compressed
/// as the browser accepts it.
pub async fn page_file(uri: Uri, RawQuery(q): RawQuery, headers: HeaderMap) -> Response {
    let path = uri.path();
    let Some((path, kind, text)) = FILES.iter().find(|(p, _, _)| *p == path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(gone) = replaced(path, q.as_deref()) {
        return gone;
    }
    let mut answer = encoded_answer(
        kind,
        keeping(path, q.as_deref()),
        text.as_bytes(),
        encoded(path),
        &headers,
    );
    let said = answer.headers_mut();
    said.insert(
        SECURITY_POLICY,
        axum::http::HeaderValue::from_static(POLICY),
    );
    said.insert(
        REFERRER_POLICY,
        axum::http::HeaderValue::from_static("no-referrer"),
    );
    answer
}

/// A file of game content whose name stays the same when it changes, e.g. a
/// theme's or a picture: checked each time, by an `ETag` of its stamp, so
/// one which has not changed is not sent again (`304`).
pub fn checked(kind: &'static str, bytes: Vec<u8>, headers: &HeaderMap) -> Response {
    checked_keeping(kind, bytes, headers, None)
}

/// As `checked`, but kept by the browser for good when asked for by the
/// stamp of its bytes, `?v=<stamp>`, as the page's files are: that address
/// never holds anything else. Asked for by another stamp, or none, it is
/// checked each time, so a picture improved is seen at once.
pub fn checked_keeping(
    kind: &'static str,
    bytes: Vec<u8>,
    headers: &HeaderMap,
    query: Option<&str>,
) -> Response {
    let now = stamp(&bytes);
    let keep = match query.and_then(|q| q.strip_prefix("v=")) {
        Some(asked) if asked == now => "public, max-age=31536000, immutable",
        _ => "no-cache",
    };
    let tag = format!("\"{now}\"");
    let same = headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|t| t.trim() == tag || t.trim() == "*");
    let common = [
        (CACHE_CONTROL, keep.to_string()),
        (ETAG, tag),
        (SECURITY_POLICY, CONTENT_POLICY.to_string()),
        (NO_SNIFF, "nosniff".to_string()),
    ];
    if same {
        (StatusCode::NOT_MODIFIED, common).into_response()
    } else {
        (StatusCode::OK, common, [(CONTENT_TYPE, kind)], bytes).into_response()
    }
}

/// The picture behind the first screen. Made by `scripts/card-art.py` from
/// `backdrop.prompts.json`.
pub async fn backdrop() -> impl IntoResponse {
    file(
        "image/webp",
        "no-cache",
        include_bytes!("../web/backdrop.webp").as_slice(),
    )
}

/// Charming's icon, as the tab shows it: an SVG, a 32 pixel PNG for browsers
/// which want one, and a 180 pixel PNG for a phone's home screen. Made by
/// `scripts/make-icons.mjs` (see Charming's icon in docs/DEVELOPERS.md).
pub async fn icon_svg() -> impl IntoResponse {
    file(
        "image/svg+xml",
        "no-cache",
        include_bytes!("../web/icon/icon.svg").as_slice(),
    )
}

pub async fn icon_32() -> impl IntoResponse {
    file(
        "image/png",
        "no-cache",
        include_bytes!("../web/icon/icon-32.png").as_slice(),
    )
}

pub async fn icon_180() -> impl IntoResponse {
    file(
        "image/png",
        "no-cache",
        include_bytes!("../web/icon/icon-180.png").as_slice(),
    )
}

/// The engine, for the browser, as three modules, each if it was built (see
/// `scripts/build-module.sh`), as it is; `build.rs` compresses them (see
/// `encoded`). Each is at its path, and named to `engine.js` by a `meta`.
/// The page works without them, and shows no previews.
const MODULES: [(&str, &str, Option<&[u8]>); 3] = [
    ("/creation.wasm", "charming-creation", CREATION_MODULE),
    ("/maps.wasm", "charming-maps", MAPS_MODULE),
    ("/workshop.wasm", "charming-workshop", WORKSHOP_MODULE),
];

/// Making a character and its sheet: only character making and a draft's
/// sheet fetch it.
#[cfg(creation_module)]
const CREATION_MODULE: Option<&[u8]> = Some(include_bytes!("../web/creation.wasm"));
#[cfg(not(creation_module))]
const CREATION_MODULE: Option<&[u8]> = None;

/// Playing on a map: only the map fetches it, which needs none of making a
/// character, usually done in another session.
#[cfg(maps_module)]
const MAPS_MODULE: Option<&[u8]> = Some(include_bytes!("../web/maps.wasm"));
#[cfg(not(maps_module))]
const MAPS_MODULE: Option<&[u8]> = None;

/// The workshop's module, a file's structure: only the workshop fetches
/// it, which shows the text alone without it.
#[cfg(workshop_module)]
const WORKSHOP_MODULE: Option<&[u8]> = Some(include_bytes!("../web/workshop.wasm"));
#[cfg(not(workshop_module))]
const WORKSHOP_MODULE: Option<&[u8]> = None;

/// One of the modules, by the path it was asked for, compressed for a
/// browser which accepts it, which is every browser: a quarter of the
/// download gzipped, and less with brotli. `404` if it was not built.
pub async fn module(uri: Uri, RawQuery(q): RawQuery, headers: HeaderMap) -> Response {
    let Some((path, plain)) = MODULES
        .iter()
        .find(|(p, _, _)| *p == uri.path())
        .and_then(|(p, _, m)| Some((*p, (*m)?)))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(gone) = replaced(path, q.as_deref()) {
        return gone;
    }
    module_answer(path, plain, &headers, q.as_deref())
}

fn module_answer(
    path: &'static str,
    plain: &'static [u8],
    headers: &HeaderMap,
    q: Option<&str>,
) -> Response {
    encoded_answer(
        "application/wasm",
        keeping(path, q),
        plain,
        encoded(path),
        headers,
    )
}

include!(concat!(env!("OUT_DIR"), "/compressed.rs"));

/// A file of the page's own, or a module, gzipped and with brotli, as
/// `build.rs` made them.
fn encoded(path: &str) -> Option<(&'static [u8], &'static [u8])> {
    COMPRESSED
        .iter()
        .find(|(p, _, _)| *p == path)
        .map(|(_, gzip, br)| (*gzip, *br))
}

/// How a file is sent: with brotli, gzipped, or as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coding {
    Brotli,
    Gzip,
    Plain,
}

/// The smallest coding the browser accepts: brotli, which a browser sends
/// only over HTTPS and to `localhost`, then gzip, which every browser does.
fn coding_for(headers: &HeaderMap) -> Coding {
    let said: Vec<&str> = headers
        .get_all(ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    if said.iter().any(|v| accepts(v, "br")) {
        Coding::Brotli
    } else if said.iter().any(|v| accepts(v, "gzip")) {
        Coding::Gzip
    } else {
        Coding::Plain
    }
}

/// A file as the browser accepts it, kept as `keep` says. A cache keeps
/// each coding's answer apart, by `Vary`.
fn encoded_answer(
    kind: &'static str,
    keep: &'static str,
    plain: &'static [u8],
    compressed: Option<(&'static [u8], &'static [u8])>,
    headers: &HeaderMap,
) -> Response {
    let common = [
        (CONTENT_TYPE, kind),
        (NO_SNIFF, "nosniff"),
        (CACHE_CONTROL, keep),
        (VARY, "accept-encoding"),
    ];
    match (compressed, coding_for(headers)) {
        (Some((_, br)), Coding::Brotli) => {
            (StatusCode::OK, common, [(CONTENT_ENCODING, "br")], br).into_response()
        }
        (Some((gzip, _)), Coding::Gzip) => {
            (StatusCode::OK, common, [(CONTENT_ENCODING, "gzip")], gzip).into_response()
        }
        _ => (StatusCode::OK, common, plain).into_response(),
    }
}

/// Whether an `Accept-Encoding` value accepts gzip (see `accepts`).
pub(crate) fn accepts_gzip(value: &str) -> bool {
    accepts(value, "gzip")
}

/// Whether an `Accept-Encoding` value accepts `coding`: by name or `*`,
/// with a weight which is not zero (`gzip;q=0` refuses it).
fn accepts(value: &str, coding: &str) -> bool {
    value.split(',').any(|said| {
        let mut parts = said.split(';').map(str::trim);
        let name = parts.next().unwrap_or_default();
        if !name.eq_ignore_ascii_case(coding) && name != "*" {
            return false;
        }
        !parts.any(|p| {
            p.strip_prefix("q=")
                .or_else(|| p.strip_prefix("Q="))
                .is_some_and(|q| q.chars().all(|c| c == '0' || c == '.'))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gzip_is_accepted_unless_its_weight_is_zero() {
        for value in [
            "gzip",
            "gzip, deflate, br, zstd",
            "br;q=1, GZIP;q=0.5",
            "*",
            "identity, *;q=0.1",
        ] {
            assert!(accepts_gzip(value), "{value}");
        }
        for value in [
            "",
            "identity",
            "br, zstd",
            "gzip;q=0",
            "gzip; q=0.000",
            "*;q=0",
            "x-gzip-like",
        ] {
            assert!(!accepts_gzip(value), "{value}");
        }
    }

    #[test]
    fn the_page_names_each_file_by_its_stamp() {
        for (path, stamp) in STAMPS.iter() {
            assert_eq!(stamp.len(), 16);
            // Relative to the page's `<base>`
            let file = path.trim_start_matches('/');
            let module = path.ends_with(".js") && !CLASSIC.contains(path);
            let named = match MODULES.iter().find(|(p, _, _)| p == path) {
                Some((_, name, _)) => {
                    format!("<meta name=\"{name}\" content=\"{file}?v={stamp}\">")
                }
                // A module is imported by its plain name, which the import
                // map gives its stamp; one of others' code by its own name
                None if module => match VENDOR.iter().find(|(_, p)| p == path) {
                    Some((name, _)) => format!("\"{name}\":\"./{file}?v={stamp}\""),
                    None => format!("\"./{file}\":\"./{file}?v={stamp}\""),
                },
                None => format!("\"{file}?v={stamp}\""),
            };
            assert!(INDEX.contains(&named), "{named} in\n{}", *INDEX);
        }
        // Every file the page loads is stamped: the model, the modules' entry,
        // and the model's worker (see The local model in docs/page/module.md)
        let main = stamp_of("/main.js").unwrap();
        assert!(INDEX.contains(&format!(
            "<script type=\"module\" src=\"main.js?v={main}\">"
        )));
        assert!(!INDEX.contains("src=\"main.js\""), "{}", *INDEX);
        let model = stamp_of("/model.js").unwrap();
        assert!(
            INDEX.contains(&format!(
                "<meta name=\"charming-model\" content=\"model.js?v={model}\">"
            )),
            "{}",
            *INDEX
        );
        assert!(!INDEX.contains(".css\""), "{}", *INDEX);
        // A change of one byte is a new stamp
        assert_ne!(stamp(b"let a = 1;"), stamp(b"let a = 2;"));
        assert_eq!(stamp(b"let a = 1;"), stamp(b"let a = 1;"));
    }

    #[test]
    fn the_import_map_runs_by_its_hash_in_the_pages_policy() {
        let map = format!("<script type=\"importmap\">{}</script>", *IMPORT_MAP);
        assert!(INDEX.contains(&map), "{}", *INDEX);
        let policy = PagePolicy::new(None).0;
        assert!(
            policy.contains(&format!("script-src 'self' {} ", *IMPORT_MAP_HASH)),
            "{policy}"
        );
        // The policy of the page's own files names no hash: nothing in them
        // runs inline
        assert!(!POLICY.contains("sha256"));
        // Base64 as RFC 4648 writes it
        for (bytes, said) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(bytes), said);
        }
    }

    #[test]
    fn a_file_asked_for_by_its_stamp_is_kept_for_good() {
        let now = stamp_of("/app.js").unwrap();
        assert_eq!(
            keeping("/app.js", Some(&format!("v={now}"))),
            "public, max-age=31536000, immutable"
        );
        // An old stamp, or none, is checked each time, as the file may not
        // be what that name held
        assert_eq!(keeping("/app.js", Some("v=0123456789abcdef")), "no-cache");
        assert_eq!(keeping("/app.js", None), "no-cache");
        assert_eq!(keeping("/backdrop.webp", Some("v=x")), "no-cache");
    }

    #[test]
    fn a_file_asked_for_by_an_old_stamp_is_refused() {
        let now = stamp_of("/app.js").unwrap();
        assert!(replaced("/app.js", Some(&format!("v={now}"))).is_none());
        // No stamp: as it is now, for what names no stamp
        assert!(replaced("/app.js", None).is_none());
        let gone = replaced("/app.js", Some("v=0123456789abcdef")).unwrap();
        assert_eq!(gone.status(), StatusCode::GONE);
        assert_eq!(gone.headers()[CACHE_CONTROL], "no-store");
        // What has no stamp of its own is not refused
        assert!(replaced("/backdrop.webp", Some("v=x")).is_none());
    }

    #[test]
    fn the_page_and_every_answer_say_which_build_they_are() {
        assert_eq!(BUILD.len(), 16);
        assert!(INDEX.contains(&format!(
            "<meta name=\"charming-build\" content=\"{}\">",
            *BUILD
        )));
    }

    #[test]
    fn content_is_sent_again_only_when_it_has_changed() {
        let first = checked("image/svg+xml", b"<svg/>".to_vec(), &HeaderMap::new());
        assert_eq!(first.status(), StatusCode::OK);
        assert_eq!(first.headers()[CACHE_CONTROL], "no-cache");
        let tag = first.headers()[ETAG].clone();
        let mut asking = HeaderMap::new();
        asking.insert(IF_NONE_MATCH, tag.clone());
        let same = checked("image/svg+xml", b"<svg/>".to_vec(), &asking);
        assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
        let changed = checked("image/svg+xml", b"<svg></svg>".to_vec(), &asking);
        assert_eq!(changed.status(), StatusCode::OK);
        assert_ne!(changed.headers()[ETAG], tag);
    }

    #[test]
    fn a_file_is_sent_as_the_browser_accepts_it() {
        let sent = |accepted: Option<&str>| {
            let mut headers = HeaderMap::new();
            if let Some(a) = accepted {
                headers.insert(ACCEPT_ENCODING, a.parse().unwrap());
            }
            let answer = encoded_answer(
                "application/wasm",
                "no-cache",
                b"plain",
                Some((b"gzipped", b"brotli")),
                &headers,
            );
            assert_eq!(answer.headers()[VARY], "accept-encoding");
            assert_eq!(answer.headers()[CONTENT_TYPE], "application/wasm");
            answer
                .headers()
                .get(CONTENT_ENCODING)
                .map(|c| c.to_str().unwrap().to_string())
        };
        assert_eq!(sent(None), None);
        assert_eq!(sent(Some("gzip, deflate")).as_deref(), Some("gzip"));
        // Brotli first, whatever order it is said in
        assert_eq!(sent(Some("gzip, deflate, br, zstd")).as_deref(), Some("br"));
        assert_eq!(sent(Some("br;q=0, gzip")).as_deref(), Some("gzip"));
        assert_eq!(sent(Some("identity")), None);
    }

    /// Where a stylesheet's braces do not meet: a `{` never closed, by the
    /// line it opens on, or a `}` which closes nothing. Comments and strings
    /// are skipped, as a browser skips them.
    fn unmatched_braces(css: &str) -> Vec<String> {
        let mut open = Vec::new();
        let mut problems = Vec::new();
        let mut line = 1;
        let mut chars = css.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\n' => line += 1,
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    let mut last = ' ';
                    for c in chars.by_ref() {
                        if c == '\n' {
                            line += 1;
                        }
                        if last == '*' && c == '/' {
                            break;
                        }
                        last = c;
                    }
                }
                '"' | '\'' => {
                    while let Some(s) = chars.next() {
                        match s {
                            '\\' => {
                                chars.next();
                            }
                            '\n' => line += 1,
                            _ if s == c => break,
                            _ => {}
                        }
                    }
                }
                '{' => open.push(line),
                '}' if open.pop().is_none() => {
                    problems.push(format!("a `}}` on line {line} closes nothing"));
                }
                _ => {}
            }
        }
        problems.extend(
            open.iter()
                .map(|at| format!("a `{{` on line {at} is never closed")),
        );
        problems
    }

    /// A rule left open takes every rule after it inside itself, as rules
    /// nested in it, which match nothing: a merge of two branches which both
    /// added rules at the stylesheet's end once dropped a `}` so, and the
    /// rules after it went unseen.
    #[test]
    fn the_stylesheet_closes_every_rule_it_opens() {
        assert!(unmatched_braces(".a {\n  color: red;\n}\n").is_empty());
        assert!(unmatched_braces(".a { content: \"}\"; } /* { */\n").is_empty());
        assert_eq!(
            unmatched_braces(".a {\n  color: red;\n\n.b {\n}\n"),
            ["a `{` on line 1 is never closed"]
        );
        assert_eq!(
            unmatched_braces(".a {}\n}\n"),
            ["a `}` on line 2 closes nothing"]
        );
        // Each part on its own, so a rule never runs from one into the next
        let mut whole = Vec::new();
        for (part, css) in stylesheet_parts() {
            assert_eq!(unmatched_braces(&css), Vec::<String>::new(), "{part}");
            whole.push(css);
        }
        let whole = whole.join("\n");
        let (_, _, served) = FILES.iter().find(|(p, _, _)| *p == "/style.css").unwrap();
        assert_eq!(*served, whole, "style.css is its parts, in order");
    }

    /// The stylesheet's parts in `web/style/`, by name, in the order
    /// `build.rs` joins them.
    fn stylesheet_parts() -> Vec<(String, String)> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/style");
        let mut parts: Vec<(String, String)> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "css"))
            .map(|p| {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read_to_string(&p).unwrap())
            })
            .collect();
        parts.sort();
        assert!(parts.len() > 1, "{}", folder.display());
        parts
    }

    /// What `build.rs` made of each file is that file, gzipped and with
    /// brotli, and every file of the page's own, and each module built, has
    /// them.
    #[test]
    fn every_file_is_compressed_as_it_is() {
        use std::io::Read;
        let mut files: Vec<(&str, &[u8])> =
            FILES.iter().map(|(p, _, t)| (*p, t.as_bytes())).collect();
        files.extend(MODULES.iter().filter_map(|(p, _, m)| Some((*p, (*m)?))));
        for (path, plain) in files {
            let (gzip, br) = encoded(path).unwrap_or_else(|| panic!("{path} is compressed"));
            let mut out = Vec::new();
            flate2::read::GzDecoder::new(gzip)
                .read_to_end(&mut out)
                .unwrap();
            assert_eq!(out, plain, "{path} gzipped");
            let mut out = Vec::new();
            brotli::Decompressor::new(br, 4096)
                .read_to_end(&mut out)
                .unwrap();
            assert_eq!(out, plain, "{path} with brotli");
            assert!(br.len() < plain.len(), "{path}");
        }
    }
}
