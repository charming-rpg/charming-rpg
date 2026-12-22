//! A user's library of characters (see Users and their libraries in docs/server/users.md).

use charming_rpg_dsl::wire::Wire;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{PathOf, Queried, Session};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use serde_json::json;

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft};
use charming_rpg_engine::edit;
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_storage::{Character, UsersError};

use super::drafts::as_finished;
use super::offers::{already_placed, placed_since};
use super::{Answer, ApiError, Sent, blocking, no_sign_in, on_world};
use crate::worlds::Worlds;

pub(super) const MAX_CHARACTER_NAME: usize = 100;

/// Text PostgreSQL can hold: it refuses the NUL character.
pub(super) fn storable(text: &str) -> bool {
    !text.contains('\0')
}

/// Why a character's name cannot be used, if it cannot.
pub(super) fn check_character_name(name: &str) -> Result<(), ApiError> {
    let chars = name.chars().count();
    if name.trim().is_empty()
        || chars > MAX_CHARACTER_NAME
        || name.chars().any(char::is_control)
        || name.contains(['<', '>'])
    {
        return Err(ApiError::bad_request(format!(
            "a character's name must be from 1 to {MAX_CHARACTER_NAME} characters of plain text, with no `<` or `>`"
        )));
    }
    Ok(())
}

/// Why a value cannot be in a library, if it cannot. An entity's id means
/// something only in the world it came from, and a library has no world.
pub(super) fn check_library_value(attribute: &str, value: &Value) -> Result<(), ApiError> {
    match value {
        Value::Entity(_) => Err(ApiError::bad_request(format!(
            "`{attribute}` is an entity, which belongs to one world, and a library character belongs to none"
        ))),
        Value::String(text) if !storable(text) => Err(ApiError::bad_request(format!(
            "`{attribute}` has a NUL character, which cannot be stored"
        ))),
        Value::List(items) => items
            .iter()
            .try_for_each(|v| check_library_value(attribute, v)),
        Value::Object(fields) => fields.iter().try_for_each(|(name, v)| {
            if storable(name) {
                check_library_value(attribute, v)
            } else {
                Err(ApiError::bad_request(format!(
                    "`{attribute}` has a field with a NUL character, which cannot be stored"
                )))
            }
        }),
        _ => Ok(()),
    }
}

/// A character made by the game's choices, as a library first keeps it. One
/// made at a higher level keeps each level as one of its levels, in
/// `made_from` (see Advancement in docs/engine/characters.md).
pub(super) fn made_character(
    id: String,
    game: &GameDefinition,
    done: draft::Finished,
    made_from: Draft,
    portrait: Option<String>,
    now: u64,
) -> Result<Character, ApiError> {
    check_character_name(&done.name)?;
    check_attributes(&done.attributes)?;
    Ok(Character {
        id,
        system: game.system.id.clone(),
        system_version: game.system.version.clone(),
        name: done.name,
        attributes: done.attributes,
        created: now,
        updated: now,
        checked: Some(game.system.version.clone()),
        items: done.items,
        entity_type: Some(done.entity_type),
        made_from: Some(made_from),
        edits: Vec::new(),
        edits_played: 0,
        sent_back: None,
        shown_to_gms: false,
        portrait,
    })
}

pub(super) fn check_attributes(attributes: &BTreeMap<String, Value>) -> Result<(), ApiError> {
    attributes.iter().try_for_each(|(name, value)| {
        if storable(name) {
            check_library_value(name, value)
        } else {
            Err(ApiError::bad_request(
                "an attribute's name has a NUL character, which cannot be stored",
            ))
        }
    })
}

pub(super) fn no_such_character(id: &str) -> ApiError {
    ApiError::not_found(format!("you have no character `{id}`"))
}

/// A new character's id: not game state, and not to be guessed.
pub(super) fn new_character_id() -> Result<String, ApiError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| ApiError::failed(format!("cannot make a character's id: {e}")))?;
    Ok(crate::secrets::to_hex(&bytes))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LibraryQuery {
    /// Only this game system's characters.
    pub(super) system: Option<String>,
    /// Where the page to read starts: the `next` of the last, which is
    /// opaque to a client.
    #[serde(default)]
    pub(super) after: Option<String>,
    pub(super) limit: Option<usize>,
}

/// How many characters one page of a library holds, and how many it holds
/// if no limit is asked for: more than a library is allowed by default.
pub(super) const LIBRARY_PAGE: usize = 1000;

/// A character's place in a library's order: by system, then name, then id.
type Place<'a> = (&'a str, &'a str, &'a str);

/// What `next` says of the last character of a page: its system, id and name,
/// one to a line, so the next page starts after it even if it has gone.
fn cursor(character: &Character) -> String {
    format!("{}\n{}\n{}", character.system, character.id, character.name)
}

/// The place a cursor says, or `None` if it is not one.
fn cursor_place(after: &str) -> Option<Place<'_>> {
    let mut parts = after.splitn(3, '\n');
    let (system, id, name) = (parts.next()?, parts.next()?, parts.next()?);
    Some((system, name, id))
}

/// One game system's shelf of a user's library.
#[derive(Serialize)]
pub(super) struct Shelf {
    pub(super) system: String,
    /// `None` if the game system has left this server's content, which
    /// loses nobody their characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    pub(super) characters: Vec<Shelved>,
}

/// A character, and where it is, if it is in a world.
#[derive(Serialize)]
pub(super) struct Shelved {
    #[serde(flatten)]
    pub(super) character: Character,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) world: Option<String>,
    /// Waiting for the GM, not yet in a seat.
    pub(super) offered: bool,
    /// The seat it is in, or offered for, by its key, if it is in a world.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) seat: Option<String>,
    /// The address of its portrait's file, if it has one (see A character's
    /// portrait in docs/engine/characters.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) portrait_url: Option<String>,
    /// It was made by choices, so it can be edited (see Editing a character in play in docs/engine/characters.md).
    pub(super) editable: bool,
    /// It can gain levels: it was made by choices, by a game with an
    /// advancement (see Advancement in docs/engine/characters.md).
    pub(super) advances: bool,
    /// The levels it has gained, each by its class's name, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) levels: Vec<String>,
    /// Its sheet's one line about it, if its sheet has one, e.g. "High elf
    /// · Rogue 1 · Criminal", so two of one name can be told apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) summary: Option<String>,
    /// The house rules it was made with, each by its id and name (see
    /// Content Layers in docs/dsl/content-layers.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) house_rules: Vec<HouseRule>,
    /// What its player writes of it, by label, e.g. "Notes", as the game
    /// marks it `written_by = "player"`: written on its sheet here, or in
    /// the world it is played in (see Notes in docs/engine/sheets.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) writes: Vec<String>,
}

/// A Content Layer a character was made with.
#[derive(Serialize)]
pub(super) struct HouseRule {
    id: String,
    name: String,
}

/// Each game system's definitions, with the layers a character was made
/// with, loaded once, or `None` if they cannot be.
pub(super) type Games = BTreeMap<(String, Vec<String>), Option<Arc<GameDefinition>>>;

/// What a library character's card says of it, beside what it is.
pub(super) struct Card {
    /// Its sheet's one line about it, if its sheet has one.
    pub(super) summary: Option<String>,
    /// It can gain levels: it was made by choices, by a game with an
    /// advancement.
    pub(super) advances: bool,
    /// The levels it has gained, each by its class's name, in order.
    pub(super) levels: Vec<String>,
    pub(super) house_rules: Vec<HouseRule>,
    /// What its player writes of it, by label.
    pub(super) writes: Vec<String>,
}

/// The entity type a library character is: its own, or what its game's
/// choice process makes.
fn kind_of(game: &GameDefinition, character: &Character) -> Option<String> {
    character
        .entity_type
        .clone()
        .or_else(|| game.choice_process.as_ref().map(|p| p.creates.clone()))
}

/// What the game says a character's player writes of it, by label, in the
/// game's order.
fn player_writes(game: &GameDefinition, character: &Character) -> Vec<String> {
    let Some(kind) = kind_of(game, character) else {
        return Vec::new();
    };
    game.attributes_of(&kind)
        .into_iter()
        .filter(|a| a.written_by_player)
        .map(|a| a.label.clone().unwrap_or_else(|| a.name.clone()))
        .collect()
}

/// What a library character's card says of it, its game's definitions
/// loaded into `games` once for all its characters: one whose game cannot
/// be loaded has no summary.
pub(super) fn describe(worlds: &Worlds, games: &mut Games, character: &Character) -> Card {
    let made_with = layers_of(character);
    let game = games
        .entry((character.system.clone(), made_with.clone()))
        .or_insert_with(|| worlds.draft_definitions(&character.system, &made_with).ok());
    let summary = game.as_ref().and_then(|g| {
        let finished = as_finished(g, character.clone())?;
        draft::finished_summary(g, &finished).ok().flatten()
    });
    let advancing = game.as_ref().filter(|g| g.advancement.is_some());
    let names = super::offers::layer_names(worlds, &made_with);
    let writes = game
        .as_ref()
        .map(|g| player_writes(g, character))
        .unwrap_or_default();
    Card {
        writes,
        summary,
        advances: advancing.is_some() && character.made_from.is_some(),
        levels: match (advancing, &character.made_from) {
            (Some(g), Some(made)) => edit::levels_gained(g, made),
            _ => Vec::new(),
        },
        house_rules: made_with
            .iter()
            .map(|id| HouseRule {
                name: names.get(id).cloned().unwrap_or_else(|| id.clone()),
                id: id.clone(),
            })
            .collect(),
    }
}

/// The user's characters, by game system (see Users and their libraries in docs/server/users.md).
pub(super) async fn list_characters(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Queried(query): Queried<LibraryQuery>,
) -> Answer<serde_json::Value> {
    let limit = query.limit.unwrap_or(LIBRARY_PAGE);
    if limit == 0 || limit > LIBRARY_PAGE {
        return Err(ApiError::bad_request(format!(
            "the limit must be from 1 to {LIBRARY_PAGE}"
        )));
    }
    if query
        .after
        .as_deref()
        .is_some_and(|a| cursor_place(a).is_none())
    {
        return Err(ApiError::bad_request(
            "`after` must be the `next` of an earlier page",
        ));
    }
    blocking(move || {
        let after = query.after.as_deref().and_then(cursor_place);
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let mut shelves: Vec<Shelf> = Vec::new();
        let placed = store.placements_of(&user.id)?;
        let mut games = Games::new();
        // The library's pictures, read once if a character has a portrait
        let mut pictures: Option<Vec<charming_rpg_storage::LibraryAsset>> = None;
        let mut next = None;
        let mut more = false;
        let mut read = 0;
        for character in store.characters(&user.id)? {
            if query
                .system
                .as_ref()
                .is_some_and(|s| *s != character.system)
            {
                continue;
            }
            // The characters come in this order, so those before the page
            // are passed over, and the page ends where it is full.
            let here: Place = (&character.system, &character.name, &character.id);
            if after.is_some_and(|a| here <= a) {
                continue;
            }
            if read == limit {
                more = true;
                break;
            }
            read += 1;
            next = Some(cursor(&character));
            let place = placed.iter().find(|p| p.character == character.id);
            let card = describe(&worlds, &mut games, &character);
            let portrait_url = match &character.portrait {
                // One of the game's own, drawn from its art
                Some(id) if super::assets::game_picture(id).is_some() => {
                    super::assets::game_picture(id)
                        .map(|file| format!("/art/{}/{file}", character.system))
                }
                Some(id) => {
                    if pictures.is_none() {
                        pictures = Some(store.library_assets(&user.id)?);
                    }
                    pictures
                        .iter()
                        .flatten()
                        .find(|a| a.id == *id)
                        .and_then(|a| super::assets::address_of(&worlds, a))
                }
                None => None,
            };
            let shelved = Shelved {
                world: place.map(|p| p.world.clone()),
                offered: place.is_some_and(|p| !p.seated),
                seat: place.map(|p| p.seat.clone()),
                portrait_url,
                editable: character.made_from.is_some(),
                advances: card.advances,
                levels: card.levels,
                summary: card.summary,
                house_rules: card.house_rules,
                writes: card.writes,
                character,
            };
            let system = shelved.character.system.clone();
            match shelves.last_mut() {
                Some(shelf) if shelf.system == system => shelf.characters.push(shelved),
                _ => shelves.push(Shelf {
                    name: worlds.system(&system).ok().and_then(|s| s.name),
                    system,
                    characters: vec![shelved],
                }),
            }
        }
        // Only a page which was full has a next, and it starts after the last
        // character read; one more is looked for, so a page which ends the
        // library has none
        let mut answer = json!({ "systems": Wire(&shelves) });
        if let (Some(next), Some(fields)) = (more.then_some(next).flatten(), answer.as_object_mut())
        {
            fields.insert("next".into(), json!(next));
        }
        Ok(Json(answer))
    })
    .await
}

/// A character's portrait, chosen or taken off.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Portrait {
    /// One of the user's pictures, by its id, or none to take it off.
    asset: Option<String>,
}

/// Gives a library character its portrait, one of its owner's pictures, or
/// takes it off. Not while it is in a world, where its portrait is the
/// world's to change (see A character's portrait in docs/engine/characters.md).
pub(super) async fn set_portrait(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(body): Sent<Portrait>,
) -> Answer<Character> {
    blocking(move || {
        let now = worlds.now();
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if let Some(asset) = &body.asset {
            let system = store
                .character(&user.id, &id)?
                .map(|c| c.system)
                .ok_or_else(|| no_such_character(&id))?;
            super::assets::portrait_for(&worlds, &user.id, &system, asset)?;
        }
        match store.set_character_portrait(&user.id, &id, body.asset.as_deref(), now)? {
            Some(changed) => Ok(Json(changed)),
            None => {
                let name = store
                    .character(&user.id, &id)?
                    .map(|c| c.name)
                    .ok_or_else(|| no_such_character(&id))?;
                Err(placed_since(store, &id, &name, no_such_character(&id)))
            }
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewCharacter {
    pub(super) system: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) attributes: BTreeMap<String, Value>,
}

pub(super) async fn create_character(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(body): Sent<NewCharacter>,
) -> Result<impl IntoResponse, ApiError> {
    check_character_name(&body.name)?;
    check_attributes(&body.attributes)?;
    let id = new_character_id()?;
    let character = blocking(move || {
        super::quotas::not_too_fast(&worlds, &user)?;
        super::quotas::room_for_a_character(&worlds, &user, true)?;
        let system = worlds.system(&body.system)?;
        let now = worlds.now();
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let character = Character {
            id,
            system: body.system,
            system_version: system.version.unwrap_or_default(),
            name: body.name,
            attributes: body.attributes,
            created: now,
            updated: now,
            checked: None,
            items: Vec::new(),
            entity_type: None,
            made_from: None,
            edits: Vec::new(),
            edits_played: 0,
            sent_back: None,
            shown_to_gms: false,
            portrait: None,
        };
        sign_in
            .remember(&user, now)
            .map_err(|e| ApiError::from(UsersError(e)))?;
        sign_in.users().add_character(&user.id, &character)?;
        Ok(character)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(character)))
}

pub(super) async fn read_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<Character> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        store
            .character(&user.id, &id)?
            .map(Json)
            .ok_or_else(|| no_such_character(&id))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChangedCharacter {
    pub(super) name: String,
    pub(super) attributes: BTreeMap<String, Value>,
}

/// Replaces a character's name and attributes. Its game system stays: a
/// character for another system is another character.
pub(super) async fn update_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(body): Sent<ChangedCharacter>,
) -> Answer<Character> {
    check_character_name(&body.name)?;
    check_attributes(&body.attributes)?;
    blocking(move || {
        let now = worlds.now();
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if let Some(place) = store.placement(&id)?.filter(|p| p.owner == user.id) {
            return Err(already_placed(&body.name, &place));
        }
        match store.update_character(&user.id, &id, &body.name, &body.attributes, now)? {
            Some(changed) => Ok(Json(changed)),
            None => Err(placed_since(store, &id, &body.name, no_such_character(&id))),
        }
    })
    .await
}

/// One attribute's text, as its player writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Writing {
    pub(super) value: String,
}

/// Writes what the game says a character's player writes of it, e.g. its
/// notes, one attribute at a time, as a world's sheet does (see Notes in
/// docs/engine/sheets.md). Any other attribute is refused, so nothing the rules read
/// changes and a character made by the rules stays checked. One seated in a
/// world is written there, in the world's copy, which is the one played: it
/// is an edit by its player, on the Timeline, whether or not a session has
/// started, and the library's copy takes it back with the character.
pub(super) async fn write_attribute(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, attribute)): PathOf<(String, String)>,
    Session(user): Session,
    Sent(writing): Sent<Writing>,
) -> Answer<Character> {
    let w = Arc::clone(&worlds);
    let (attribute, named) = (attribute.clone(), attribute);
    let step = blocking(move || {
        let store = w.sign_in().ok_or_else(no_sign_in)?.users();
        let character = store
            .character(&user.id, &id)?
            .ok_or_else(|| no_such_character(&id))?;
        let place = store.placement(&id)?.filter(|p| p.owner == user.id);
        if let Some(place) = place.as_ref().filter(|p| !p.seated) {
            return Err(written_in_its_world(&character.name, place));
        }
        let game = w.draft_definitions(&character.system, &layers_of(&character))?;
        let def = kind_of(&game, &character).and_then(|k| game.attribute(&k, &attribute).cloned());
        let Some(def) = def else {
            return Err(ApiError::not_found(format!(
                "{} has no `{attribute}`",
                character.name
            )));
        };
        if !def.written_by_player || def.ty != charming_rpg_dsl::model::AttrType::String {
            let what = def.label.as_deref().unwrap_or(&def.name);
            return Err(ApiError::forbidden(format!(
                "{what} is not written by a player: only what the game says a player writes, such as notes, is written here, so what the rules made stays as it was"
            )));
        }
        let what = def.label.as_deref().unwrap_or(&def.name);
        let kept = charming_rpg_engine::written::plain_text(&writing.value, what)
            .map_err(ApiError::bad_request)?;
        let value = Value::String(kept);
        if let Some(place) = place {
            return Ok(Step::InWorld(place, character, value));
        }
        match store.write_character_attribute(&user.id, &id, &attribute, &value, w.now())? {
            Some(changed) => Ok(Step::Done(changed)),
            None => match store.placement(&id)? {
                Some(place) if !place.seated => Err(written_in_its_world(&character.name, &place)),
                // Seated since it was read: written again, in its world
                Some(place) => Ok(Step::InWorld(place, character, value)),
                None => Err(no_such_character(&id)),
            },
        }
    })
    .await?;
    let (place, character, value) = match step {
        Step::Done(changed) => return Ok(Json(changed)),
        Step::InWorld(place, character, value) => (place, character, value),
    };
    let w = Arc::clone(&worlds);
    let world = place.world.clone();
    on_world(worlds, world.clone(), move |g| {
        let seat = super::offers::in_its_seat(g, &w, &world, &place, &character)?;
        let viewer = charming_rpg_engine::Viewer::player(Some(seat));
        match g.write_as_player(seat, &named, value, viewer)? {
            charming_rpg_engine::Outcome::Accepted { .. } => {}
            refused => return Err(ApiError::refused(g.outcome_as(refused, viewer))),
        }
        Ok(Json(as_played(g, seat, character)))
    })
    .await
}

/// What writing a library character's attribute came to.
enum Step {
    /// Written in the library.
    Done(Character),
    /// It is seated, so written in its world's copy.
    InWorld(charming_rpg_storage::Placement, Character, Value),
}

/// As `as_played`, reading the world: the library's own copy if the world
/// does not have it in its seat yet.
pub(super) async fn as_played_in(
    worlds: &Arc<Worlds>,
    place: charming_rpg_storage::Placement,
    character: Character,
) -> Character {
    let w = Arc::clone(worlds);
    let world = place.world.clone();
    let kept = character.clone();
    let read = on_world(Arc::clone(worlds), world.clone(), move |g| {
        let seat = super::offers::in_its_seat(g, &w, &world, &place, &character)?;
        Ok(as_played(g, seat, character))
    })
    .await;
    read.unwrap_or(kept)
}

/// A seated library character as the world has it for what its player
/// writes, e.g. its notes: the world's copy is the one played, so the
/// library's own is shown with those values from the world.
pub(super) fn as_played(
    g: &charming_rpg_engine::Game<charming_rpg_storage::SqliteStorage>,
    seat: EntityId,
    mut character: Character,
) -> Character {
    let Some(entity) = g.world().entity(seat) else {
        return character;
    };
    for (name, value) in &entity.stored {
        let writes = g
            .definition()
            .attribute(&entity.entity_type, name)
            .is_some_and(|a| a.written_by_player);
        if writes {
            character.attributes.insert(name.clone(), value.clone());
        }
    }
    character
}

/// Why a character's notes are not written in the library: it is offered to
/// a world and not yet in it, so its GM's answer comes first.
fn written_in_its_world(name: &str, place: &charming_rpg_storage::Placement) -> ApiError {
    let world = &place.world;
    ApiError::conflict(format!(
        "{name} is offered to world `{world}`; take the offer back to write it here, or write it in the world once its GM takes it"
    ))
}

pub(super) async fn remove_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if let Some(place) = store.placement(&id)?.filter(|p| p.owner == user.id) {
            return Err(already_placed("That character", &place));
        }
        if store.remove_character(&user.id, &id)? {
            Ok(Json(json!({ "removed": id })))
        } else {
            let otherwise = no_such_character(&id);
            Err(placed_since(store, &id, "That character", otherwise))
        }
    })
    .await
}

/// A seat of a world, for choosing one.
#[derive(Serialize)]
pub(super) struct SeatInfo {
    pub(super) character: String,
    pub(super) id: EntityId,
    pub(super) name: String,
    /// The game's one line about it, e.g. "High elf · Rogue 1 · Criminal",
    /// as its sheet's summary says, if it has one and the asker may see it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) summary: Option<String>,
    /// What the scenario says of it, its description, as prose, if it says
    /// anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) description: Option<String>,
    /// Someone holds it. In a world with one seat, nobody needs to.
    pub(super) taken: bool,
    /// The person asking holds it.
    pub(super) yours: bool,
    /// Who holds it, for the GM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) held_by: Option<String>,
    /// Whoever holds it has the world open now, for the GM (see Who is
    /// online in docs/server/roles.md); left out for anyone else, and when not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) online: bool,
    /// Seconds since 1970 when they were last here since the server started,
    /// for the GM, if they are not here now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) last_here: Option<u64>,
    /// The name of what it plays for now, or null if nothing. Its own, usually
    /// (see Swap and possession in docs/engine/seats.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) playing: Option<String>,
    /// It can gain levels: it was made by choices, by a game with an
    /// advancement (see Advancement in docs/engine/characters.md).
    pub(super) advances: bool,
    /// The levels it has gained, each by its class's name, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) levels: Vec<String>,
    /// A level is due, as the advancement says.
    pub(super) level_due: bool,
    /// Mistakes in the game's rules met in working this out, e.g. an
    /// `available` which cannot be read, said rather than taken as "no".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) errors: Vec<String>,
    /// Its player rolls their own dice (see Own dice in docs/engine/randomness.md).
    pub(super) own_dice: bool,
    /// The GM has set it aside for now (see A seat set aside in docs/engine/seats.md).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) aside: bool,
    /// Seconds since 1970 when someone with a world token last played it
    /// since the server started, for the GM: a token has no account, so
    /// People says it so (see A player's world token in SERVER.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) token_last: Option<u64>,
}

/// The Content Layers a library character was made with, by id (see Content
/// Layers in docs/dsl/content-layers.md).
pub(super) fn layers_of(character: &charming_rpg_storage::Character) -> Vec<String> {
    character
        .made_from
        .as_ref()
        .map(|d| d.layers.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_plain_text_of_a_limit() {
        assert!(check_character_name("Pip the Brave").is_ok());
        assert!(check_character_name("Pip <3").is_err());
        assert!(check_character_name("<b>Pip</b>").is_err());
        assert!(check_character_name("Pip\nPop").is_err());
        assert!(check_character_name("  ").is_err());
        assert!(check_character_name(&"p".repeat(MAX_CHARACTER_NAME)).is_ok());
        assert!(check_character_name(&"p".repeat(MAX_CHARACTER_NAME + 1)).is_err());
    }
}
