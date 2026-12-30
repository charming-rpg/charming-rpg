//! The page's session, in cookies its script cannot read (see Sessions in
//! cookies in docs/server/signing-in.md). The page signs in with `Charming-Page` on its
//! requests, and is given its session and refresh token as `HttpOnly`
//! cookies, not in the answer's JSON. A request which carries no
//! `Authorization` is then authorised by the session's cookie, as if it had
//! sent it in the header, so every handler reads one token as it always has.
//! A token in `Authorization` wins over the cookie, so `charming-rpg remote`,
//! other clients, and a world's token on the page, are as they were.

use std::fmt::Write as _;
use std::sync::Arc;

use axum::extract::{MatchedPath, Request, State};
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL, COOKIE, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::{ApiError, authority_of};
use crate::base::Base;
use crate::signin::Signed;
use crate::telemetry::{self, Forged};
use crate::worlds::Worlds;

/// The session's cookie, sent with every request to the API.
pub(super) const SESSION: &str = "charming_session";
/// The refresh token's cookie, sent only to `/api/v1/auth` and below.
pub(super) const REFRESH: &str = "charming_refresh";
/// The header the page sends with every request, which a form or a link on
/// another site cannot, and another site's script may not without the
/// server's leave, which it never gives.
pub(super) const FROM_PAGE: &str = "charming-page";

/// The paths a session's cookie is sent to, and a refresh token's.
fn session_path(base: &str) -> String {
    format!("{base}/api/")
}

fn refresh_path(base: &str) -> String {
    format!("{base}/api/v1/auth")
}

/// The path the guides' copy of the session is sent to (see
/// `crate::help::COOKIE_NAME`).
fn help_path(base: &str) -> String {
    format!("{base}/help")
}

/// Where the cookies are set: the path the server is served under, and
/// whether the page is on https, so the cookies are `Secure`.
pub(super) struct Jar {
    base: String,
    secure: bool,
}

impl Jar {
    pub(super) fn of(worlds: &Worlds, headers: &HeaderMap, base: Option<&Base>) -> Jar {
        Jar {
            base: base.map(|Base(b)| b.to_string()).unwrap_or_default(),
            secure: on_https(worlds, headers),
        }
    }

    /// A cookie of `name` holding `value`, for `path`, kept `max_age`
    /// seconds, or until the browser closes if `None`.
    fn cookie(&self, name: &str, value: &str, path: &str, max_age: Option<u64>) -> HeaderValue {
        let mut said = format!("{name}={value}; Path={path}; HttpOnly; SameSite=Strict");
        if let Some(age) = max_age {
            let _ = write!(said, "; Max-Age={age}");
        }
        if self.secure {
            said.push_str("; Secure");
        }
        // A token is base64url and dots, which a cookie holds as it is;
        // anything else is no cookie
        HeaderValue::from_str(&said).unwrap_or_else(|_| self.cleared(name, path))
    }

    fn cleared(&self, name: &str, path: &str) -> HeaderValue {
        let secure = if self.secure { "; Secure" } else { "" };
        HeaderValue::from_str(&format!(
            "{name}=; Path={path}; HttpOnly; SameSite=Strict; Max-Age=0{secure}"
        ))
        .unwrap_or_else(|_| HeaderValue::from_static("charming_session=; Max-Age=0"))
    }

    /// The cookies of a session just signed in or refreshed: the session's
    /// for as long as it lasts, at the API and at the guides, which a
    /// browser opens by navigating, and the refresh token's until the
    /// browser closes, or taken away if the provider gave none.
    fn signed(&self, signed: &Signed) -> [HeaderValue; 3] {
        let session = self.cookie(
            SESSION,
            &signed.access_token,
            &session_path(&self.base),
            Some(signed.expires_in),
        );
        let refresh = match &signed.refresh_token {
            Some(token) if is_cookie_value(token) => {
                self.cookie(REFRESH, token, &refresh_path(&self.base), None)
            }
            _ => self.cleared(REFRESH, &refresh_path(&self.base)),
        };
        let help = self.cookie(
            crate::help::COOKIE_NAME,
            &signed.access_token,
            &help_path(&self.base),
            Some(signed.expires_in),
        );
        [session, refresh, help]
    }

    /// Every cookie of the session taken away.
    fn both_cleared(&self) -> [HeaderValue; 3] {
        [
            self.cleared(SESSION, &session_path(&self.base)),
            self.cleared(REFRESH, &refresh_path(&self.base)),
            self.cleared(crate::help::COOKIE_NAME, &help_path(&self.base)),
        ]
    }
}

/// Whether the page is on https: the server serves it, or a proxy in front
/// of it says it was asked for so.
fn on_https(worlds: &Worlds, headers: &HeaderMap) -> bool {
    worlds.serves_tls()
        || headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("https"))
}

/// Whether a token can go in a cookie as it is.
fn is_cookie_value(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.~+/=".contains(&b))
}

/// Whether the request says it comes from the page.
pub(super) fn from_page(headers: &HeaderMap) -> bool {
    headers.contains_key(FROM_PAGE)
}

/// The value of the cookie `name`, if the request has it.
pub(super) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(n, _)| *n == name)
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
}

/// What a sign-in or a refresh answers: to the page, the user and how long
/// the session lasts, with the tokens in cookies; to anyone else, the
/// tokens in the JSON, as before. Nothing on the way may keep either.
pub(super) fn signed_answer(signed: Signed, headers: &HeaderMap, jar: &Jar) -> Response {
    if !from_page(headers) {
        return super::account::no_store(signed).into_response();
    }
    let body = serde_json::json!({
        "user": signed.user,
        "expires_in": signed.expires_in,
    });
    let mut response = (
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        super::Json(body),
    )
        .into_response();
    for cookie in jar.signed(&signed) {
        response.headers_mut().append(SET_COOKIE, cookie);
    }
    response
}

/// Whether a request which a cookie authorises, and which may change
/// something, came from the page: it sends `Charming-Page`, which a form on
/// another site cannot, and the browser says it came from this origin, by
/// `Sec-Fetch-Site`, or, from a browser which does not send that, by
/// `Origin`. Why it is refused, if it is, as it is counted, and the
/// words it is told.
fn forged(headers: &HeaderMap, uri: &axum::http::Uri) -> Option<(Forged, &'static str)> {
    if !from_page(headers) {
        return Some((
            Forged::NoPageHeader,
            "a request signed in by the page's cookie must come from Charming's page, with `Charming-Page`; any other client sends its session as `Authorization: Bearer <token>`",
        ));
    }
    let other_site = (
        Forged::OtherSite,
        "a request signed in by the page's cookie must come from this server's own page, not another site",
    );
    if let Some(site) = headers.get("sec-fetch-site") {
        return (site.as_bytes() != b"same-origin").then_some(other_site);
    }
    // No `Sec-Fetch-Site`, as from an old browser, and no `Origin` either:
    // `Charming-Page` alone, which is enough, as no other site may send it
    let origin = headers.get(ORIGIN).and_then(|o| o.to_str().ok())?;
    let there = origin
        .split_once("://")
        .map(|(scheme, host)| without_default_port(&host.to_ascii_lowercase(), scheme));
    let here = authority_of(headers, uri).map(str::to_ascii_lowercase);
    let same = match (there, here) {
        (Some(there), Some(here)) => {
            there == here
                || there == without_default_port(&here, "https")
                || there == without_default_port(&here, "http")
        }
        _ => false,
    };
    (!same).then_some(other_site)
}

fn without_default_port(authority: &str, scheme: &str) -> String {
    let default = if scheme == "https" { ":443" } else { ":80" };
    authority
        .strip_suffix(default)
        .unwrap_or(authority)
        .to_string()
}

/// The route a request is to, by its pattern, never its path, which holds
/// ids and codes.
fn route_of(request: &Request) -> &str {
    request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
}

/// Lets the page's cookie authorise a request with no `Authorization`, as
/// if it had sent its session there, once it is shown to come from the page
/// if it may change anything. Takes the cookies away as the page signs out,
/// and as a refresh they hold is refused with no session left that is good.
pub(super) async fn cookie_session(
    State(worlds): State<Arc<Worlds>>,
    mut request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let by_header = headers.contains_key(AUTHORIZATION);
    let session = cookie(headers, SESSION).map(String::from);
    let has_refresh = cookie(headers, REFRESH).is_some();
    let by_cookie = !by_header && (session.is_some() || has_refresh);
    let changes = !matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    if by_cookie
        && changes
        && let Some((why, said)) = forged(headers, request.uri())
    {
        // Nothing of whom it came from or what it said: a sign of an attack
        // or of a client which is broken, and counted
        telemetry::forged(why);
        tracing::warn!(
            "A {} request to {} was refused: {}",
            request.method(),
            route_of(&request),
            why.said()
        );
        return ApiError::forbidden(said).into_response();
    }
    let jar = Jar::of(&worlds, headers, request.extensions().get::<Base>());
    let path = request.uri().path();
    let signing_out = path == "/api/v1/auth/sign-out" && (by_cookie || from_page(headers));
    let refreshing = path == "/api/v1/auth/refresh" && has_refresh;
    let session = session.filter(|_| !by_header);
    if let Some(token) = &session
        && let Ok(bearer) = HeaderValue::from_str(&format!("Bearer {token}"))
    {
        request.headers_mut().insert(AUTHORIZATION, bearer);
    }
    let mut response = next.run(request).await;
    let unauthorised = response.status() == StatusCode::UNAUTHORIZED;
    // The provider may refuse to renew a sign-in whose session still holds,
    // as when its user has signed in on another device since: that session is
    // good for the rest of its hour. One which was ended, or whose user is
    // blocked, does not hold
    let holds = || {
        session
            .as_deref()
            .is_some_and(|t| worlds.session(t).is_some())
    };
    // Signed out, whatever the server said, or the refresh refused with no
    // session which holds, as the user's sessions were taken back or have run
    // out: nothing is kept. A session refused alone is left, as it runs out
    // by its `Max-Age`, and taking it away could take away the one a refresh
    // has just set, if its answer came after
    let clear = if signing_out || (refreshing && unauthorised && !holds()) {
        jar.both_cleared().to_vec()
    } else {
        Vec::new()
    };
    for cookie in clear {
        response.headers_mut().append(SET_COOKIE, cookie);
    }
    if session.is_some() {
        keep_private(response.headers_mut());
    }
    response
}

/// An answer to a request a cookie authorised is the user's alone: a cache
/// on the way may not keep it for another, as it would not one asked with
/// `Authorization`.
fn keep_private(headers: &mut HeaderMap) {
    let now = headers
        .get(CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let private = match now {
        None => "private".to_string(),
        Some(said) if said.contains("no-store") || said.contains("private") => return,
        Some(said) => format!("private, {said}"),
    };
    if let Ok(value) = HeaderValue::from_str(&private) {
        headers.insert(CACHE_CONTROL, value);
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Uri;

    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(
                axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_str(value).unwrap(),
            );
        }
        headers
    }

    fn why(pairs: &[(&str, &str)]) -> Option<Forged> {
        let uri: Uri = "/api/v1/characters".parse().unwrap();
        forged(&headers(pairs), &uri).map(|(why, _)| why)
    }

    /// A forged request is told apart as one which never said it came from
    /// the page, and one the browser says came from another site.
    #[test]
    fn a_forged_request_is_told_by_why() {
        assert_eq!(why(&[]), Some(Forged::NoPageHeader));
        assert_eq!(
            why(&[("sec-fetch-site", "same-origin")]),
            Some(Forged::NoPageHeader)
        );
        assert_eq!(
            why(&[("charming-page", "1"), ("sec-fetch-site", "cross-site")]),
            Some(Forged::OtherSite)
        );
        assert_eq!(
            why(&[
                ("charming-page", "1"),
                ("origin", "https://elsewhere.example")
            ]),
            Some(Forged::OtherSite)
        );
        assert_eq!(
            why(&[("charming-page", "1"), ("sec-fetch-site", "same-origin")]),
            None
        );
        assert_eq!(why(&[("charming-page", "1")]), None);
    }
}
