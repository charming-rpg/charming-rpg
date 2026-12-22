//! Effects: planning them, then applying them all at once.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::dice::{Addition, Dice, MOST_THROWN};
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{
    AttrType, BlockKind, ENGINE_MOVED, EffectDef, EffectKind, EndsOnDef, GameDefinition, Repeat,
    RerollKeep, StatusDef, StatusHookDef, Whose,
};

use super::create::{PlannedCreate, plan_create};
use super::decks::{PlannedDraw, plan_draw};
use super::roll::{tags_text, throw_addition};
use super::sustain::uses_of;
use super::tick::{Halt, Pending, Rolling, Step, TickRun, event_args};
use super::triggers::Firing;
use super::turns::{EncounterAsk, eligible};
use super::walk::{PlannedWalk, plan_walk};
use crate::eval::{DECKS, Eval, EvalError, Ref, STATUSES_RUN, Scope};
use crate::maps;
use crate::throw;
use crate::timeline::{
    DieRecord, EntryKind, Lifecycle, Message, RollPart, RollRecord, RollStep, RollStepKind,
    StatusEnd,
};
use crate::world::{
    Bonus, Entity, EntityId, Instance, Location, Placement, Scheduled, Value, World,
};

mod apply;
mod plan;
mod roll_changes;
mod statuses;

pub(super) use statuses::*;

/// Why `value` cannot be stored in an attribute of type `ty`, if it cannot.
pub(super) fn value_problem(
    game: &GameDefinition,
    world: &World,
    value: &Value,
    ty: &AttrType,
) -> Option<String> {
    let wrong = || Some(format!("this value is {}", value.type_name()));
    match (ty, value) {
        (AttrType::Number, Value::Number(_))
        | (AttrType::String, Value::String(_))
        | (AttrType::Bool, Value::Bool(_)) => None,
        (AttrType::Enum(values), Value::String(s)) => {
            if values.contains(s) {
                None
            } else {
                Some(format!("\"{s}\" is not one of them"))
            }
        }
        (AttrType::Set(inner) | AttrType::List(inner), Value::List(items)) => items
            .iter()
            .find_map(|i| value_problem(game, world, i, inner)),
        (
            AttrType::Entity(_)
            | AttrType::Point
            | AttrType::Definition(_)
            | AttrType::Region
            | AttrType::Status
            | AttrType::Encounter,
            Value::Null,
        ) => None,
        (
            AttrType::Encounter,
            Value::Block {
                kind: BlockKind::Encounter,
                ..
            },
        ) => None,
        (
            AttrType::Status,
            Value::Block {
                kind: BlockKind::Status,
                ..
            },
        ) => None,
        (
            AttrType::Region,
            Value::Block {
                kind: BlockKind::Region,
                ..
            },
        ) => None,
        // A definition reads as its name (see Definitions as values in
        // DSL.md).
        (
            AttrType::Definition(t),
            Value::Block {
                kind: BlockKind::Definition,
                name,
            },
        ) => match game.definition(name) {
            Some(d) if t.as_ref().is_none_or(|t| game.is_a(&d.entity_type, t)) => None,
            Some(d) => Some(format!("this is a definition of a {}", d.entity_type)),
            None => Some(format!("there is no definition `{name}`")),
        },
        (AttrType::Point, Value::Point(_)) => None,
        (AttrType::Entity(t), Value::Entity(id)) => match world.entity(*id) {
            Some(e) if game.is_a(&e.entity_type, t) => None,
            Some(e) => Some(format!("this is a {}", e.entity_type)),
            None => Some("this entity no longer exists".into()),
        },
        _ => wrong(),
    }
}

pub(super) fn effect_kind(kind: &EffectKind) -> &str {
    match kind {
        EffectKind::Set { .. } => "set",
        EffectKind::Change { .. } => "change",
        EffectKind::Reset { .. } => "reset",
        EffectKind::Move { .. } => "move",
        EffectKind::Walk(_) => "walk",
        EffectKind::StopWalk { .. } => "stop_walk",
        EffectKind::StopAct { .. } => "stop_act",
        EffectKind::Face { .. } => "face",
        EffectKind::Shuffle { .. } => "shuffle",
        EffectKind::Draw { .. } => "draw",
        EffectKind::Create(_) => "create",
        EffectKind::Remove { .. } => "remove",
        EffectKind::StartStatus { .. } => "status",
        EffectKind::EndStatus { .. } | EffectKind::EndUse { .. } => "end_status",
        EffectKind::EndSustain { .. } => "end_sustain",
        EffectKind::Play { .. } => "play",
        EffectKind::EndPlay { .. } => "end_play",
        EffectKind::Emit { .. } => "emit",
        EffectKind::EndScenario { .. } => "end_scenario",
        EffectKind::RequestTime { .. } => "request_time",
        EffectKind::Remind { .. } => "remind",
        EffectKind::StartEncounter { .. } => "start_encounter",
        EffectKind::EndEncounter => "end_encounter",
        EffectKind::JoinEncounter { .. } => "join_encounter",
        EffectKind::LeaveEncounter { .. } => "leave_encounter",
        EffectKind::Reroll { .. } => "reroll",
        EffectKind::AddToRoll { .. } => "add_to_roll",
        EffectKind::ReplaceRoll { .. } => "replace_roll",
        EffectKind::SetOutcome { .. } => "set_outcome",
        EffectKind::Schedule { .. } => "schedule",
        EffectKind::Unschedule { .. } => "unschedule",
        EffectKind::Learn { .. } => "learn",
        EffectKind::Forget { .. } => "forget",
        EffectKind::Use { .. } => "use",
        EffectKind::Prepare { .. } => "prepare",
        EffectKind::Recover { .. } | EffectKind::RecoverUse { .. } => "recover",
        EffectKind::Call { procedure, .. } => procedure,
    }
}

/// Who moves something: the rules, which look for where to stand and set
/// things off, or a GM's edit, which does neither, and which may force a move
/// past a status which holds something in place.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MovedBy {
    Rules,
    Edit,
    Forced,
}

/// An effect whose arguments have been evaluated, ready to apply.
pub(super) enum Planned {
    /// Turns start or end, or someone joins or leaves, once the rules in
    /// hand are done.
    Encounter(EncounterAsk),
    Set {
        attribute: Ref,
        value: Value,
    },
    Change {
        attribute: Ref,
        by: Decimal,
    },
    /// Attributes put back to their defaults, each as a `set`.
    Reset {
        values: Vec<(Ref, Value)>,
    },
    Move {
        entity: EntityId,
        /// With none, it stays on its map.
        to: Option<Ref>,
        at: Option<Point>,
        by: MovedBy,
    },
    Walk(Box<PlannedWalk>),
    StopWalk {
        entity: EntityId,
    },
    /// The act with this entry number stops (see `stop_act`).
    StopAct {
        act: u64,
        refund: Vec<String>,
    },
    Face {
        entity: EntityId,
        degrees: Decimal,
    },
    Shuffle {
        container: Ref,
        gather: Vec<Ref>,
    },
    Draw(Box<PlannedDraw>),
    Create(Box<PlannedCreate>),
    Remove {
        entity: EntityId,
    },
    StartStatus {
        status: String,
        entities: Vec<EntityId>,
        source: Option<EntityId>,
        lasts: Option<u64>,
        sustain: Option<String>,
        /// Ends of its own, the GM's.
        ends: Vec<EndsOnDef>,
        /// What an effect gave its params, if an effect started it.
        params: Option<Vec<(String, Value)>>,
    },
    EndStatus {
        status: String,
        entity: EntityId,
        /// How many stacks it loses, or with none, all of it.
        stacks: Option<u64>,
        /// Only those from this source, if it says.
        from: Option<Option<EntityId>>,
    },
    /// Every instance of a use.
    EndUse {
        use_id: u64,
    },
    /// Sustained uses, each ending with its instances.
    EndSustain {
        uses: Vec<u64>,
    },
    Play {
        seat: EntityId,
        entity: Option<EntityId>,
        lasts: Option<u64>,
    },
    EndPlay {
        seat: EntityId,
    },
    Emit {
        event: String,
        target: Option<EntityId>,
        args: BTreeMap<String, Value>,
    },
    /// The same event to each of these, in order.
    EmitEach {
        event: String,
        targets: Vec<EntityId>,
        args: BTreeMap<String, Value>,
    },
    EndScenario {
        message: Option<Message>,
        ending: Option<String>,
    },
    /// A note for the GM: what it says, its heading, who it is about, and
    /// a command it offers with its button's words and who it runs on.
    Remind {
        note: String,
        title: Option<String>,
        entity: Option<EntityId>,
        command: Option<(String, Option<String>, Vec<EntityId>)>,
        errors: Vec<EvalError>,
    },
    RequestTime {
        amount: u64,
        reason: Option<Message>,
        long: bool,
        /// The entity the effect runs on, whom the request names as having
        /// asked when an action's own player asks.
        by: Option<EntityId>,
        key: Option<Value>,
    },
    /// Which of the roll's own dice to re-roll, in order.
    Reroll {
        dice: Vec<bool>,
        keep: RerollKeep,
    },
    AddToRoll {
        add: Value,
        source: Option<EntityId>,
        /// The part's own tags, if it gives them (see A roll's parts in docs/dsl/rolls.md).
        tags: Option<Vec<String>>,
    },
    ReplaceRoll {
        value: Decimal,
        source: Option<EntityId>,
    },
    SetOutcome {
        succeeded: bool,
        source: Option<EntityId>,
    },
    Schedule {
        event: String,
        target: Option<EntityId>,
        after: u64,
        args: BTreeMap<String, Value>,
        key: Option<Value>,
    },
    Unschedule {
        key: Value,
    },
    /// Abilities (see Abilities in docs/dsl/abilities.md), which the module does not know.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Learn {
        ability: String,
        holder: EntityId,
        source: Option<EntityId>,
    },
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Forget {
        ability: EntityId,
    },
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Use {
        ability: EntityId,
    },
    /// One use of an ability given back.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    RecoverUse {
        ability: EntityId,
    },
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Prepare {
        ability: EntityId,
        ready: bool,
    },
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Recover {
        recovery: String,
        targets: Vec<EntityId>,
    },
}

pub(super) const TOO_LARGE: &str = crate::eval::TOO_LARGE;

/// How deep statuses' `on_start` and `on_end` can nest within one effect, a
/// guard kept as `charming-rpg check` refuses a cycle of them (see Statuses which set each other off in docs/dsl/statuses.md).
const MAX_STATUS_DEPTH: u32 = 100;
const NOT_ROLLING: &str = "a roll can only be changed while it is being made";

/// A roll can only be changed during its moment (see Rolls in docs/engine/rolls.md).
pub(super) fn not_rolling(span: Option<Span>) -> Halt {
    Halt::Error(EvalError {
        message: NOT_ROLLING.into(),
        span,
    })
}

/// What has been added to a roll, on top of its kept dice.
pub(super) fn additions_of(record: &RollRecord) -> Result<Decimal, EvalError> {
    Ok(record.total.checked_sub(record.natural).ok_or(TOO_LARGE)?)
}

/// A die as a `reroll` condition sees it, as `each`.
pub(super) fn die_value(die: &DieRecord) -> Value {
    let rerolls = die.rerolls.iter().map(|f| Value::whole(*f));
    let symbols = die.symbols.iter().map(|s| Value::String(s.clone()));
    let parts = die.parts.iter().map(|f| Value::whole(*f));
    Value::Object(BTreeMap::from([
        (
            "die".to_string(),
            die.die.clone().map_or(Value::Null, Value::String),
        ),
        ("symbols".to_string(), Value::List(symbols.collect())),
        ("parts".to_string(), Value::List(parts.collect())),
        ("face".to_string(), Value::whole(die.face)),
        ("sides".to_string(), Value::whole(i64::from(die.sides))),
        ("kept".to_string(), Value::Bool(die.kept)),
        ("rerolls".to_string(), Value::List(rerolls.collect())),
    ]))
}

/// An effect's number, or `what`, and what it is instead.
pub(super) fn number_for(
    value: Value,
    span: Option<Span>,
    what: &str,
) -> Result<Decimal, EvalError> {
    match value {
        Value::Number(n) => Ok(n),
        other => Err(EvalError {
            message: format!("{what}, but is {}", other.type_name()),
            span,
        }),
    }
}

/// The entry number of the act a `stop_act` names: an origin, `trigger.origin`,
/// or its `id` carried on as a number.
pub(super) fn act_of(value: Value, span: Option<Span>) -> Result<u64, EvalError> {
    let number = match &value {
        Value::Object(fields) => fields.get("id").cloned(),
        other => Some(other.clone()),
    };
    match number {
        Some(Value::Number(n)) => n.to_int().and_then(|i| u64::try_from(i).ok()),
        _ => None,
    }
    .ok_or_else(|| EvalError {
        message: format!(
            "`act` must be `trigger.origin`, or its `id`, but is {}",
            value.type_name()
        ),
        span,
    })
}

/// The attribute an effect changes.
pub(super) fn stored_attribute(r: Ref) -> Result<(EntityId, String), EvalError> {
    match r {
        Ref::Attribute(id, name) => Ok((id, name)),
        Ref::Holder(_, h) => Err(format!("`{h}` is a slot or container; use `move`").into()),
        Ref::Entity(_) => Err("this names an entity, not one of its attributes".into()),
        Ref::OffMap => Err("`off_map` is not an attribute; use `move`".into()),
        Ref::Clock(c) => Err(format!("`clock.{c}` is a clock, not an attribute").into()),
    }
}

/// The entity an optional expression names, if it does.
pub(super) fn optional_entity(
    eval: &Eval,
    expr: Option<&Expr>,
    scope: &Scope,
) -> Result<Option<EntityId>, EvalError> {
    match expr {
        Some(e) => entity_or_null(eval.eval(e, scope)?, e.span),
        None => Ok(None),
    }
}

/// An event's `targets`, or an Encounter's `with`: entities, in the order
/// given. `null` is none.
fn entity_list(value: Value, span: Option<Span>, what: &str) -> Result<Vec<EntityId>, EvalError> {
    let items = match value {
        Value::Null => Vec::new(),
        Value::List(items) => items,
        other => {
            return Err(EvalError {
                message: format!("`{what}` needs a list, but this is {}", other.type_name()),
                span,
            });
        }
    };
    items
        .into_iter()
        .map(|item| match item {
            Value::Entity(id) => Ok(id),
            other => Err(EvalError {
                message: format!(
                    "`{what}` needs entities, but this has {}",
                    other.type_name()
                ),
                span,
            }),
        })
        .collect()
}

/// An event's `target`: an entity, or nothing.
pub(super) fn entity_or_null(
    value: Value,
    span: Option<Span>,
) -> Result<Option<EntityId>, EvalError> {
    match value {
        Value::Entity(id) => Ok(Some(id)),
        Value::Null => Ok(None),
        other => Err(EvalError {
            message: format!(
                "`target` needs an entity, but this is {}",
                other.type_name()
            ),
            span,
        }),
    }
}

/// The entity an effect moves, turns or stops.
/// The seat an effect names: the one playing that entity, or else the
/// seat which is that entity (see Swap and possession in docs/engine/seats.md).
fn seat_named(eval: &Eval, seat: &Expr, scope: &Scope) -> Result<EntityId, EvalError> {
    let id = entity_to_move(eval, seat, scope, "play")?;
    eval.seat_for(id).ok_or_else(|| EvalError {
        message: format!(
            "{} is not a seat, and no seat is playing them",
            eval.own_name(id)
        ),
        span: seat.span,
    })
}

/// The stored attribute of an instance which counts its stacks (see Several at once in docs/dsl/statuses.md).
pub(crate) const STACKS: &str = "stacks";

/// The stored attribute of an instance which counts the uses it has left.
pub(crate) const CHARGES: &str = "charges";

/// What a status landing on an entity does, by its `repeat`.
enum Landing {
    /// It starts, once these have ended.
    Start(Vec<(EntityId, StatusEnd)>),
    /// Nothing happens.
    Keep,
    /// The instance there lasts as long as either would.
    Longer(EntityId),
    /// The instance there gains a stack.
    Stack(EntityId),
}

/// What a `status` effect's instances share: how long they last, their
/// source, and once the first has started, their use.
pub(super) struct Sharing {
    pub(super) lasts: Option<u64>,
    pub(super) source: Option<EntityId>,
    pub(super) use_id: Option<u64>,
    pub(super) sustain: Option<String>,
    /// Ends of its own, which the GM gave (see `Until`).
    pub(super) ends: Vec<EndsOnDef>,
    /// What the effect gave the status's params, worked out; none for a
    /// status no effect started, which has each param's default (see A
    /// status's own params in docs/dsl/statuses.md).
    pub(super) params: Option<Vec<(String, Value)>>,
}

/// The entities a list names, e.g. a `status` effect's `targets`.
fn entities_in(
    eval: &Eval,
    list: &Expr,
    scope: &Scope,
    effect: &str,
) -> Result<Vec<EntityId>, EvalError> {
    match eval.eval(list, scope)? {
        Value::List(items) => items
            .into_iter()
            .map(|v| match v {
                Value::Entity(id) => Ok(id),
                other => Err(EvalError {
                    message: format!(
                        "`{effect}` needs a list of entities, but it has {}",
                        other.type_name()
                    ),
                    span: list.span,
                }),
            })
            .collect(),
        Value::Null => Ok(Vec::new()),
        other => Err(EvalError {
            message: format!(
                "`{effect}` needs a list of entities, but this is {}",
                other.type_name()
            ),
            span: list.span,
        }),
    }
}

pub(super) fn entity_to_move(
    eval: &Eval,
    entity: &Expr,
    scope: &Scope,
    effect: &str,
) -> Result<EntityId, EvalError> {
    match eval.eval(entity, scope)? {
        Value::Entity(id) => Ok(id),
        other => Err(EvalError {
            message: format!(
                "`{effect}` needs an entity, but this is {}",
                other.type_name()
            ),
            span: entity.span,
        }),
    }
}

/// The entity a `move`, `remove`, `walk`, `face` or `play` acts on, which
/// cannot be a status: an instance is in no place, and ends only as a status
/// does (see Language limits in docs/dsl/language-rules.md).
pub(super) fn thing_to_move(
    eval: &Eval,
    entity: &Expr,
    scope: &Scope,
    effect: &str,
) -> Result<EntityId, EvalError> {
    let id = entity_to_move(eval, entity, scope, effect)?;
    match eval.world.entity(id) {
        Some(e) if e.is_instance() => Err(EvalError {
            message: if crate::eval::ABILITIES && eval.game.ability_of(&e.entity_type).is_some() {
                format!("`{effect}` cannot act on an ability, which is in no place; use `forget`")
            } else {
                format!(
                    "`{effect}` cannot act on a status, which is in no place; use `end_status` to end it"
                )
            },
            span: entity.span,
        }),
        _ => Ok(id),
    }
}

/// The use an effect's `use` names, as `instance.use` or one of
/// `sustaining(...)` gives it (see Uses in docs/engine/statuses.md).
fn use_named(eval: &Eval, value: &Expr, scope: &Scope, effect: &str) -> Result<u64, EvalError> {
    let id = match eval.eval(value, scope)? {
        Value::Object(fields) => match fields.get("id") {
            Some(Value::Number(n)) => n.to_int().and_then(|n| u64::try_from(n).ok()),
            _ => None,
        },
        _ => None,
    };
    id.ok_or_else(|| EvalError {
        message: format!(
            "the `use` of `{effect}` needs a use, e.g. `instance.use` or `sustaining(self)[0]`"
        ),
        span: value.span,
    })
}

/// A whole number of units of time to ask for, 0 or more and not more than
/// can pass at once (see Requesting time in docs/engine/time.md).
pub(super) fn requested_time(
    value: &Value,
    span: Option<Span>,
    what: &str,
    long: bool,
) -> Result<u64, EvalError> {
    let n = whole_amount(value, span, what, 0)?;
    let most = if long {
        super::MAX_LONG_TIME
    } else {
        super::MAX_TIME_AT_ONCE
    };
    if n > most {
        return Err(EvalError {
            message: format!(
                "{what} must be at most {most}, the most time which can pass at once{}, but is {n}",
                if long {
                    ""
                } else {
                    " (a request with `long = true` may be for more)"
                }
            ),
            span,
        });
    }
    Ok(n)
}

/// A whole number of units of time, at least `min`, e.g. for `takes`.
/// How long what is started lasts: as long as its `lasts` says, or until it
/// is ended, with none, or one which gives nothing.
pub(super) fn how_long(
    eval: &Eval<'_>,
    lasts: Option<&Expr>,
    scope: &Scope,
) -> Result<Option<u64>, EvalError> {
    let Some(l) = lasts else {
        return Ok(None);
    };
    match eval.eval(l, scope)? {
        Value::Null => Ok(None),
        n => whole_amount(&n, l.span, "`lasts`", 1).map(Some),
    }
}

/// The sustain which keeps up what is started: the one named, unless its
/// condition does not hold (see Sustaining in docs/dsl/statuses.md).
pub(super) fn kept_by(
    eval: &Eval<'_>,
    sustain: Option<&String>,
    when: Option<&Expr>,
    scope: &Scope,
) -> Result<Option<String>, EvalError> {
    Ok(match when {
        Some(w) if !eval.condition(w, scope)? => None,
        _ => sustain.cloned(),
    })
}

pub(super) fn whole_amount(
    value: &Value,
    span: Option<Span>,
    what: &str,
    min: u64,
) -> Result<u64, EvalError> {
    let n = match value {
        Value::Number(n) => n.to_int().and_then(|n| u64::try_from(n).ok()),
        _ => None,
    };
    match n {
        Some(n) if n >= min => Ok(n),
        _ => Err(EvalError {
            message: format!(
                "{what} must be a whole number, {min} or more, but is {}",
                match value {
                    Value::Number(n) => n.to_string(),
                    other => other.type_name().to_string(),
                }
            ),
            span,
        }),
    }
}
