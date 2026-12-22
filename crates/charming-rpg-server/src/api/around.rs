//! What every request goes through on its way in, and every answer on its way
//! out.

use std::sync::Arc;

use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};

use crate::version::API_VERSION;
use crate::web;
use crate::worlds::Worlds;

use super::{ApiError, bearer, blocking};

/// A stopping server answers only the requests it already has (see `charming-rpg serve` in docs/server/command-line.md). One which comes in on a connection kept open is
/// refused, and the connection closed, so the client tries again, perhaps
/// on another server.
pub(super) async fn refuse_while_stopping(
    axum::extract::State(worlds): axum::extract::State<Arc<Worlds>>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if !worlds.is_stopping() {
        return next.run(request).await;
    }
    let mut response =
        ApiError::unavailable("the server is stopping; try again in a moment").into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONNECTION, HeaderValue::from_static("close"));
    headers.insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
    response
}

/// A request with a body which needs a token, and has none, or one which
/// lets nobody in, is refused before its body is read, so nobody can have
/// the server hold what they send without being let in. Signing in carries
/// no token; a world always needs one, and anything else only on a server
/// which is guarded. Whether the token may do what it asks is for the
/// request itself.
pub(super) async fn refuse_bodies_without_a_token(
    axum::extract::State(worlds): axum::extract::State<Arc<Worlds>>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let path = request.uri().path();
    let has_body = request.headers().contains_key(header::TRANSFER_ENCODING)
        || request
            .headers()
            .get(header::CONTENT_LENGTH)
            .is_some_and(|n| n.as_bytes() != b"0");
    let world = path
        .strip_prefix("/api/v1/worlds/")
        .and_then(|rest| rest.split('/').next())
        .filter(|w| !w.is_empty());
    let needs_token = world.is_some()
        || (path.starts_with("/api/v1/") && !path.starts_with("/api/v1/auth/") && worlds.guarded());
    if !has_body || !needs_token {
        return next.run(request).await;
    }
    let world = world.map(String::from);
    if let Some(token) = bearer(request.headers()).map(String::from) {
        let w = Arc::clone(&worlds);
        let lets_in = blocking(move || {
            Ok(w.session(&token).is_some()
                || w.is_server_token(&token)
                || world.is_some_and(|world| matches!(w.role(&world, &token), Ok(Some(_)))))
        })
        .await;
        if matches!(lets_in, Ok(true)) {
            return next.run(request).await;
        }
        return ApiError::unauthorized("that token lets nobody in here: send your session if you have signed in, refreshed if it has run out, or one of the world's tokens",
        )
        .into_response();
    }
    ApiError::unauthorized("this needs a token, as `Authorization: Bearer <token>`: your session if you have signed in, or one of the world's tokens",
    )
    .into_response()
}

/// Every answer says which version of the API gave it (see Versions in
/// docs/server/versions.md), and which build of the page goes with it.
pub(super) async fn api_version_header(mut response: Response) -> Response {
    response.headers_mut().insert(
        "charming-api-version",
        HeaderValue::from_static(API_VERSION),
    );
    // Which build of the page goes with it, for a page open across an
    // upgrade to see it has been left behind (see Versions in docs/page/module.md)
    if let Ok(build) = HeaderValue::from_str(&web::BUILD) {
        response.headers_mut().insert("charming-build", build);
    }
    response
}

/// Every answer is read as the type it says it is, and never sniffed for
/// another. Over TLS, the browser is told to come back only over TLS, for a
/// year, to this host alone, as a host may serve other things beside
/// Charming. Not to `localhost`, whose other ports are a developer's own, nor
/// an address, which browsers ignore it for.
pub(super) async fn security_headers(
    axum::extract::State(tls): axum::extract::State<bool>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let named = tls
        && authority_of(request.headers(), request.uri())
            .is_some_and(|authority| !is_local_host(host_of(authority)));
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if !headers.contains_key(header::X_CONTENT_TYPE_OPTIONS) {
        headers.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
    }
    if named {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    response
}

/// The host and port a request was sent to: HTTP/2's authority, or
/// HTTP/1's `Host`.
pub(super) fn authority_of<'a>(
    headers: &'a HeaderMap,
    uri: &'a axum::http::Uri,
) -> Option<&'a str> {
    match uri.authority() {
        Some(authority) => Some(authority.as_str()),
        None => headers.get(header::HOST)?.to_str().ok(),
    }
}

/// An authority's host, without its port.
pub(super) fn host_of(authority: &str) -> &str {
    match authority.rsplit_once(':') {
        // `[::1]:7878` and `example.org:443`, but not `[::1]` alone
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => authority,
    }
}

/// `localhost`, a name under it, or an address.
pub(super) fn is_local_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host.starts_with('[')
        || host.parse::<std::net::IpAddr>().is_ok()
}
