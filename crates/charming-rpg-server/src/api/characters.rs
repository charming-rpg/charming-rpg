//! A design's characters made with the character maker (see For a design in
//! docs/page/making-a-character.md): a draft for a design, new, from one of its characters' choices, or
//! from the designer's library, finished into the design as its `choices`, and
//! the design's party as the workshop lists it.

use super::extract::{Designer, PathOf};
use std::fmt::Write as _;
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, ForDesign};
use charming_rpg_engine::edit;
use charming_rpg_storage::StoredDraft;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::designs::{owned, save, scenario_id};
use super::drafts::{answer, from_draft, users};
use super::library::new_character_id;
use super::{Answer, ApiError, Sent, blocking};
use crate::signin::User;
use crate::worlds::Worlds;

/// How many drafts a design may have at once. They do not count towards
/// the user's own.
pub(super) const MAX_DESIGN_DRAFTS: usize = 10;

/// The file a new character is written in, if no file has it.
const PARTY_FILE: &str = "party.charmrpg";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewDesignDraft {
    /// One of the design's characters, to change.
    entity: Option<String>,
    /// One of the designer's library characters, to copy.
    from_library: Option<String>,
}

/// The design's game system and files, and the game it loads as; none if it
/// does not load.
type Loaded = (
    String,
    std::collections::BTreeMap<String, String>,
    Option<GameDefinition>,
);

fn design_choices(worlds: &Worlds, user: &User, id: &str) -> Result<Loaded, ApiError> {
    let design = owned(worlds, user, id)?;
    let game = worlds.design_game(&design.system, &design.files)?.ok();
    Ok((design.system, design.files, game))
}

/// A draft for a design: new, or from one of its characters' choices, at
/// Review, or from a library character's, as the character maker is to
/// change it.
pub(super) async fn create(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(body): Sent<NewDesignDraft>,
) -> Result<impl IntoResponse, ApiError> {
    let draft_id = new_character_id()?;
    let seed_bytes = new_character_id()?;
    let (w, u) = (Arc::clone(&worlds), user.clone());
    let (game, made) = blocking(move || {
        let (worlds, user) = (w, u);
        if body.entity.is_some() && body.from_library.is_some() {
            return Err(ApiError::bad_request(
                "give one of `entity` and `from_library`, not both".to_string(),
            ));
        }
        let design = owned(&worlds, &user, &id)?;
        let game = worlds.system_definitions(&design.system)?;
        if game.choice_process.is_none() {
            return Err(ApiError::unprocessable(format!("{} has no character creation", game.system.name),
            ));
        }
        let store = users(&worlds)?;
        let seed = u64::from_str_radix(&seed_bytes[..16], 16)
            .map_err(|e| ApiError::failed(e.to_string()))?;
        let mut made = match (&body.entity, &body.from_library) {
            (Some(key), _) => {
                let (_, _, loaded) = design_choices(&worlds, &user, &id)?;
                let loaded = loaded.ok_or_else(|| {
                    ApiError::unprocessable("the design has errors; put them right first, so its characters can be read"
                            .to_string(),
                    )
                })?;
                let entity = loaded
                    .entities
                    .iter()
                    .find(|e| e.key == *key)
                    .ok_or_else(|| ApiError::not_found(format!("the design has no `{key}`")))?;
                let choices = entity.choices.as_ref().ok_or_else(|| {
                    ApiError::conflict(format!("`{key}` is written by hand, not as its choices, so it is changed in the text"),
                    )
                })?;
                let mut d = draft::from_choices(&game, choices).map_err(from_draft)?;
                d.version.clone_from(&game.system.version);
                d
            }
            (None, Some(character)) => {
                let found = store.character(&user.id, character)?.ok_or_else(|| {
                    ApiError::not_found(format!("you have no character `{character}`"))
                })?;
                if found.system != game.system.id {
                    return Err(ApiError::bad_request(format!(
                        "{} is a character of another game",
                        found.name
                    )));
                }
                let mut d = found.made_from.ok_or_else(|| {
                    ApiError::conflict(format!("{} was not made with the character maker, so has no choices to copy", found.name),
                    )
                })?;
                d.editing = None;
                d.base = None;
                d
            }
            (None, None) => draft::new_draft(&game, seed).map_err(from_draft)?,
        };
        // Its own generator, so a roll a change asks for can be made
        made.rng = seed;
        made.revision = 1;
        made.design = Some(ForDesign {
            design: id.clone(),
            entity: body.entity,
        });
        Ok((game, made))
    })
    .await?;
    let shown = answer(&worlds, &user, &game, draft_id.clone(), &made).await?;
    let (w, owner, kept) = (Arc::clone(&worlds), user.id.clone(), draft_id);
    blocking(move || {
        if !users(&w)?.add_draft_within(&owner, &kept, &made, w.now(), MAX_DESIGN_DRAFTS)? {
            return Err(ApiError::conflict(format!(
                "This design has {MAX_DESIGN_DRAFTS} characters being made. Finish or throw one away first."
            )));
        }
        Ok(())
    })
    .await?;
    Ok((StatusCode::CREATED, Json(shown)))
}

/// What finishing a draft for a design answers: the design's new revision,
/// what checking it found, and the character's key.
#[derive(Serialize)]
struct PutIn {
    design: String,
    entity: String,
    revision: u64,
    check: crate::worlds::CheckReport,
}

/// Finishes a draft for a design: the character written into the design as
/// its `choices`, as a new revision, and added to the party if it is new.
/// Nothing goes to the library, and the draft goes.
pub(super) async fn finish_into_design(
    worlds: Arc<Worlds>,
    user: User,
    stored: StoredDraft,
    game: Arc<GameDefinition>,
) -> Result<Response, ApiError> {
    let Some(target) = stored.draft.design.clone() else {
        return Err(ApiError::bad_request(
            "this draft is not for a design".to_string(),
        ));
    };
    let (w, u, draft_id) = (Arc::clone(&worlds), user.clone(), stored.id.clone());
    let design_id = target.design.clone();
    let (written, key, location, from) = blocking(move || {
        let done = draft::finish(&game, &stored.draft).map_err(from_draft)?;
        let mut full: Draft = edit::made_from(&stored.draft);
        full.design = None;
        let written = draft::choices_hcl(&game, &full).map_err(from_draft)?;
        let design = owned(&w, &u, &design_id)?;
        let key = match &target.entity {
            Some(k) => k.clone(),
            None => free_key(&design.files, &scenario_id(&done.name)),
        };
        // A new one starts where the first of the party does
        let location = match target.entity {
            Some(_) => None,
            None => w
                .design_game(&design.system, &design.files)?
                .ok()
                .and_then(|g| first_place(&g)),
        };
        Ok((written, key, location, design.revision))
    })
    .await?;
    let entity_key = key.clone();
    let saved = save(
        Arc::clone(&worlds),
        user.clone(),
        target.design.clone(),
        from,
        move |files| {
            let mut changed = Vec::new();
            let mut found = false;
            for (path, text) in files.iter_mut() {
                if !charming_rpg_dsl::is_content_file(path) {
                    continue;
                }
                if let Some(t) =
                    charming_rpg_dsl::structure::set_entity_choices(text, &entity_key, &written)
                        .map_err(|e| ApiError::bad_request(format!("{path}: {e}")))?
                {
                    *text = t;
                    changed.push(path.clone());
                    found = true;
                    break;
                }
            }
            if !found {
                let mut entity = format!("entity \"{entity_key}\" {{\n");
                if let Some(l) = &location {
                    let _ = write!(entity, "  location = {l}\n\n");
                }
                entity.push_str(&written);
                entity.push_str("}\n");
                changed.extend(add_to_party(files, &entity_key, &entity)?);
            }
            Ok(changed)
        },
    )
    .await?;
    let Json(saved) = saved;
    let (w, u) = (Arc::clone(&worlds), user.clone());
    blocking(move || {
        users(&w)?.remove_draft(&u.id, &draft_id)?;
        Ok(())
    })
    .await?;
    let put = PutIn {
        design: target.design,
        entity: key,
        revision: saved.revision,
        check: saved.check,
    };
    Ok((StatusCode::CREATED, Json(put)).into_response())
}

/// A new seat's block written in the party's file, and its key added to the
/// scenario's players: the files which changed.
fn add_to_party(
    files: &mut std::collections::BTreeMap<String, String>,
    key: &str,
    entity: &str,
) -> Result<Vec<String>, ApiError> {
    let mut changed = Vec::new();
    let text = match files.get(PARTY_FILE) {
        Some(there) => format!("{}\n\n{entity}", there.trim_end()),
        None => format!("# The party, made with the character maker\n\n{entity}"),
    };
    files.insert(PARTY_FILE.to_string(), text);
    changed.push(PARTY_FILE.to_string());
    for (path, text) in files.iter_mut() {
        if !charming_rpg_dsl::is_content_file(path) {
            continue;
        }
        if let Some(t) = charming_rpg_dsl::structure::add_player(text, key)
            .map_err(|e| ApiError::bad_request(format!("{path}: {e}")))?
        {
            if t != *text {
                *text = t;
                changed.push(path.clone());
            }
            break;
        }
    }
    Ok(changed)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OpenSeat {
    /// What the seat is called, as the Party and the seat list say it.
    name: String,
    /// Its level, for a game whose character maker says which attribute is
    /// one (`level` of its `choice_process`); the type's own value if left out.
    level: Option<i64>,
}

/// A whole number a loaded expression writes out, if it does.
fn whole_of(e: &charming_rpg_dsl::expr::Expr) -> Option<i64> {
    match &e.kind {
        charming_rpg_dsl::expr::ExprKind::Number(n) => n.to_int(),
        _ => None,
    }
}

/// What an open seat may be asked for its level: the attribute the game's
/// character maker says is one, and the range the type gives it where that
/// is written out as numbers.
#[derive(Serialize)]
struct SeatLevel {
    /// The attribute, as the design writes it in the seat's block.
    attribute: String,
    /// What the game calls it.
    label: String,
    /// The value the type gives, if a number.
    default: Option<i64>,
    min: Option<i64>,
    max: Option<i64>,
}

fn seat_level(game: &GameDefinition) -> Option<SeatLevel> {
    let process = game.choice_process.as_ref()?;
    let name = process.level.as_ref()?;
    let attribute = game.attribute(&process.creates, name)?;
    Some(SeatLevel {
        attribute: name.clone(),
        label: attribute.label.clone().unwrap_or_else(|| name.clone()),
        default: game.default_of(&process.creates, name).and_then(whole_of),
        min: attribute.min.as_ref().and_then(whole_of),
        max: attribute.max.as_ref().and_then(whole_of),
    })
}

/// What an open seat answers: its key, and the design's new revision and
/// check.
#[derive(Serialize)]
struct SeatMade {
    design: String,
    entity: String,
    revision: u64,
    check: crate::worlds::CheckReport,
}

/// The line above an open seat's block, which the party knows it by.
pub(super) const OPEN_SEAT: &str = "# An open seat: a player makes this character at the table";

/// `POST /api/v1/designs/{design}/seats`: an open seat, a character for a
/// player to make at the table, as a fifth edition scenario's Novice is: a plain character of
/// the type the game's character maker makes, with a name, in the party, and
/// where the first of the party starts. Its values are the type's own.
pub(super) async fn open_seat(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(body): Sent<OpenSeat>,
) -> Result<Response, ApiError> {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request(
            "an open seat needs a name, e.g. Novice".to_string(),
        ));
    }
    let (w, u, design_id, called) = (Arc::clone(&worlds), user.clone(), id.clone(), name.clone());
    let asked = body.level;
    let (made, key, location, from, level) = blocking(move || {
        let design = owned(&w, &u, &design_id)?;
        let game = w.system_definitions(&design.system)?;
        let Some(process) = game.choice_process.as_ref() else {
            return Err(ApiError::unprocessable(format!(
                "{} has no character creation, so no one makes a character at the table",
                game.system.name
            )));
        };
        let location = w
            .design_game(&design.system, &design.files)?
            .ok()
            .and_then(|g| first_place(&g));
        let key = free_key(&design.files, &scenario_id(&called));
        let level = match (asked, seat_level(&game)) {
            (None, _) => None,
            (Some(_), None) => {
                return Err(ApiError::bad_request(format!(
                    "{} does not say which attribute is a character's level, so a seat has none to be asked",
                    game.system.name
                )));
            }
            (Some(n), Some(l)) => {
                if l.min.is_some_and(|m| n < m) || l.max.is_some_and(|m| n > m) {
                    let range = match (l.min, l.max) {
                        (Some(a), Some(b)) => format!("from {a} to {b}"),
                        (Some(a), None) => format!("{a} or more"),
                        (None, Some(b)) => format!("{b} or less"),
                        (None, None) => String::new(),
                    };
                    return Err(ApiError::bad_request(format!(
                        "{} is {range}, not {n}",
                        l.label
                    )));
                }
                Some((l.attribute, n))
            }
        };
        Ok((process.creates.clone(), key, location, design.revision, level))
    })
    .await?;
    let entity_key = key.clone();
    let saved = save(Arc::clone(&worlds), user, id.clone(), from, move |files| {
        let mut entity = format!(
            "{OPEN_SEAT}\nentity \"{entity_key}\" {{\n  type = {made}\n  name = {}\n",
            charming_rpg_dsl::structure::quoted(&name)
        );
        if let Some(l) = &location {
            let _ = writeln!(entity, "  location = {l}");
        }
        if let Some((attribute, n)) = &level {
            let _ = writeln!(entity, "  {attribute} = {n}");
        }
        entity.push_str("}\n");
        add_to_party(files, &entity_key, &entity)
    })
    .await?;
    let Json(saved) = saved;
    let put = SeatMade {
        design: id,
        entity: key,
        revision: saved.revision,
        check: saved.check,
    };
    Ok((StatusCode::CREATED, Json(put)).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StartAt {
    /// The key of the map it starts on.
    place: String,
    /// The cell, as the map's picture says it.
    x: String,
    y: String,
}

/// `PUT /api/v1/designs/{design}/characters/{entity}/start`: where a
/// character of the party starts, its `location` and `at` in the design,
/// whether it was made with the character maker or written by hand.
pub(super) async fn set_start(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key)): PathOf<(String, String)>,
    Designer(user): Designer,
    Sent(body): Sent<StartAt>,
) -> Answer<super::designs::Saved> {
    let (w, u, design_id, k, place) = (
        Arc::clone(&worlds),
        user.clone(),
        id.clone(),
        key.clone(),
        body.place.clone(),
    );
    let (from, at) = blocking(move || {
        let (_, _, loaded) = design_choices(&w, &u, &design_id)?;
        let game = loaded.ok_or_else(|| {
            ApiError::unprocessable(
                "the design has errors: put them right, and its party can be placed".to_string(),
            )
        })?;
        if !game
            .scenario
            .players
            .iter()
            .chain(std::iter::once(&game.scenario.player))
            .any(|p| *p == k)
        {
            return Err(ApiError::not_found(format!(
                "`{k}` is not one of the scenario's players"
            )));
        }
        let Some(map) = game
            .entities
            .iter()
            .find(|e| e.key == place && (e.map_block || game.is_map(&e.entity_type)))
            .and_then(|e| e.map.as_ref())
        else {
            return Err(ApiError::bad_request(format!(
                "`{place}` is not a map of the design"
            )));
        };
        let number = |text: &str| {
            charming_rpg_dsl::decimal::Decimal::parse(text.trim())
                .map_err(|_| ApiError::bad_request(format!("`{text}` is not a number")))
        };
        let point = charming_rpg_dsl::geometry::Point::new(number(&body.x)?, number(&body.y)?);
        if !map.grid.contains(point) {
            return Err(ApiError::bad_request(format!(
                "({}, {}) is not a cell of that map",
                point.x, point.y
            )));
        }
        let revision = owned(&w, &u, &design_id)?.revision;
        Ok((revision, format!("point({}, {})", point.x, point.y)))
    })
    .await?;
    save(worlds, user, id, from, move |files| {
        for (path, text) in files.iter_mut() {
            if !charming_rpg_dsl::is_content_file(path) {
                continue;
            }
            let placed = charming_rpg_dsl::structure::set_entity_value(
                text,
                &key,
                "location",
                Some(&body.place),
            )
            .map_err(|e| ApiError::bad_request(format!("{path}: {e}")))?;
            let Some(placed) = placed else {
                continue;
            };
            let at = charming_rpg_dsl::structure::set_entity_value(&placed, &key, "at", Some(&at))
                .map_err(|e| ApiError::bad_request(format!("{path}: {e}")))?;
            *text = at.unwrap_or(placed);
            return Ok(vec![path.clone()]);
        }
        Ok(Vec::new())
    })
    .await
}

/// A key no entity of the design has yet: `brannoc`, or `brannoc_2`.
pub(super) fn free_key(files: &std::collections::BTreeMap<String, String>, wanted: &str) -> String {
    let taken = |k: &str| {
        files
            .values()
            .any(|t| t.contains(&format!("entity \"{k}\"")) || t.contains(&format!("map \"{k}\"")))
    };
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..)
        .map(|n| format!("{wanted}_{n}"))
        .find(|k| !taken(k))
        .unwrap_or_else(|| wanted.to_string())
}

/// Where the first of a scenario's party starts, if it says.
fn first_place(game: &GameDefinition) -> Option<String> {
    let first = game
        .scenario
        .players
        .first()
        .unwrap_or(&game.scenario.player);
    game.entities
        .iter()
        .find(|e| e.key == *first)
        .and_then(|e| e.location.clone())
}

/// Whether the design's text marks `key` an open seat, by the line above it.
fn marked_open(files: &std::collections::BTreeMap<String, String>, key: &str) -> bool {
    let head = format!("entity \"{key}\"");
    files.values().any(|text| {
        let mut lines = text.lines();
        let mut before = "";
        lines.any(|line| {
            let found = line.starts_with(&head) && before.trim() == OPEN_SEAT;
            before = line;
            found
        })
    })
}

/// What the game's sheet says a character written by hand is, in a line,
/// as the party's line says it: worked out in a world of the design, which
/// is never kept. `None` if the sheet says nothing.
fn written_summary(
    g: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    key: &str,
) -> Option<String> {
    use charming_rpg_dsl::model::PlaceName;
    use charming_rpg_engine::sheet::Place;
    let id = g
        .world()
        .entities
        .iter()
        .find(|e| e.key.as_deref() == Some(key))?
        .id;
    g.form_of(
        id,
        Place::at(PlaceName::Party),
        charming_rpg_engine::Viewer::gm(None),
    )
    .ok()?
    .summary
    .filter(|s| !s.is_empty())
}

/// One of the design's party, as the workshop lists it.
#[derive(Serialize)]
struct Member {
    entity: String,
    name: String,
    /// What its sheet says it is, in a line, if the game's sheet says.
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    /// Made with the character maker: written as its `choices`.
    made: bool,
    /// An open seat: a character for a player to make at the table (see
    /// `open_seat`), not yet made.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    open: bool,
    /// A draft of it being made, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    draft: Option<String>,
    /// What the GM gave it beside its choices, if it has them.
    #[serde(skip_serializing_if = "Option::is_none")]
    given: Option<super::given::Given>,
    /// Where it starts, if the scenario says: the map's key and the cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    starts: Option<Starts>,
}

/// Where a character starts: a map by its key, and a cell of it.
#[derive(Serialize)]
struct Starts {
    place: String,
    x: String,
    y: String,
}

/// A map of the design a character may start on, with its picture.
#[derive(Serialize)]
struct StartPlace {
    key: String,
    name: String,
    map: Option<serde_json::Value>,
}

#[derive(Serialize)]
pub(super) struct Party {
    /// Whether the design loads: if not, its party cannot be read.
    loads: bool,
    /// Whether its game makes characters with a choice process.
    makes: bool,
    /// What an open seat is asked for its level, where the game's character
    /// maker says which attribute is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    level: Option<SeatLevel>,
    party: Vec<Member>,
    /// The design's maps, each with its picture, for choosing where the party
    /// starts.
    places: Vec<StartPlace>,
    /// New characters being made for it, not yet put in.
    drafts: Vec<serde_json::Value>,
    /// What may be given to its characters beside their choices, by
    /// their entity type.
    gives: std::collections::BTreeMap<String, super::given::Gives>,
}

/// The design's party: each of its scenario's players, in order, by name,
/// with what it is in a line and whether it was made with the character
/// maker; and the drafts being made for it.
pub(super) async fn party(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<Party> {
    blocking(move || {
        let (system, files, loaded) = design_choices(&worlds, &user, &id)?;
        let game = worlds.system_definitions(&system)?;
        let ours: Vec<StoredDraft> = users(&worlds)?
            .drafts(&user.id)?
            .into_iter()
            .filter(|d| d.draft.design.as_ref().is_some_and(|f| f.design == id))
            .collect();
        let draft_of = |key: &str| {
            ours.iter()
                .find(|d| d.draft.design.as_ref().and_then(|f| f.entity.as_deref()) == Some(key))
                .map(|d| d.id.clone())
        };
        let mut party = Vec::new();
        let mut gives = std::collections::BTreeMap::new();
        // A world of the design, made once, for the first character written
        // by hand, and `None` inside if it will not start
        let mut world = None;
        if let Some(loaded) = &loaded {
            let keys: Vec<String> = if loaded.scenario.players.is_empty() {
                vec![loaded.scenario.player.clone()]
            } else {
                loaded.scenario.players.clone()
            };
            for key in keys.iter().filter(|k| !k.is_empty()) {
                let Some(e) = loaded.entities.iter().find(|e| e.key == *key) else {
                    continue;
                };
                let finished = e
                    .choices
                    .as_ref()
                    .and_then(|c| draft::from_choices(&game, c).ok())
                    .and_then(|d| draft::finish_unchecked(&game, &d).ok());
                let written = e.display_name.as_ref().and_then(|n| match &n.kind {
                    charming_rpg_dsl::expr::ExprKind::String(s) => Some(s.clone()),
                    _ => None,
                });
                let name = written
                    .or_else(|| finished.as_ref().map(|f| f.name.clone()))
                    .unwrap_or_else(|| key.clone());
                let summary = match &finished {
                    Some(f) => draft::finished_summary(&game, f).ok().flatten(),
                    // Written by hand: read from the world it is in, as a
                    // seat's line is, from its values as the sheet reads them
                    None => world
                        .get_or_insert_with(|| worlds.in_memory(loaded.clone()).ok())
                        .as_ref()
                        .and_then(|g| written_summary(g, key)),
                };
                let given = e.choices.as_ref().map(|_| {
                    gives
                        .entry(e.entity_type.clone())
                        .or_insert_with(|| super::given::gives(loaded, &e.entity_type));
                    super::given::given(loaded, e, finished.as_ref().map(|f| &f.attributes))
                });
                party.push(Member {
                    entity: key.clone(),
                    name,
                    summary,
                    made: e.choices.is_some(),
                    open: e.choices.is_none() && marked_open(&files, key),
                    draft: draft_of(key),
                    given,
                    starts: match (&e.location, &e.at) {
                        (Some(place), Some(at)) => Some(Starts {
                            place: place.clone(),
                            x: at.x.to_string(),
                            y: at.y.to_string(),
                        }),
                        _ => None,
                    },
                });
            }
        }
        // The maps a character may start on, drawn as the encounter builder
        // draws them
        let places = match &loaded {
            Some(loaded) => {
                let g = world
                    .get_or_insert_with(|| worlds.in_memory(loaded.clone()).ok())
                    .as_ref();
                loaded
                    .entities
                    .iter()
                    .filter(|e| e.map_block || loaded.is_map(&e.entity_type))
                    .filter_map(|e| {
                        let g = g?;
                        let id = g
                            .world()
                            .entities
                            .iter()
                            .find(|x| x.key.as_deref() == Some(e.key.as_str()))?
                            .id;
                        Some(StartPlace {
                            key: e.key.clone(),
                            name: g.name(id),
                            map: serde_json::to_value(
                                g.map_for(id, charming_rpg_engine::Viewer::gm(None))
                                    .ok()
                                    .flatten(),
                            )
                            .ok(),
                        })
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let drafts = ours
            .iter()
            .filter(|d| d.draft.design.as_ref().is_some_and(|f| f.entity.is_none()))
            .map(|d| {
                let name = match d.draft.choices.get("name") {
                    Some(draft::Choice::Text(t)) if !t.is_empty() => t.clone(),
                    _ => "Unnamed".to_string(),
                };
                // How far it got: the furthest step reached, and where
                // that is among the steps, as the character maker counts
                let view = draft::view(&game, &d.draft).ok();
                let at = view.as_ref().and_then(|v| {
                    v.steps
                        .iter()
                        .rposition(|s| s.reached)
                        .map(|i| (v.steps[i].label.clone(), i + 1, v.steps.len()))
                });
                match at {
                    Some((label, step, steps)) => json!({
                        "id": d.id,
                        "name": name,
                        "at": label,
                        "step": step,
                        "steps": steps,
                    }),
                    None => json!({"id": d.id, "name": name}),
                }
            })
            .collect();
        Ok(Json(Party {
            loads: loaded.is_some(),
            makes: game.choice_process.is_some(),
            level: seat_level(&game),
            party,
            places,
            drafts,
            gives,
        }))
    })
    .await
}
