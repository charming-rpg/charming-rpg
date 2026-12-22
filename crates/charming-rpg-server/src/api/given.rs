//! What the GM gives a design's character beside its choices (see Given by the
//! GM, in For a design in docs/page/making-a-character.md): values written in its block, which win over
//! what the choices give, and items written after it, held by it, which no
//! choice gave. The Party lists them, offers what may be given, and writes each
//! as a revision of the design.

use super::extract::{Designer, PathOf};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::model::{AttrType, AttributeDef, EntityDef, GameDefinition};
use charming_rpg_dsl::structure;
use charming_rpg_engine::world::Value;
use serde::{Deserialize, Serialize};

use super::designs::{Saved, owned, save};
use super::{Answer, ApiError, Sent, blocking};
use crate::worlds::Worlds;

/// What a character made by choices was given beside them.
#[derive(Serialize)]
pub(super) struct Given {
    /// Its type, whose `gives` say what more it may be given.
    entity_type: String,
    values: Vec<GivenValue>,
    items: Vec<GivenItem>,
    /// What it was taught, written beside its choices.
    abilities: Vec<GivenAbility>,
}

#[derive(Serialize)]
struct GivenAbility {
    definition: String,
    name: String,
    /// Known and not ready, as `learn` leaves one: written in its block's
    /// `abilities_learnt`, not `abilities`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    learnt: bool,
}

#[derive(Serialize)]
struct GivenValue {
    attribute: String,
    label: String,
    /// As written, or none if it is worked out, not a plain value.
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    /// What the choices give, if they give it.
    #[serde(skip_serializing_if = "Option::is_none")]
    chosen: Option<String>,
}

#[derive(Serialize)]
struct GivenItem {
    key: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    definition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<String>,
    /// Where it is held, in words, e.g. "Main hand".
    #[serde(rename = "where")]
    #[serde(skip_serializing_if = "Option::is_none")]
    held: Option<String>,
    /// What was written of it beside its definition, by the game's label.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    values: Vec<GivenItemValue>,
}

#[derive(Serialize)]
struct GivenItemValue {
    label: String,
    value: String,
}

/// What may be given to a character of one entity type.
#[derive(Serialize)]
pub(super) struct Gives {
    attributes: Vec<Settable>,
    holders: Vec<Holder>,
    items: Vec<Giveable>,
    /// What may be set on an item as it is given, by the entity type of the
    /// items: those a GM may set, as for a character, and no type with none.
    item_values: BTreeMap<String, Vec<Settable>>,
    /// What it may be taught: each ability its game lets it have.
    abilities: Vec<Teachable>,
}

#[derive(Serialize)]
struct Teachable {
    definition: String,
    name: String,
    /// What the game calls its kind's list, e.g. "Spells".
    kind: String,
    /// Whether its kind has some only ready, e.g. prepared.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    readied: bool,
}

#[derive(Serialize)]
struct Settable {
    name: String,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    section: Option<String>,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<Decimal>,
}

#[derive(Serialize)]
struct Holder {
    holder: String,
    label: String,
    /// It holds what a character was made by, not what it carries.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    record: bool,
}

#[derive(Serialize)]
struct Giveable {
    definition: String,
    name: String,
    /// Its entity type, which says what may be set on it as it is given.
    entity_type: String,
    /// The slots and containers which hold it.
    holders: Vec<String>,
    /// Only record holders hold it: what a character is made by, listed
    /// after what is carried.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    record: bool,
}

/// A holder as the game says it: its `label`, or its key in words.
pub(super) fn holder_label(h: &charming_rpg_dsl::model::HolderDef) -> String {
    h.label.clone().unwrap_or_else(|| holder_words(&h.name))
}

/// What each of these types says of itself, for a client to name them and
/// say what they are where they are chosen: `{"room": {"label": "Dungeon
/// room", "short": "...", "help": "..."}}`, each only where the type, or
/// one it extends, says it, and a type which says nothing left out.
pub(super) fn type_words<'a>(
    game: &GameDefinition,
    names: impl IntoIterator<Item = &'a str>,
) -> serde_json::Map<String, serde_json::Value> {
    names
        .into_iter()
        .filter_map(|name| {
            let mut said = serde_json::Map::new();
            if let Some(label) = game.type_label_said(name) {
                said.insert("label".into(), label.into());
            }
            if let Some(short) = game.type_short(name) {
                said.insert("short".into(), short.into());
            }
            if let Some(help) = game.type_help(name) {
                said.insert("help".into(), help.into());
            }
            (!said.is_empty()).then(|| (name.to_string(), said.into()))
        })
        .collect()
}

/// A holder's name in words: `main_hand` is "Main hand".
pub(super) fn holder_words(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

/// A plain value as written, e.g. `16`, `true` or `"Rook"` as Rook.
fn written(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Number(n) => Some(n.to_string()),
        ExprKind::Bool(b) => Some(b.to_string()),
        ExprKind::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// A value worked out, as the Party says it.
fn shown(value: &Value) -> Option<String> {
    match value {
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// The kind of value the Party may set for an attribute, if it may.
fn kind_of(attribute: &AttributeDef) -> Option<&'static str> {
    // A counter refilled each turn is not part of who the character is
    if attribute.hidden || attribute.label.is_none() || attribute.refill.is_some() {
        return None;
    }
    match attribute.ty {
        AttrType::Number => Some("number"),
        AttrType::String => Some("text"),
        AttrType::Bool => Some("bool"),
        _ => None,
    }
}

fn literal(expr: Option<&Expr>) -> Option<Decimal> {
    match expr.map(|e| &e.kind) {
        Some(ExprKind::Number(n)) => Some(*n),
        _ => None,
    }
}

/// The name a definition is shown by.
fn definition_name(game: &GameDefinition, name: &str) -> String {
    game.definition(name)
        .and_then(|d| d.display_name.as_ref())
        .and_then(written)
        .unwrap_or_else(|| name.to_string())
}

/// The slots and containers of an entity type, its parents' too.
pub(super) fn holders_of<'g>(
    game: &'g GameDefinition,
    entity_type: &str,
) -> Vec<&'g charming_rpg_dsl::model::HolderDef> {
    game.type_chain(entity_type)
        .into_iter()
        .rev()
        .flat_map(|t| t.slots.iter().chain(t.containers.iter()))
        .collect()
}

/// A holder's place among its type's, as the game declares them, its
/// parents' first, but for those which hold what an entity was made by,
/// which come after all the others, so a list says what is carried first.
pub(super) fn holder_order(game: &GameDefinition, entity_type: &str, name: &str) -> Option<usize> {
    let holders = holders_of(game, entity_type);
    let at = holders.iter().position(|h| h.name == name)?;
    Some(if holders[at].record {
        holders.len() + at
    } else {
        at
    })
}

/// What a GM may set of an entity of `entity_type`, as the game labels it.
fn settable(game: &GameDefinition, entity_type: &str) -> Vec<Settable> {
    game.attributes_of(entity_type)
        .into_iter()
        .filter_map(|a| {
            Some(Settable {
                name: a.name.clone(),
                label: a.label.clone()?,
                section: a.section.clone(),
                kind: kind_of(a)?,
                min: literal(a.min.as_ref()),
                max: literal(a.max.as_ref()),
            })
        })
        .collect()
}

/// What may be given to a character of `entity_type`.
pub(super) fn gives(game: &GameDefinition, entity_type: &str) -> Gives {
    let attributes = settable(game, entity_type);
    // What a holder grants the features of, a feat or a school, is given
    // too: a GM gives a boon, as a printed character may have
    let holders = holders_of(game, entity_type);
    let mut items: Vec<Giveable> = game
        .definitions
        .iter()
        .filter_map(|d| {
            let by: Vec<&&charming_rpg_dsl::model::HolderDef> = holders
                .iter()
                .filter(|h| game.is_a(&d.entity_type, &h.holds))
                .collect();
            (!by.is_empty()).then(|| Giveable {
                definition: d.name.clone(),
                name: definition_name(game, &d.name),
                entity_type: d.entity_type.clone(),
                record: by.iter().all(|h| h.record),
                holders: by.iter().map(|h| h.name.clone()).collect(),
            })
        })
        .collect();
    // What is carried first, then what a character was made by, each in
    // the game's order (a stable sort keeps it)
    items.sort_by_key(|i| i.record);
    // What the game lets this type have: the definitions of each Ability Kind
    // whose holder it is, in the game's order
    let abilities = game
        .definitions
        .iter()
        .filter_map(|d| {
            let kind = game.ability_of(&d.entity_type)?;
            game.is_a(entity_type, &kind.holder).then(|| Teachable {
                definition: d.name.clone(),
                name: definition_name(game, &d.name),
                kind: written(&kind.label).unwrap_or_else(|| d.entity_type.clone()),
                readied: kind.ready.is_some(),
            })
        })
        .collect();
    let mut item_values = BTreeMap::new();
    for i in &items {
        if !item_values.contains_key(&i.entity_type) {
            let values = settable(game, &i.entity_type);
            if !values.is_empty() {
                item_values.insert(i.entity_type.clone(), values);
            }
        }
    }
    Gives {
        abilities,
        item_values,
        attributes,
        holders: holders
            .iter()
            .map(|h| Holder {
                holder: h.name.clone(),
                label: holder_label(h),
                record: h.record,
            })
            .collect(),
        items,
    }
}

/// What `entity`, made by choices, was given beside them; `chosen` the
/// values its choices give, as finished.
pub(super) fn given(
    game: &GameDefinition,
    entity: &EntityDef,
    chosen: Option<&BTreeMap<String, Value>>,
) -> Given {
    let values = entity
        .values
        .iter()
        .map(|(name, expr)| GivenValue {
            attribute: name.clone(),
            label: game
                .attribute(&entity.entity_type, name)
                .and_then(|a| a.label.clone())
                .unwrap_or_else(|| name.clone()),
            value: written(expr),
            chosen: chosen.and_then(|c| c.get(name)).and_then(shown),
        })
        .collect();
    let items = game
        .entities
        .iter()
        .filter(|e| e.location.as_deref() == Some(entity.key.as_str()))
        .map(|e| GivenItem {
            key: e.key.clone(),
            name: e
                .display_name
                .as_ref()
                .and_then(written)
                .or_else(|| e.definition.as_deref().map(|d| definition_name(game, d)))
                .unwrap_or_else(|| e.key.clone()),
            definition: e.definition.clone(),
            holder: e.holder.clone(),
            held: e
                .holder
                .as_deref()
                .map(|h| game.holder_label(&entity.entity_type, h)),
            values: e
                .values
                .iter()
                .filter_map(|(name, expr)| {
                    let a = game.attribute(&e.entity_type, name)?;
                    Some(GivenItemValue {
                        label: a.label.clone()?,
                        value: written(expr)?,
                    })
                })
                .collect(),
        })
        .collect();
    let taught = |names: &[String], learnt: bool| -> Vec<GivenAbility> {
        names
            .iter()
            .map(|a| GivenAbility {
                definition: a.clone(),
                name: definition_name(game, a),
                learnt,
            })
            .collect()
    };
    let mut abilities = taught(&entity.abilities, false);
    abilities.extend(taught(&entity.abilities_learnt, true));
    Given {
        entity_type: entity.entity_type.clone(),
        values,
        items,
        abilities,
    }
}

/// The design's character `key`, made by choices, in the design as it
/// loads now, and the design's game.
fn made_by_choices(
    worlds: &Worlds,
    user: &crate::signin::User,
    id: &str,
    key: &str,
) -> Result<(u64, GameDefinition, EntityDef), ApiError> {
    let design = owned(worlds, user, id)?;
    let game = worlds
        .design_game(&design.system, &design.files)?
        .map_err(|_| {
            ApiError::unprocessable(
                "the design has errors: put them right, and its party can be given things",
            )
        })?;
    let entity = game
        .entities
        .iter()
        .find(|e| e.key == key)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("the design has no `{key}`")))?;
    if entity.choices.is_none() {
        return Err(ApiError::bad_request(format!(
            "`{key}` is written by hand, so what it has is changed in the text"
        )));
    }
    Ok((design.revision, game, entity))
}

/// Applies `change` to the first `.charmrpg` file it finds what it changes in.
fn in_first_file(
    files: &mut BTreeMap<String, String>,
    change: impl Fn(&str) -> Result<Option<String>, String>,
) -> Result<Vec<String>, ApiError> {
    for (path, text) in files.iter_mut() {
        if !charming_rpg_dsl::is_content_file(path) {
            continue;
        }
        if let Some(t) = change(text).map_err(|e| ApiError::bad_request(format!("{path}: {e}")))? {
            *text = t;
            return Ok(vec![path.clone()]);
        }
    }
    Ok(Vec::new())
}

/// A value a GM gives, checked against its attribute and written as the
/// language writes it: a number held to the attribute's least and most,
/// `true` or `false`, or text.
fn checked_value(a: &AttributeDef, kind: &str, raw: &str) -> Result<String, ApiError> {
    let label = a.label.clone().unwrap_or_default();
    Ok(match kind {
        "number" => {
            let n = Decimal::parse(raw.trim())
                .map_err(|_| ApiError::bad_request(format!("{label} is a number, e.g. 3")))?;
            if literal(a.min.as_ref()).is_some_and(|min| n < min)
                || literal(a.max.as_ref()).is_some_and(|max| n > max)
            {
                let range = match (literal(a.min.as_ref()), literal(a.max.as_ref())) {
                    (Some(min), Some(max)) => format!("from {min} to {max}"),
                    (Some(min), None) => format!("at least {min}"),
                    (None, Some(max)) => format!("at most {max}"),
                    (None, None) => String::new(),
                };
                return Err(ApiError::bad_request(format!("{label} is {range}")));
            }
            n.to_string()
        }
        "bool" => match raw.trim() {
            "true" | "false" => raw.trim().to_string(),
            _ => {
                return Err(ApiError::bad_request(format!(
                    "{label} is `true` or `false`"
                )));
            }
        },
        _ => structure::quoted(raw),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetValue {
    /// The value, as the Party's form gives it: a number, text, or
    /// `true` or `false`.
    value: String,
}

/// `PUT /api/v1/designs/{id}/characters/{entity}/values/{attribute}`: a
/// value written beside the character's choices.
pub(super) async fn set_value(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key, attribute)): PathOf<(String, String, String)>,
    Designer(user): Designer,
    Sent(body): Sent<SetValue>,
) -> Answer<Saved> {
    let (w, u, design, k) = (Arc::clone(&worlds), user.clone(), id.clone(), key.clone());
    let (from, value) = blocking(move || {
        let (revision, game, entity) = made_by_choices(&w, &u, &design, &k)?;
        let found = game.attribute(&entity.entity_type, &attribute);
        let Some((a, kind)) = found.and_then(|a| Some((a, kind_of(a)?))) else {
            return Err(ApiError::bad_request(format!(
                "`{attribute}` is not a value of {} a GM may give",
                entity.entity_type.replace('_', " ")
            )));
        };
        let value = checked_value(a, kind, &body.value)?;
        Ok((revision, (attribute, value)))
    })
    .await?;
    let (attribute, value) = value;
    save(worlds, user, id, from, move |files| {
        in_first_file(files, |text| {
            structure::set_entity_value(text, &key, &attribute, Some(&value))
        })
    })
    .await
}

/// `DELETE .../characters/{entity}/values/{attribute}`: the value taken
/// out, so the choices give it again.
pub(super) async fn remove_value(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key, attribute)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<Saved> {
    let (w, u, design, k, a) = (
        Arc::clone(&worlds),
        user.clone(),
        id.clone(),
        key.clone(),
        attribute.clone(),
    );
    let from = blocking(move || {
        let (revision, _, entity) = made_by_choices(&w, &u, &design, &k)?;
        if !entity.values.iter().any(|(name, _)| *name == a) {
            return Err(ApiError::bad_request(format!(
                "`{k}` has no `{a}` written beside its choices"
            )));
        }
        Ok(revision)
    })
    .await?;
    save(worlds, user, id, from, move |files| {
        in_first_file(files, |text| {
            structure::set_entity_value(text, &key, &attribute, None)
        })
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GiveItem {
    definition: String,
    /// The slot or container it is held in.
    holder: String,
    /// Values to set on it as it is given, by attribute, as the Party's form
    /// gives them, e.g. `{"ATTUNED": "true"}`.
    #[serde(default)]
    values: BTreeMap<String, String>,
}

/// An item given, with the design's revision and check.
#[derive(Serialize)]
struct ItemGiven {
    key: String,
    revision: u64,
    check: crate::worlds::CheckReport,
}

/// `POST .../characters/{entity}/items`: an item written after the
/// character, held by it.
pub(super) async fn give_item(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key)): PathOf<(String, String)>,
    Designer(user): Designer,
    Sent(body): Sent<GiveItem>,
) -> Result<Response, ApiError> {
    let (w, u, design, k) = (Arc::clone(&worlds), user.clone(), id.clone(), key.clone());
    let (from, item, written) = blocking(move || {
        let (revision, game, entity) = made_by_choices(&w, &u, &design, &k)?;
        let Some(definition) = game.definition(&body.definition) else {
            return Err(ApiError::bad_request(format!(
                "the game has no `{}`",
                body.definition
            )));
        };
        let holders = holders_of(&game, &entity.entity_type);
        let Some(holder) = holders.iter().find(|h| h.name == body.holder) else {
            return Err(ApiError::bad_request(format!(
                "{} has no `{}` to hold things in",
                entity.entity_type.replace('_', " "),
                body.holder
            )));
        };
        if !game.is_a(&definition.entity_type, &holder.holds) {
            return Err(ApiError::bad_request(format!(
                "{} holds {}, and {} is not one",
                holder_label(holder),
                holder.holds.replace('_', " "),
                definition_name(&game, &definition.name)
            )));
        }
        let files = owned(&w, &u, &design)?.files;
        let item = super::characters::free_key(&files, &format!("{k}_{}", definition.name));
        let mut written = format!(
            "entity \"{item}\" {{\n  definition = {}\n  location = {k}\n  holder = {}\n",
            definition.name,
            structure::quoted(&holder.name)
        );
        // What is set on it as it is given, in the order the game declares
        // its attributes, so the text reads the same however it was asked
        for a in game.attributes_of(&definition.entity_type) {
            let Some(raw) = body.values.get(&a.name) else {
                continue;
            };
            let Some(kind) = kind_of(a) else {
                continue;
            };
            let _ = writeln!(written, "  {} = {}", a.name, checked_value(a, kind, raw)?);
        }
        if let Some(name) = body.values.keys().find(|n| {
            !game
                .attributes_of(&definition.entity_type)
                .iter()
                .any(|a| a.name == **n && kind_of(a).is_some())
        }) {
            return Err(ApiError::bad_request(format!(
                "`{name}` is not a value of {} a GM may give",
                definition_name(&game, &definition.name)
            )));
        }
        written.push_str("}\n");
        Ok((revision, item, written))
    })
    .await?;
    let Json(saved) = save(worlds, user, id, from, move |files| {
        in_first_file(files, |text| {
            structure::add_after_entity(text, &key, &written)
        })
    })
    .await?;
    let given = ItemGiven {
        key: item,
        revision: saved.revision,
        check: saved.check,
    };
    Ok((StatusCode::CREATED, Json(given)).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Teach {
    /// The definition of the ability.
    definition: String,
    /// Known and not ready, as `learn` leaves one in play, for a kind with
    /// some only ready: written in `abilities_learnt`. Ready as far as its
    /// kind allows, as `abilities` has it, if left out.
    #[serde(default)]
    learnt: bool,
}

/// The attribute a list of abilities is written in.
fn abilities_key(learnt: bool) -> &'static str {
    if learnt {
        "abilities_learnt"
    } else {
        "abilities"
    }
}

/// `abilities = [a, b]` as the language writes it, or none for no list.
fn abilities_written(names: &[String]) -> Option<String> {
    (!names.is_empty()).then(|| format!("[{}]", names.join(", ")))
}

/// `POST .../characters/{entity}/abilities`: an ability the character's game
/// lets it have, written in its block's `abilities`, beside its choices. It is
/// learnt as the character is, and ready as far as its kind's limit allows,
/// as a scenario's own abilities are; or, with `learnt`, in `abilities_learnt`,
/// known and not ready (see Abilities in docs/dsl/abilities.md).
pub(super) async fn teach(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key)): PathOf<(String, String)>,
    Designer(user): Designer,
    Sent(body): Sent<Teach>,
) -> Answer<Saved> {
    let (w, u, design, k) = (Arc::clone(&worlds), user.clone(), id.clone(), key.clone());
    let learnt = body.learnt;
    let (from, names) = blocking(move || {
        let (revision, game, entity) = made_by_choices(&w, &u, &design, &k)?;
        let Some(definition) = game.definition(&body.definition) else {
            return Err(ApiError::bad_request(format!(
                "the game has no `{}`",
                body.definition
            )));
        };
        let teachable = game
            .ability_of(&definition.entity_type)
            .is_some_and(|kind| game.is_a(&entity.entity_type, &kind.holder));
        if !teachable {
            return Err(ApiError::bad_request(format!(
                "{} is not an ability {} may have",
                definition_name(&game, &definition.name),
                entity.entity_type.replace('_', " ")
            )));
        }
        if entity.abilities.contains(&definition.name)
            || entity.abilities_learnt.contains(&definition.name)
        {
            return Err(ApiError::bad_request(format!(
                "`{k}` is taught {} already",
                definition_name(&game, &definition.name)
            )));
        }
        if learnt
            && game
                .ability_of(&definition.entity_type)
                .is_some_and(|kind| kind.ready.is_none())
        {
            return Err(ApiError::bad_request(format!(
                "{} is always ready, as its kind has none to ready, so it cannot be learnt and not ready",
                definition_name(&game, &definition.name)
            )));
        }
        let mut names = if learnt {
            entity.abilities_learnt
        } else {
            entity.abilities
        };
        names.push(definition.name.clone());
        Ok((revision, names))
    })
    .await?;
    let list = abilities_written(&names);
    save(worlds, user, id, from, move |files| {
        in_first_file(files, |text| {
            structure::set_entity_value(text, &key, abilities_key(learnt), list.as_deref())
        })
    })
    .await
}

/// `DELETE .../characters/{entity}/abilities/{ability}`: an ability it was
/// taught, taken away.
pub(super) async fn take_away(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key, ability)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<Saved> {
    let (w, u, design, k, a) = (
        Arc::clone(&worlds),
        user.clone(),
        id.clone(),
        key.clone(),
        ability.clone(),
    );
    let (from, names, learnt) = blocking(move || {
        let (revision, _, entity) = made_by_choices(&w, &u, &design, &k)?;
        // Taught ready, or learnt and not ready: it is in one list
        let learnt = entity.abilities_learnt.contains(&a);
        if !learnt && !entity.abilities.contains(&a) {
            return Err(ApiError::bad_request(format!("`{k}` was taught no `{a}`")));
        }
        let names: Vec<String> = if learnt {
            entity.abilities_learnt
        } else {
            entity.abilities
        }
        .into_iter()
        .filter(|n| *n != a)
        .collect();
        Ok((revision, names, learnt))
    })
    .await?;
    let list = abilities_written(&names);
    save(worlds, user, id, from, move |files| {
        in_first_file(files, |text| {
            structure::set_entity_value(text, &key, abilities_key(learnt), list.as_deref())
        })
    })
    .await
}

/// `DELETE .../characters/{entity}/items/{item}`: an item it was given
/// taken back.
pub(super) async fn take_back_item(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key, item)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<Saved> {
    let (w, u, design, k, i) = (
        Arc::clone(&worlds),
        user.clone(),
        id.clone(),
        key.clone(),
        item.clone(),
    );
    let from = blocking(move || {
        let (revision, game, _) = made_by_choices(&w, &u, &design, &k)?;
        if !game
            .entities
            .iter()
            .any(|e| e.key == i && e.location.as_deref() == Some(k.as_str()))
        {
            return Err(ApiError::bad_request(format!("`{k}` was given no `{i}`")));
        }
        Ok(revision)
    })
    .await?;
    save(worlds, user, id, from, move |files| {
        in_first_file(files, |text| structure::remove_entity(text, &item))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{gives, holder_order};

    const GAME: &str = r#"
system "g" {
  name    = "G"
  version = "1"
}
entity_type "hero" {
  attribute "BRAWN" {
    type    = number
    default = 1
    label   = "Brawn"
  }
  attribute "ACTIONS" {
    type    = number
    default = 1
    label   = "Actions"
    refill {
      on = [engine.turn_started]
    }
  }
  slot "hand" {
    holds = tool
  }
  container "feats" {
    holds  = feat
    grants = true
  }
}
entity_type "tool" {}
entity_type "feat" {}
definition "knife" {
  type = tool
}
definition "lucky" {
  type = feat
}
scenario "s" {
  name    = "S"
  version = "1"
  system  = g
  player  = ann
}
entity "ann" {
  type = hero
}
"#;

    /// What a turn refills is not set; what a holder grants may be given.
    #[test]
    fn the_party_sets_no_counter_a_turn_refills() {
        let game =
            charming_rpg_dsl::load_sources(&[("g.charmrpg", GAME)], true).unwrap_or_else(|f| {
                panic!("{}", f.render());
            });
        let said = serde_json::to_value(gives(&game, "hero")).unwrap();
        let names: Vec<&str> = said["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["name"].as_str())
            .collect();
        assert_eq!(names, ["BRAWN"]);
        let items: Vec<&str> = said["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["definition"].as_str())
            .collect();
        assert_eq!(items, ["knife", "lucky"]);
        assert_eq!(said["holders"].as_array().unwrap().len(), 2);
    }

    /// What a character carries is offered before what it was made by,
    /// though the game writes the second first; both may be given.
    #[test]
    fn what_is_carried_comes_before_what_a_character_was_made_by() {
        let text = GAME
            .replace(
                "  container \"feats\" {\n    holds  = feat\n    grants = true\n  }",
                "  container \"feats\" {\n    holds  = feat\n    grants = true\n    record = true\n  }",
            )
            .replace(
                "definition \"knife\" {\n  type = tool\n}\ndefinition \"lucky\" {\n  type = feat\n}",
                "definition \"lucky\" {\n  type = feat\n}\ndefinition \"knife\" {\n  type = tool\n}",
            );
        let game =
            charming_rpg_dsl::load_sources(&[("g.charmrpg", &text)], true).unwrap_or_else(|f| {
                panic!("{}", f.render());
            });
        let said = serde_json::to_value(gives(&game, "hero")).unwrap();
        let items = said["items"].as_array().unwrap();
        let names: Vec<&str> = items
            .iter()
            .filter_map(|i| i["definition"].as_str())
            .collect();
        assert_eq!(names, ["knife", "lucky"]);
        assert!(items[0].get("record").is_none());
        assert_eq!(items[1]["record"], true);
        let holders = said["holders"].as_array().unwrap();
        assert_eq!(holders[0].get("record"), None);
        assert_eq!(holders[1]["record"], true);
        // The world list groups what is held in that order too
        assert_eq!(holder_order(&game, "hero", "hand"), Some(0));
        assert_eq!(holder_order(&game, "hero", "feats"), Some(3));
        assert_eq!(holder_order(&game, "hero", "nothing"), None);
    }
}
