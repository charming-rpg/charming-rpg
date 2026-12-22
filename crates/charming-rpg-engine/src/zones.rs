//! What carries a zone, and what it covers now (see Zones in docs/dsl/maps.md). The rules
//! fire a zone's triggers (in `game`); what reads the map, its terrain and
//! what stops movement and the senses, reads what a zone covers too.

use std::collections::BTreeSet;

use charming_rpg_dsl::geometry::{Measure, Point, Segment};
use charming_rpg_dsl::model::{BlockKind, Coverage, GameDefinition, MAX_ZONES, ZoneDef};

use crate::eval::{Eval, EvalError, Scope};
use crate::world::{EntityId, Value, World};

/// What carries a zone, and where it stands.
pub(crate) struct Carrier<'g> {
    /// The entity, or the status's instance.
    pub(crate) key: EntityId,
    /// What the zone is around: the entity, or the instance's target.
    pub(crate) bearer: EntityId,
    /// The instance, and where it came from, for a status's zone.
    pub(crate) instance: Option<(EntityId, Option<EntityId>)>,
    pub(crate) zone: &'g ZoneDef,
    /// The type or status which declares the zone, for its triggers' names.
    pub(crate) declared: &'g str,
}

impl Carrier<'_> {
    /// What the zone's expressions read: `self` the bearer, and on a status
    /// its `instance` and `source`.
    pub(crate) fn scope(&self) -> Scope {
        let scope = Scope::of_self(Some(self.bearer));
        match self.instance {
            Some((instance, source)) => scope
                .with("instance", Value::Entity(instance))
                .with("source", source.map_or(Value::Null, Value::Entity)),
            None => scope,
        }
    }

    /// Where a status it gives comes from: the status's source, or else the
    /// bearer.
    pub(crate) fn source(&self) -> EntityId {
        self.instance.and_then(|(_, s)| s).unwrap_or(self.bearer)
    }
}

/// Every zone, carried by an entity in entity order, then by statuses'
/// instances in the order they started, whose bearer stands on a map with
/// positions, or is held by what does.
pub(crate) fn carriers<'g>(game: &'g GameDefinition, world: &World) -> Vec<Carrier<'g>> {
    let mut out = Vec::new();
    if game.entity_types.iter().any(|t| t.zone.is_some()) {
        for e in world.things() {
            let declared = game
                .type_chain(&e.entity_type)
                .into_iter()
                .find(|t| t.zone.is_some());
            if let Some(t) = declared
                && let Some(zone) = &t.zone
                && world.position(e.id).is_some()
            {
                out.push(Carrier {
                    key: e.id,
                    bearer: e.id,
                    instance: None,
                    zone,
                    declared: &t.name,
                });
            }
        }
    }
    if game.statuses.iter().any(|s| s.zone.is_some()) {
        for i in &world.instances {
            if let Some(def) = game.status(&i.status)
                && let Some(zone) = &def.zone
                && world.position(i.target).is_some()
            {
                out.push(Carrier {
                    key: i.id,
                    bearer: i.target,
                    instance: Some((i.id, i.source)),
                    zone,
                    declared: &def.name,
                });
            }
        }
    }
    out
}

/// The map a zone is on and what it covers there, or none: its bearer is
/// on no map with positions, or its `area` reads as `null`. An `area` may be
/// one area or region, or a list of them, e.g. `along` a wall. A region is
/// its cells on the bearer's map, and nothing on a map which has none of
/// that name.
pub(crate) fn cover(
    eval: &Eval,
    c: &Carrier,
) -> Result<Option<(EntityId, Vec<Coverage>)>, EvalError> {
    let Some(map) = eval.world.map_of(eval.game, c.bearer) else {
        return Ok(None);
    };
    let Some(held) = eval.world.maps.get(&map) else {
        return Ok(None);
    };
    let wrong = |v: &Value| {
        EvalError::new(
            c.zone.area.span,
            format!(
                "a zone's `area` must be an area or a region, or a list of them, but this is {}",
                v.type_name()
            ),
        )
    };
    let one = |v: &Value| -> Result<Option<Coverage>, EvalError> {
        match v {
            Value::Area(area) => Ok(Some(Coverage::Area(*area))),
            Value::Block {
                kind: BlockKind::Region,
                name,
            } => Ok(held
                .def
                .regions
                .iter()
                .find(|r| r.name == *name)
                .map(|r| r.covers.clone())),
            other => Err(wrong(other)),
        }
    };
    let covers = match eval.eval(&c.zone.area, &c.scope())? {
        Value::Null => return Ok(None),
        Value::List(items) => {
            let mut out = Vec::new();
            for v in &items {
                out.extend(one(v)?);
            }
            out
        }
        other => one(&other)?.into_iter().collect(),
    };
    Ok(Some((map, covers)))
}

/// Whether any of what a zone covers takes in a point.
pub(crate) fn covers(covers: &[Coverage], measure: &Measure, p: Point) -> bool {
    covers.iter().any(|c| crate::maps::covers(c, measure, p))
}

/// The cells a zone covers, each once, in order.
pub(crate) fn cells(covers: &[Coverage], measure: &Measure) -> BTreeSet<Point> {
    covers
        .iter()
        .flat_map(|c| match c {
            Coverage::Cells(cells) => cells.clone(),
            Coverage::Area(area) => measure.covered(area),
        })
        .collect()
}

/// Whether a game has any zone which says something of the map: terrain, or
/// what it stops. Nothing is worked out for one which has none.
fn shapes_the_map(game: &GameDefinition, terrain: bool) -> bool {
    let says = |z: &Option<ZoneDef>| {
        z.as_ref().is_some_and(|z| {
            if terrain {
                z.terrain.is_some()
            } else {
                z.stops.is_some()
            }
        })
    };
    game.entity_types.iter().any(|t| says(&t.zone)) || game.statuses.iter().any(|s| says(&s.zone))
}

/// The names zones on `map` add to a point's terrain, in the order of their
/// carriers.
pub(crate) fn terrain_at(
    eval: &Eval,
    map: EntityId,
    measure: &Measure,
    at: Point,
) -> Result<Vec<String>, EvalError> {
    let mut out = Vec::new();
    if !shapes_the_map(eval.game, true) {
        return Ok(out);
    }
    for c in carriers(eval.game, eval.world) {
        let Some(terrain) = &c.zone.terrain else {
            continue;
        };
        let Some((on, areas)) = eval.deeper(None, || cover(eval, &c))? else {
            continue;
        };
        if on == map && covers(&areas, measure, at) {
            out.extend(eval.deeper(None, || names(eval, terrain, &c))?);
        }
    }
    Ok(out)
}

/// The edges of every cell a zone on `map` covers, of those which stop
/// `what`: no line into, out of or across such a zone is clear.
pub(crate) fn lines_stopping(
    eval: &Eval,
    map: EntityId,
    measure: &Measure,
    what: &str,
    stops: impl Fn(&[String], &str) -> bool,
) -> Result<Vec<Segment>, EvalError> {
    let mut out = Vec::new();
    if !shapes_the_map(eval.game, false) {
        return Ok(out);
    }
    for c in carriers(eval.game, eval.world) {
        let Some(stopping) = &c.zone.stops else {
            continue;
        };
        if !stops(&eval.deeper(None, || names(eval, stopping, &c))?, what) {
            continue;
        }
        let Some((on, areas)) = eval.deeper(None, || cover(eval, &c))? else {
            continue;
        };
        if on != map {
            continue;
        }
        for cell in cells(&areas, measure) {
            out.extend(measure.grid.outline(cell));
        }
    }
    Ok(out)
}

/// Whether one more zone may come into play on `map`: there are fewer than
/// `MAX_ZONES` there now, and an error saying so if not (see Zones in docs/dsl/maps.md).
pub(crate) fn room_on(
    game: &GameDefinition,
    world: &World,
    map: EntityId,
) -> Result<(), EvalError> {
    let on = carriers(game, world)
        .iter()
        .filter(|c| world.map_of(game, c.bearer) == Some(map))
        .count();
    if on >= MAX_ZONES {
        return Err(format!(
            "a map can have at most {MAX_ZONES} zones in play, and this would be one more"
        )
        .into());
    }
    Ok(())
}

/// A zone's `terrain` or `stops`, as names, read with `self` its bearer.
/// Nothing for `null`.
pub(crate) fn names(
    eval: &Eval,
    e: &charming_rpg_dsl::expr::Expr,
    c: &Carrier,
) -> Result<Vec<String>, EvalError> {
    let wrong = |v: &Value| {
        EvalError::new(
            e.span,
            format!("this must be a list of names, not {}", v.type_name()),
        )
    };
    crate::maps::names_in(eval.eval(e, &c.scope())?, wrong)
}
