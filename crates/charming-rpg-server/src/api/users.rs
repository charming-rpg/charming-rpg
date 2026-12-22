//! The server's users, for its operators alone (see The server's users in
//! docs/server/signing-in.md, and Users in docs/API.md): who has signed in, and making one a
//! GM, blocking them, and removing them. Each act is recorded.

use super::extract::{Operator, PathOf};
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use charming_rpg_storage::{OperatorAct, Role, UserSummary};
use serde::Deserialize;
use serde_json::json;

use super::welcome::{current, read_state};
use super::{Answer, ApiError, Sent, bearer, blocking, no_sign_in};
use crate::signin::{SignIn, User};
use crate::welcome::{Page, page, posts_to_discord};
use crate::worlds::Worlds;

/// How many of the latest acts the list of users carries.
const ACTS_SHOWN: u32 = 50;

/// The operator asking: a signed-in operator, or none for the server's
/// token. Anyone else is refused, on the server, whatever the page shows.
pub(super) fn operator(worlds: &Worlds, headers: &HeaderMap) -> Result<Option<User>, ApiError> {
    if worlds.sign_in().is_none() {
        return Err(no_sign_in());
    }
    let refused = || {
        ApiError::forbidden(
            "the server's users are for its operators alone, named by `--oidc-admins`",
        )
    };
    let token = bearer(headers).ok_or_else(|| {
        ApiError::unauthorized("this needs an operator to sign in; send the session as `Authorization: Bearer <token>`",
        )
    })?;
    if worlds.is_server_token(token) {
        return Ok(None);
    }
    match worlds.session(token) {
        Some(user) if user.admin => Ok(Some(user)),
        Some(_) => Err(refused()),
        None => Err(ApiError::unauthorized(
            "this needs an operator to sign in; the session has run out, or is not this server's",
        )),
    }
}

/// How a user is shown in what is recorded: their email, or name, or id.
fn shown_as(email: Option<&str>, name: Option<&str>, id: &str) -> String {
    email.or(name).unwrap_or(id).to_string()
}

/// Records an operator's act, with when and who.
pub(super) fn record(
    worlds: &Worlds,
    by: Option<&User>,
    act: &str,
    subject: &str,
    said: String,
) -> Result<(), ApiError> {
    let Some(sign_in) = worlds.sign_in() else {
        return Ok(());
    };
    let act = OperatorAct {
        at: worlds.now(),
        operator: by.map(|u| u.id.clone()),
        operator_name: Some(match by {
            Some(u) => shown_as(u.email.as_deref(), u.name.as_deref(), &u.id),
            None => "the server's token".into(),
        }),
        act: act.into(),
        subject: subject.into(),
        said,
    };
    sign_in.users().record_act(&act)?;
    Ok(())
}

/// A user as an operator sees them, with what the server's settings say of
/// them, which the page cannot change.
fn user_json(sign_in: &SignIn, u: &UserSummary, page: &Page) -> serde_json::Value {
    let (operator, named_gm) = sign_in.named(u.email.as_deref());
    let mut shown = json!({
        "id": u.id,
        "email": u.email,
        "name": u.name,
        "first_seen": u.first_seen,
        "last_seen": u.last_seen,
        "operator": operator,
        "named_gm": named_gm,
        "made_gm": u.gm,
        "gm": operator || named_gm || u.gm || !sign_in.lists_gms(),
        "blocked": u.blocked,
        "worlds": u.worlds,
        "welcome": read_state(page, u),
    });
    // When they asked to be removed, while it waits
    if let Some(asked) = u.removal_asked {
        shown["removal_asked"] = json!(asked);
    }
    shown
}

/// A user, by id, or 404.
fn find(sign_in: &SignIn, id: &str) -> Result<UserSummary, ApiError> {
    sign_in
        .users()
        .users()?
        .into_iter()
        .find(|u| u.id == id)
        .ok_or_else(|| ApiError::not_found(format!("there is no user `{id}`")))
}

fn refused(message: String) -> ApiError {
    ApiError::conflict(message)
}

/// Refuses a change to one the server's settings name, or to oneself.
fn changeable(
    sign_in: &SignIn,
    by: Option<&User>,
    u: &UserSummary,
    what: &str,
) -> Result<(), ApiError> {
    let who = shown_as(u.email.as_deref(), u.name.as_deref(), &u.id);
    let (operator, named_gm) = sign_in.named(u.email.as_deref());
    if by.is_some_and(|b| b.id == u.id) {
        return Err(refused(format!(
            "an operator cannot {what} themselves; ask another, or change the server's settings"
        )));
    }
    if operator {
        return Err(refused(format!(
            "{who} is an operator, named by `--oidc-admins`, so only the server's settings can change that"
        )));
    }
    if named_gm {
        return Err(refused(format!(
            "{who} is a GM named by `--oidc-gms`, so only the server's settings can change that"
        )));
    }
    Ok(())
}

/// Everyone the server has recorded, and the latest of what its operators
/// did.
pub(super) async fn list_users(
    State(worlds): State<Arc<Worlds>>,
    Operator(_): Operator,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let page = current(&worlds)?;
        let users: Vec<serde_json::Value> = sign_in
            .users()
            .users()?
            .iter()
            .map(|u| user_json(sign_in, u, &page))
            .collect();
        Ok(Json(json!({
            "users": users,
            "lists_gms": sign_in.lists_gms(),
            "acts": sign_in.users().acts(ACTS_SHOWN)?,
        })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GmBody {
    gm: bool,
}

/// Makes a user a GM, or not, beside the server's list of GMs.
pub(super) async fn set_gm(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Operator(by): Operator,
    Sent(body): Sent<GmBody>,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let u = find(sign_in, &id)?;
        if !sign_in.lists_gms() {
            return Err(refused(
                "this server keeps no list of GMs, so everyone is one; start it with `--oidc-gms` to choose".into(),
            ));
        }
        changeable(sign_in, by.as_ref(), &u, "make a GM, or unmake,")?;
        sign_in.users().set_gm(&id, body.gm)?;
        sign_in.now_gm(&id, body.gm);
        let who = shown_as(u.email.as_deref(), u.name.as_deref(), &u.id);
        let (act, said) = if body.gm {
            ("made_gm", format!("Made {who} a GM"))
        } else {
            ("unmade_gm", format!("Took GM from {who}"))
        };
        record(&worlds, by.as_ref(), act, &id, said)?;
        Ok(Json(user_json(sign_in, &find(sign_in, &id)?, &current(&worlds)?)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BlockedBody {
    blocked: bool,
}

/// Blocks a user from signing in, ending their sessions, or lets them in
/// again. Their seats and library are kept.
pub(super) async fn set_blocked(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Operator(by): Operator,
    Sent(body): Sent<BlockedBody>,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let u = find(sign_in, &id)?;
        changeable(sign_in, by.as_ref(), &u, "block, or unblock,")?;
        sign_in.users().set_blocked(&id, body.blocked)?;
        sign_in.now_blocked(&id, body.blocked);
        // Their sessions end for good, so unblocking them lets in only a
        // new sign-in, not a session or a refresh token taken meanwhile
        if body.blocked {
            let now = worlds.now();
            sign_in.users().end_sessions(&id, now)?;
            sign_in.now_ended(&id, now);
        }
        let who = shown_as(u.email.as_deref(), u.name.as_deref(), &u.id);
        let (act, said) = if body.blocked {
            ("blocked", format!("Blocked {who}"))
        } else {
            ("unblocked", format!("Unblocked {who}"))
        };
        record(&worlds, by.as_ref(), act, &id, said)?;
        Ok(Json(user_json(
            sign_in,
            &find(sign_in, &id)?,
            &current(&worlds)?,
        )))
    })
    .await
}

/// What removing a user would take, and why it may not be done yet.
fn removal(
    sign_in: &SignIn,
    by: Option<&User>,
    u: &UserSummary,
) -> Result<serde_json::Value, ApiError> {
    let users = sign_in.users();
    let mut alone = Vec::new();
    let mut in_worlds = Vec::new();
    for w in &u.worlds {
        let gms = users
            .members(&w.id)?
            .iter()
            .filter(|m| m.role == Role::Gm)
            .count();
        let only_gm = w.role == Role::Gm && gms <= 1;
        if only_gm {
            alone.push(w.id.clone());
        }
        in_worlds.push(json!({ "id": w.id, "role": w.role, "only_gm": only_gm }));
    }
    let refused = match changeable(sign_in, by, u, "remove") {
        Err(e) => Some(e.message),
        Ok(()) if !alone.is_empty() => Some(format!(
            "they are the only GM of {}; remove {} first, or ask them to",
            alone.join(", "),
            if alone.len() > 1 {
                "those worlds"
            } else {
                "that world"
            }
        )),
        Ok(()) => None,
    };
    Ok(super::no_nulls(json!({
        "user": user_json(sign_in, u, &page(&users.welcome_words()?, posts_to_discord())),
        "characters": users.characters(&u.id)?.len(),
        "drafts": users.draft_count(&u.id)?,
        "designs": users.designs(&u.id)?.len(),
        "pools": users.pools(&u.id)?.len(),
        "worlds": in_worlds,
        "refused": refused,
    })))
}

/// What removing a user would do, to say before it is done.
pub(super) async fn user_removal(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Operator(by): Operator,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let u = find(sign_in, &id)?;
        Ok(Json(removal(sign_in, by.as_ref(), &u)?))
    })
    .await
}

/// Removes a user who asks: their library, drafts, designs and pools, and
/// their places in worlds. The worlds keep any character of theirs seated
/// there, for its GM. Refused while they are the only GM of a world.
pub(super) async fn remove_user(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Operator(by): Operator,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let u = find(sign_in, &id)?;
        let what = removal(sign_in, by.as_ref(), &u)?;
        if let Some(why) = what["refused"].as_str() {
            return Err(refused(why.to_string()));
        }
        worlds.changing_members(|| sign_in.users().remove_user(&id))?;
        sign_in.now_removed(&id);
        let who = shown_as(u.email.as_deref(), u.name.as_deref(), &u.id);
        let count = |key: &str, one: &str| {
            let n = what[key].as_u64().unwrap_or(0);
            format!("{n} {one}{}", if n == 1 { "" } else { "s" })
        };
        let said = format!(
            "Removed {who}, with {}, {}, {} and {}, from {}",
            count("characters", "character"),
            count("drafts", "draft"),
            count("designs", "design"),
            count("pools", "pool"),
            count_worlds(u.worlds.len()),
        );
        record(&worlds, by.as_ref(), "removed", &id, said)?;
        Ok(Json(json!({ "removed": id })))
    })
    .await
}

fn count_worlds(n: usize) -> String {
    format!("{n} world{}", if n == 1 { "" } else { "s" })
}
