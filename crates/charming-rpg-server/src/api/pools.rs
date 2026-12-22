//! A GM's saved pools of dice, in their library, by game system (see The
//! dice pool builder in MVP44.md). Each is a name and notation alone: not a
//! world's, not on the Timeline, and seen by nobody else.

use std::sync::Arc;

use super::Json;
use super::extract::{PathOf, Queried, Session};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};

use charming_rpg_dsl::dice::Dice;
use charming_rpg_storage::SavedPool;

use super::chances::MAX_NOTATION;
use super::library::{check_character_name, new_character_id, storable};
use super::{Answer, ApiError, Sent, blocking, no_sign_in};
use crate::worlds::Worlds;

/// The most pools a user may keep.
pub(super) const MAX_POOLS: usize = 500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PoolsQuery {
    /// Only this game system's pools.
    system: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Pools {
    pools: Vec<SavedPool>,
}

pub(super) async fn list_pools(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Queried(query): Queried<PoolsQuery>,
) -> Answer<Pools> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let pools = store
            .pools(&user.id)?
            .into_iter()
            .filter(|p| query.system.as_ref().is_none_or(|s| *s == p.system))
            .collect();
        Ok(Json(Pools { pools }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewPool {
    system: String,
    name: String,
    dice: String,
}

/// Why a pool's name cannot be used, if it cannot: as a character's.
fn check_name(name: &str) -> Result<(), ApiError> {
    check_character_name(name).map_err(|_| {
        ApiError::bad_request(
            "a pool's name must be from 1 to 100 characters of plain text, with no `<` or `>`",
        )
    })
}

pub(super) async fn save_pool(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(new): Sent<NewPool>,
) -> Result<impl IntoResponse, ApiError> {
    check_name(&new.name)?;
    if new.dice.len() > MAX_NOTATION || !storable(&new.dice) {
        return Err(ApiError::bad_request(format!(
            "dice notation is at most {MAX_NOTATION} characters of plain text"
        )));
    }
    let dice = Dice::parse(&new.dice).map_err(ApiError::bad_request)?;
    blocking(move || {
        // Its dice are the game system's, as it is now.
        let game = worlds.system_definitions(&new.system)?;
        dice.check(|n| game.die_faces(n))
            .map_err(ApiError::bad_request)?;
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if store.pools(&user.id)?.len() >= MAX_POOLS {
            return Err(ApiError::bad_request(format!(
                "you have {MAX_POOLS} pools saved, as many as can be kept; remove one first"
            )));
        }
        let pool = SavedPool {
            id: new_character_id()?,
            system: new.system,
            name: new.name.trim().to_string(),
            dice: dice.to_string(),
            created: worlds.now(),
        };
        store.add_pool(&user.id, &pool)?;
        Ok((StatusCode::CREATED, Json(pool)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rename {
    name: String,
}

fn no_such_pool(id: &str) -> ApiError {
    ApiError::not_found(format!("you have no pool `{id}`"))
}

pub(super) async fn rename_pool(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(rename): Sent<Rename>,
) -> Answer<serde_json::Value> {
    check_name(&rename.name)?;
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if !store.rename_pool(&user.id, &id, rename.name.trim())? {
            return Err(no_such_pool(&id));
        }
        Ok(Json(serde_json::json!({ "renamed": id })))
    })
    .await
}

pub(super) async fn remove_pool(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if !store.remove_pool(&user.id, &id)? {
            return Err(no_such_pool(&id));
        }
        Ok(Json(serde_json::json!({ "removed": id })))
    })
    .await
}
