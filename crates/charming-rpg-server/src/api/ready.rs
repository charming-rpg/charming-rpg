//! Ready-made characters (see Ready-made characters in PAGE.md): the party
//! of a scenario on the server, each made by the game's choices, offered in
//! Make a character, and copied into a library as it is.

use std::sync::Arc;

use super::Json;
use super::drafts::from_draft;
use super::extract::Session;
use super::library::{made_character, new_character_id};
use super::{Answer, ApiError, Sent, blocking, no_sign_in};
use crate::worlds::Worlds;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft;
use charming_rpg_engine::edit;
use serde::{Deserialize, Serialize};

/// A scenario's party, as Make a character offers it.
#[derive(Serialize)]
pub(super) struct Party {
    scenario: String,
    name: String,
    system: String,
    characters: Vec<Ready>,
}

/// One of its characters: a seat of the scenario.
#[derive(Serialize)]
pub(super) struct Ready {
    seat: String,
    name: String,
    /// What it is, in the game's own line for a character, e.g. "High elf ·
    /// Fighter 3 · Soldier", if its sheet has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Parties {
    scenarios: Vec<Party>,
}

/// The seats of a scenario made by choices, in the scenario's order, made as
/// the game's own rules make them: none if it does not load, or its game has
/// no character creation.
fn party_of(worlds: &Worlds, system: &str, scenario: &str) -> Option<Vec<(String, draft::Draft)>> {
    let game = worlds.system_definitions(system).ok()?;
    game.choice_process.as_ref()?;
    let loaded = worlds.graph(system, scenario).ok()?;
    let loaded = &loaded.game;
    let keys: Vec<String> = if loaded.scenario.players.is_empty() {
        vec![loaded.scenario.player.clone()]
    } else {
        loaded.scenario.players.clone()
    };
    let made = keys
        .into_iter()
        .filter_map(|key| {
            let e = loaded.entities.iter().find(|e| e.key == key)?;
            let mut d = draft::from_choices(&game, e.choices.as_ref()?).ok()?;
            d.version.clone_from(&game.system.version);
            Some((key, d))
        })
        .collect::<Vec<_>>();
    Some(made)
}

/// The characters the server's scenarios have ready, each scenario's party
/// with what each is.
pub(super) async fn list(
    State(worlds): State<Arc<Worlds>>,
    Session(_user): Session,
) -> Answer<Parties> {
    blocking(move || {
        let mut scenarios = Vec::new();
        for info in worlds.content().scenarios {
            let Some(system) = info.system.clone() else {
                continue;
            };
            let Some(made) = party_of(&worlds, &system, &info.id) else {
                continue;
            };
            let game = worlds.system_definitions(&system)?;
            let characters: Vec<Ready> = made
                .into_iter()
                .filter_map(|(seat, d)| {
                    let done = draft::finish(&game, &d).ok()?;
                    let finished = draft::Finished {
                        name: done.name.clone(),
                        entity_type: done.entity_type,
                        attributes: done.attributes,
                        items: done.items,
                        portrait: None,
                    };
                    Some(Ready {
                        seat,
                        name: done.name,
                        summary: draft::finished_summary(&game, &finished).ok().flatten(),
                    })
                })
                .collect();
            if !characters.is_empty() {
                scenarios.push(Party {
                    name: info.name.unwrap_or_else(|| info.id.clone()),
                    scenario: info.id,
                    system,
                    characters,
                });
            }
        }
        Ok(Json(Parties { scenarios }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Taking {
    scenario: String,
    seat: String,
}

/// Copies a scenario's character into the asker's library as it is, made by
/// the same choices, as theirs: changed, levelled and played as any library
/// character, and shared with nobody who takes the same one.
pub(super) async fn take(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(body): Sent<Taking>,
) -> Result<impl IntoResponse, ApiError> {
    let new_id = new_character_id()?;
    let character = blocking(move || {
        super::quotas::not_too_fast(&worlds, &user)?;
        super::quotas::room_for_a_character(&worlds, &user, true)?;
        let info = worlds
            .content()
            .scenarios
            .into_iter()
            .find(|s| s.id == body.scenario)
            .ok_or_else(|| {
                ApiError::not_found(format!("there is no scenario `{}`", body.scenario))
            })?;
        let system = info
            .system
            .ok_or_else(|| ApiError::unprocessable(format!("`{}` does not load", body.scenario)))?;
        let game: Arc<GameDefinition> = worlds.system_definitions(&system)?;
        let made = party_of(&worlds, &system, &body.scenario).unwrap_or_default();
        let (_, d) = made
            .into_iter()
            .find(|(seat, _)| *seat == body.seat)
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "`{}` has no ready-made character in seat `{}`",
                    body.scenario, body.seat
                ))
            })?;
        let done = draft::finish(&game, &d).map_err(from_draft)?;
        let now = worlds.now();
        let character = made_character(new_id, &game, done, edit::made_from(&d), None, now)?;
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        sign_in
            .remember(&user, now)
            .map_err(|e| ApiError::from(charming_rpg_storage::UsersError(e)))?;
        sign_in.users().add_character(&user.id, &character)?;
        Ok(character)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(character)))
}
