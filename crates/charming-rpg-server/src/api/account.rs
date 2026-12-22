//! Signing in, and who the signed-in user is (see Signing in in docs/server/signing-in.md).

use std::sync::Arc;

use super::Json;
use super::extract::{Queried, Session};
use axum::Extension;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderMap, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use serde_json::json;
use url::Url;

use super::{Answer, ApiError, Sent, authority_of, blocking, cookies, with_sign_in};
use crate::base::Base;
use crate::signin::Signed;
use crate::worlds::Worlds;

/// Checks the provider is to send the browser back to this server's own
/// page, `<base>/auth/callback`, at the host the request was sent to, so a
/// link made elsewhere cannot have a sign-in's code sent to another site
/// (see Signing in in docs/server/signing-in.md). The provider checks it too, against the
/// addresses it was told of.
fn check_callback(
    redirect_uri: &str,
    headers: &HeaderMap,
    uri: &Uri,
    base: Option<&Extension<Base>>,
) -> Result<(), ApiError> {
    let base = base.map_or("", |Extension(Base(base))| base);
    let callback = format!("{base}/auth/callback");
    let refused = || {
        ApiError::bad_request(format!(
            "`redirect_uri` must be this server's own `{callback}`, at the address the page was opened at"
        ))
    };
    let Ok(asked) = Url::parse(redirect_uri) else {
        return Err(refused());
    };
    let here = authority_of(headers, uri).map(str::to_ascii_lowercase);
    let there = asked.host_str().map(|host| match asked.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    });
    let fits = matches!(asked.scheme(), "https" | "http")
        && asked.username().is_empty()
        && asked.password().is_none()
        && asked.query().is_none()
        && asked.fragment().is_none()
        && asked.path() == callback
        && there.is_some()
        && there == here.map(|h| without_default_port(&h, asked.scheme()));
    if fits { Ok(()) } else { Err(refused()) }
}

/// `example.org:443` is `example.org` for https, as a parsed address says it.
fn without_default_port(authority: &str, scheme: &str) -> String {
    let default = if scheme == "https" { ":443" } else { ":80" };
    authority
        .strip_suffix(default)
        .unwrap_or(authority)
        .to_string()
}

/// Whether this server has sign-in, which a client asks first. Needs no
/// token, as it comes before having one. With a session, it says whose, so
/// the page, which cannot read its cookie, knows who is signed in; with
/// none, but the page's refresh token, that it can refresh.
pub(super) async fn auth_info(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    Json(match worlds.sign_in() {
        Some(sign_in) => {
            let mut said = json!({
                "sign_in": true,
                "ways": sign_in.ways(),
                "by_invitation": sign_in.by_invitation(),
                "world_tokens": sign_in.world_tokens(),
            });
            match super::bearer(&headers).and_then(|t| worlds.session(t)) {
                Some(user) => {
                    said["user"] = json!(user);
                    // Told before they meet it (see Limits for those signed
                    // in in docs/server/api-server.md)
                    let held = Arc::clone(&worlds);
                    let locked = super::blocking(move || super::quotas::locked_to(&held, &user))
                        .await
                        .ok()
                        .flatten();
                    if let Some(most) = locked {
                        said["locked_to"] = json!(most);
                    }
                }
                None if cookies::cookie(&headers, cookies::REFRESH).is_some() => {
                    said["can_refresh"] = json!(true);
                }
                None => {}
            }
            said
        }
        None => json!({ "sign_in": false }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LoginQuery {
    /// Where the provider sends the browser back: this server's own
    /// `/auth/callback`, which the provider allows too.
    pub(super) redirect_uri: String,
    pub(super) state: String,
    /// The PKCE challenge, made by SHA-256 from a verifier the client keeps.
    pub(super) code_challenge: String,
    pub(super) connector: Option<String>,
}

/// Sends the browser to the identity provider to sign in (see Signing in in
/// docs/server/signing-in.md).
pub(super) async fn login(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    uri: Uri,
    base: Option<Extension<Base>>,
    Queried(query): Queried<LoginQuery>,
) -> Result<Redirect, ApiError> {
    super::sign_in(&worlds)?;
    check_callback(&query.redirect_uri, &headers, &uri, base.as_ref())?;
    let (redirect_uri, state) = (query.redirect_uri.clone(), query.state.clone());
    let url = with_sign_in(worlds, move |s, now| {
        s.login_url(
            &query.redirect_uri,
            &query.state,
            &query.code_challenge,
            query.connector.as_deref(),
            now,
        )
    })
    .await;
    match url {
        Ok(url) => Ok(Redirect::to(&url)),
        // A browser, which cannot read JSON, is sent back to the page as the
        // provider would send it with an error, which the page says in words
        // (see Signing in in docs/server/signing-in.md). `redirect_uri` is the server's own
        // callback, as checked above. A client which asks for JSON gets it.
        Err(e) if e.is_not_now() && wants_page(&headers) => {
            // Rendered for its log, as every answer with a detail is
            let _ = e.into_response();
            let mut back = Url::parse(&redirect_uri).map_err(|_| {
                ApiError::bad_request("`redirect_uri` must be this server's own callback")
            })?;
            back.query_pairs_mut()
                .append_pair("error", "temporarily_unavailable")
                .append_pair(
                    "error_description",
                    "Signing in is not working now. Try again in a moment.",
                )
                .append_pair("state", &state);
            Ok(Redirect::to(back.as_str()))
        }
        Err(e) => Err(e),
    }
}

/// Whether the request is a browser's navigation, which asks for a page.
fn wants_page(headers: &HeaderMap) -> bool {
    headers
        .get_all(axum::http::header::ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.contains("text/html"))
}

/// A session is sent to one client: nothing on the way may keep it.
pub(super) fn no_store(signed: Signed) -> impl IntoResponse {
    ([(CACHE_CONTROL, "no-store")], Json(signed))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExchangeRequest {
    pub(super) code: String,
    pub(super) code_verifier: String,
    pub(super) redirect_uri: String,
}

/// Turns the code the provider gave the browser into a session.
pub(super) async fn exchange(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    uri: Uri,
    base: Option<Extension<Base>>,
    Sent(body): Sent<ExchangeRequest>,
) -> Result<Response, ApiError> {
    super::sign_in(&worlds)?;
    check_callback(&body.redirect_uri, &headers, &uri, base.as_ref())?;
    let jar = cookies::Jar::of(&worlds, &headers, base.as_ref().map(|Extension(b)| b));
    let signed = with_sign_in(worlds, move |s, now| {
        s.exchange(&body.code, &body.code_verifier, &body.redirect_uri, now)
    })
    .await?;
    Ok(cookies::signed_answer(signed, &headers, &jar))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RefreshRequest {
    /// Left out by the page, whose refresh token is in its cookie.
    pub(super) refresh_token: Option<String>,
}

/// Gives a new session for a refresh token, if the provider still knows the
/// user: the one sent, or else the page's, from its cookie.
pub(super) async fn refresh(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    base: Option<Extension<Base>>,
    Sent(body): Sent<RefreshRequest>,
) -> Result<Response, ApiError> {
    let Some(token) = body
        .refresh_token
        .or_else(|| cookies::cookie(&headers, cookies::REFRESH).map(String::from))
    else {
        return Err(ApiError::unauthorized(
            "there is no session to refresh: send `refresh_token`, or sign in again",
        ));
    };
    let jar = cookies::Jar::of(&worlds, &headers, base.as_ref().map(|Extension(b)| b));
    let signed = with_sign_in(worlds, move |s, now| s.refresh(&token, now)).await?;
    Ok(cookies::signed_answer(signed, &headers, &jar))
}

/// Ends every session of the signed-in user, on every device, and their
/// refreshes, so a session taken from them is no use either (see Sessions
/// in docs/server/signing-in.md). Signing in again gives a new one.
pub(super) async fn sign_out(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(super::no_sign_in)?;
        let now = worlds.now();
        // A user whose record was lost, e.g. with a database restored, is
        // recorded again, so the end of their sessions is kept
        if !sign_in.users().end_sessions(&user.id, now)? {
            sign_in
                .remember(&user, now)
                .map_err(ApiError::unavailable)?;
            sign_in.users().end_sessions(&user.id, now)?;
        }
        sign_in.now_ended(&user.id, now);
        Ok(Json(json!({ "user": user.id, "sessions_from": now })))
    })
    .await
}

/// Who is signed in, and the worlds they belong to.
pub(super) async fn me(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let list = worlds.worlds_of(&user)?;
        // A world made from one of their designs says which (see
        // Play-testing in MVP44.md).
        let tested = match worlds.sign_in() {
            Some(s) => s.users().design_worlds(&user.id)?,
            None => Vec::new(),
        };
        let list: Vec<serde_json::Value> = list
            .into_iter()
            .map(|w| {
                // Read from the world's file, which is not opened (see
                // Who you are in docs/API.md)
                let seen = worlds.glimpse(&w);
                let mut entry = json!(w);
                // What its GM calls it, or its id where it has no name
                entry["name"] = json!(seen.name.unwrap_or_else(|| w.id.clone()));
                if !seen.opens {
                    entry["opens"] = json!(false);
                }
                if let Some(scenario) = seen.scenario {
                    entry["scenario"] = json!(scenario);
                }
                if let Some(system) = seen.system {
                    entry["system"] = json!(system);
                }
                if let Some(name) = seen.system_name {
                    entry["system_name"] = json!(name);
                }
                if let Some(character) = seen.character {
                    entry["character"] = json!(character);
                }
                if let Some(last_played) = seen.last_played {
                    entry["last_played"] = json!(last_played);
                }
                if let Some((number, open)) = seen.session {
                    entry["session"] = json!({ "number": number, "open": open });
                }
                if let Some(link) = seen.next_session {
                    entry["next_session"] = json!(link);
                }
                if let Some(t) = tested.iter().find(|t| t.world == w.id) {
                    entry["design"] = json!({ "id": t.design, "name": t.name });
                }
                entry
            })
            .collect();
        Ok(Json(json!({ "user": user, "worlds": list })))
    })
    .await
}
