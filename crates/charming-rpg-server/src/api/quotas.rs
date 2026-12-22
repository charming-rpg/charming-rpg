//! What one user may take of the server (see Limits for those signed in in
//! docs/server/api-server.md): worlds, library characters, event streams, and how fast they
//! make them. Each refusal says what the user holds, the most the server
//! allows, and what to do. The server's operators are held to none.
//!
//! The counts are read, then the thing is made, so a few made at the very
//! same moment may pass together; the limit is to keep one user from filling
//! the server, not to the last one.

use axum::http::StatusCode;

use super::{ApiError, no_sign_in};
use crate::signin::User;
use crate::telemetry::{self, Limit};
use crate::worlds::Worlds;

/// Refused if `user` has made as many worlds as the server allows.
pub(super) fn room_for_a_world(worlds: &Worlds, user: &User) -> Result<(), ApiError> {
    let most = worlds.limits().worlds_each;
    if user.admin || most == 0 {
        return Ok(());
    }
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    let made = sign_in.users().worlds_made(&user.id)?;
    if made >= most {
        telemetry::refused(Limit::Worlds);
        return Err(ApiError::conflict(format!(
            "You have made {made} worlds, the most this server allows; remove one to make another"
        )));
    }
    Ok(())
}

/// What is said to one who has not joined a world, and what lifts it.
const ASK_FOR_AN_INVITATION: &str = "until you join a world: ask your GM for an invitation";

/// The most characters and drafts together `user` may keep, if they are
/// held to the soft lock: not an operator or a GM, not yet a member of any
/// world (see Limits for those signed in in docs/server/api-server.md). `None` if not.
pub(super) fn locked_to(worlds: &Worlds, user: &User) -> Result<Option<usize>, ApiError> {
    let most = worlds.limits().characters_before_a_world;
    if user.admin || user.gm || most == 0 {
        return Ok(None);
    }
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    if sign_in.users().joined_world(&user.id)? {
        return Ok(None);
    }
    Ok(Some(most))
}

/// Refused if `user`, not yet in a world, keeps as many characters and
/// drafts together as the lock allows.
pub(super) fn room_before_a_world(worlds: &Worlds, user: &User) -> Result<(), ApiError> {
    let Some(most) = locked_to(worlds, user)? else {
        return Ok(());
    };
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    let users = sign_in.users();
    if users.count_characters(&user.id)? + users.draft_count(&user.id)? >= most {
        telemetry::refused(Limit::Characters);
        return Err(ApiError::conflict(format!(
            "You can keep {most} characters {ASK_FOR_AN_INVITATION}"
        )));
    }
    Ok(())
}

/// Refused if `user` is not yet in a world: no pictures or sounds are kept
/// until then.
pub(super) fn files_after_a_world(worlds: &Worlds, user: &User) -> Result<(), ApiError> {
    if locked_to(worlds, user)?.is_some() {
        telemetry::refused(Limit::Characters);
        return Err(ApiError::conflict(format!(
            "You can keep no pictures or sounds {ASK_FOR_AN_INVITATION}"
        )));
    }
    Ok(())
}

/// Refused if `user`'s library holds as many characters as the server
/// allows, or as the lock does while they are in no world. A draft being
/// finished is already counted, so finishing one passes `false` for `new`.
pub(super) fn room_for_a_character(
    worlds: &Worlds,
    user: &User,
    new: bool,
) -> Result<(), ApiError> {
    if new {
        room_before_a_world(worlds, user)?;
    }
    let most = worlds.limits().characters_each;
    if user.admin || most == 0 {
        return Ok(());
    }
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    let held = sign_in.users().count_characters(&user.id)?;
    if held >= most {
        telemetry::refused(Limit::Characters);
        return Err(ApiError::conflict(format!(
            "Your library has {held} characters, the most this server allows; remove one to make another"
        )));
    }
    Ok(())
}

/// Refused if `user` is making worlds, archives or characters faster than
/// the server allows.
pub(super) fn not_too_fast(worlds: &Worlds, user: &User) -> Result<(), ApiError> {
    if worlds.may_make(user) {
        return Ok(());
    }
    telemetry::refused(Limit::Makes);
    Err(ApiError::new(
        StatusCode::TOO_MANY_REQUESTS,
        format!(
            "You are making things faster than this server allows, {} a minute; wait a minute and try again",
            worlds.limits().makes_a_minute
        ),
    ))
}

/// The words for a user with as many event streams open as the server
/// allows.
pub(super) fn too_many_streams(worlds: &Worlds) -> ApiError {
    telemetry::refused(Limit::Streams);
    ApiError::new(
        StatusCode::TOO_MANY_REQUESTS,
        format!(
            "You have {} event streams open, the most this server allows; close a tab or a client and connect again",
            worlds.limits().streams_each
        ),
    )
}
