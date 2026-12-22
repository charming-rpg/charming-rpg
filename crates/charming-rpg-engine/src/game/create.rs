//! The `create` effect: the rules making an entity in play (see Decks and making entities in docs/engine/decks.md). It
//! is made with nowhere to be, then moved, so it goes through what any move
//! does: what a container holds, how full it is, and where it lies in a deck.
//! What it makes can be kept up by a use, or last a while, and then goes
//! (see Keeping up what was made in docs/dsl/statuses.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::geometry::{Point, WallLine};
use charming_rpg_dsl::model::{BlockKind, CreateDef};

use super::edits::{NewEntity, refers_to};
use super::effects::{MovedBy, how_long, kept_by};
use super::tick::{Halt, TickRun, event_args};
use crate::eval::{DECKS, Eval, EvalError, Ref, Scope};
use crate::timeline::EntryKind;
use crate::world::{EntityId, Location, Made, Value};

/// How many entities one tick can make. Rules which go on making them are
/// also stopped by the limit on Passes, but one Pass can make a great many.
const MAX_CREATED: u32 = 1000;

/// A `create` whose arguments have been evaluated.
pub(super) struct PlannedCreate {
    definition: String,
    to: Ref,
    at: Option<Point>,
    /// For a barrier, the line it runs along, of which `at` is the start.
    line: Option<Vec<Point>>,
    values: BTreeMap<String, Value>,
    then: Option<String>,
    args: BTreeMap<String, Value>,
    sustain: Option<String>,
    lasts: Option<u64>,
    source: Option<EntityId>,
    /// Placed at the nearest free cell to `at`, if something is there, as a
    /// prepared encounter's creatures are (see The `encounter` block in
    /// MVP44.md).
    free_near: bool,
    /// Its name, in place of its definition's, as an encounter's creature
    /// with a `label` is named.
    name: Option<String>,
}

impl PlannedCreate {
    /// One made from `definition` in `to`, at the nearest free cell to `at`.
    pub(super) fn near(definition: String, to: Ref, at: Option<Point>) -> PlannedCreate {
        PlannedCreate {
            definition,
            to,
            at,
            line: None,
            values: BTreeMap::new(),
            then: None,
            args: BTreeMap::new(),
            sustain: None,
            lasts: None,
            source: None,
            free_near: true,
            name: None,
        }
    }

    /// Named `name`, in place of its definition's.
    pub(super) fn named(mut self, name: Option<String>) -> PlannedCreate {
        self.name = name;
        self
    }
}

pub(super) fn plan_create(
    eval: &Eval,
    create: &CreateDef,
    scope: &Scope,
) -> Result<PlannedCreate, Halt> {
    let definition = match eval.eval(&create.definition, scope)? {
        Value::Block {
            kind: BlockKind::Definition,
            name,
        } => name,
        other => {
            return Err(Halt::Error(EvalError {
                message: format!(
                    "`definition` needs a definition, but this is {}",
                    other.type_name()
                ),
                span: create.definition.span,
            }));
        }
    };
    let mut values = BTreeMap::new();
    for (name, e) in &create.values {
        values.insert(name.clone(), eval.eval(e, scope)?);
    }
    let args = match &create.then {
        Some(event) => event_args(eval, event, &create.args, scope)?,
        None => BTreeMap::new(),
    };
    let (at, line) = match &create.at {
        Some(e) => match eval.eval(e, scope)? {
            Value::Null => (None, None),
            Value::Point(p) => (Some(p), None),
            // A barrier's line (see Walls in docs/dsl/maps.md)
            Value::List(items) => {
                let points: Option<Vec<Point>> = items
                    .iter()
                    .map(|v| match v {
                        Value::Point(p) => Some(*p),
                        _ => None,
                    })
                    .collect();
                match points {
                    Some(points) if points.len() >= 2 => (points.first().copied(), Some(points)),
                    _ => {
                        return Err(Halt::Error(EvalError {
                            message: "`at` as a list is a barrier's line: two points or more"
                                .into(),
                            span: e.span,
                        }));
                    }
                }
            }
            other => {
                return Err(Halt::Error(EvalError {
                    message: format!("`at` needs a point, but this is {}", other.type_name()),
                    span: e.span,
                }));
            }
        },
        None => (None, None),
    };
    let lasts = how_long(eval, create.lasts.as_ref(), scope)?;
    let source = match &create.source {
        // A `source` which is written must be an entity, as for a status.
        Some(s) => match eval.eval(s, scope)? {
            Value::Entity(id) => Some(id),
            other => {
                return Err(Halt::Error(EvalError {
                    message: format!(
                        "`source` must be an entity, but this is {}",
                        other.type_name()
                    ),
                    span: s.span,
                }));
            }
        },
        None => match scope.get("self") {
            Some(Value::Entity(id)) => Some(*id),
            _ => None,
        },
    };
    Ok(PlannedCreate {
        definition,
        to: eval.reference(&create.to, scope)?,
        at,
        line,
        values,
        then: create.then.clone(),
        args,
        sustain: kept_by(
            eval,
            create.sustain.as_ref(),
            create.sustain_when.as_ref(),
            scope,
        )?,
        lasts,
        source,
        free_near: false,
        name: None,
    })
}

impl TickRun<'_> {
    /// A `create` among an action's or rule's effects: one kept up makes
    /// room for its use first, as a sustained status does.
    pub(super) fn create_kept(
        &mut self,
        create: PlannedCreate,
        actor: &Actor,
        cause: u64,
        span: Option<Span>,
    ) -> Result<(), Halt> {
        if let Some(sustain) = &create.sustain {
            let Some(source) = create.source else {
                return Err(Halt::Error(EvalError {
                    message: format!(
                        "what is made sustained as `{sustain}` needs a source to keep it up"
                    ),
                    span,
                }));
            };
            let sustain = sustain.clone();
            self.make_room(&sustain, source, actor, cause, span)?;
        }
        self.apply_create(create, actor, cause)
            .map_err(|e| Halt::Error(e.or_at(span)))
    }

    pub(super) fn apply_create(
        &mut self,
        create: PlannedCreate,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        self.make(create, actor, cause).map(|_| ())
    }

    /// Makes what `create` says, and gives its id: `None` where nothing is
    /// made, as in the module.
    pub(super) fn make(
        &mut self,
        create: PlannedCreate,
        actor: &Actor,
        cause: u64,
    ) -> Result<Option<EntityId>, EvalError> {
        if !DECKS {
            return Ok(None);
        }
        self.created += 1;
        if self.created > MAX_CREATED {
            return Err(format!(
                    "{MAX_CREATED} entities were made in one tick, the last from `{}`, so rules seem to be setting each other off",
                    create.definition
                ).into());
        }
        let new = NewEntity {
            key: None,
            name: create.name,
            description: None,
            entity_type: None,
            definition: Some(create.definition),
            location: None,
            values: create.values,
        };
        let holds = self
            .game
            .definition(new.definition.as_deref().unwrap_or_default())
            .map(|d| d.holds.clone())
            .unwrap_or_default();
        if create.line.is_some() {
            self.line_fits(new.definition.as_deref().unwrap_or_default(), &create.to)?;
        }
        // A zone it bears is one more on the map it goes to (see Zones in docs/dsl/maps.md).
        let bears = self
            .game
            .definition(new.definition.as_deref().unwrap_or_default())
            .is_some_and(|d| self.game.zone_of(&d.entity_type).is_some());
        if bears && let Ref::Entity(map) = &create.to {
            crate::zones::room_on(self.game, &self.world, *map)?;
        }
        let id = self.create_entity(new, actor, cause)?;
        // It acts for what made it, e.g. a zone it bears (see Origins in docs/dsl/rules.md).
        if let Some(origin) = self.origin_of(cause) {
            self.world.origins.insert(id, origin);
        }
        if create.sustain.is_some() || create.lasts.is_some() {
            self.keep_made(id, create.sustain, create.lasts, create.source);
        }
        // A barrier's line is on its map as it arrives, so what it sets off
        // there, as its zone appearing, finds it where it runs.
        if let (Some(points), Ref::Entity(map)) = (create.line, &create.to) {
            self.runs_along(id, *map, points, actor, cause);
        }
        let at = match (create.free_near, create.at, &create.to) {
            (true, Some(spot), Ref::Entity(map)) => {
                let eval = Eval::new(self.game, &self.world);
                crate::maps::nearest_free(&eval, *map, id, spot)?.or(Some(spot))
            }
            _ => create.at,
        };
        self.apply_move(id, Some(create.to), at, MovedBy::Rules, actor, cause)?;
        // What its definition holds, made with it (see Definitions in docs/dsl/definitions.md)
        for (holder, definitions) in holds {
            for d in definitions {
                let held = NewEntity {
                    key: None,
                    name: None,
                    description: None,
                    entity_type: None,
                    definition: Some(d),
                    location: None,
                    values: BTreeMap::new(),
                };
                let made = self.create_entity(held, actor, cause)?;
                let to = crate::eval::Ref::Holder(id, holder.clone());
                self.apply_move(made, Some(to), None, MovedBy::Rules, actor, cause)?;
            }
        }
        if let Some(event) = create.then {
            self.apply_emit(event, Some(id), create.args, actor, cause)?;
        }
        Ok(Some(id))
    }
}

impl TickRun<'_> {
    /// A line is for a barrier, made on a square or measured map, whose
    /// lines run between points; a hex map's run along the sides of cells.
    fn line_fits(&self, definition: &str, to: &Ref) -> Result<(), EvalError> {
        let ty = self
            .game
            .definition(definition)
            .map(|d| d.entity_type.clone());
        if ty.is_none_or(|t| self.game.barrier_of(&t).is_none()) {
            return Err(format!(
                "`at` is a line, which only a barrier runs along, and `{definition}` is not one"
            )
            .into());
        }
        let map = match to {
            Ref::Entity(m) => self.world.maps.get(m),
            _ => None,
        };
        if map.is_some_and(|m| matches!(m.def.grid, charming_rpg_dsl::geometry::Grid::Hex { .. })) {
            return Err(
                "a barrier made on a hex map runs along the sides of cells, so `at` must be a point"
                    .into(),
            );
        }
        Ok(())
    }

    /// A barrier just made runs along its line, which its map keeps, as a
    /// scenario's does, and the Timeline says where.
    fn runs_along(
        &mut self,
        id: EntityId,
        map: EntityId,
        points: Vec<Point>,
        actor: &Actor,
        cause: u64,
    ) {
        let Some(held) = self.world.maps.get_mut(&map) else {
            return;
        };
        let corners: Vec<String> = points
            .iter()
            .map(|p| format!("({}, {})", p.x, p.y))
            .collect();
        held.barriers.insert(id, WallLine::Points(points));
        let what = format!("{} runs along {}", self.name_of(id), corners.join(", "));
        self.push(
            actor,
            Some(cause),
            Some(id),
            EntryKind::MapChanged {
                map,
                what,
                secret: false,
            },
        );
    }

    /// Records what was just made as kept up, or lasting a while, in a use
    /// of its own, numbered by the entry which made it.
    fn keep_made(
        &mut self,
        id: EntityId,
        sustain: Option<String>,
        lasts: Option<u64>,
        source: Option<EntityId>,
    ) {
        let made_by =
            self.written.entries.iter().rev().find(|e| {
                e.target == Some(id) && matches!(e.kind, EntryKind::EntityCreated { .. })
            });
        let Some(use_id) = made_by.map(|e| e.id) else {
            return;
        };
        let now = *self.world.time.now;
        let source_name = source.map(|s| self.name_of(s)).unwrap_or_default();
        self.world.made.push(Made {
            id,
            use_id,
            source,
            source_name,
            sustain,
            started: now,
            due: lasts.map(|l| now.saturating_add(l)),
        });
    }

    /// Everything a use made goes, in the order made.
    pub(super) fn made_goes(&mut self, use_id: u64, actor: &Actor, cause: u64) -> Result<(), Halt> {
        let made: Vec<EntityId> = (self.world.made.iter())
            .filter(|m| m.use_id == use_id)
            .map(|m| m.id)
            .collect();
        for id in made {
            self.goes(id, actor, cause)?;
        }
        Ok(())
    }

    /// What was made whose time is up goes.
    pub(super) fn made_ran_out(&mut self, now: u64, cause: u64) -> Result<(), Halt> {
        let due: Vec<EntityId> = (self.world.made.iter())
            .filter(|m| m.due.is_some_and(|d| d <= now))
            .map(|m| m.id)
            .collect();
        for id in due {
            self.goes(id, &Actor::Engine, cause)?;
        }
        Ok(())
    }

    /// Something made goes, and nothing is left pointing at it, so it never
    /// halts the tick as a `remove` of something still named would: it
    /// leaves the order of turns, what it holds is put where it stood, an
    /// attribute which names it no longer does, and an event scheduled for
    /// it is dropped. Each is on the Timeline, caused by `cause`.
    fn goes(&mut self, id: EntityId, actor: &Actor, cause: u64) -> Result<(), Halt> {
        let Some(entity) = self.world.entity(id) else {
            return Ok(());
        };
        let stood = entity.location.clone();
        let fail = Halt::Error;
        self.leave_turns(id, cause)?;
        // What it holds, where it stood: on its map at its place, in what
        // held it, or nowhere.
        let held: Vec<EntityId> = (self.world.things())
            .filter(|e| e.location.as_ref().is_some_and(|l| l.parent() == id))
            .map(|e| e.id)
            .collect();
        let (to, at) = match &stood {
            Some(Location::Map { map, at }) => (Ref::Entity(*map), at.as_ref().map(|p| p.at)),
            Some(Location::Held { parent, holder }) => (
                match holder {
                    Some(h) => Ref::Holder(*parent, h.clone()),
                    None => Ref::Entity(*parent),
                },
                None,
            ),
            Some(Location::On { .. }) | None => (Ref::OffMap, None),
        };
        for thing in held {
            self.apply_move(thing, Some(to.clone()), at, MovedBy::Edit, actor, cause)
                .map_err(fail)?;
        }
        // What names it, in any attribute of anything else, instances
        // included.
        let naming: Vec<(EntityId, String, Value)> = (self.world.entities.iter())
            .filter(|e| e.id != id)
            .flat_map(|e| {
                e.stored
                    .iter()
                    .filter(|(_, v)| refers_to(v, id))
                    .map(move |(name, v)| (e.id, name.clone(), without(v, id)))
            })
            .collect();
        for (holder, name, value) in naming {
            self.change_attribute(holder, &name, None, value, actor, cause);
        }
        let (dropped, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut *self.world.time.queue)
            .into_iter()
            .partition(|s| s.target == Some(id) || s.args.values().any(|v| refers_to(v, id)));
        self.world.time.queue = kept.into();
        for s in dropped {
            self.push(
                actor,
                Some(cause),
                s.target,
                EntryKind::ScheduledDropped {
                    event: s.event,
                    due: s.due,
                },
            );
        }
        self.remove_entity(id, actor, cause).map_err(fail)
    }
}

/// A value with an entity taken out of it: `null` in its place, or gone
/// from a list.
fn without(value: &Value, id: EntityId) -> Value {
    match value {
        Value::Entity(e) if *e == id => Value::Null,
        Value::List(items) => Value::List(
            items
                .iter()
                .filter(|v| !matches!(v, Value::Entity(e) if *e == id))
                .map(|v| without(v, id))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), without(v, id)))
                .collect(),
        ),
        other => other.clone(),
    }
}
