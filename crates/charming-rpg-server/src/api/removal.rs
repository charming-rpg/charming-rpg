//! A user asking the server's operators to remove their account (see Asking
//! the operator to remove an account in docs/server/signing-in.md): kept in
//! the users' store, seen by the operators on Operator functions, who remove
//! the user, which clears it, or turn it down. A user sees and changes only
//! their own request.

use std::sync::Arc;

use axum::extract::State;
use charming_rpg_storage::RemovalAsk;
use serde_json::json;

use super::extract::{Operator, PathOf, Session};
use super::users::record;
use super::{Answer, ApiError, Json, blocking, no_sign_in};
use crate::worlds::Worlds;

fn said(ask: RemovalAsk) -> serde_json::Value {
    super::no_nulls(json!({ "asked": ask.asked, "turned_down": ask.turned_down }))
}

/// Refuses a user who is not the one named: a request is its user's alone.
fn own(session: &crate::signin::User, id: &str) -> Result<(), ApiError> {
    if session.id == id {
        Ok(())
    } else {
        Err(ApiError::forbidden(
            "a request to remove an account is its own user's: you can see and change only yours",
        ))
    }
}

/// The signed-in user's own request, and what an operator said of it.
pub(super) async fn read_request(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        own(&user, &id)?;
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        Ok(Json(said(sign_in.users().removal_ask(&id)?)))
    })
    .await
}

/// Asks the operators to remove the user's account. Asking while a request
/// waits keeps the one request, as it was asked.
pub(super) async fn ask(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        own(&user, &id)?;
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        if !sign_in.users().ask_removal(&id, worlds.now())? {
            // A record lost, e.g. with a database restored, is made again
            sign_in
                .remember(&user, worlds.now())
                .map_err(ApiError::unavailable)?;
            sign_in.users().ask_removal(&id, worlds.now())?;
        }
        Ok(Json(said(sign_in.users().removal_ask(&id)?)))
    })
    .await
}

/// Takes the request back, or dismisses the operators' answer to it.
pub(super) async fn withdraw(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        own(&user, &id)?;
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        sign_in.users().withdraw_removal(&id)?;
        Ok(Json(said(RemovalAsk::default())))
    })
    .await
}

/// An operator turns a waiting request down, recorded among what operators
/// did. The user is told on their first screen.
pub(super) async fn turn_down(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Operator(by): Operator,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let users = sign_in.users();
        let who = users
            .users()?
            .into_iter()
            .find(|u| u.id == id)
            .ok_or_else(|| ApiError::not_found(format!("there is no user `{id}`")))?;
        if !users.turn_down_removal(&id, worlds.now())? {
            return Err(ApiError::conflict(
                "that user has no request waiting to remove their account",
            ));
        }
        let name = who.email.or(who.name).unwrap_or_else(|| id.clone());
        record(
            &worlds,
            by.as_ref(),
            "turned_down_removal",
            &id,
            format!("Turned down {name}'s request to remove their account"),
        )?;
        Ok(Json(said(users.removal_ask(&id)?)))
    })
    .await
}
