//! What a world has recorded: its Timeline, entities and event stream.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::Arc;

use super::Json;
use super::blocking;
use super::extract::{Gm, PathOf, Player, Queried, WorldRole};
use super::play::seen_entity;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use charming_rpg_engine::explain::{Explanation, History, NotExplained};
use futures_util::StreamExt;
use futures_util::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::broadcast::{self, error::RecvError};

use charming_rpg_dsl::wire::Tagged;
use charming_rpg_engine::timeline::{Entry, EntryKind};
use charming_rpg_engine::world::{Entity, EntityId, Value};
use charming_rpg_engine::{Game, StatusChoice, StatusRow, UseRow, Viewer};
use charming_rpg_storage::{Role, SqliteStorage};

use super::play::AfterQuery;
use super::{
    Answer, ApiError, TIMELINE_PAGE, TIMELINE_PAGE_LIMIT, as_seat, authorise, bearer, on_world,
    role_of, seat_key_of, seat_of, seated, viewer_of,
};
use crate::notices::{Notice, caught_up_since};
use crate::worlds::Worlds;

/// The fields of Timeline entries which hold the random generator's 64-bit
/// state, by the entry's kind, and so are often larger than JavaScript can
/// hold exactly: they are text.
pub const TEXT_NUMBERS: [(&str, &str); 5] = [
    ("seed", "seed"),
    ("roll", "rng_before"),
    ("roll", "rng_after"),
    ("shuffled", "rng_before"),
    ("shuffled", "rng_after"),
];

/// A Timeline entry as the API sends it (see The Timeline in docs/API.md):
/// its kind tagged by `kind`, with its fields beside it, and the entry's own
/// beside those, `{"id": 4, "tick": 2, ..., "kind": "roll", "rng_before":
/// "...", ...}`, every enum in it tagged by `kind` too, and its values and
/// inputs in the API's form. What is stored is not changed.
pub fn entry_json(entry: &Entry) -> Result<serde_json::Value, ApiError> {
    let failed = |e: &dyn std::fmt::Display| {
        ApiError::failed(format!(
            "Timeline entry {} could not be written: {e}",
            entry.id
        ))
    };
    let mut value = serde_json::to_value(Tagged(&entry.kind)).map_err(|e| failed(&e))?;
    let serde_json::Value::Object(fields) = &mut value else {
        return Err(failed(&"its kind is not an object"));
    };
    let kind = fields
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    for (of, field) in TEXT_NUMBERS {
        if of == kind
            && let Some(n) = fields.get_mut(field)
            && n.is_number()
        {
            *n = serde_json::Value::String(n.to_string());
        }
    }
    let mut own = vec![
        ("id", json!(entry.id)),
        ("tick", json!(entry.tick)),
        ("pass", json!(entry.pass)),
        ("sequence", json!(entry.sequence)),
        ("time", json!(entry.time)),
        ("actor", json!(entry.actor)),
    ];
    if let Some(cause) = entry.cause {
        own.push(("cause", json!(cause)));
    }
    if let Some(target) = entry.target {
        own.push(("target", json!(target)));
    }
    // A roll which threw dice, whose chances the GM can see (see The dice
    // pool builder in MVP44.md).
    if let EntryKind::Roll { record, .. } = &entry.kind
        && charming_rpg_engine::chances::pool_of(record).is_some()
    {
        own.push(("chances", json!(true)));
    }
    for (name, field) in own {
        if fields.insert(name.to_string(), field).is_some() {
            return Err(failed(&format!(
                "its kind, `{kind}`, has a field `{name}`, which is the entry's own"
            )));
        }
    }
    Ok(value)
}

pub(super) async fn timeline(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<AfterQuery>,
) -> Answer<serde_json::Value> {
    // A member, before what they ask is read; what they ask says whether
    // they must be the GM.
    if let Some(about) = query.about.clone() {
        // The latest lines, as many as asked for, to the most a page holds
        let limit =
            Some(super::play::log_limit(query.limit)?.unwrap_or(super::play::LOG_PAGE) as u64);
        return as_seat(worlds, world, &headers, role, move |g, seat| {
            let viewer = viewer_of(seat, role);
            let id = super::play::seen_entity(g, &about, viewer)
                .ok_or_else(|| ApiError::not_found(format!("there is no `{about}` you can see")))?;
            Ok(Json(
                json!({ "about": id, "lines": g.journal(id, viewer, limit) }),
            ))
        })
        .await;
    }
    authorise(&worlds, &world, &headers, Role::Gm).await?;
    let limit = query.limit.unwrap_or(TIMELINE_PAGE);
    if limit == 0 || limit > TIMELINE_PAGE_LIMIT {
        return Err(ApiError::bad_request(format!(
            "the limit must be from 1 to {TIMELINE_PAGE_LIMIT}"
        )));
    }
    on_world(worlds, world, move |g| {
        // Read a page at a time, from the file for those the world does
        // not hold
        let (page, more) = g.timeline_page(query.after, limit)?;
        // Where the next page starts, if there is more.
        let next = more.then(|| page.last().map(|e| e.id)).flatten();
        let entries = page
            .iter()
            .map(|e| {
                let mut entry = entry_json(e)?;
                entry["text"] = json!(g.entry_text(e, false));
                // As the table says it; one which changes nothing the table
                // would name has no `words` and is `quiet`, which the page
                // folds, and shows on asking
                match g.entry_words(e) {
                    Some(words) => entry["words"] = json!(words),
                    None => entry["quiet"] = json!(true),
                }
                // For the GM alone, as no player is told of it, whether or
                // not its kind says it is secret.
                if g.secret_entry(e.id) {
                    entry["secret"] = json!(true);
                }
                Ok(entry)
            })
            .collect::<Result<Vec<serde_json::Value>, ApiError>>()?;
        Ok(Json(super::no_nulls(
            json!({ "entries": entries, "next": next }),
        )))
    })
    .await
}

/// How many entities one page of the list of everything holds, and how many
/// it holds if no limit is asked for: more than any world made by hand has.
pub(super) const ENTITIES_PAGE: usize = 5000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EntitiesQuery {
    /// The entity the last page ended with: this one starts after it.
    #[serde(default)]
    pub(super) after: u64,
    pub(super) limit: Option<usize>,
}

/// An entity in the list of everything, for the GM.
#[derive(Serialize)]
pub(super) struct EntityRow {
    pub(super) id: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) key: Option<String>,
    pub(super) entity_type: String,
    pub(super) name: String,
    /// Which of its name it is, from 1, where more than one thing of its
    /// name is in the same place, in order of id: "Goblin warrior" with
    /// `number` 2 is the second. The name is left as the world keeps it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) number: Option<u32>,
    /// Where it is, in words, e.g. "Uugh's hand".
    pub(super) whereabouts: String,
    /// What it is in or on: a map, a place, or what holds it, so a client
    /// can show the scene by place (see The GM's table on the page in docs/page/gm-screen.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) parent: Option<EntityId>,
    /// A character someone can play.
    pub(super) seat: bool,
    /// What the party holds together, as its treasure: its type says
    /// `party_store` (see Entity types and attributes in docs/dsl/entity-types.md).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) party_store: bool,
    /// The character it goes with, if it is a companion: its type says
    /// `companion`, and something commands it (see Companions in
    /// docs/engine/characters.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) companion_of: Option<EntityId>,
    /// The slot or container of what holds it, if it is in one, so a client
    /// can group what something holds (see The GM's table on the page in
    /// docs/page/gm-screen.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) holder: Option<InHolder>,
    /// The label of its ability kind, e.g. "Features", if it is an ability,
    /// as the sheet lists it under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ability: Option<String>,
}

/// A slot or container something is in: its name, in words, and its place
/// among its holder's, as the game declares them, its parents' first, those
/// which hold what it was made by after the rest.
#[derive(Serialize)]
pub(super) struct InHolder {
    pub(super) name: String,
    pub(super) label: String,
    pub(super) order: usize,
    /// How full it is, if it is a container with a `capacity`: what it
    /// holds, by size, and what it may (see Sizes in docs/dsl/containers.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) used: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) capacity: Option<u64>,
    /// What this thing takes of it, where it counts by `size`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) size: Option<u64>,
    /// The labels of the other slots it fills as well (see Filling several
    /// slots in docs/dsl/containers.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) also: Vec<String>,
}

/// The number of each thing which shares its name and its place with
/// another, from 1, in order of id, so a client tells them apart without
/// numbering them itself (see Names told apart in docs/engine/worlds.md). Counted over
/// everything, whatever page of the list is asked for.
fn numbers_of(g: &Game<SqliteStorage>) -> BTreeMap<EntityId, u32> {
    let mut groups: BTreeMap<(Option<EntityId>, String), Vec<EntityId>> = BTreeMap::new();
    for e in g.world().things() {
        let place = e.location.as_ref().map(|l| l.parent());
        groups.entry((place, g.name(e.id))).or_default().push(e.id);
    }
    let mut numbers = BTreeMap::new();
    for ids in groups.values().filter(|ids| ids.len() > 1) {
        for (n, id) in (1..).zip(ids) {
            numbers.insert(*id, n);
        }
    }
    numbers
}

/// The holder `e` is in, if it is in a slot or container.
fn in_holder(g: &Game<SqliteStorage>, e: &Entity) -> Option<InHolder> {
    let location = e.location.as_ref()?;
    let name = location.holder()?;
    let game = g.definition();
    let order = g
        .world()
        .entity(location.parent())
        .and_then(|parent| super::given::holder_order(game, &parent.entity_type, name))
        .unwrap_or(usize::MAX);
    let label = g.world().entity(location.parent()).map_or_else(
        || super::given::holder_words(name),
        |parent| game.holder_label(&parent.entity_type, name),
    );
    let full = g.fullness(location.parent(), name);
    Some(InHolder {
        name: name.to_string(),
        label,
        order,
        used: full.map(|f| f.used),
        capacity: full.map(|f| f.capacity),
        size: g.size_held(e.id),
        also: g.also_filled(e.id),
    })
}

/// Everything in the world, and what can be made, for the GM's screen (see
/// The GM's screen in docs/page/gm-screen.md).
pub(super) async fn entities(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Queried(query): Queried<EntitiesQuery>,
) -> Answer<serde_json::Value> {
    let limit = query.limit.unwrap_or(ENTITIES_PAGE);
    if limit == 0 || limit > ENTITIES_PAGE {
        return Err(ApiError::bad_request(format!(
            "the limit must be from 1 to {ENTITIES_PAGE}"
        )));
    }
    on_world(worlds, world, move |g| {
        let seats = g.all_seats();
        let numbers = numbers_of(g);
        // One more than a page, to know whether there is a next
        let mut rows: Vec<EntityRow> = g
            .world()
            .things()
            .filter(|e| e.id.0 > query.after)
            .take(limit + 1)
            .map(|e| EntityRow {
                id: e.id,
                key: e.key.clone(),
                entity_type: e.entity_type.clone(),
                name: g.name(e.id),
                number: numbers.get(&e.id).copied(),
                whereabouts: g.whereabouts(e.id),
                parent: e.location.as_ref().map(|l| l.parent()),
                seat: seats.contains(&e.id),
                party_store: g.definition().is_party_store(&e.entity_type),
                companion_of: g.companion_of(e.id),
                holder: in_holder(g, e),
                ability: g.ability_kind_label(e.id),
            })
            .collect();
        // Where the next page starts, if there is more
        let next = (rows.len() > limit)
            .then(|| rows.get(limit - 1).map(|r| r.id))
            .flatten();
        rows.truncate(limit);
        let game = g.definition();
        let types: Vec<&str> = game
            .entity_types
            .iter()
            .filter(|t| !t.is_abstract && !t.status)
            .map(|t| t.name.as_str())
            .collect();
        let definitions: Vec<&str> = game.definitions.iter().map(|d| d.name.as_str()).collect();
        // The kinds a new place with a map may be, and whether the game's
        // creatures see, for Add a map... (see Adding a place in docs/page/gm-screen.md),
        // as the design's guide gives them
        let place_types: Vec<&str> = game
            .entity_types
            .iter()
            .filter(|t| !t.is_abstract && game.is_map(&t.name))
            .map(|t| t.name.as_str())
            .collect();
        let sees = game
            .system
            .space
            .as_ref()
            .is_some_and(|s| !s.senses.is_empty());
        let units = game
            .system
            .space
            .as_ref()
            .map_or("units", |s| s.units.as_str());
        let mut answer = json!({
            "entities": rows,
            "types": types,
            "definitions": definitions,
            "turns": game.system.turns.is_some(),
            "type_words": super::given::type_words(
                game,
                types.iter().copied(),
            ),
            "place_types": place_types,
            "sees": sees,
            "units": units,
        });
        if let (Some(next), Some(fields)) = (next, answer.as_object_mut()) {
            fields.insert("next".into(), json!(next));
        }
        Ok(Json(answer))
    })
    .await
}

/// A definition drawn by its type's `card` form, for the GM's pickers of
/// definitions (see An option drawn by its game's card in ENGINE.md):
/// `{"card": ...}`, or `{}` where its type has none.
pub(super) async fn definition_card(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, definition),
        ..
    }: WorldRole<Gm, (String, String)>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, move |g| {
        let card = charming_rpg_engine::draft::option_card(g.definition(), &definition)
            .map_err(|e| ApiError::not_found(e.to_string()))?;
        Ok(Json(match card {
            Some(card) => json!({ "card": charming_rpg_dsl::wire::Wire(&card) }),
            None => json!({}),
        }))
    })
    .await
}

/// What the GM can make, and where things can go, for Add to the world and
/// Move (see The GM's screen in docs/page/gm-screen.md): every definition by its name and
/// type; each concrete type's slots and containers, its parents' first; and
/// every type with those it extends, so a client offers only a slot or
/// container which can take a thing. It changes only with the content, so
/// is apart from `entities`, which is read far more often.
pub(super) async fn catalogue(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, |g| {
        let game = g.definition();
        let definitions: Vec<serde_json::Value> = g
            .definitions_named()
            .into_iter()
            .map(|(name, label)| {
                let ty = game.definition(&name).map(|d| d.entity_type.as_str());
                json!({ "name": name, "label": label, "type": ty })
            })
            .collect();
        let mut holders = serde_json::Map::new();
        let mut types = serde_json::Map::new();
        for t in &game.entity_types {
            let chain = game.type_chain(&t.name);
            let names: Vec<&str> = chain.iter().map(|c| c.name.as_str()).collect();
            types.insert(t.name.clone(), json!(names));
            if t.is_abstract || t.status {
                continue;
            }
            let has: Vec<serde_json::Value> = super::given::holders_of(game, &t.name)
                .into_iter()
                .map(|h| {
                    let slot = chain
                        .iter()
                        .any(|c| c.slots.iter().any(|s| s.name == h.name));
                    json!({
                        "name": h.name,
                        "label": super::given::holder_label(h),
                        "holds": h.holds,
                        "slot": slot,
                    })
                })
                .collect();
            if !has.is_empty() {
                holders.insert(t.name.clone(), json!(has));
            }
        }
        Ok(Json(json!({
            "definitions": definitions,
            "holders": holders,
            "types": types,
            "barriers": barrier_kinds(g),
        })))
    })
    .await
}

/// What the GM can make along a line with the map's Doors tool (see Doors
/// are entities in docs/engine/maps.md): each kind of thing whose type has a
/// `barrier`, and each definition of one, which can be made with nothing
/// given, as every stored attribute has a value from its type or its
/// definition. Where the game's recipes make an entity along a line they
/// ask for, as a fifth edition game's A door does, those kinds alone, as they are what the
/// game puts along a wall, and not what its rules make, such as a spell's
/// wall. A definition by its label, a type by its name in words.
pub(super) fn barrier_kinds(g: &Game<SqliteStorage>) -> Vec<serde_json::Value> {
    let game = g.definition();
    let by_recipe = recipes_along_lines(game);
    let makeable = |ty: &str, def: Option<&charming_rpg_dsl::model::DefinitionDef>| {
        game.entity_type(ty)
            .is_some_and(|t| !t.is_abstract && !t.status)
            && game.barrier_of(ty).is_some()
            && game.attributes_of(ty).iter().all(|a| {
                game.default_of(ty, &a.name).is_some()
                    || def.is_some_and(|d| d.values.iter().any(|(n, _)| *n == a.name))
            })
    };
    let wanted = |kind: (&str, &str)| {
        by_recipe.is_empty()
            || by_recipe
                .iter()
                .any(|(k, n)| (k.as_str(), n.as_str()) == kind)
    };
    let mut out: Vec<serde_json::Value> = game
        .entity_types
        .iter()
        .filter(|t| makeable(&t.name, None) && wanted(("type", &t.name)))
        .map(|t| {
            json!({
                "type": t.name,
                "label": super::given::holder_words(&t.name),
                "asks": barrier_asks(game, &t.name, None),
            })
        })
        .collect();
    for (name, label) in g.definitions_named() {
        let Some(d) = game.definition(&name) else {
            continue;
        };
        if makeable(&d.entity_type, Some(d)) && wanted(("definition", &name)) {
            out.push(json!({
                "definition": name,
                "label": label,
                "type": d.entity_type,
                "asks": barrier_asks(game, &d.entity_type, Some(d)),
            }));
        }
    }
    out
}

/// What the Doors tool asks of one it makes, beside its name: each of the
/// type's attributes a GM sets (`settable_attributes`) of true or false, a
/// number, text or one of a list, by its label, with what it is if not
/// changed, its definition's or its type's, where that is written as a
/// value. One holding an entity, or a list of them, such as a door's keys,
/// is `entity` or `entities`, with `of`, the type of what it holds, for the
/// page to choose from the world's own, with no default.
fn barrier_asks(
    game: &charming_rpg_dsl::model::GameDefinition,
    ty: &str,
    def: Option<&charming_rpg_dsl::model::DefinitionDef>,
) -> Vec<serde_json::Value> {
    use charming_rpg_dsl::expr::ExprKind;
    use charming_rpg_dsl::model::AttrType;
    game.settable_attributes(ty)
        .into_iter()
        .filter_map(|a| {
            let mut of = None;
            let kind = match &a.ty {
                AttrType::Bool => "bool",
                AttrType::Number => "number",
                AttrType::String => "string",
                AttrType::Enum(_) => "enum",
                AttrType::Entity(t) => {
                    of = Some(t);
                    "entity"
                }
                AttrType::List(inner) | AttrType::Set(inner) => match &**inner {
                    AttrType::Entity(t) => {
                        of = Some(t);
                        "entities"
                    }
                    _ => return None,
                },
                _ => return None,
            };
            let given = def
                .and_then(|d| d.values.iter().find(|(n, _)| *n == a.name).map(|(_, v)| v))
                .or(game.default_of(ty, &a.name));
            let default = match given.map(|e| &e.kind) {
                Some(ExprKind::Bool(b)) => json!(b),
                Some(ExprKind::Number(n)) => json!(n.to_string()),
                Some(ExprKind::String(t)) => json!(t),
                _ => serde_json::Value::Null,
            };
            let mut ask = json!({
                "name": a.name,
                "label": a.label,
                "kind": kind,
            });
            if !default.is_null() {
                ask["default"] = default;
            }
            if let AttrType::Enum(values) = &a.ty {
                ask["values"] = json!(values);
            }
            if let Some(of) = of {
                ask["of"] = json!(of);
            }
            Some(ask)
        })
        .collect()
}

/// The type or definition of each entity a recipe makes `at` a line it
/// asks for, as `("type", "door")`, read from its `make` as written.
fn recipes_along_lines(game: &charming_rpg_dsl::model::GameDefinition) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for recipe in &game.recipes {
        let lines: Vec<String> = recipe
            .asks
            .iter()
            .filter(|a| a.kind == charming_rpg_dsl::model::AskKind::Line)
            .map(|a| format!("ask.{}", a.name))
            .collect();
        for make in recipe.makes.iter().filter(|m| m.kind == "entity") {
            let (mut what, mut along) = (None, false);
            for line in make.text.lines() {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let (key, value) = (key.trim(), value.trim());
                match key {
                    "type" | "definition" if what.is_none() => {
                        what = Some((key.to_string(), value.to_string()));
                    }
                    "at" => along |= lines.iter().any(|l| l == value),
                    _ => {}
                }
            }
            if let (Some(what), true) = (what, along)
                && !out.contains(&what)
            {
                out.push(what);
            }
        }
    }
    out
}

/// What an entity is in, and the slot or container of it.
#[derive(Serialize)]
pub(super) struct WhereItIs {
    pub(super) parent: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) holder: Option<String>,
}

/// One entity's state, for the GM (see The GM's commands in docs/API.md).
#[derive(Serialize)]
pub(super) struct EntityState {
    pub(super) id: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) key: Option<String>,
    pub(super) entity_type: String,
    /// The definition it was made from, where it was made from one, e.g.
    /// `iron_sword`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) definition: Option<String>,
    pub(super) name: String,
    /// What it is, in its own text, where it has any: an item's, to read
    /// beside what it gives.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) location: Option<WhereItIs>,
    /// Stored attributes, in the form they are stored in, e.g.
    /// `{"Number": "40.1"}`.
    pub(super) attributes: BTreeMap<String, Value>,
    /// The kind of value each of `attributes` is declared to hold, e.g.
    /// `"number"`, so the GM is offered only a value which fits (see
    /// `AttrType::kind`).
    pub(super) kinds: BTreeMap<String, &'static str>,
    /// The label of each of `attributes` the game labels, e.g. `"Force DC"`
    /// for `FORCE_DC`, so a client names it as the game does.
    pub(super) labels: BTreeMap<String, String>,
    /// The instances of statuses on it, in the order they started.
    /// `attributes` are what is beneath them.
    pub(super) effects: Vec<StatusState>,
    /// The uses it keeps up.
    pub(super) sustaining: Vec<UseRow>,
    /// The statuses the game has for it, which the GM can start.
    pub(super) can_have: Vec<StatusChoice>,
    /// What it gives, if its definition has `grant` blocks (see What a
    /// definition gives in docs/dsl/abilities.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) gives: Vec<charming_rpg_engine::GrantView>,
}

/// An instance of a status on an entity, for the GM.
#[derive(Serialize)]
pub(super) struct StatusState {
    #[serde(flatten)]
    pub(super) row: StatusRow,
    /// What it holds for itself.
    pub(super) stored: BTreeMap<String, Value>,
    /// The item which gives it, where a definition's `grant` does, which
    /// the GM ends it by (see What a definition gives in docs/dsl/abilities.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) given_by: Option<String>,
}

pub(super) async fn entity(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, entity),
        ..
    }: WorldRole<Gm, (String, String)>,
) -> Answer<EntityState> {
    on_world(worlds, world.clone(), move |g| {
        let id = match entity.parse::<u64>() {
            Ok(n) => Some(EntityId(n)),
            Err(_) => g.by_key(&entity),
        };
        let Some(e) = id.and_then(|id| g.world().entity(id)) else {
            return Err(ApiError::not_found(format!(
                "there is no entity `{entity}` in world `{world}`; give its id or its key, e.g. `uugh`"
            )));
        };
        Ok(Json(EntityState {
            id: e.id,
            key: e.key.clone(),
            entity_type: e.entity_type.clone(),
            definition: e.definition.clone(),
            name: g.name(e.id),
            description: g.description(e.id),
            location: e.location.as_ref().map(|l| WhereItIs {
                parent: l.parent(),
                holder: l.holder().map(String::from),
            }),
            attributes: e.stored.clone(),
            kinds: e
                .stored
                .keys()
                .filter_map(|name| {
                    let declared = g.definition().attribute(&e.entity_type, name)?;
                    Some((name.clone(), declared.ty.kind()))
                })
                .collect(),
            labels: e
                .stored
                .keys()
                .filter_map(|name| {
                    let label = g.definition().attribute(&e.entity_type, name)?.label.clone()?;
                    Some((name.clone(), label))
                })
                .collect(),
            effects: g
                .status_rows(e.id, Viewer::everything())
                .into_iter()
                .map(|row| StatusState {
                    given_by: g
                        .world()
                        .grant_given
                        .iter()
                        .find(|x| x.instance == Some(row.instance))
                        .map(|x| g.name(x.item)),
                    stored: g
                        .world()
                        .entity(row.instance)
                        .map(|l| l.stored.clone())
                        .unwrap_or_default(),
                    row,
                })
                .collect(),
            sustaining: g.use_rows(e.id, Viewer::everything()),
            can_have: g.statuses_for(e.id),
            gives: g.grants_of(e.id, Viewer::everything()),
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EventsQuery {
    pub(super) after: Option<u64>,
}

/// What a subscriber's stream of notices needs between events.
pub(super) struct Feed {
    pub(super) worlds: Arc<Worlds>,
    pub(super) world: String,
    /// What the subscriber connected with, checked again for each notice.
    pub(super) token: String,
    /// The role they had when last asked, kept when the server cannot say.
    pub(super) role: Role,
    pub(super) receiver: broadcast::Receiver<Notice>,
    /// The last entry the client has been told of.
    pub(super) last_seen: u64,
    /// A notice to send before waiting for the next.
    pub(super) pending: Option<Notice>,
    /// What the subscriber connected with, for who they are each time.
    pub(super) headers: HeaderMap,
    /// Its place among the user's open streams, given back as it ends.
    pub(super) _place: Option<crate::quotas::StreamPlace>,
    /// That the user is here, taken back as it ends.
    pub(super) _here: Option<Here>,
    /// That a world token's holder is here, as the seat they play, taken
    /// back as it ends.
    pub(super) _token: Option<TokenHere>,
}

/// A world token's holder with a stream open as the seat they play, which
/// keeps it theirs while it is (see A player's world token in SERVER.md).
pub(super) struct TokenHere {
    worlds: Arc<Worlds>,
    world: String,
    seat: String,
    holder: String,
}

impl Drop for TokenHere {
    fn drop(&mut self) {
        self.worlds
            .presence
            .token_stream(&self.world, &self.seat, &self.holder, false);
    }
}

/// How long a user's last stream may stay closed before the GMs are told they
/// went: a page reconnecting is not leaving.
const LEAVE_GRACE: std::time::Duration = std::time::Duration::from_secs(3);

/// A signed-in user's presence in a world while one of their streams is open
/// (see Who is online in docs/server/roles.md). The GMs are told, once, as the first
/// opens and as the last has been closed a moment.
pub(super) struct Here {
    worlds: Arc<Worlds>,
    world: String,
    user: String,
    told: bool,
}

impl Here {
    /// A GM is here too, and is read in the lists, but is not told, as GMs
    /// have little to learn from each other's windows.
    fn arrive(worlds: &Arc<Worlds>, world: &str, user: &str, told: bool) -> Here {
        if worlds.presence.arrive(world, user) && told {
            tell_presence(
                Arc::clone(worlds),
                world.to_string(),
                std::time::Duration::ZERO,
                user.to_string(),
                true,
            );
        }
        Here {
            worlds: Arc::clone(worlds),
            world: world.to_string(),
            user: user.to_string(),
            told,
        }
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        if self.worlds.presence.leave(&self.world, &self.user) && self.told {
            tell_presence(
                Arc::clone(&self.worlds),
                self.world.clone(),
                LEAVE_GRACE,
                self.user.clone(),
                false,
            );
        }
    }
}

/// Tells the world's GMs that who is online changed, after `wait`, unless the
/// user's state is no longer what it was (`online`) by then.
fn tell_presence(
    worlds: Arc<Worlds>,
    world: String,
    wait: std::time::Duration,
    user: String,
    online: bool,
) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    runtime.spawn(async move {
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        if worlds.presence.seen(&world, &user).online != online {
            return;
        }
        let told = Arc::clone(&worlds);
        if let Ok(notice) = on_world(Arc::clone(&worlds), world.clone(), |g| {
            Ok(crate::notices::presence_notice(g))
        })
        .await
        {
            told.tell(&world, notice);
        }
    });
}

pub(super) fn notice_event(notice: &Notice) -> Event {
    Event::default()
        .id(notice.last_entry.to_string())
        .event("change")
        .json_data(notice)
        .unwrap_or_else(|e| Event::default().comment(format!("a notice could not be sent: {e}")))
}

/// A notice as this subscriber may read it. It costs a call to the world only
/// if something moved, or a map changed.
///
/// The world may not answer in time, as when a burst of changes has many
/// readers waiting on it. The stream is not ended for that, as the client
/// would show "offline" and listen again: it is sent the notice as one of
/// what it missed (`Notice::unreadable`), which it reads everything again
/// for. The second of the answer says it was.
async fn readable(feed: &Feed, notice: Notice, role: Role) -> (Notice, bool) {
    let notice = if role == Role::Gm {
        notice
    } else {
        notice.for_players()
    };
    let private = !notice.moved.is_empty()
        || !notice.edited.is_empty()
        || notice.ping.is_some()
        || notice.drawn.is_some();
    if !private {
        return (notice, false);
    }
    let seat = seat_of(&feed.worlds, &feed.world, &feed.headers, role).await;
    let viewer = viewer_of(seat.unwrap_or(None), role);
    let worlds = Arc::clone(&feed.worlds);
    let for_them = notice.clone();
    match on_world(worlds, feed.world.clone(), move |g| {
        Ok(for_them.for_viewer(g, viewer))
    })
    .await
    {
        Ok(read) => (read, false),
        Err(_) => (notice.unreadable(), true),
    }
}

/// Notices of changes to a world, as Server Sent Events (see Updates in docs/API.md). The first notice says where the world is now.
/// A client which reconnects gives the id of the last event it had, as
/// `Last-Event-ID` (browsers send it themselves) or `?after=`, and is first
/// sent one notice of what it missed, or nothing if it missed nothing. The
/// stream ends before a notice its token no longer gives it: a session which
/// has run out, or tokens replaced. A client then connects again, and either
/// refreshes or is told why not. It ends too as the server stops.
pub(super) async fn events(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<EventsQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let after = match headers.get("last-event-id") {
        Some(id) => Some(
            id.to_str()
                .ok()
                .and_then(|id| id.trim().parse::<u64>().ok())
                .ok_or_else(|| {
                    ApiError::bad_request(
                        "`Last-Event-ID` must be the id of an event from this world: a whole number",
                    )
                })?,
        ),
        None => query.after,
    };
    // A user's streams are counted, so one cannot hold all the server's
    let user = bearer(&headers).and_then(|t| worlds.session(t));
    let place = user
        .as_ref()
        .map(|user| {
            worlds
                .stream_place(user)
                .ok_or_else(|| super::quotas::too_many_streams(&worlds))
        })
        .transpose()?;
    // Subscribed before the first notice is made, so no change falls between.
    let receiver = worlds.subscribe(&world)?;
    let tokened = user.is_none() && role == Role::Player;
    let here = user.map(|u| Here::arrive(&worlds, &world, &u.id, role != Role::Gm));
    // A world token plays the seat its stream names, which it takes now: it
    // is refused if another holder plays it, as a request would be
    let token_seat = if tokened {
        let (w, id, h) = (Arc::clone(&worlds), world.clone(), headers.clone());
        seat_key_of(w, id, &h, role).await?
    } else {
        None
    };
    let holder = headers
        .get(super::TOKEN_HOLDER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let token_here = token_seat.map(|seat| {
        worlds.presence.token_stream(&world, &seat, &holder, true);
        TokenHere {
            worlds: Arc::clone(&worlds),
            world: world.clone(),
            seat,
            holder,
        }
    });
    let named = world.clone();
    let (first, after) = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        // A number given to a player does not count what the GM alone sees.
        let viewer = viewer_of(None, role);
        let after = after.map(|a| g.entry_seen_as(a, viewer));
        Ok((caught_up_since(g, &named, after.unwrap_or(u64::MAX)), after))
    })
    .await?;
    let missed = after.is_none_or(|a| a < first.last_entry);
    let feed = Feed {
        worlds,
        world,
        token: bearer(&headers).unwrap_or_default().to_string(),
        role,
        receiver,
        last_seen: first.last_entry,
        // Reconnected, with entries missed: and perhaps what is not on the
        // Timeline too
        pending: missed.then(|| {
            if after.is_some() {
                first.behind()
            } else {
                first
            }
        }),
        headers,
        _place: place,
        _here: here,
        _token: token_here,
    };
    let stream = stream::unfold(feed, |mut feed| async move {
        loop {
            if let Some(notice) = feed.pending.take() {
                let allowed = role_of(
                    Arc::clone(&feed.worlds),
                    feed.world.clone(),
                    feed.token.clone(),
                );
                let role = match allowed.await {
                    Ok(Some(role)) => {
                        feed.role = role;
                        role
                    }
                    // The server could not say just now, as it is busy: they
                    // are who they were, and the stream is not ended for it
                    Err(e) if e.is_transient() => feed.role,
                    _ => return None,
                };
                // Nothing at all reaches them of what is the GM's alone.
                if notice.secret && role != Role::Gm {
                    continue;
                }
                let aimed = notice.ping.is_some() || notice.drawn.is_some();
                let (notice, unread) = readable(&feed, notice, role).await;
                // A ping or drawing on a map they do not know of is nothing
                // to them.
                if aimed && !unread && notice.ping.is_none() && notice.drawn.is_none() {
                    continue;
                }
                return Some((Ok(notice_event(&notice)), feed));
            }
            let next = tokio::select! {
                next = feed.receiver.recv() => next,
                // A stopping server waits for its connections, so the
                // stream ends, and the client connects again elsewhere or
                // later.
                () = feed.worlds.until_stopping() => return None,
            };
            match next {
                // Nor is a ping on the Timeline, a reminder cleared, a link
                // to Discord changed, a picture or sound changed, so they
                // are always news.
                Ok(notice) if notice.off_timeline() => feed.pending = Some(notice),
                // Already covered by an earlier notice.
                Ok(notice) if notice.last_entry <= feed.last_seen => {}
                Ok(notice) => {
                    feed.last_seen = notice.last_entry;
                    feed.pending = Some(notice);
                }
                // Too far behind: one notice of everything missed instead.
                Err(RecvError::Lagged(_)) => {
                    crate::telemetry::stream_lagged();
                    let after = feed.last_seen;
                    let named = feed.world.clone();
                    let worlds = Arc::clone(&feed.worlds);
                    let caught_up = on_world(worlds, feed.world.clone(), move |g| {
                        Ok(caught_up_since(g, &named, after))
                    })
                    .await
                    .ok()?;
                    // Sent even with no entry missed, as what was dropped may
                    // be what is not on the Timeline
                    feed.last_seen = feed.last_seen.max(caught_up.last_entry);
                    feed.pending = Some(caught_up.behind());
                }
                Err(RecvError::Closed) => return None,
            }
        }
    });
    // Something sent at once, as a comment a client ignores, so the response
    // begins, and the client (and a proxy before it) knows it is listening,
    // not after the first keep-alive, 15 seconds on
    let opened = stream::once(async { Ok(Event::default().comment("listening")) });
    Ok(Sse::new(opened.chain(stream)).keep_alive(KeepAlive::default()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NearbyQuery {
    #[serde(default)]
    pub(super) name: String,
}

/// An entity the player character could look at.
#[derive(Serialize)]
pub(super) struct NearbyEntity {
    pub(super) id: EntityId,
    pub(super) name: String,
    /// Where it is, in words, e.g. "Uugh's hand".
    pub(super) whereabouts: String,
}

/// What the player character could look at, as the TTY's `look` finds it:
/// those whose name matches `name` (part of it is enough), or all of them.
pub(super) async fn nearby(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<NearbyQuery>,
) -> Answer<serde_json::Value> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let seat = seated(seat)?;
        let ids = if query.name.trim().is_empty() {
            g.nearby_for(seat.character)
        } else {
            g.find_nearby_for(seat.character, &query.name)
        };
        let entities: Vec<NearbyEntity> = ids
            .into_iter()
            .map(|id| NearbyEntity {
                id,
                name: g.name(id),
                whereabouts: g.whereabouts(id),
            })
            .collect();
        Ok(Json(json!({ "entities": entities })))
    })
    .await
}

/// What looking at an entity shows (see `Game::look`). The player may look
/// only at what their character could look at; the GM at anything.
pub(super) async fn look(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity),
        role,
        ..
    }: WorldRole<Player, (String, u64)>,
) -> Answer<charming_rpg_engine::ViewModel> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let seat = seated(seat)?;
        let id = EntityId(entity);
        let near = g.nearby_for(seat.character).contains(&id);
        if g.world().entity(id).is_none() || (role == Role::Player && !near) {
            return Err(ApiError::not_found(format!(
                "there is no entity {entity} here to look at; `nearby` lists what there is"
            )));
        }
        let view = g.look_for(id, viewer_of(Some(seat), role))?;
        // Recorded when something is next done (see Errors while running
        // in docs/engine/ticks.md).
        g.note_errors(&view.errors);
        Ok(Json(view))
    })
    .await
}

/// A picture from a game system. It takes no sign-in, as an `img` cannot send
/// a token, and art is no secret: a player is only told of a card's picture
/// once they can see the card, and a name says nothing of who holds one.
///
/// It is checked each time by its stamp, as an author may change a picture
/// under the same name (see `web::checked`).
pub(super) async fn art(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    PathOf((system, file)): PathOf<(String, String)>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let (kind, bytes) = blocking(move || Ok(worlds.art(&system, &file)?)).await?;
    Ok(crate::web::checked(kind, bytes, &headers))
}

fn explain_error(e: NotExplained, entity: &str, attribute: &str) -> ApiError {
    match e {
        NotExplained::NotFound => ApiError::not_found(format!(
            "there is no `{attribute}` of `{entity}` you can see; give an attribute or derived attribute of something you can see"
        )),
        NotExplained::Failed(m) => ApiError::unprocessable(m),
    }
}

/// How an attribute of an entity has its value, as the asker may be told
/// (see Explain in docs/engine/explain.md).
pub(super) async fn explain(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity, attribute),
        role,
        ..
    }: WorldRole<Player, (String, String, String)>,
) -> Answer<Explanation> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let id = seen_entity(g, &entity, viewer)
            .ok_or_else(|| explain_error(NotExplained::NotFound, &entity, &attribute))?;
        g.explain(id, &attribute, viewer)
            .map(Json)
            .map_err(|e| explain_error(e, &entity, &attribute))
    })
    .await
}

/// What an item gives, grant by grant, as the asker may know it (see What a
/// definition gives in docs/dsl/abilities.md).
#[derive(Serialize)]
pub(super) struct Gives {
    gives: Vec<charming_rpg_engine::GrantView>,
}

pub(super) async fn gives(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
) -> Answer<Gives> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let id = seen_entity(g, &entity, viewer)
            .ok_or_else(|| ApiError::not_found(format!("there is no `{entity}` you can see")))?;
        Ok(Json(Gives {
            gives: g.grants_of(id, viewer),
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HistoryQuery {
    before: Option<u64>,
}

/// A page of a stored value's changes, newest first (see Explain in docs/engine/explain.md).
pub(super) async fn history(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity, attribute),
        role,
        ..
    }: WorldRole<Player, (String, String, String)>,
    Queried(query): Queried<HistoryQuery>,
) -> Answer<History> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let id = seen_entity(g, &entity, viewer)
            .ok_or_else(|| explain_error(NotExplained::NotFound, &entity, &attribute))?;
        g.history(id, &attribute, viewer, query.before)
            .map(Json)
            .map_err(|e| explain_error(e, &entity, &attribute))
    })
    .await
}

#[cfg(test)]
mod tests {
    /// The fields an entry has of its own, and those the Timeline's answer
    /// adds, which no kind of entry may have, as they sit beside its fields.
    const OWN: [&str; 10] = [
        "id", "tick", "pass", "sequence", "time", "actor", "cause", "target", "chances", "text",
    ];

    /// No kind of entry has a field named as one of the entry's own, so
    /// `entry_json` never fails for one, read from the engine's source as
    /// serde would write it.
    #[test]
    fn no_kind_of_entry_has_a_field_of_the_entrys_own() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../charming-rpg-engine/src/timeline.rs"
        );
        let source = std::fs::read_to_string(path).unwrap();
        let start = source.find("pub enum EntryKind {").unwrap();
        let mut depth = 0i32;
        let mut clashes = Vec::new();
        let mut kinds = 0;
        for line in source[start..].lines().skip(1) {
            let trimmed = line.trim();
            if depth == 0 && trimmed.starts_with('}') {
                break;
            }
            if depth == 0 && trimmed.starts_with(|c: char| c.is_ascii_uppercase()) {
                kinds += 1;
            }
            // A field of a kind, at the depth of its braces
            if depth == 1
                && let Some((name, _)) = trimmed.trim_start_matches("pub ").split_once(':')
                && OWN.contains(&name.trim())
            {
                clashes.push(name.trim().to_string());
            }
            for c in line.chars() {
                match c {
                    '{' | '(' => depth += 1,
                    '}' | ')' => depth -= 1,
                    _ => {}
                }
            }
        }
        assert!(kinds > 80, "only {kinds} kinds of entry were read");
        assert_eq!(clashes, Vec::<String>::new());
    }
}
