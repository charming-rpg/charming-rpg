//! The encounter builder's side of the server (see The builder in
//! MVP44.md): what a design's encounters may hold and where, how each is
//! started, how hard a fight would be against a party, and the party kept
//! with the design. Each is worked out in a world made in memory from the
//! design, which is never kept.

use super::extract::{Designer, PathOf};
use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use charming_rpg_dsl::chosen::Reward;
use charming_rpg_dsl::model::{EffectKind, GameDefinition, TriggerOn, TriggerWhere};
use charming_rpg_dsl::wire::Wire;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{Game, Outcome, StandIn, Viewer, Weighed};
use charming_rpg_storage::{Design, UserStore};

use super::designs::owned;
use super::{Answer, ApiError, Sent, blocking, no_sign_in};
use crate::signin::User;
use crate::worlds::{ContentGraph, Worlds};

/// The most creatures a fight weighed may have, in all.
const MOST_CREATURES: usize = 200;
/// The most of a stand-in party.
const MOST_STANDING_IN: usize = 10;
/// The most values a table across a stand-in's levels has.
const MOST_ACROSS: i64 = 30;

/// The party a design's fights are measured against (see Decision 5 in
/// MVP44.md): its own characters, characters from the designer's library,
/// or the game system's stand-in, `count` of them, each with `set`, and a
/// table `across` one of what it varies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum PartyChoice {
    Design,
    Library {
        characters: Vec<String>,
    },
    StandIn {
        count: usize,
        #[serde(default)]
        set: BTreeMap<String, i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        across: Option<Across>,
    },
}

/// A party as the users' store keeps it, tagged by `of`, as it was before
/// the API tagged everything by `kind` (see Types of its own in docs/API.md).
#[derive(Serialize, Deserialize)]
#[serde(
    remote = "PartyChoice",
    tag = "of",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum StoredParty {
    Design,
    Library {
        characters: Vec<String>,
    },
    StandIn {
        count: usize,
        #[serde(default)]
        set: BTreeMap<String, i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        across: Option<Across>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Across {
    attribute: String,
    from: i64,
    to: i64,
}

/// One creature of a fight being weighed: `count` made from `definition`,
/// or the scenario's `entity`, by its key.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Creature {
    #[serde(default)]
    definition: Option<String>,
    #[serde(default)]
    entity: Option<String>,
    #[serde(default = "one")]
    count: usize,
}

const fn one() -> usize {
    1
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Weigh {
    creatures: Vec<Creature>,
    /// The party kept with the design, or its own characters, if not given.
    #[serde(default)]
    party: Option<PartyChoice>,
}

/// The design loaded with its game system, which must have no errors, or
/// its `what`, such as its encounters, cannot be worked out.
pub(super) fn loaded(
    worlds: &Worlds,
    user: &User,
    design: &Design,
    what: &str,
) -> Result<Arc<ContentGraph>, ApiError> {
    let (loaded, loads) = worlds.design_graph(&user.id, design)?;
    if !loads {
        let report = match worlds.design_game(&design.system, &design.files)? {
            Err(report) => report,
            Ok(_) => String::new(),
        };
        return Err(ApiError::unprocessable(format!(
            "{} has errors, so its {what} cannot be worked out until it has none:\n{report}",
            design.name
        )));
    }
    Ok(loaded)
}

/// The scenario's entity with this key, in the world made from it.
fn keyed(g: &Game<MemoryStorage>, key: &str) -> Option<EntityId> {
    g.world()
        .entities
        .iter()
        .find(|e| e.key.as_deref() == Some(key))
        .map(|e| e.id)
}

/// The type which takes part in Encounters, if the game system has them.
fn taking_part(game: &GameDefinition) -> Option<&str> {
    game.system
        .turns
        .as_ref()
        .filter(|t| t.mode == charming_rpg_dsl::model::TurnMode::Encounter)
        .map(|t| t.from.as_str())
}

/// The game system's `worth`, as the builder shows it: each attribute with
/// its label, the first of a type which takes part to have it, and the
/// budget's tiers (see What a creature is worth in MVP44.md).
fn worth_shown(game: &GameDefinition) -> Value {
    let Some(w) = game.system.turns.as_ref().and_then(|t| t.worth.as_ref()) else {
        return Value::Null;
    };
    let label = |name: &str| charming_rpg_engine::worth_label(game, name);
    json!({
        "value": w.value,
        "label": label(&w.value),
        "rating": w.rating,
        "rating_label": w.rating.as_deref().map(label),
        "budget": w.budget.is_some(),
        "tiers": w.tiers,
    })
}

/// What starts each encounter: the blocks the graph wires to it by
/// `starts`, and the map triggers whose effects start it.
fn started_by(loaded: &ContentGraph, name: &str) -> Vec<Value> {
    let node = format!("encounter:{name}");
    let mut by: Vec<Value> = loaded
        .graph
        .wires
        .iter()
        .filter(|w| w.to == node && w.kind.word() == "starts")
        .map(|w| {
            let (kind, block) = w.from.split_once(':').unwrap_or(("", &w.from));
            json!({ "kind": kind, "name": block })
        })
        .collect();
    for e in &loaded.game.entities {
        for t in e.map.iter().flat_map(|m| &m.triggers) {
            let starts = t.effects.iter().any(|eff| match &eff.kind {
                EffectKind::StartEncounter {
                    encounter: Some(enc),
                    ..
                } => enc
                    .path()
                    .is_some_and(|(root, rest)| root == "encounter" && rest == [name]),
                _ => false,
            });
            if !starts {
                continue;
            }
            let region = match (&t.place, t.on) {
                (Some(TriggerWhere::Region(r)), TriggerOn::Enter) => Some(r.clone()),
                _ => None,
            };
            by.push(json!({
                "kind": "trigger",
                "name": t.name,
                "map": e.key,
                "enters": region,
            }));
        }
    }
    by
}

/// What the builder needs of a design: who may take part, the scenario's
/// creatures and places, with their maps, the encounters and what starts
/// each, the parties it may be measured against, and the one kept.
pub(super) async fn encounters(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "encounters")?;
        let game = &loaded.game;
        let Some(from) = taking_part(game) else {
            return Ok(Json(json!({
                "from": null,
                "why": format!("{} has no Encounters, so a design on it has none to build.", game.system.name),
            })));
        };
        let g = worlds.in_memory(game.clone())?;
        let kinds: Vec<Value> = charming_rpg_dsl::design::kinds(game, &loaded.graph)
            .into_iter()
            // A kind within a kind holds some of its parent's, listed there
            .filter(|k| k.parent.is_none() && game.is_a(&k.entity_type, from))
            .map(|k| json!({ "id": k.id, "label": k.label, "entity_type": k.entity_type }))
            .collect();
        let played = g.played();
        let named = |id: EntityId| json!({ "id": id, "name": g.name(id) });
        let entities: Vec<Value> = game
            .entities
            .iter()
            .filter(|e| game.is_a(&e.entity_type, from))
            .filter_map(|e| Some((e, keyed(&g, &e.key)?)))
            .filter(|(_, id)| !played.contains(id))
            .map(|(e, id)| json!({ "key": e.key, "name": g.name(id) }))
            .collect();
        // A place is a map, or what anything of the scenario starts in which
        // is not itself one who takes part, as a character holding a sword
        let places: Vec<Value> = game
            .entities
            .iter()
            .filter(|e| {
                e.map_block
                    || game.is_map(&e.entity_type)
                    || (!game.is_a(&e.entity_type, from)
                        && game.entities.iter().any(|o| {
                            o.location.as_deref() == Some(e.key.as_str())
                                && game.is_a(&o.entity_type, from)
                        }))
            })
            .filter_map(|e| Some((e, keyed(&g, &e.key)?)))
            .map(|(e, id)| {
                let map = g.map_for(id, Viewer::gm(None)).ok().flatten();
                let regions: Vec<Value> = e
                    .map
                    .iter()
                    .flat_map(|m| &m.regions)
                    .map(|r| json!({ "name": r.name, "label": r.label.clone().unwrap_or_else(|| r.name.clone()) }))
                    .collect();
                json!({ "key": e.key, "name": g.name(id), "map": map, "regions": regions })
            })
            .collect();
        let listed: Vec<Value> = g
            .prepared()
            .into_iter()
            .map(|p| {
                let place = p.place.and_then(|id| g.world().entity(id)?.key.clone());
                // Its treasure's effects read back as rewards chosen, as an
                // ending's are, or why the form cannot show them
                let effects = game
                    .encounters
                    .iter()
                    .find(|e| e.name == p.name)
                    .map_or(&[][..], |e| &e.effects[..]);
                let (chosen, why) = match Reward::of(game, effects) {
                    Ok(rewards) => (json!(rewards), Value::Null),
                    Err(why) => (Value::Null, json!(why)),
                };
                super::no_nulls(json!({
                    "name": p.name,
                    "label": p.label,
                    "place": place,
                    "started_by": started_by(&loaded, &p.name),
                    "chosen": chosen,
                    "why": why,
                }))
            })
            .collect();
        // What the treasure's form offers, as the Endings tab's rewards
        let offered = g.reward_offers();
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let library: Vec<Value> = store
            .characters(&user.id)?
            .into_iter()
            .filter(|c| c.system == design.system)
            .map(|c| json!({ "id": c.id, "name": c.name }))
            .collect();
        let kept = store
            .design_party(&user.id, &design.id)?
            .and_then(|v| StoredParty::deserialize(v).ok());
        let stand_in = game
            .system
            .turns
            .as_ref()
            .and_then(|t| t.party.as_ref())
            .map(|p| json!({ "definition": p.definition, "vary": p.vary }));
        Ok(Json(super::no_nulls(json!({
            "from": from,
            "difficulty": game.system.turns.as_ref().is_some_and(|t| t.difficulty.is_some()),
            "worth": worth_shown(game),
            "kinds": kinds,
            "entities": entities,
            "characters": played.iter().map(|id| named(*id)).collect::<Vec<_>>(),
            "library": library,
            "stand_in": stand_in,
            "places": places,
            "encounters": listed,
            "rewards": {
                "offers": Wire(&offered.offers),
                "to": offered.to,
                "definitions": offered.definitions,
            },
            "party": kept,
        }))))
    })
    .await
}

/// The design's maps, each as the GM sees it in a world made from the
/// design, for the workshop's pictures of a file's maps (see Blocks and
/// maps in PAGE.md). A map is drawn from what `GET /maps/{map}` gives, so
/// the page draws both alike. A design with errors has none to give.
pub(super) async fn maps(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "maps")?;
        let game = &loaded.game;
        let g = worlds.in_memory(game.clone())?;
        let maps: Vec<Value> = game
            .entities
            .iter()
            .filter(|e| e.map_block || game.is_map(&e.entity_type))
            .filter_map(|e| {
                let id = keyed(&g, &e.key)?;
                let map = g.map_for(id, Viewer::gm(None)).ok().flatten()?;
                Some(json!({ "key": e.key, "name": g.name(id), "map": map }))
            })
            .collect();
        Ok(Json(json!({ "revision": design.revision, "maps": maps })))
    })
    .await
}

/// A party chosen, held to what it may be.
fn party_problem(game: &GameDefinition, party: &PartyChoice) -> Option<String> {
    match party {
        PartyChoice::Design => None,
        PartyChoice::Library { characters } if characters.len() > MOST_STANDING_IN => {
            Some(format!("a party has at most {MOST_STANDING_IN} characters"))
        }
        PartyChoice::Library { .. } => None,
        PartyChoice::StandIn { count, set, across } => {
            let Some(stand_in) = game.system.turns.as_ref().and_then(|t| t.party.as_ref()) else {
                return Some(format!(
                    "{} declares no `party` to stand in, so a party is the design's characters or your library's",
                    game.system.name
                ));
            };
            if !(1..=MOST_STANDING_IN).contains(count) {
                return Some(format!(
                    "a party stood in for has 1 to {MOST_STANDING_IN}, not {count}"
                ));
            }
            let varies = |name: &str| stand_in.vary.iter().any(|v| v == name);
            if let Some(name) = set.keys().find(|n| !varies(n)) {
                return Some(format!(
                    "the party stood in for varies {}, not `{name}`",
                    stand_in.vary.join(", ")
                ));
            }
            match across {
                Some(a) if !varies(&a.attribute) => Some(format!(
                    "the party stood in for varies {}, not `{}`",
                    stand_in.vary.join(", "),
                    a.attribute
                )),
                Some(a) if a.to < a.from || a.to - a.from >= MOST_ACROSS => Some(format!(
                    "a table across {} goes up from `from` to `to`, at most {MOST_ACROSS} values",
                    a.attribute
                )),
                _ => None,
            }
        }
    }
}

/// A party taken from the designer's library, a character to each seat of the
/// design, in order; those which cannot be seated are left out, and say why.
fn seat_library(
    g: &mut Game<MemoryStorage>,
    store: &dyn UserStore,
    user: &User,
    design: &Design,
    characters: &[String],
    weighed: &mut Weighed,
    left_out: &mut Vec<String>,
) -> Result<(), ApiError> {
    let mine = store.characters(&user.id)?;
    let seats = g.seats();
    let mut seats = seats.into_iter();
    for wanted in characters {
        let Some(c) = mine.iter().find(|c| &c.id == wanted) else {
            return Err(ApiError::bad_request(format!(
                "your library has no character `{wanted}`"
            )));
        };
        if c.system != design.system {
            left_out.push(format!("{} is of another game system", c.name));
            continue;
        }
        let Some(seat) = seats.next() else {
            left_out.push(format!(
                "{}: the design has only {} seats",
                c.name,
                g.seats().len()
            ));
            continue;
        };
        let outcome = g
            .seat_character(
                seat,
                &c.name,
                &c.attributes,
                &c.items,
                c.made_from.as_ref(),
                &[],
            )
            .map_err(|e| ApiError::bad_request(e.to_string()))?;
        match outcome {
            Outcome::Rejected { reason } => {
                left_out.push(format!("{}: {reason}", c.name));
            }
            _ => weighed.party.push(seat),
        }
    }
    Ok(())
}

/// How hard a fight would be: its creatures, made in a world in memory
/// from the design, beside a party, as the game's `difficulty` says. With
/// a stand-in `across` what it varies, a table of each value.
pub(super) async fn difficulty(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(weigh): Sent<Weigh>,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "encounters")?;
        let game = &loaded.game;
        let Some(from) = taking_part(game) else {
            return Err(ApiError::bad_request(format!(
                "{} has no Encounters",
                game.system.name
            )));
        };
        if game
            .system
            .turns
            .as_ref()
            .is_none_or(|t| t.difficulty.is_none() && t.worth.is_none())
        {
            return Ok(Json(json!({})));
        }
        let mut g = worlds.in_memory(game.clone())?;
        let mut weighed = Weighed::default();
        let mut total = 0;
        for c in &weigh.creatures {
            match (&c.definition, &c.entity) {
                (Some(d), None) => {
                    let def = game.definition(d).ok_or_else(|| {
                        ApiError::bad_request(format!("there is no definition `{d}`"))
                    })?;
                    if !game.is_a(&def.entity_type, from) {
                        return Err(ApiError::bad_request(format!(
                            "`{d}` is a {}, which takes no part in Encounters, as a {from} does",
                            def.entity_type
                        )));
                    }
                    total += c.count;
                    weighed.made.push((d.clone(), c.count));
                }
                (None, Some(key)) => {
                    let id = keyed(&g, key).ok_or_else(|| {
                        ApiError::bad_request(format!("the scenario has no entity `{key}`"))
                    })?;
                    total += 1;
                    weighed.entities.push(id);
                }
                _ => {
                    return Err(ApiError::bad_request(
                        "each creature has one of `definition` and `entity`",
                    ));
                }
            }
        }
        if total > MOST_CREATURES {
            return Err(ApiError::bad_request(format!(
                "a fight weighed has at most {MOST_CREATURES} creatures, not {total}"
            )));
        }
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let party = match weigh.party {
            Some(p) => p,
            None => store
                .design_party(&user.id, &design.id)?
                .and_then(|v| StoredParty::deserialize(v).ok())
                .unwrap_or(PartyChoice::Design),
        };
        if let Some(why) = party_problem(game, &party) {
            return Err(ApiError::bad_request(why));
        }
        let mut left_out = Vec::new();
        let across = match &party {
            PartyChoice::Design => {
                weighed.party = g.played();
                None
            }
            PartyChoice::Library { characters } => {
                seat_library(
                    &mut g,
                    store,
                    &user,
                    &design,
                    characters,
                    &mut weighed,
                    &mut left_out,
                )?;
                None
            }
            PartyChoice::StandIn { count, set, across } => {
                weighed.stand_in = Some(StandIn {
                    count: *count,
                    set: set
                        .iter()
                        .map(|(k, v)| (k.clone(), charming_rpg_engine::world::Value::whole(*v)))
                        .collect(),
                });
                across.clone()
            }
        };
        let party_names: Vec<String> = weighed.party.iter().map(|id| g.name(*id)).collect();
        // A fight against nobody is no measure of one, but its creatures
        // are still worth what they are
        if weighed.party.is_empty() && weighed.stand_in.is_none() {
            let worth = g.worth_of(&weighed).map(|mut w| {
                w.budget.clear();
                w
            });
            return Ok(Json(super::no_nulls(json!({
                "why": "The party is empty, so there is nobody to measure it against.",
                "worth": worth,
                "party": party_names,
                "left_out": left_out,
            }))));
        }
        if let Some(a) = across {
            let mut table = Vec::new();
            let mut worth = None;
            for value in a.from..=a.to {
                if let Some(s) = weighed.stand_in.as_mut() {
                    s.set.insert(
                        a.attribute.clone(),
                        charming_rpg_engine::world::Value::whole(value),
                    );
                }
                let w = g.worth_of(&weighed);
                table.push(json!({
                    "value": value,
                    "difficulty": g.difficulty_of(&weighed),
                    "budget": w.as_ref().map(|w| &w.budget),
                }));
                worth = worth.or(w);
            }
            // The total is the same at every value; the budget is each row's
            let worth = worth.map(|mut w| {
                w.budget.clear();
                w
            });
            return Ok(Json(
                json!({ "table": table, "attribute": a.attribute, "worth": worth }),
            ));
        }
        Ok(Json(super::no_nulls(json!({
            "difficulty": g.difficulty_of(&weighed),
            "worth": g.worth_of(&weighed),
            "party": party_names,
            "left_out": left_out,
        }))))
    })
    .await
}

/// Keeps the party the design's fights are measured against.
pub(super) async fn set_party(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(party): Sent<PartyChoice>,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        // A design with errors is its game system alone, which says what
        // may stand in
        let (loaded, _) = worlds.design_graph(&user.id, &design)?;
        if let Some(why) = party_problem(&loaded.game, &party) {
            return Err(ApiError::bad_request(why));
        }
        let stored = StoredParty::serialize(&party, serde_json::value::Serializer)
            .map_err(|e| ApiError::failed(e.to_string()))?;
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        store.set_design_party(&user.id, &design.id, &stored)?;
        Ok(Json(super::no_nulls(json!({ "party": party }))))
    })
    .await
}
