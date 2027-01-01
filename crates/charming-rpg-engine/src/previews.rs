//! What a viewer can work out for themselves on a map: routes, measuring,
//! areas, and where an action can be aimed (see Map previews in docs/page/maps.md).
//!
//! Everything here works from a [`Known`], and an [`Eval`] reading what it
//! says. The server gets those from the world, and the module in the browser
//! makes them from `GET /maps/{map}` and a [`Plan`], so the two run the same
//! code on the same map, and neither can say more than the viewer may know.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::builtins::Builtin;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind, TemplatePart};
use charming_rpg_dsl::geometry::{Area, Grid, Measure, Point, Token};
use charming_rpg_dsl::model::{
    AreaDef, FogMode, FunctionDef, GameDefinition, MapDef, PathDef, PointDef, STOPS_MOVE,
    STOPS_SENSES, SpaceDef, SpaceWords, TerrainDef, Wants,
};
use charming_rpg_dsl::paths::{
    KnownMap, Reach, RouteStep, clear_between, cut_off, route_steps, search,
};
use serde::{Deserialize, Serialize};

use crate::eval::{Eval, EvalError, Scope};
use crate::map_view::{AreaModel, At, MapModel, Measured, Seen};
use crate::maps::{self, KNOWN_HEIGHT, KNOWN_SIZE, Known, Map};
use crate::world::{Entity, EntityId, Location, Placement, Value, World};

/// Either what is accepted, or why not, in words for the player.
pub(crate) type Refusable<T> = Result<Result<T, String>, EvalError>;

/// The values of the inputs chosen before an area or a point, which its
/// `shape`, `range`, `from` and `where` read as `input.<name>` (see Inputs
/// from a client in docs/dsl/actions.md).
pub type Earlier = BTreeMap<String, Value>;

/// `self`, and the inputs chosen so far.
fn of_mover(mover: EntityId, inputs: &Earlier) -> Scope {
    Scope::of_self(Some(mover)).with("input", Value::Object(inputs.clone()))
}

/// What the module needs to preview an action, sent with the action if all it
/// reads is what the mover's player may see (see Map previews in docs/page/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// Only what a preview reads of the action's input.
    pub wants: Wants,
    /// The attributes of the mover that reads, with their values.
    pub values: BTreeMap<String, Value>,
    /// The functions of the game system that reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<FunctionDef>,
}

/// What `each` is, for what an expression can read of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Each {
    /// A step of a path.
    Step,
    /// A point chosen.
    Point,
    /// What stands on a point chosen, if anything.
    Standing,
}

/// What expressions read, found by looking at them. It is only of use if
/// every expression could be looked through: anything else needs the server.
pub(crate) struct Reads<'a> {
    game: &'a GameDefinition,
    /// Attributes of `self`, stored or derived, as written.
    pub(crate) attributes: BTreeSet<String>,
    pub(crate) functions: BTreeSet<String>,
    /// All the text written in them, which goes to the browser with them.
    pub(crate) words: BTreeSet<String>,
    /// All the places written in them, in the same way.
    pub(crate) places: BTreeSet<Point>,
    /// A function reads what a preview cannot.
    unreadable: bool,
    locals: Vec<String>,
}

impl<'a> Reads<'a> {
    pub(crate) fn new(game: &'a GameDefinition) -> Self {
        Reads {
            game,
            attributes: BTreeSet::new(),
            functions: BTreeSet::new(),
            words: BTreeSet::new(),
            places: BTreeSet::new(),
            unreadable: false,
            locals: Vec::new(),
        }
    }

    fn all(&mut self, items: &[Expr], each: Option<Each>, function: bool) -> bool {
        items.iter().all(|e| self.look(e, each, function))
    }

    fn parts(&mut self, parts: &[TemplatePart], each: Option<Each>, function: bool) -> bool {
        parts.iter().all(|part| match part {
            TemplatePart::Literal(text) => {
                self.words.insert(text.clone());
                true
            }
            TemplatePart::Interp(e) => self.look(e, each, function),
            TemplatePart::If {
                cond,
                then,
                otherwise,
            } => {
                self.look(cond, each, function)
                    && self.parts(then, each, function)
                    && self.parts(otherwise, each, function)
            }
            TemplatePart::For { .. } => false,
        })
    }

    /// Whether an expression can be run on what a preview holds. `function`
    /// says it is inside a function, which reads only its parameters.
    fn look(&mut self, e: &Expr, each: Option<Each>, function: bool) -> bool {
        match &e.kind {
            ExprKind::Null | ExprKind::Bool(_) | ExprKind::Number(_) => true,
            ExprKind::String(text) => {
                self.words.insert(text.clone());
                true
            }
            ExprKind::Template(parts) => self.parts(parts, each, function),
            ExprKind::Array(items) => self.all(items, each, function),
            ExprKind::Object(fields) => fields.iter().all(|(_, v)| self.look(v, each, function)),
            ExprKind::Var(name) => {
                self.locals.contains(name)
                    || (name == "self" && !function)
                    || (name == "each" && each.is_some())
                    || (name == "param" && function)
            }
            ExprKind::GetAttr(owner, attribute) => {
                self.look_at_attribute(owner, attribute, each, function)
            }
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
                self.look(a, each, function) && self.look(b, each, function)
            }
            ExprKind::Unary(_, inner) => self.look(inner, each, function),
            ExprKind::Cond(a, b, c) => {
                self.look(a, each, function)
                    && self.look(b, each, function)
                    && self.look(c, each, function)
            }
            ExprKind::Call(name, args) => {
                if let Some(f) = self.game.function(name) {
                    // Looked through once, whatever else is said of the call,
                    // as `optional` may look at it twice.
                    if self.functions.insert(name.clone()) && !self.look(&f.value, None, true) {
                        self.unreadable = true;
                    }
                    return self.all(args, each, function);
                }
                if let ("point", [x, y]) = (name.as_str(), args.as_slice())
                    && let (ExprKind::Number(x), ExprKind::Number(y)) = (&x.kind, &y.kind)
                {
                    self.places.insert(Point::new(*x, *y));
                }
                // Those which read the world are not run by a preview
                Builtin::named(name).is_some_and(Builtin::is_pure) && self.all(args, each, function)
            }
            ExprKind::For {
                var,
                collection,
                value,
                cond,
                index,
            } => {
                let ok = self.look(collection, each, function);
                let before = self.locals.len();
                self.locals.push(var.clone());
                self.locals.extend(index.iter().cloned());
                let inner = self.look(value, each, function)
                    && cond.as_ref().is_none_or(|c| self.look(c, each, function));
                self.locals.truncate(before);
                ok && inner
            }
        }
    }

    fn look_at_attribute(
        &mut self,
        owner: &Expr,
        attribute: &str,
        each: Option<Each>,
        function: bool,
    ) -> bool {
        match &owner.kind {
            ExprKind::Var(root) if root == "self" && !function => {
                self.attributes.insert(attribute.to_string());
                true
            }
            ExprKind::Var(root) if root == "param" && function => true,
            ExprKind::Var(root) if root == "each" => match each {
                Some(Each::Step) => matches!(attribute, "from" | "to" | "distance" | "terrain"),
                Some(Each::Point) => matches!(attribute, "x" | "y"),
                _ => false,
            },
            // The parts of a point, whatever gave it.
            _ if matches!(attribute, "x" | "y") => self.look(owner, each, function),
            _ => false,
        }
    }

    fn optional(&mut self, e: Option<&Expr>, each: Option<Each>) -> bool {
        e.is_none_or(|e| self.look(e, None, false) || self.look(e, each, false))
    }

    /// Looks through what a preview of this input reads, and gives that part
    /// of it, or `None` if it reads what a preview cannot.
    pub(crate) fn input(&mut self, wants: &Wants) -> Option<Wants> {
        let ok = match wants {
            Wants::Path(def) => {
                self.optional(def.limit.as_ref(), None)
                    && self.optional(def.cost.as_ref(), Some(Each::Step))
            }
            Wants::Point(def) => {
                self.optional(def.from.as_ref(), None)
                    && self.optional(def.range.as_ref(), None)
                    && self.optional(def.filter.as_ref(), Some(Each::Standing))
            }
            Wants::Area(def) => {
                self.words.extend(def.needs.clone());
                self.words.extend(def.blocked_by.iter().cloned());
                self.look(&def.shape, Some(Each::Point), false)
                    && self.optional(def.from.as_ref(), None)
                    && self.optional(def.range.as_ref(), None)
            }
        };
        (ok && !self.unreadable).then(|| match wants {
            Wants::Path(def) => Wants::Path(PathDef {
                through: None,
                ..def.clone()
            }),
            // The question is the server's to work out, as it reads who the
            // area catches by their sides
            Wants::Area(def) => Wants::Area(AreaDef {
                ask: None,
                ..def.clone()
            }),
            other => other.clone(),
        })
    }

    /// Whether all the text and places written in what was looked through
    /// are things `known` holds, or the names of senses in `senses`. Anything
    /// else may be what the viewer is not to know, so what names it is not
    /// sent, even if it reads nothing of it (see Map previews in docs/page/maps.md).
    pub(crate) fn names_only_what_is_known(
        &self,
        known: Option<&Known>,
        senses: &BTreeSet<String>,
    ) -> bool {
        let terrain = known.iter().flat_map(|k| &k.terrain).map(|t| &t.name);
        let regions = known.iter().flat_map(|k| &k.regions).map(|r| &r.name);
        let mut names: BTreeSet<&str> = terrain.chain(regions).map(String::as_str).collect();
        names.extend(senses.iter().map(String::as_str));
        names.extend([STOPS_MOVE, STOPS_SENSES]);
        self.words.iter().all(|w| names.contains(w.as_str()))
            && self
                .places
                .iter()
                .all(|p| known.is_some_and(|k| k.knows_cell(*p)))
    }

    /// Looks through a derived attribute, as what it reads counts as read.
    pub(crate) fn derived(&mut self, value: &Expr) -> bool {
        self.look(value, None, false) && !self.unreadable
    }
}

/// A number, or `null`, from an expression.
pub(crate) fn number(
    eval: &Eval,
    e: &Expr,
    scope: &Scope,
    what: &str,
) -> Result<Option<Decimal>, EvalError> {
    match eval.or_if_unseen(Value::Null, || eval.eval(e, scope))? {
        Value::Number(n) => Ok(Some(n)),
        Value::Null => Ok(None),
        other => Err(EvalError {
            message: format!("{what} needs a number, but this is {}", other.type_name()),
            span: e.span,
        }),
    }
}

/// What one step costs, by the path's `cost`, or its distance. `terrain` is
/// what is known of the map, for a preview, and all of it for a walk, which
/// names its map in `zones`, as zones' terrain counts too (see Zones in docs/dsl/maps.md).
pub(crate) fn step_cost(
    eval: &Eval,
    cost: Option<&Expr>,
    scope: &Scope,
    (grid, terrain): (Grid, &[TerrainDef]),
    step: &RouteStep,
    zones: Option<EntityId>,
) -> Result<Decimal, EvalError> {
    let Some(cost) = cost else {
        return Ok(step.distance);
    };
    let measure = Measure {
        grid,
        diagonals: eval.game.diagonals(),
    };
    let mut names = maps::terrain_at(&measure, terrain, step.to);
    if let Some(map) = zones {
        let zoned = crate::zones::terrain_at(eval, map, &measure, step.to)?;
        names.extend(zoned.into_iter().map(Value::String));
    }
    let at = scope.clone().with("each", maps::step_value(step, names));
    match eval.or_if_unseen(Value::Null, || eval.eval(cost, &at))? {
        Value::Number(n) if n >= Decimal::ZERO => Ok(n),
        // All a viewer can be told of it is what the step is.
        Value::Null if eval.did_ask_unseen() => Ok(step.distance),
        other => Err(EvalError {
            message: format!(
                "a step's `cost` must be a number, 0 or more, but this is {}",
                match other {
                    Value::Number(n) => n.to_string(),
                    v => v.type_name().to_string(),
                }
            ),
            span: cost.span,
        }),
    }
}

/// Every cell `mover` can reach by a path.
pub(crate) fn reach_on(
    eval: &Eval,
    known: &Known,
    map: &KnownMap,
    (mover, start): (EntityId, Point),
    path: &PathDef,
) -> Result<Reach, EvalError> {
    let scope = Scope::of_self(Some(mover));
    let limit = match &path.limit {
        Some(e) => number(eval, e, &scope, "`limit`")?,
        None => None,
    };
    let terrain = known.terrain_with_zones();
    let cost = |step: &RouteStep| {
        let ground = (known.grid, terrain.as_slice());
        step_cost(eval, path.cost.as_ref(), &scope, ground, step, None)
    };
    search(map, start, limit, cost)
}

/// Where `from` is, for `range`.
fn origin(
    eval: &Eval,
    from: Option<&Expr>,
    mover: EntityId,
    inputs: &Earlier,
) -> Result<Option<Token>, EvalError> {
    let scope = of_mover(mover, inputs);
    let who = match from {
        Some(e) => eval.or_if_unseen(Value::Null, || eval.eval(e, &scope))?,
        None => Value::Entity(mover),
    };
    Ok(match who {
        Value::Entity(id) => match eval.known_position(id) {
            Some(at) => Some(Token::grounded(at, maps::token_size(eval, id)?)),
            None => None,
        },
        Value::Point(at) => Some(Token::grounded(at, Decimal::ZERO)),
        _ => None,
    })
}

fn in_range(
    eval: &Eval,
    known: &Known,
    range: Option<&Expr>,
    (from, mover): (Token, EntityId),
    point: Point,
    inputs: &Earlier,
) -> Refusable<()> {
    if !known.grid.contains(point) {
        return Ok(Err(format!(
            "({}, {}) is not on this map.",
            point.x, point.y
        )));
    }
    let Some(range) = range else {
        return Ok(Ok(()));
    };
    let scope = of_mover(mover, inputs);
    let Some(range) = number(eval, range, &scope, "`range`")? else {
        return Ok(Ok(()));
    };
    let to = Token::grounded(point, Decimal::ZERO);
    Ok(
        if known.measure().tokens_within(from, to, range) == Some(true) {
            Ok(())
        } else {
            Err(format!("That is further than {range} away."))
        },
    )
}

/// Whether a point can be chosen for an action.
pub(crate) fn judge_point(
    eval: &Eval,
    known: &Known,
    def: &PointDef,
    mover: EntityId,
    point: Point,
    inputs: &Earlier,
) -> Refusable<()> {
    if !known.knows_cell(point) {
        return Ok(Err("There is nothing there to aim at.".to_string()));
    }
    let Some(from) = origin(eval, def.from.as_ref(), mover, inputs)? else {
        return Ok(Err("That needs somewhere to start from.".to_string()));
    };
    if let Err(why) = in_range(
        eval,
        known,
        def.range.as_ref(),
        (from, mover),
        point,
        inputs,
    )? {
        return Ok(Err(why));
    }
    let Some(filter) = &def.filter else {
        return Ok(Ok(()));
    };
    // What stands there, as far as the player can know.
    let there = known
        .tokens
        .iter()
        .find(|(id, token)| *id != mover && known.grid.footprint(*token).contains(&point));
    let each = there.map_or(Value::Null, |(id, _)| Value::Entity(*id));
    let scope = of_mover(mover, inputs).with("each", each);
    Ok(
        if eval.or_if_unseen(false, || eval.condition(filter, &scope))? {
            Ok(())
        } else {
            Err("That cannot be chosen.".to_string())
        },
    )
}

/// The area an action would make with a point chosen, if it can be chosen.
pub(crate) fn judge_area(
    eval: &Eval,
    known: &Known,
    def: &AreaDef,
    mover: EntityId,
    point: Point,
    inputs: &Earlier,
) -> Refusable<Area> {
    let Some(from) = origin(eval, def.from.as_ref(), mover, inputs)? else {
        return Ok(Err("That needs somewhere to start from.".to_string()));
    };
    if let Err(why) = in_range(
        eval,
        known,
        def.range.as_ref(),
        (from, mover),
        point,
        inputs,
    )? {
        return Ok(Err(why));
    }
    if let Some(needs) = &def.needs {
        let stopping = if needs == "move" { STOPS_MOVE } else { needs };
        let walls = known.walls_stopping(stopping);
        let to = Token::grounded(point, Decimal::ZERO);
        if !clear_between(&known.grid, &walls, from, to) {
            return Ok(Err(format!("There is no clear line for {needs} to there.")));
        }
    }
    let scope = of_mover(mover, inputs).with("each", Value::Point(point));
    match eval.or_if_unseen(Value::Null, || eval.eval(&def.shape, &scope))? {
        Value::Area(area) => Ok(Ok(area)),
        Value::Null if eval.did_ask_unseen() => Ok(Err("That cannot be chosen.".to_string())),
        other => Err(EvalError {
            message: format!("`shape` must be an area, but this is {}", other.type_name()),
            span: def.shape.span,
        }),
    }
}

/// What an area covers, of what is known.
pub(crate) fn area_on(
    eval: &Eval,
    known: &Known,
    def: &AreaDef,
    mover: EntityId,
    point: Point,
    inputs: &Earlier,
) -> Result<AreaModel, EvalError> {
    let shape = match judge_area(eval, known, def, mover, point, inputs)? {
        Ok(shape) => shape,
        Err(refused) => {
            return Ok(AreaModel {
                refused: Some(refused),
                cells: Vec::new(),
                entities: Vec::new(),
                ask: None,
            });
        }
    };
    let measure = known.measure();
    // What the walls known of cut off from where it starts is not covered
    let walls: Vec<_> = def
        .blocked_by
        .iter()
        .map(|what| known.walls_stopping(what))
        .collect();
    let reached = |c: &Point| !cut_off(&known.grid, &walls, shape.origin(), *c);
    let mut cells = measure.covered(&shape);
    cells.retain(reached);
    let entities = known
        .tokens
        .iter()
        .filter(|(_, token)| {
            let covered = |c: &Point| measure.covers(&shape, *c) == Some(true) && reached(c);
            let footprint = known.grid.footprint(*token);
            // A cone's point of origin is not in it (SRD 5.2.1, Areas of
            // Effect), so what stands there, its caster, is not covered
            if let Area::Cone { from, .. } = shape
                && footprint.contains(&from)
            {
                return false;
            }
            footprint.iter().any(covered)
        })
        .map(|(id, _)| Seen {
            id: *id,
            name: eval.name_or_error(*id),
        })
        .collect();
    Ok(AreaModel {
        refused: None,
        cells: cells.into_iter().map(At).collect(),
        entities,
        ask: None,
    })
}

/// Every cell an action wanting a point or area can be aimed at.
pub(crate) fn choices_on(
    eval: &Eval,
    known: &Known,
    wants: &Wants,
    mover: EntityId,
    inputs: &Earlier,
) -> Result<Vec<Point>, EvalError> {
    let mut out = Vec::new();
    for cell in known.grid.cells() {
        let ok = match wants {
            Wants::Point(def) => judge_point(eval, known, def, mover, cell, inputs)?.is_ok(),
            Wants::Area(def) => judge_area(eval, known, def, mover, cell, inputs)?.is_ok(),
            Wants::Path(_) => false,
        };
        if ok {
            out.push(cell);
        }
    }
    Ok(out)
}

/// What the rules would have said of `mover` going to `goal` by a path, in
/// words, from what `known` holds. So a player is told nothing of what they
/// cannot know, and the GM, given all of it, is told of a hidden wall. Nothing
/// here stops the move (see Free move in docs/engine/maps.md).
pub(crate) fn rules_would_say(
    eval: &Eval,
    known: &Known,
    map: &KnownMap,
    (mover, start): (EntityId, Point),
    goal: Point,
    path: &PathDef,
    words: &SpaceWords,
) -> Result<Vec<String>, EvalError> {
    let name = eval.name_or_error(mover);
    let scope = Scope::of_self(Some(mover));
    let limit = match &path.limit {
        Some(e) => number(eval, e, &scope, "`limit`")?,
        None => None,
    };
    let too_far = |distance: Decimal, limit: Decimal| {
        format!(
            "That is {}, and {name} has {limit} left.",
            words.said(distance)
        )
    };
    if !map.enterable(goal) {
        return Ok(vec!["Something is in the way there.".to_string()]);
    }
    if let Grid::Measured { .. } = known.grid {
        let Ok(steps) = route_steps(&known.grid, &known.diagonals, start, &[goal]) else {
            return Ok(Vec::new());
        };
        let mut total = Decimal::ZERO;
        let terrain = known.terrain_with_zones();
        let ground = (known.grid, terrain.as_slice());
        for step in &steps {
            let cost = step_cost(eval, path.cost.as_ref(), &scope, ground, step, None)?;
            total = total.checked_add(cost).unwrap_or(total);
        }
        let mut out = Vec::new();
        if steps.iter().any(|s| map.walled(s.from, s.to)) {
            out.push("That is through a wall.".to_string());
        }
        if let Some(limit) = limit.filter(|l| total > *l) {
            out.push(too_far(total, limit));
        }
        return Ok(out);
    }
    let reach = reach_on(eval, known, map, (mover, start), path)?;
    Ok(match reach.cells.get(&goal) {
        Some(cell) if cell.can_stop => Vec::new(),
        Some(_) => vec!["Something is in the way there.".to_string()],
        None => {
            let distance = known.measure().distance(start, goal);
            match distance.zip(limit).filter(|(d, l)| d > l) {
                Some((distance, limit)) => vec![too_far(distance, limit)],
                None => vec!["That is through a wall.".to_string()],
            }
        }
    })
}

/// A distance through some places, by the game's rules. Each leg is measured
/// alone, so a ruler with corners is the sum of its legs. A place is a token;
/// a point counts as nothing wide.
pub(crate) fn measure_on(known: &Known, words: &SpaceWords, places: &[Token]) -> Option<Measured> {
    let measure = known.measure();
    let mut total = Some(Decimal::ZERO);
    for leg in places.windows(2) {
        let part = measure.between(leg[0], leg[1]);
        total = total.zip(part).and_then(|(t, p)| t.checked_add(p));
    }
    (places.len() >= 2).then(|| Measured {
        distance: total,
        text: total.map_or_else(|| "too far to say".to_string(), |d| words.said(d)),
    })
}

/// Stand-ins for the world and rules, holding only what a viewer was sent,
/// for an [`Eval`] in the browser.
pub struct StandIn {
    game: GameDefinition,
    world: World,
    known: Known,
    mover: Option<EntityId>,
}

impl StandIn {
    /// Makes one from a map as it was sent, what a plan says, and who moves.
    pub fn new(model: &MapModel, plan: Option<&Plan>, mover: Option<EntityId>) -> Self {
        let known = model.known();
        let mut entities: Vec<Entity> = known
            .tokens
            .iter()
            .map(|(id, token)| {
                let mut attributes = BTreeMap::new();
                if Some(*id) == mover {
                    attributes.extend(plan.map(|p| p.values.clone()).unwrap_or_default());
                }
                attributes.insert(KNOWN_SIZE.to_string(), Value::Number(token.size));
                attributes.insert(KNOWN_HEIGHT.to_string(), Value::Number(token.height));
                let name = model.tokens.iter().find(|t| t.id == *id);
                Entity {
                    id: *id,
                    key: None,
                    entity_type: String::new(),
                    definition: None,
                    location: Some(Location::Map {
                        map: model.id,
                        at: Some(Placement {
                            at: token.at,
                            facing: name.map_or(0, |t| t.facing),
                        }),
                    }),
                    stored: attributes,
                    name: name.map(|t| Expr::new(ExprKind::String(t.name.clone()), None)),
                    description: None,
                    number: None,
                    sessions: 0,
                }
            })
            .collect();
        entities.push(Entity {
            id: model.id,
            key: None,
            entity_type: String::new(),
            definition: None,
            location: None,
            stored: BTreeMap::new(),
            name: None,
            description: None,
            number: None,
            sessions: 0,
        });
        let mut world = World::empty(0);
        world.entities = entities.into();
        let def = MapDef {
            grid: known.grid,
            ambient: Decimal::ZERO,
            fog: FogMode::Off,
            free_move: None,
            layers: Vec::new(),
            entries: Vec::new(),
            walls: known.walls.clone(),
            terrain: known.terrain.clone(),
            regions: known.regions.clone(),
            triggers: Vec::new(),
            tilesets: Vec::new(),
            base: None,
            wall_look: None,
            grounds: known.grounds.clone(),
            sites: Vec::new(),
            span: None,
        };
        world.maps.insert(model.id, Map::new(&def));
        let space = SpaceDef {
            unit: model.unit.clone(),
            units: model.units.clone(),
            larger: model.larger.clone(),
            diagonals: model.diagonals.clone(),
            free_move: false,
            fog_group: None,
            senses: Vec::new(),
            span: None,
        };
        let functions = plan.map(|p| p.functions.clone()).unwrap_or_default();
        let game = GameDefinition::only_maths(functions, Some(space));
        StandIn {
            game,
            world,
            known,
            mover,
        }
    }

    fn eval(&self) -> Eval<'_> {
        Eval::new(&self.game, &self.world).knowing(&self.known)
    }

    /// `reach`, as the server would answer. `None` if it asks for no path, or
    /// the mover is not there.
    pub fn reach(&self, model: &MapModel, plan: &Plan) -> Result<Option<Reach>, EvalError> {
        let Wants::Path(path) = &plan.wants else {
            return Ok(None);
        };
        let Some(mover) = self.mover else {
            return Ok(None);
        };
        let (Some(start), Some(map)) = (self.world.position(mover), model.for_mover(mover)) else {
            return Ok(None);
        };
        reach_on(&self.eval(), &self.known, &map, (mover, start), path).map(Some)
    }

    /// What the rules would say of going to `goal`, as `check` of
    /// `POST /free-move` would answer.
    pub fn warnings(
        &self,
        model: &MapModel,
        plan: &Plan,
        goal: Point,
    ) -> Result<Option<Vec<String>>, EvalError> {
        let (Wants::Path(path), Some(mover)) = (&plan.wants, self.mover) else {
            return Ok(None);
        };
        let (Some(start), Some(map)) = (self.world.position(mover), model.for_mover(mover)) else {
            return Ok(None);
        };
        let words = model.words();
        let at = (mover, start);
        rules_would_say(&self.eval(), &self.known, &map, at, goal, path, &words).map(Some)
    }

    /// `POST /area`, as the server would answer.
    pub fn area(&self, plan: &Plan, at: Point) -> Result<Option<AreaModel>, EvalError> {
        let (Wants::Area(def), Some(mover)) = (&plan.wants, self.mover) else {
            return Ok(None);
        };
        area_on(&self.eval(), &self.known, def, mover, at, &Earlier::new()).map(Some)
    }

    /// `GET /choices`, as the server would answer.
    pub fn choices(&self, plan: &Plan) -> Result<Option<Vec<Point>>, EvalError> {
        let Some(mover) = self.mover else {
            return Ok(None);
        };
        choices_on(
            &self.eval(),
            &self.known,
            &plan.wants,
            mover,
            &Earlier::new(),
        )
        .map(Some)
    }
}
