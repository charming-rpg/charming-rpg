//! Serving under a path, e.g. `/charming`, behind a proxy which serves other
//! things beside it (see `charming-rpg serve` in docs/server/command-line.md).

use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{StatusCode, Uri};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Redirect, Response};

/// The path the server is served under, as the page is told it: `/charming`,
/// or empty at the root.
#[derive(Clone)]
pub struct Base(pub Arc<str>);

/// The path to serve under, from what was asked for: `/charming`, from
/// `/charming` or `/charming/`, and empty, the root, from nothing or `/`.
/// Each part is letters, digits, `-`, `_`, `.` and `~`, so the path goes into
/// the page as it is.
pub fn base_path(asked: &str) -> Result<String, String> {
    let trimmed = asked.trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let bad = || {
        format!(
            "the base path {asked:?} is not one: give a path such as /charming, of letters, digits, -, _, . and ~"
        )
    };
    let Some(rest) = trimmed.strip_prefix('/') else {
        return Err(bad());
    };
    let fits = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.~".contains(c))
    };
    if rest.split('/').all(fits) {
        Ok(trimmed.to_string())
    } else {
        Err(bad())
    }
}

/// `app`, served under `base`: a request for `base/x` is answered as `/x`
/// would be, the root and `base` itself are sent to `base/`, and anything
/// else is not found. At the root, `app` as it is.
pub fn under(app: Router, base: &str) -> Router {
    if base.is_empty() {
        return app;
    }
    // The outer router has only its fallback, so its layer sees every
    // request before `app` routes it.
    Router::new()
        .fallback_service(app)
        .layer(from_fn_with_state(Base(base.into()), strip))
}

async fn strip(State(base): State<Base>, mut request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if path == "/" || path == &*base.0 {
        return Redirect::to(&format!("{}/", base.0)).into_response();
    }
    let Some(rest) = path.strip_prefix(&*base.0).filter(|r| r.starts_with('/')) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let within = match request.uri().query() {
        Some(query) => format!("{rest}?{query}"),
        None => rest.to_string(),
    };
    // HTTP/2's scheme and authority are kept, as what the request was sent
    // to is read from them (see `host_of` in the API)
    let mut parts = request.uri().clone().into_parts();
    let Ok(within) = within.parse() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    parts.path_and_query = Some(within);
    let Ok(uri) = Uri::from_parts(parts) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    *request.uri_mut() = uri;
    request.extensions_mut().insert(base);
    next.run(request).await
}
