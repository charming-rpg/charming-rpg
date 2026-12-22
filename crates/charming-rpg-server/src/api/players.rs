//! A GM's players: who plays in the worlds they run, the seat each holds
//! there, and the library characters each shows their GMs, in a world or
//! not (see My Players in PAGE.md, and Who can reach a character in
//! docs/server/users.md).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::Json;
use super::extract::{PathOf, Session};
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::json;

use charming_rpg_storage::{Character, Role};

use super::drafts::library_sheet;
use super::library::{Games, HouseRule, describe, no_such_character};
use super::{Answer, ApiError, Sent, blocking, no_sign_in, on_world, seat_keys};
use crate::signin::User;
use crate::worlds::Worlds;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Shown {
    shown: bool,
}

/// Shows one of the user's characters to the GMs of their worlds, or hides
/// it again. It changes nothing of the character, so it may be done while
/// the character is in a world.
pub(super) async fn show_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(body): Sent<Shown>,
) -> Answer<Character> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        store
            .show_character(&user.id, &id, body.shown)?
            .map(Json)
            .ok_or_else(|| no_such_character(&id))
    })
    .await
}

/// A player of the GM's, with where they play and what they show.
#[derive(Serialize)]
struct Player {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    /// Each of the GM's worlds they belong to, in order of id.
    worlds: Vec<Seated>,
    /// The library characters they show their GMs.
    characters: Vec<ShownCharacter>,
}

/// One of the GM's worlds a player belongs to, and the seat they hold.
#[derive(Serialize)]
struct Seated {
    world: String,
    /// The world's name, which its GM chose, if its file can be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// The key of the seat they hold, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    seat: Option<String>,
    /// The name of the seat's character, as the world has it now.
    #[serde(skip_serializing_if = "Option::is_none")]
    playing: Option<String>,
}

/// A library character a player shows their GMs, as their library's card
/// says it.
#[derive(Serialize)]
struct ShownCharacter {
    id: String,
    name: String,
    system: String,
    /// `None` if the game system has left this server's content.
    #[serde(skip_serializing_if = "Option::is_none")]
    system_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    levels: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    house_rules: Vec<HouseRule>,
    /// The GM's world it is in, or offered to.
    #[serde(skip_serializing_if = "Option::is_none")]
    world: Option<String>,
    /// That world's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    world_name: Option<String>,
    /// Waiting for the GM of `world`, not yet in its seat.
    offered: bool,
    /// It is in a world this GM does not run, which is not named.
    elsewhere: bool,
    created: u64,
    updated: u64,
}

/// The worlds `user` is a GM of, in order of id.
fn run_by(worlds: &Worlds, user: &User) -> Result<Vec<String>, ApiError> {
    Ok(worlds
        .worlds_of(user)?
        .into_iter()
        .filter(|w| w.role == Role::Gm)
        .map(|w| w.id)
        .collect())
}

/// Whether `player` is a player in one of `ours`.
fn plays_in(worlds: &Worlds, ours: &[String], player: &str) -> Result<bool, ApiError> {
    for world in ours {
        let members = worlds.members(world)?;
        if members
            .iter()
            .any(|m| m.id == player && m.role == Role::Player)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The players of the worlds the user runs, by id, comparing bytes, each
/// with the worlds of theirs they play in and the characters they show
/// their GMs. A world which cannot be opened gives its seats' keys alone.
pub(super) async fn players(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    let w = Arc::clone(&worlds);
    let mut players = blocking(move || {
        let store = w.sign_in().ok_or_else(no_sign_in)?.users();
        let ours = run_by(&w, &user)?;
        let mut players: BTreeMap<String, Player> = BTreeMap::new();
        for world in &ours {
            for m in w.members(world)? {
                if m.role != Role::Player {
                    continue;
                }
                let player = players.entry(m.id.clone()).or_insert_with(|| Player {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    email: m.email.clone(),
                    worlds: Vec::new(),
                    characters: Vec::new(),
                });
                player.worlds.push(Seated {
                    name: w.name_of(world),
                    world: world.clone(),
                    seat: m.character,
                    playing: None,
                });
            }
        }
        let mut games = Games::new();
        for player in players.values_mut() {
            let placed = store.placements_of(&player.id)?;
            for character in store.characters(&player.id)? {
                if !character.shown_to_gms {
                    continue;
                }
                let place = placed.iter().find(|p| p.character == character.id);
                let ours_place = place.filter(|p| ours.contains(&p.world));
                let card = describe(&w, &mut games, &character);
                player.characters.push(ShownCharacter {
                    system_name: w.system(&character.system).ok().and_then(|s| s.name),
                    summary: card.summary,
                    levels: card.levels,
                    house_rules: card.house_rules,
                    world: ours_place.map(|p| p.world.clone()),
                    world_name: ours_place.and_then(|p| w.name_of(&p.world)),
                    offered: ours_place.is_some_and(|p| !p.seated),
                    elsewhere: place.is_some() && ours_place.is_none(),
                    id: character.id,
                    name: character.name,
                    system: character.system,
                    created: character.created,
                    updated: character.updated,
                });
            }
        }
        Ok(players)
    })
    .await?;
    // The name of each seat held, as its world has it now
    let held: BTreeSet<String> = players
        .values()
        .flat_map(|p| &p.worlds)
        .filter(|s| s.seat.is_some())
        .map(|s| s.world.clone())
        .collect();
    let mut names: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for world in held {
        let named = on_world(Arc::clone(&worlds), world.clone(), |g| {
            Ok(seat_keys(g)
                .into_iter()
                .map(|(key, id)| (key, g.name(id)))
                .collect::<BTreeMap<String, String>>())
        })
        .await;
        if let Ok(named) = named {
            names.insert(world, named);
        }
    }
    for seated in players.values_mut().flat_map(|p| &mut p.worlds) {
        if let Some(seat) = &seated.seat {
            seated.playing = names.get(&seated.world).and_then(|n| n.get(seat)).cloned();
        }
    }
    let players: Vec<Player> = players.into_values().collect();
    Ok(Json(json!({ "players": players })))
}

/// A character a player shows their GMs, on its game's sheet, for a GM of
/// a world they play in. Any other is not found, as if it were not there.
pub(super) async fn player_sheet(
    State(worlds): State<Arc<Worlds>>,
    PathOf((player, id, page)): PathOf<(String, String, String)>,
    Session(user): Session,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let ours = run_by(&worlds, &user)?;
        let not_shown =
            || ApiError::not_found(format!("none of your players shows you a character `{id}`"));
        if !plays_in(&worlds, &ours, &player)? {
            return Err(not_shown());
        }
        let character = store
            .character(&player, &id)?
            .filter(|c| c.shown_to_gms)
            .ok_or_else(not_shown)?;
        library_sheet(&worlds, character, &page).map(Json)
    })
    .await
}
