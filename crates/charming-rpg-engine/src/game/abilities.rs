//! Abilities: what an entity has, ready or not, with uses left; learning,
//! forgetting, readying, granting from slots, and recovery (see Abilities in docs/dsl/abilities.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{
    BlockKind, DefinitionDef, GameDefinition, Given, GrantDef, RECOVERED, RollDef,
};
use serde::{Deserialize, Serialize};

use super::effects::whole_amount;
use super::tick::{Halt, TickRun, refill_value};
use super::{Game, GameError};
use crate::eval::{ABILITIES, Eval, EvalError, Scope};
use crate::storage::Storage;
use crate::timeline::EntryKind;
use crate::view::Viewer;
use crate::world::{Entity, EntityId, Known, Location, Value, World};

/// One ability, as the page lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityView {
    pub id: EntityId,
    /// Its kind, e.g. `spell`, and what the kind's list is called.
    pub kind: String,
    pub kind_label: String,
    pub name: String,
    pub description: String,
    pub ready: bool,
    /// What being ready is called, if the kind has `ready`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_label: Option<String>,
    /// Uses left, and of how many, if it has a limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses_left: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<u64>,
    /// What it came from, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// How many uses an ability has, if its kind limits them.
pub(crate) fn uses_of(
    game: &GameDefinition,
    world: &World,
    known: &Known,
) -> Result<Option<u64>, EvalError> {
    let Some(entity) = world.entity(known.id) else {
        return Ok(None);
    };
    let Some(uses) = game
        .ability_of(&entity.entity_type)
        .and_then(|a| a.uses.as_ref())
    else {
        return Ok(None);
    };
    // Read on the ability, with its holder, so uses can follow the holder's
    // level, e.g. as often as the proficiency bonus.
    let scope = Scope::of_self(Some(known.id)).with("holder", Value::Entity(known.holder));
    match Eval::new(game, world).eval(uses, &scope)? {
        Value::Null => Ok(None),
        n @ Value::Number(_) => whole_amount(&n, uses.span, "`uses`", 0).map(Some),
        other => Err(EvalError::new(
            uses.span,
            format!("`uses` must be a number, but this is {}", other.type_name()),
        )),
    }
}

/// Uses left: what it has, less what is spent. `None` for no limit.
pub(crate) fn uses_left(
    game: &GameDefinition,
    world: &World,
    known: &Known,
) -> Result<Option<u64>, EvalError> {
    Ok(uses_of(game, world, known)?.map(|u| u.saturating_sub(known.used)))
}

/// How many of a kind its holder can have ready at once, if its kind says.
fn ready_limit(
    game: &GameDefinition,
    world: &World,
    kind: &str,
    holder: EntityId,
) -> Result<Option<u64>, EvalError> {
    let Some(limit) = game
        .ability_of(kind)
        .and_then(|a| a.ready.as_ref())
        .and_then(|r| r.limit.as_ref())
    else {
        return Ok(None);
    };
    let scope = Scope::new().with("holder", Value::Entity(holder));
    match Eval::new(game, world).eval(limit, &scope)? {
        n @ Value::Number(_) => whole_amount(&n, limit.span, "`limit`", 0).map(Some),
        Value::Null => Ok(None),
        other => Err(EvalError::new(
            limit.span,
            format!(
                "`limit` must be a number, but this is {}",
                other.type_name()
            ),
        )),
    }
}

/// The kind of an ability's entity.
fn kind_of(world: &World, id: EntityId) -> Option<&str> {
    world.entity(id).map(|e| e.entity_type.as_str())
}

/// How many of a kind a holder has ready, of those it chose: granted ones
/// are always ready, and count for nothing.
fn ready_count(world: &World, holder: EntityId, kind: &str) -> u64 {
    let n = world
        .abilities
        .iter()
        .filter(|k| k.holder == holder && k.ready && !k.granted)
        .filter(|k| kind_of(world, k.id) == Some(kind))
        .count();
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Makes an ability's entity, on its holder, and notes it. Its attributes
/// come from its definition.
fn make_ability(
    game: &GameDefinition,
    world: &mut World,
    holder: EntityId,
    ability: &str,
    source: Option<EntityId>,
) -> Result<Known, EvalError> {
    let Some(def) = game.definition(ability) else {
        return Err(format!("there is no definition `{ability}`").into());
    };
    let kind = &def.entity_type;
    let Some(ab) = game.ability_of(kind) else {
        return Err(format!("`{ability}` is a {kind}, which is not an Ability Kind").into());
    };
    let Some(owner) = world.entity(holder) else {
        return Err(format!(
                "entity #{} no longer exists, so it cannot learn `{ability}`; something removed it before it learnt",
                holder.0
            ).into());
    };
    let owner_name = Eval::new(game, world).name_or_error(holder);
    if !game.is_a(&owner.entity_type, &ab.holder) {
        return Err(format!(
            "{owner_name} is a {}, and only a {} can have a {kind}",
            owner.entity_type, ab.holder
        )
        .into());
    }
    let id = world.new_entity_id();
    world.entities.insert(Entity {
        id,
        key: None,
        entity_type: kind.clone(),
        definition: Some(ability.to_string()),
        location: Some(Location::On { target: holder }),
        stored: BTreeMap::new(),
        name: def.display_name.clone(),
        description: def.description.clone(),
        number: None,
        sessions: 0,
    });
    let mut stored = BTreeMap::new();
    for a in game.attributes_of(kind) {
        let expr = def
            .values
            .iter()
            .find(|(n, _)| *n == a.name)
            .map(|(_, v)| v)
            .or(game.default_of(kind, &a.name));
        let value = match expr {
            Some(e) => Eval::new(game, world).eval(e, &Scope::of_self(Some(id)))?,
            None => Value::Null,
        };
        stored.insert(a.name.clone(), value);
    }
    if let Some(e) = world.entity_mut(id) {
        e.stored = stored;
    }
    let source_name = source
        .map(|s| Eval::new(game, world).name_or_error(s))
        .unwrap_or_default();
    Ok(Known {
        id,
        holder,
        ability: ability.to_string(),
        source,
        source_name,
        granted: false,
        ready: ab.ready.is_none(),
        used: 0,
    })
}

/// Adds an ability as a world starts, ready if its kind's `limit` has room
/// after those before it.
fn add_ready_in_turn(
    game: &GameDefinition,
    world: &mut World,
    mut known: Known,
) -> Result<(), GameError> {
    let kind = kind_of(world, known.id).unwrap_or_default().to_string();
    let limit =
        ready_limit(game, world, &kind, known.holder).map_err(|e| GameError::Setup(e.message))?;
    known.ready = limit.is_none_or(|l| ready_count(world, known.holder, &kind) < l);
    world.abilities.push(known);
    Ok(())
}

/// What characters made by choices learnt, each from what it holds in the
/// slot or container it came from, or by its name, with the uses spent, as
/// a library character taking a seat learns (see Abilities taking a seat in
/// docs/engine/characters.md), and ready as far as each kind's `limit` allows, in order.
pub(crate) fn learn_made(
    game: &GameDefinition,
    world: &mut World,
    entities: &[(EntityId, &[charming_rpg_dsl::model::LearntDef])],
) -> Result<(), GameError> {
    if !ABILITIES {
        return Ok(());
    }
    for (holder, learnt) in entities {
        for l in *learnt {
            let source = l.from.as_deref().and_then(|from| {
                let mut held = world.held(*holder, from);
                match &l.from_item {
                    Some(d) => held.find(|e| e.definition.as_deref() == Some(d.as_str())),
                    None => held.next(),
                }
                .map(|e| e.id)
            });
            let mut known = make_ability(game, world, *holder, &l.definition, source)
                .map_err(|e| GameError::Setup(super::error_text(game, &e)))?;
            if source.is_none()
                && let Some(name) = &l.from_name
            {
                known.source_name.clone_from(name);
            }
            known.used = l.used;
            add_ready_in_turn(game, world, known)?;
        }
    }
    Ok(())
}

/// The abilities the scenario's entities start with: their definition's,
/// then their own, ready as far as each kind's `limit` allows, in that
/// order. No Timeline entry: the world starts so.
pub(crate) fn start_abilities(
    game: &GameDefinition,
    world: &mut World,
    entities: &[(EntityId, Vec<String>)],
) -> Result<(), GameError> {
    if !ABILITIES {
        return Ok(());
    }
    for (holder, abilities) in entities {
        for ability in abilities {
            let known = make_ability(game, world, *holder, ability, None)
                .map_err(|e| GameError::Setup(super::error_text(game, &e)))?;
            add_ready_in_turn(game, world, known)?;
        }
    }
    grant_held(game, world).map_err(|e| GameError::Setup(super::error_text(game, &e)))?;
    Ok(())
}

/// The abilities the scenario's entities know and have not made ready, as
/// `learn` leaves one in play (see Abilities in docs/dsl/abilities.md): after
/// those they start with, so these never take a place in a kind's `limit`.
/// No Timeline entry: the world starts so.
pub(crate) fn start_known(
    game: &GameDefinition,
    world: &mut World,
    entities: &[(EntityId, &[String])],
) -> Result<(), GameError> {
    if !ABILITIES {
        return Ok(());
    }
    for (holder, abilities) in entities {
        for ability in *abilities {
            let mut known = make_ability(game, world, *holder, ability, None)
                .map_err(|e| GameError::Setup(super::error_text(game, &e)))?;
            known.ready = false;
            world.abilities.push(known);
        }
    }
    Ok(())
}

/// What is held in a slot grants, by holder, definition and what grants
/// it, in entity order. A grant goes to the nearest holder who can have it,
/// up through the slots each is held in, so a subclass in its class's slot
/// grants to the character holding the class (see Abilities in
/// DSL.md).
fn grants_wanted(game: &GameDefinition, world: &World) -> Vec<(EntityId, String, EntityId)> {
    let eval = Eval::new(game, world);
    let mut out = Vec::new();
    for item in world.things() {
        let Some(def) = item.definition.as_deref().and_then(|d| game.definition(d)) else {
            continue;
        };
        let gives_abilities = def
            .gives
            .iter()
            .any(|g| matches!(g.gives, Given::Ability(_)));
        if def.grants.is_empty() && def.progression.is_none() && !gives_abilities {
            continue;
        }
        let holders = granting_holders(game, world, &eval, item);
        if holders.is_empty() {
            continue;
        }
        let by_level = progression_grants(game, &eval, item, def);
        // A `grant` block's ability, while its `when` holds for the holder
        // it would reach (see What a definition gives in docs/dsl/abilities.md).
        let by_grant: Vec<String> = def
            .gives
            .iter()
            .filter_map(|g| match &g.gives {
                Given::Ability(a) => {
                    let kind = game
                        .definition(a)
                        .and_then(|d| game.ability_of(&d.entity_type))?;
                    let bearer = nearest_holder(game, world, &holders, &kind.holder)?;
                    grant_holds(&eval, g, item.id, bearer).then(|| a.clone())
                }
                Given::Status(_) => None,
            })
            .collect();
        for ability in def.grants.iter().chain(&by_level).chain(&by_grant) {
            let Some(kind) = game
                .definition(ability)
                .and_then(|d| game.ability_of(&d.entity_type))
            else {
                continue;
            };
            if let Some(holder) = nearest_holder(game, world, &holders, &kind.holder) {
                out.push((holder, ability.clone(), item.id));
            }
        }
    }
    out
}

/// The first of `holders`, nearest first, which is a `ty`.
pub(super) fn nearest_holder(
    game: &GameDefinition,
    world: &World,
    holders: &[EntityId],
    ty: &str,
) -> Option<EntityId> {
    holders.iter().copied().find(|h| {
        world
            .entity(*h)
            .is_some_and(|e| game.is_a(&e.entity_type, ty))
    })
}

/// Whether a `grant`'s `when` holds, with `self` the item and `bearer` the
/// one it would reach. One with none always holds; one which cannot be
/// worked out, or is not true, does not.
pub(super) fn grant_holds(eval: &Eval, grant: &GrantDef, item: EntityId, bearer: EntityId) -> bool {
    let Some(when) = &grant.when else {
        return true;
    };
    let scope = Scope::of_self(Some(item)).with("bearer", Value::Entity(bearer));
    matches!(eval.eval(when, &scope), Ok(Value::Bool(true)))
}

/// What a definition's progression grants an entity made from it: each
/// row of its table whose level is no more than the entity's, in the
/// table's order (see Abilities in docs/dsl/abilities.md). A level which cannot be
/// worked out, or is not a number, grants nothing; `charming-rpg check` holds
/// it to a number.
fn progression_grants(
    game: &GameDefinition,
    eval: &Eval,
    item: &Entity,
    def: &DefinitionDef,
) -> Vec<String> {
    let Some(p) = &def.progression else {
        return Vec::new();
    };
    let Some(table) = game.table(&p.table) else {
        return Vec::new();
    };
    let Ok(Value::Number(level)) = eval.eval(&p.level, &Scope::of_self(Some(item.id))) else {
        return Vec::new();
    };
    let (Some(key), Some(column)) = (table.column(&table.key), table.column(&p.column)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in &table.rows {
        let from = match row.range {
            Some((from, _)) => Some(from),
            None => row.cells.get(key).and_then(|k| k.number()),
        };
        if from.is_none_or(|from| from > level) {
            continue;
        }
        let Some(cell) = row.cells.get(column) else {
            continue;
        };
        let items: Vec<&charming_rpg_dsl::expr::Expr> = match &cell.kind {
            charming_rpg_dsl::expr::ExprKind::Array(items) => items.iter().collect(),
            _ => vec![cell],
        };
        for item in items {
            if let Some((_, path)) = item.path()
                && let [name] = path.as_slice()
            {
                out.push((*name).to_string());
            }
        }
    }
    out
}

/// Who what an item grants may go to, nearest first: what holds it in a
/// slot, what holds that in a slot, and so on up. Empty if it is not in a
/// slot, or the slot is closed. Each step up must be a slot too, or a
/// container which says it grants, as any other gives nothing (see Several classes in docs/engine/characters.md).
pub(super) fn granting_holders(
    game: &GameDefinition,
    world: &World,
    eval: &Eval,
    item: &Entity,
) -> Vec<EntityId> {
    let mut out = Vec::new();
    let mut at = item;
    // A place holds nothing in a slot, so the chain ends; the bound only
    // guards against a world which is not a tree.
    while out.len() < world.entities.len() {
        let Some(Location::Held {
            parent,
            holder: Some(slot),
        }) = &at.location
        else {
            break;
        };
        let Some(parent_entity) = world.entity(*parent) else {
            break;
        };
        let granting = game.slot_of(&parent_entity.entity_type, slot).is_some()
            || game
                .container_of(&parent_entity.entity_type, slot)
                .is_some_and(|c| c.grants);
        if !granting || eval.closed(*parent, slot) {
            break;
        }
        out.push(*parent);
        at = parent_entity;
    }
    out
}

/// Gives what slots grant, with no Timeline, as a world or a draft is made.
/// What is had already from the same source is not given again, as this
/// runs each time an entity is added.
pub(crate) fn grant_held(game: &GameDefinition, world: &mut World) -> Result<(), EvalError> {
    for (holder, ability, source) in grants_wanted(game, world) {
        let had = world.abilities.iter().any(|k| {
            k.granted && k.holder == holder && k.ability == ability && k.source == Some(source)
        });
        if had {
            continue;
        }
        let mut known = make_ability(game, world, holder, &ability, Some(source))?;
        known.granted = true;
        known.ready = true;
        world.abilities.push(known);
    }
    Ok(())
}

/// What a library character kept of an ability, which it has again as it
/// is learnt in a seat (see Abilities chosen as a character is made in docs/engine/characters.md).
#[derive(Debug, Clone, Default)]
pub(crate) struct Learnt {
    pub source: Option<EntityId>,
    /// What it came from, by name, where the character does not hold it.
    pub source_name: Option<String>,
    /// Uses spent since it last recovered.
    pub used: u64,
}

impl TickRun<'_> {
    /// `learn`: a new ability from its definition. Not ready, if its kind
    /// has `ready`.
    pub(super) fn learn(
        &mut self,
        ability: &str,
        holder: EntityId,
        source: Option<EntityId>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let learnt = Learnt {
            source,
            ..Learnt::default()
        };
        self.learn_as(ability, holder, &learnt, false, actor, cause)
    }

    /// Learns an ability for a library character taking a seat, or an edit
    /// of one: ready as far as its kind's `limit` allows, as abilities the
    /// world starts with are (see Abilities chosen as a character is made in docs/engine/characters.md).
    pub(super) fn learn_ready(
        &mut self,
        ability: &str,
        holder: EntityId,
        learnt: &Learnt,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        if !ABILITIES {
            return Ok(());
        }
        self.learn_as(ability, holder, learnt, true, actor, cause)
    }

    fn learn_as(
        &mut self,
        ability: &str,
        holder: EntityId,
        learnt: &Learnt,
        fill: bool,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let source = learnt.source;
        // The same ability from another source is another ability, e.g. a
        // cantrip from a race and from a class (see Abilities chosen as a character is made in docs/engine/characters.md). One whose
        // source is only a name is told apart by it.
        let same = |k: &Known| {
            k.source == source
                && (source.is_some()
                    || learnt.source_name.as_deref().unwrap_or_default() == k.source_name)
        };
        if self
            .world
            .abilities
            .iter()
            .any(|k| k.holder == holder && k.ability == ability && !k.granted && same(k))
        {
            return Err(format!(
                "{} already has {}",
                self.name_of(holder),
                game.definition(ability)
                    .and_then(|d| d.display_name.as_ref())
                    .map_or_else(
                        || ability.to_string(),
                        |n| Eval::new(game, &self.world)
                            .text(n, &Scope::new())
                            .unwrap_or_else(|_| ability.to_string())
                    )
            )
            .into());
        }
        let mut known = make_ability(game, &mut self.world, holder, ability, source)?;
        if fill && !known.ready {
            let kind = kind_of(&self.world, known.id)
                .unwrap_or_default()
                .to_string();
            // The limit may count what the holder has, this ability too: a
            // spell an origin feat gives is on top of those a class's table
            // allows, so a character with none by the table could ready it
            // only once it was had
            self.world.abilities.push(known.clone());
            let limit = ready_limit(game, &self.world, &kind, holder);
            self.world.abilities.pop();
            let limit = limit?;
            known.ready = limit.is_none_or(|l| ready_count(&self.world, holder, &kind) < l);
        }
        if source.is_none()
            && let Some(name) = &learnt.source_name
        {
            known.source_name.clone_from(name);
        }
        known.used = learnt.used;
        self.gained(known, actor, cause);
        Ok(())
    }

    fn gained(&mut self, known: Known, actor: &Actor, cause: u64) {
        let entry = EntryKind::AbilityGained {
            ability: known.ability.clone(),
            instance: known.id,
            source: known.source,
            source_name: (known.source.is_none() && !known.source_name.is_empty())
                .then(|| known.source_name.clone()),
            ready: known.ready,
            used: known.used,
        };
        let holder = known.holder;
        self.world.abilities.push(known);
        let id = self.push(actor, Some(cause), Some(holder), entry);
        self.last_change.insert(holder, id);
    }

    /// An ability whose source has been replaced, as an edit replaces a
    /// character's class, is learnt again from what replaced it, keeping
    /// whether it is ready and the uses spent (see Abilities chosen as a character is made in docs/engine/characters.md).
    pub(super) fn move_source(
        &mut self,
        id: EntityId,
        source: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(old) = self.world.ability(id).cloned() else {
            return Ok(());
        };
        let mut known = make_ability(
            self.game,
            &mut self.world,
            old.holder,
            &old.ability,
            Some(source),
        )?;
        known.ready = old.ready;
        known.used = old.used;
        self.lose(id, actor, cause);
        self.gained(known, actor, cause);
        Ok(())
    }

    /// `forget`, and anything which takes an ability away.
    pub(super) fn forget(
        &mut self,
        id: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(known) = self.world.ability(id) else {
            return Err("this is not an ability anyone has".into());
        };
        if known.granted {
            return Err(format!(
                "{} is granted by {}; take that away instead",
                self.name_of(id),
                known.source_name
            )
            .into());
        }
        self.lose(id, actor, cause);
        Ok(())
    }

    fn lose(&mut self, id: EntityId, actor: &Actor, cause: u64) {
        let Some(at) = self.world.abilities.iter().position(|k| k.id == id) else {
            return;
        };
        let known = self.world.abilities.remove(at);
        self.world.entities.retain(|e| e.id != id);
        let entry = self.push(
            actor,
            Some(cause),
            Some(known.holder),
            EntryKind::AbilityLost {
                ability: known.ability,
                instance: id,
            },
        );
        self.last_change.insert(known.holder, entry);
    }

    /// The abilities of an entity being removed go with it.
    pub(super) fn lose_all(&mut self, holder: EntityId, actor: &Actor, cause: u64) {
        if !ABILITIES {
            return;
        }
        let ids: Vec<EntityId> = self
            .world
            .abilities
            .iter()
            .filter(|k| k.holder == holder)
            .map(|k| k.id)
            .collect();
        for id in ids {
            self.lose(id, actor, cause);
        }
    }

    /// `prepare`: ready or not. Readying over the kind's `limit` is
    /// refused, and says what the limit is.
    pub(super) fn prepare(
        &mut self,
        id: EntityId,
        ready: bool,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let Some(known) = self.world.ability(id) else {
            return Err("this is not an ability anyone has".into());
        };
        if known.ready == ready {
            return Ok(());
        }
        let holder = known.holder;
        let kind = kind_of(&self.world, id).unwrap_or_default().to_string();
        let ab = game.ability_of(&kind);
        if known.granted || ab.is_some_and(|a| a.ready.is_none()) {
            return Err(format!("{} is always ready", self.name_of(id)).into());
        }
        if ready
            && let Some(limit) = ready_limit(game, &self.world, &kind, holder)?
            && ready_count(&self.world, holder, &kind) >= limit
        {
            let eval = Eval::new(game, &self.world);
            let label = ab
                .map(|a| eval.text(&a.label, &Scope::new()))
                .transpose()?
                .unwrap_or(kind);
            let ready_label = ab
                .and_then(|a| a.ready.as_ref())
                .map(|r| eval.text(&r.label, &Scope::new()))
                .transpose()?
                .unwrap_or_else(|| "ready".into());
            return Err(format!(
                "{} has {limit} of {limit} {label} {} already",
                self.name_of(holder),
                ready_label.to_lowercase()
            )
            .into());
        }
        let ability = known.ability.clone();
        if let Some(k) = self.world.abilities.iter_mut().find(|k| k.id == id) {
            k.ready = ready;
        }
        let entry = self.push(
            actor,
            Some(cause),
            Some(holder),
            EntryKind::AbilityReadied {
                ability,
                instance: id,
                ready,
            },
        );
        self.last_change.insert(holder, entry);
        Ok(())
    }

    /// The `use` effect: one use of an ability spent by a rule, a reaction
    /// or an action not for it. With no limit it spends nothing; with none
    /// left it is a mistake, as the effect's `when` should ask first.
    pub(super) fn use_ability(
        &mut self,
        id: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(known) = self.world.ability(id) else {
            return Err("this is not an ability anyone has".into());
        };
        let left = uses_left(self.game, &self.world, known)?;
        if left == Some(0) {
            return Err(format!(
                "{} has no uses left; give the effect `when = uses_left(...) > 0` to skip it then",
                self.name_of(id)
            )
            .into());
        }
        self.spend_use(id, actor, cause)
    }

    /// Spends one use of the ability an action is for, if it has a limit.
    /// None left refuses it, as the action is listed unavailable.
    pub(super) fn spend_use(
        &mut self,
        id: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let Some(known) = self.world.ability(id) else {
            return Err("this ability is no longer there".into());
        };
        let Some(left) = uses_left(game, &self.world, known)? else {
            return Ok(());
        };
        if left == 0 {
            return Err(format!("{} has no uses left", self.name_of(id)).into());
        }
        let (holder, ability) = (known.holder, known.ability.clone());
        if let Some(k) = self.world.abilities.iter_mut().find(|k| k.id == id) {
            k.used += 1;
        }
        self.push(
            actor,
            Some(cause),
            Some(holder),
            EntryKind::AbilityUsed {
                ability,
                instance: id,
                left: left - 1,
            },
        );
        Ok(())
    }

    /// `recover` with `ability`: one use of it back, the opposite of `use`.
    /// One with every use left, or no limit, gets nothing, and that is no
    /// error, as a `use` of one with no limit spends nothing.
    pub(super) fn recover_use(
        &mut self,
        id: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let Some(known) = self.world.ability(id) else {
            return Err("this is not an ability anyone has".into());
        };
        if known.used == 0 || uses_left(game, &self.world, known)?.is_none() {
            return Ok(());
        }
        let (holder, ability) = (known.holder, known.ability.clone());
        if let Some(k) = self.world.abilities.iter_mut().find(|k| k.id == id) {
            k.used -= 1;
        }
        let left = self
            .world
            .abilities
            .iter()
            .find(|k| k.id == id)
            .map(|k| uses_left(game, &self.world, k))
            .transpose()?
            .flatten()
            .unwrap_or(0);
        self.push(
            actor,
            Some(cause),
            Some(holder),
            EntryKind::UseRecovered {
                ability,
                instance: id,
                left,
            },
        );
        Ok(())
    }

    /// `recover`, for each target in turn: its `refill`, then the uses of
    /// its abilities whose kind recovers by it, then `engine.recovered`.
    pub(super) fn recover(
        &mut self,
        recovery: &str,
        targets: Vec<EntityId>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let Some(def) = game.recovery(recovery) else {
            return Err(format!("there is no recovery `{recovery}`").into());
        };
        for target in targets {
            let Some(entity) = self.world.entity(target) else {
                continue;
            };
            if !game.is_a(&entity.entity_type, &def.applies_to) {
                return Err(format!(
                    "{} is a {}, and `{recovery}` is for a {}",
                    self.name_of(target),
                    entity.entity_type,
                    def.applies_to
                )
                .into());
            }
            let entry = self.push(
                actor,
                Some(cause),
                Some(target),
                EntryKind::Recovered {
                    recovery: recovery.to_string(),
                },
            );
            // What fills again by this recovery, as a refill on events does,
            // before its own `refill` sets what it names
            let mut writes = Vec::new();
            {
                let eval = Eval::new(game, &self.world);
                let ty = self.world.entity(target).map(|e| e.entity_type.clone());
                for a in game.attributes_of(&ty.unwrap_or_default()) {
                    let named = a
                        .refill
                        .as_ref()
                        .is_some_and(|r| r.recovery.iter().any(|n| n == recovery));
                    if !named {
                        continue;
                    }
                    let stored = self
                        .world
                        .entity(target)
                        .and_then(|e| e.stored.get(&a.name));
                    if let Some(value) = refill_value(&eval, a, target, stored)
                        .map_err(|e| e.or_at(a.refill.as_ref().and_then(|r| r.span)))?
                        && stored != Some(&value)
                    {
                        writes.push((a.name.clone(), value));
                    }
                }
            }
            for (name, value) in writes {
                self.change_attribute(target, &name, None, value, actor, entry);
            }
            let mut values = Vec::new();
            for (attr, e) in &def.refill {
                let value = Eval::new(game, &self.world).eval(e, &Scope::of_self(Some(target)))?;
                values.push((attr.clone(), value));
            }
            for (attr, value) in values {
                let at = crate::eval::Ref::Attribute(target, attr);
                self.apply_set(at, value, actor, entry)?;
            }
            // Each ability's uses: as its definition's recharges say, or
            // all back if it has none and its kind recovers by this (see
            // Abilities in docs/dsl/abilities.md)
            let mut giving: Vec<(EntityId, Option<&Expr>)> = Vec::new();
            for k in self.world.abilities_of(target) {
                let Some(entity) = self.world.entity(k.id) else {
                    continue;
                };
                let recharges = entity
                    .definition
                    .as_deref()
                    .and_then(|d| game.definition(d))
                    .map(|d| d.recharge.as_slice())
                    .unwrap_or_default();
                if recharges.is_empty() {
                    let recovers = game
                        .ability_of(&entity.entity_type)
                        .is_some_and(|a| a.recovers.iter().any(|r| r == recovery));
                    if recovers {
                        giving.push((k.id, None));
                    }
                }
                for r in recharges
                    .iter()
                    .filter(|r| r.recovery.as_deref() == Some(recovery))
                {
                    giving.push((k.id, r.gives.as_ref()));
                }
            }
            for (id, gives) in giving {
                // A number is given as it is; dice are rolled
                let back = match gives {
                    None => None,
                    Some(e) => {
                        match Eval::new(game, &self.world).eval(e, &Scope::of_self(Some(target)))? {
                            Value::Number(n) => Some(
                                n.to_string()
                                    .parse::<i64>()
                                    .ok()
                                    .and_then(|n| u64::try_from(n).ok())
                                    .unwrap_or(0),
                            ),
                            _ => Some(self.recharge_roll(e, target, entry)?),
                        }
                    }
                };
                if let Some(k) = self.world.abilities.iter_mut().find(|k| k.id == id) {
                    k.used = match back {
                        None => 0,
                        Some(n) => k.used.saturating_sub(n),
                    };
                }
            }
            self.last_change.insert(target, entry);
            let args = BTreeMap::from([(
                "recovery".to_string(),
                Value::block(BlockKind::Recovery, recovery),
            )]);
            self.apply_emit(RECOVERED.into(), Some(target), args, actor, entry)?;
        }
        Ok(())
    }

    /// Gives and takes what slots grant, at the end of each Pass, as `until`
    /// is checked. Each change is caused by what last changed the holder.
    pub(super) fn check_grants(&mut self) -> Result<(), Halt> {
        if !ABILITIES {
            return Ok(());
        }
        let game = self.game;
        let has_grants = game
            .definitions
            .iter()
            .any(|d| !d.grants.is_empty() || !d.gives.is_empty());
        if !has_grants && !self.world.abilities.iter().any(|k| k.granted) {
            return Ok(());
        }
        let wanted = grants_wanted(game, &self.world);
        let gone: Vec<(EntityId, EntityId)> = self
            .world
            .abilities
            .iter()
            .filter(|k| k.granted)
            .filter(|k| {
                !wanted
                    .iter()
                    .any(|(h, a, s)| *h == k.holder && *a == k.ability && Some(*s) == k.source)
            })
            .map(|k| (k.id, k.holder))
            .collect();
        for (id, holder) in gone {
            let cause = self.cause_for(holder);
            self.lose(id, &Actor::Engine, cause);
        }
        for (holder, ability, source) in wanted {
            let there = self.world.abilities.iter().any(|k| {
                k.granted && k.holder == holder && k.ability == ability && k.source == Some(source)
            });
            if there {
                continue;
            }
            let cause = self.cause_for(holder);
            let mut known = make_ability(game, &mut self.world, holder, &ability, Some(source))
                .map_err(Halt::Error)?;
            known.granted = true;
            known.ready = true;
            self.gained(known, &Actor::Engine, cause);
        }
        Ok(())
    }

    /// An action's ability's use, and its costs, paid as it is taken, before
    /// its rolls. They are not given back if it fails. Says how it was paid:
    /// "" for its own costs, or the name of the `instead` which paid, the
    /// first which could (see Costs in docs/dsl/abilities.md).
    pub(super) fn pay_for(
        &mut self,
        action: &charming_rpg_dsl::model::ActionDef,
        scope: &Scope,
        player: Option<EntityId>,
        actor: &Actor,
        cause: u64,
    ) -> Result<String, Halt> {
        if !ABILITIES {
            return Ok(String::new());
        }
        if action.ability.is_some()
            && let Some(Value::Entity(id)) = scope.get(charming_rpg_dsl::model::SOURCE)
        {
            self.spend_use(*id, actor, cause)?;
        }
        if action.costs.is_empty() {
            return Ok(String::new());
        }
        let Some(player) = player else {
            return Ok(String::new());
        };
        let ways = std::iter::once(("", &action.costs))
            .chain(action.instead.iter().map(|w| (w.name.as_str(), &w.costs)));
        for (name, costs) in ways {
            if let Some(left) = self.costs_left(costs, player, scope)? {
                self.pay(left, player, actor, cause, action.span)?;
                return Ok(name.to_string());
            }
        }
        Err(Halt::Error(EvalError::new(
            action.span,
            format!("{} cannot pay for this", self.name_of(player)),
        )))
    }

    /// What last changed an entity, or the latest entry, as a `becomes` is.
    fn cause_for(&self, id: EntityId) -> u64 {
        self.last_change
            .get(&id)
            .copied()
            .or_else(|| self.written.entries.last().map(|e| e.id))
            .unwrap_or(0)
    }
}

impl<S: Storage> Game<S> {
    /// The label of the ability kind `id` is of, e.g. "Features", as its
    /// sheet lists it under; `None` for what is no ability.
    pub fn ability_kind_label(&self, id: EntityId) -> Option<String> {
        let entity = self.world.entity(id)?;
        let ab = self.game.ability_of(&entity.entity_type)?;
        Eval::new(&self.game, &self.world)
            .text(&ab.label, &Scope::of_self(Some(id)))
            .ok()
    }

    /// The abilities an entity has, in the order gained, as `viewer` may
    /// see them.
    pub fn abilities_of(&self, holder: EntityId, viewer: Viewer) -> Vec<AbilityView> {
        if !ABILITIES {
            return Vec::new();
        }
        self.world
            .abilities
            .iter()
            .filter(|k| k.holder == holder && self.can_see(k.id, viewer))
            .filter_map(|k| ability_view(&self.game, &self.world, k))
            .collect()
    }
}

/// One ability as the page lists it, if it is one.
pub(crate) fn ability_view(
    game: &GameDefinition,
    world: &World,
    known: &Known,
) -> Option<AbilityView> {
    let eval = Eval::new(game, world);
    let entity = world.entity(known.id)?;
    let ab = game.ability_of(&entity.entity_type)?;
    let scope = Scope::of_self(Some(known.id));
    let text = |e: &charming_rpg_dsl::expr::Expr| eval.text(e, &scope).unwrap_or_default();
    Some(AbilityView {
        id: known.id,
        kind: entity.entity_type.clone(),
        kind_label: text(&ab.label),
        name: eval.name(known.id).unwrap_or_default(),
        description: eval.description(known.id).unwrap_or_default(),
        ready: known.ready,
        ready_label: ab.ready.as_ref().map(|r| {
            eval.text(
                &r.label,
                &Scope::new().with("holder", Value::Entity(known.holder)),
            )
            .unwrap_or_default()
        }),
        uses_left: uses_left(game, world, known).ok().flatten(),
        uses: uses_of(game, world, known).ok().flatten(),
        // As it is called now, or as it was, once it has gone, or where
        // only its name came with a library character.
        source: match known.source {
            Some(s) if world.entity(s).is_some() => {
                Some(eval.name(s).unwrap_or_else(|_| known.source_name.clone()))
            }
            _ if !known.source_name.is_empty() => Some(known.source_name.clone()),
            _ => None,
        },
    })
}

/// The abilities a draft's character has, all or one kind's, for its sheet,
/// which has no world in play to ask (see Abilities chosen as a character is made in docs/engine/characters.md).
pub(crate) fn draft_abilities(
    game: &GameDefinition,
    world: &World,
    of: EntityId,
    kind: Option<&str>,
) -> Vec<AbilityView> {
    world
        .abilities
        .iter()
        .filter(|k| k.holder == of)
        .filter(|k| {
            kind.is_none_or(|kind| {
                world
                    .entity(k.id)
                    .is_some_and(|e| game.is_a(&e.entity_type, kind))
            })
        })
        .filter_map(|k| ability_view(game, world, k))
        .collect()
}

impl TickRun<'_> {
    /// Rolls what a recharge gives back, or rolls to see if it does, on the
    /// Timeline as any roll is, caused by `cause`: how many uses, 0 or more.
    pub(super) fn recharge_roll(
        &mut self,
        dice: &Expr,
        holder: EntityId,
        cause: u64,
    ) -> Result<u64, EvalError> {
        let r = RollDef {
            name: "recharge".to_string(),
            dice: Some(dice.clone()),
            span: dice.span,
            ..RollDef::default()
        };
        let scope = Scope::of_self(Some(holder));
        let record = match self.roll(&r, &scope, &Actor::Engine, cause, Some(holder)) {
            Ok(record) => record,
            Err(Halt::Error(e)) => return Err(e),
            Err(_) => {
                return Err("a recharge's roll could not be made".into());
            }
        };
        let total = record.total.to_string().parse::<i64>().unwrap_or(0);
        Ok(u64::try_from(total).unwrap_or(0))
    }

    /// Recharges by an event sent to an entity: each of its abilities, used
    /// at all, whose definition recharges on that event rolls, and has every
    /// use back on `needs` or more (see Abilities in docs/dsl/abilities.md).
    pub(super) fn recharge_on(
        &mut self,
        event: &str,
        target: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(holder) = target else {
            return Ok(());
        };
        let mut rolls = Vec::new();
        for k in self
            .world
            .abilities
            .iter()
            .filter(|k| k.holder == holder && k.used > 0)
        {
            let Some(def) = self
                .world
                .entity(k.id)
                .and_then(|e| e.definition.as_deref())
                .and_then(|d| game.definition(d))
            else {
                continue;
            };
            for r in def
                .recharge
                .iter()
                .filter(|r| r.on.as_deref() == Some(event))
            {
                if let (Some(roll), Some(needs)) = (&r.roll, &r.needs) {
                    rolls.push((k.id, roll, needs));
                }
            }
        }
        for (id, roll, needs) in rolls {
            let rolled = self
                .recharge_roll(roll, holder, cause)
                .map_err(|e| e.or_at(roll.span))?;
            let needs = Eval::new(game, &self.world).eval(needs, &Scope::of_self(Some(holder)))?;
            let needed = match needs {
                Value::Number(n) => n.to_string().parse::<i64>().unwrap_or(i64::MAX),
                _ => i64::MAX,
            };
            if i64::try_from(rolled).unwrap_or(0) >= needed
                && let Some(k) = self.world.abilities.iter_mut().find(|k| k.id == id)
            {
                k.used = 0;
            }
        }
        Ok(())
    }
}
