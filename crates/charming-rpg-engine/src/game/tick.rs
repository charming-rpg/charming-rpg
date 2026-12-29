//! One tick in progress: Passes, rules, actions and procedures.

use crate::actor::Actor;
use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{
    ACTION_STARTED, Body, CHAPTER_STARTED, END_SUSTAIN, ENGINE_MOVED, EffectDef, EffectKind,
    GameDefinition, ORIGIN, Priority, ProcedureDef, RuleDef, RuleTrigger, TURN_ENDED, TURN_STARTED,
    WORLD_STARTED, Whose,
};

use super::effects::{Planned, Sharing, requested_time, would_start};
use super::play::PlannedPlay;
use super::preview::{call_scope, first_failing, with_inputs};
use super::roll::record_value;
use super::setup::{Becomer, Condition, becomes_states};
use super::triggers::TriggerRun;
use super::turns::EncounterAsk;
use super::walk::Walk;
use super::{PASS_LIMIT, REPORTED_PASSES, error_text};
use crate::eval::{Eval, EvalError, STATUSES_RUN, Scope};
use crate::timeline::{Entry, EntryKind, Message, RollRecord, StatusEnd, SustainEnd, TimeAnswer};
use crate::trace::{Phase, PhaseSpan, TickEnd, TickSpan};
use crate::world::{Answer, Ask, EntityId, Playing, Prompt, Scheduled, TimeRequest, Value, World};

pub(super) enum Halt {
    Error(EvalError),
    /// The tick used all of its steps (see The budget of steps in docs/engine/ticks.md).
    Budget(crate::budget::Usage),
    /// The Pass limit was reached; the rules which were still running.
    PassLimit(Vec<String>),
    /// The tick needs an answer to go on (see Prompts and stopped ticks in
    /// docs/engine/rolls.md).
    Prompt(Box<Prompt>),
}

/// An error halting the tick, said at `span` if it says nowhere.
fn at_span(halt: Halt, span: Option<charming_rpg_dsl::diag::Span>) -> Halt {
    match halt {
        Halt::Error(e) => Halt::Error(e.or_at(span)),
        other => other,
    }
}

impl From<EvalError> for Halt {
    fn from(e: EvalError) -> Self {
        Halt::Error(e)
    }
}

/// Something waiting to run in the next Pass.
pub(super) enum Pending {
    Event {
        event: String,
        target: Option<EntityId>,
        args: BTreeMap<String, Value>,
        cause: u64,
    },
    Rule {
        index: usize,
        entity: Option<EntityId>,
        cause: u64,
    },
    Trigger(TriggerRun),
}

/// A rule about to run in a Pass.
pub(super) struct RuleRun {
    pub(super) priority: Priority,
    /// The rule's position among all rules, which orders rules of equal priority.
    pub(super) index: usize,
    /// The entity the rule runs on, for rules with `applies_to`.
    pub(super) this: Option<EntityId>,
    pub(super) cause: u64,
    /// The event which triggered the rule, as `trigger`.
    pub(super) trigger: Option<Value>,
    /// For a status's rule, the instance it runs for.
    pub(super) instance: Option<EntityId>,
}

/// `trigger` for an event's rules and message: its target and arguments.
pub(super) fn trigger_value(target: Option<EntityId>, args: &BTreeMap<String, Value>) -> Value {
    let mut fields = args.clone();
    fields.insert("target".into(), target.map_or(Value::Null, Value::Entity));
    Value::Object(fields)
}

/// An `emit`'s arguments, with the event's defaults for any not given.
pub(super) fn event_args(
    eval: &Eval<'_>,
    event: &str,
    args: &[(String, Expr)],
    scope: &Scope,
) -> Result<BTreeMap<String, Value>, EvalError> {
    let mut out = BTreeMap::new();
    for (name, e) in args {
        out.insert(name.clone(), eval.eval(e, scope)?);
    }
    if let Some(ev) = eval.game.event(event) {
        for p in &ev.params {
            if let (false, Some(d)) = (out.contains_key(&p.name), &p.default) {
                out.insert(p.name.clone(), eval.eval(d, &Scope::new())?);
            }
        }
    }
    Ok(out)
}

/// A planned effect, with what made it and its cause, in the order effects
/// are applied: a call's effects in place of the call.
pub(super) struct Step {
    pub(super) planned: Planned,
    pub(super) span: Option<Span>,
    pub(super) actor: Actor,
    pub(super) cause: u64,
}

/// One tick in progress, on a copy of the world which is committed only if the
/// tick completes.
pub(super) struct TickRun<'g> {
    /// The tick's span, entered while it runs (see Traces, logs and metrics
    /// in docs/server/api-server.md).
    span: TickSpan,
    pub(super) game: &'g GameDefinition,
    pub(super) world: World,
    /// What the tick writes: its entries, and how they are numbered.
    pub(super) written: Written,
    pub(super) pass: u32,
    pub(super) time: u64,
    pub(super) queue: Vec<Pending>,
    /// The latest state change of each entity in this tick, as the cause of
    /// any `becomes` condition it makes true.
    pub(super) last_change: BTreeMap<EntityId, u64>,
    /// An edit only the GM may know of (see `kept_from_players`).
    pub(super) secret_edit: bool,
    /// This tick's entries which are part of something the GM runs
    /// secretly, so seats are offered no reactions to them (see
    /// `secret_in_run`).
    pub(super) secret: BTreeSet<u64>,
    /// The rules which ran in the last few Passes, to report if the Pass
    /// limit is reached.
    pub(super) ran_in_pass: Vec<String>,
    /// The rolls being made, innermost last, with their names, which rules
    /// and reactions on the roll events may change.
    pub(super) rolling: Vec<Rolling>,
    /// The entity answering an ask with its own dice in this tick, if any,
    /// so each throw of its rolls stops for its faces (see Real dice in
    /// docs/engine/randomness.md). A seat's own dice are the world's (`World::own_dice`).
    pub(super) own_dice: Option<EntityId>,
    /// The name and label of the roll last thrown, for a throw by hand's question.
    pub(super) roll_label: Option<(String, String)>,
    /// What holds each roll modifier of the roll being made, named before
    /// its charges are spent: a status whose last charge goes is over, and
    /// has no name to give by the time the roll's steps are written.
    pub(super) modifier_holders: std::collections::BTreeMap<EntityId, String>,
    /// Who had a throw rolled by the generator instead in this tick, so the
    /// rest of their throws in it are too.
    pub(super) by_generator: BTreeSet<EntityId>,
    /// What this run replays of earlier runs of the tick.
    pub(super) replay: Replay,
    /// What effects asked of the Encounter, in order.
    pub(super) encounter: Vec<EncounterAsk>,
    /// The scenario's end, as an effect first asked for it: its message, its
    /// ending, who asked and why. It ends once the rest of the tick is done.
    pub(super) end_asked: Option<(Option<Message>, Option<String>, Actor, u64)>,
    /// The creatures of a prepared encounter's `group`, each set sharing
    /// one Initiative roll.
    pub(super) shared_rolls: Vec<Vec<EntityId>>,
    /// The walks in progress.
    pub(super) walking: Walking,
    /// Statuses started within statuses.
    pub(super) nested: Nested,
    /// The acts which announced their start and may still be stopped, by
    /// their entry (see `starting.rs`).
    pub(super) beginning: BTreeMap<u64, super::starting::Beginning>,
    /// How many entities this tick has made (see `create.rs`).
    pub(super) created: u32,
    /// The Pass the Pass limit counts from. Each step of a walk moves it on,
    /// as steps are finite.
    pub(super) pass_base: u32,
    /// The steps the tick may still take (see The budget of steps in docs/engine/ticks.md).
    meter: crate::budget::Metered,
}

/// What a tick writes: its entries, the next entry's number, and how many
/// moments there have been.
pub(super) struct Written {
    pub(super) entries: Vec<Entry>,
    pub(super) next_id: u64,
    pub(super) sequence: u32,
    /// Entries whose origin is fixed, whatever their chain of causes says
    /// (see `TickRun::pin`).
    pub(super) pinned: BTreeMap<u64, Option<crate::world::Origin>>,
}

/// What a run of a tick replays: the answers to its Prompts, from earlier
/// runs of it, and how many Prompts this run has reached.
pub(super) struct Replay {
    pub(super) answers: Vec<Answer>,
    pub(super) prompts: usize,
}

/// The walks of a tick.
pub(super) struct Walking {
    /// The walks in progress, the newest last, which goes first: a step
    /// waits for whatever a rule started on the one before.
    pub(super) walks: Vec<Walk>,
    /// How many walks this tick has started, so rules which keep starting
    /// them are stopped.
    pub(super) started: u32,
}

/// Statuses started and ended within statuses.
pub(super) struct Nested {
    /// How deep statuses' `on_start` and `on_end` are nested now.
    pub(super) depth: u32,
    /// The uses whose `status` effect is still starting instances, innermost
    /// last. One of these has not ended while it has none, as an instance
    /// it replaced may be followed by another (see Uses in docs/engine/statuses.md).
    pub(super) making_uses: Vec<u64>,
    /// Whose turn is ending, while its `engine.turn_ended` runs, so a
    /// status started then waits for the next one (see How one ends in
    /// DSL.md).
    pub(super) ending_turn: Option<EntityId>,
}

/// A roll being made: its name, what it has so far, and whose it is, if
/// anyone's.
#[derive(Clone)]
pub(super) struct Rolling {
    pub(super) name: String,
    pub(super) record: RollRecord,
    pub(super) roller: Option<EntityId>,
}

/// What is working out some `let`s.
pub(super) struct LetSource<'a> {
    source: &'a Actor,
    cause: u64,
    player: Option<EntityId>,
}

/// The `let` values which need a roll or a call, each worked out as soon
/// as what it reads is known (see `Body::let_stages`).
pub(super) struct LetsAfter<'a> {
    defs: &'a [(String, Expr)],
    stages: BTreeMap<String, usize>,
    lets: BTreeMap<String, Value>,
    from: LetSource<'a>,
}

impl<'g> TickRun<'g> {
    /// A new tick, on a copy of `world`, after the entries on `timeline`,
    /// started by `kind`, e.g. "action", which its span says.
    pub(super) fn new(
        game: &'g GameDefinition,
        world: &World,
        timeline: &crate::entries::Entries,
        time: u64,
        kind: &'static str,
    ) -> Self {
        let span = TickSpan::start(kind, *world.tick + 1);
        let copying = PhaseSpan::start(Phase::Copy);
        let mut world = world.clone();
        copying.end();
        *world.tick += 1;
        TickRun {
            span,
            game,
            world,
            written: Written {
                entries: Vec::new(),
                next_id: timeline.next_id(),
                sequence: 0,
                pinned: BTreeMap::new(),
            },
            pass: 1,
            time,
            queue: Vec::new(),
            last_change: BTreeMap::new(),
            secret_edit: false,
            secret: BTreeSet::new(),
            ran_in_pass: Vec::new(),
            rolling: Vec::new(),
            own_dice: None,
            roll_label: None,
            modifier_holders: std::collections::BTreeMap::new(),
            by_generator: BTreeSet::new(),
            replay: Replay {
                answers: Vec::new(),
                prompts: 0,
            },
            encounter: Vec::new(),
            end_asked: None,
            shared_rolls: Vec::new(),
            walking: Walking {
                walks: Vec::new(),
                started: 0,
            },
            nested: Nested {
                depth: 0,
                making_uses: Vec::new(),
                ending_turn: None,
            },
            beginning: BTreeMap::new(),
            created: 0,
            pass_base: 0,
            meter: crate::budget::start(crate::budget::STEP_BUDGET),
        }
    }

    /// Ends the tick: its world, its entries, and how it went. A tick which
    /// used all of its steps is halted, whatever else happened, as an error
    /// on the way may have been shown in a message and not stopped it.
    pub(super) fn end(mut self, result: Result<(), Halt>) -> (World, Vec<Entry>, Result<(), Halt>) {
        self.record_origins();
        let usage = self.meter.end();
        let steps = usage.used;
        let result = if usage.spent {
            Err(Halt::Budget(usage))
        } else {
            result
        };
        let ended = match &result {
            Ok(()) => TickEnd::Accepted,
            Err(Halt::Prompt(_)) => TickEnd::Waiting,
            Err(Halt::Error(_)) => TickEnd::Halted("error"),
            Err(Halt::Budget(_)) => TickEnd::Halted("budget"),
            Err(Halt::PassLimit(_)) => TickEnd::Halted("passes"),
        };
        self.span.end(self.pass, steps, ended);
        (self.world, self.written.entries, result)
    }

    /// Takes a step from the tick's budget.
    pub(super) fn step(&self) -> Result<(), Halt> {
        crate::budget::charge(1).map_err(|m| Halt::Error(m.into()))
    }

    /// Ends the statuses whose `lasts` is up, and what was made to last a
    /// while goes.
    fn end_what_ran_out(&mut self, now: u64, cause: u64) -> Result<(), Halt> {
        self.made_ran_out(now, cause)?;
        let ran_out: Vec<EntityId> = self
            .world
            .instances
            .iter()
            .filter(|l| l.due.is_some_and(|d| d <= now))
            .map(|l| l.id)
            .collect();
        for id in ran_out {
            self.finish_instance(id, StatusEnd::Lasts, &Actor::Engine, cause)?;
        }
        let due = |p: &&Playing| p.due.is_some_and(|d| d <= now);
        let ran_out: Vec<u64> = self.world.plays.iter().filter(due).map(|p| p.id).collect();
        self.end_plays(&ran_out, StatusEnd::Lasts, &Actor::Engine, cause)
            .map_err(Halt::Error)
    }

    /// A tick of Game Time passing: emits the events scheduled for now, in
    /// the order they were scheduled, then the system's time event, and
    /// runs Passes until the world settles.
    pub(super) fn pass_time(&mut self, passed: u64) -> Result<(), Halt> {
        let now = *self.world.time.now;
        if STATUSES_RUN {
            self.end_what_ran_out(now, passed)?;
        }
        let (due, waiting): (Vec<Scheduled>, Vec<Scheduled>) =
            std::mem::take(&mut *self.world.time.queue)
                .into_iter()
                .partition(|s| s.due <= now);
        *self.world.time.queue = waiting;
        // A scheduled event is emitted for the act it was scheduled for.
        let mut emits: Vec<(Planned, &Actor, u64, Option<Option<crate::world::Origin>>)> = due
            .into_iter()
            .map(|s| {
                (
                    Planned::Emit {
                        event: s.event,
                        target: s.target,
                        args: s.args,
                    },
                    &Actor::Queue,
                    s.cause,
                    Some(s.origin),
                )
            })
            .collect();
        if let Some(time) = &self.game.system.time {
            emits.push((
                Planned::Emit {
                    event: time.event.clone(),
                    target: None,
                    args: BTreeMap::new(),
                },
                &Actor::Engine,
                passed,
                None,
            ));
        }
        for (planned, actor, cause, origin) in emits {
            let event = self.written.next_id;
            if let Some(origin) = origin {
                self.pin(event, origin);
            }
            self.apply(planned, actor, cause)?;
        }
        self.process()
    }

    /// Sends `engine.chapter_started`, and runs Passes until the world
    /// settles.
    pub(super) fn chapter_event(&mut self, cause: u64) -> Result<(), Halt> {
        // The first scenario is the world beginning
        let event = if self.world.chapter <= 1 {
            WORLD_STARTED
        } else {
            CHAPTER_STARTED
        };
        let start = Planned::Emit {
            event: event.into(),
            target: None,
            args: BTreeMap::new(),
        };
        self.apply(start, &Actor::Engine, cause)?;
        self.process()
    }

    /// Adds a request for time to the one waiting for the GM, if any: the
    /// larger amount is kept, with every reason.
    #[allow(clippy::too_many_arguments)] // one for each of the effect's keys, and who and why
    pub(super) fn request_time(
        &mut self,
        amount: u64,
        reason: Option<Message>,
        long: bool,
        key: Option<Value>,
        askers: &[EntityId],
        actor: &Actor,
        cause: u64,
    ) {
        if amount == 0 || self.world.ended.is_some() {
            return;
        }
        let id = self.push(
            actor,
            Some(cause),
            None,
            EntryKind::TimeRequested {
                amount,
                reason: reason.clone(),
            },
        );
        let round = *actor == Actor::Turns;
        let request = self.world.time.request.get_or_insert(TimeRequest {
            amount: 0,
            reasons: Vec::new(),
            asked_by: Vec::new(),
            cause: id,
            long,
            held: false,
            round,
            asks: Vec::new(),
        });
        // A world stored before the asks were kept has one request, whole
        if request.asks.is_empty() && request.amount > 0 {
            request.asks.push(Ask {
                amount: request.amount,
                reason: None,
                asked_by: None,
                cause: request.cause,
                long: request.long,
                round: request.round,
                key: None,
            });
        }
        request.round &= round;
        if amount > request.amount {
            request.amount = amount;
            request.cause = id;
            request.long = long;
        }
        request.reasons.extend(reason.clone());
        for asker in askers {
            if !request.asked_by.contains(asker) {
                request.asked_by.push(*asker);
            }
        }
        request.asks.push(Ask {
            amount,
            reason,
            asked_by: askers.first().copied(),
            cause: id,
            long,
            round,
            key,
        });
    }

    /// Withdraws the requests for time which were asked for with `key`: what
    /// is left of the one waiting is made again from the rest, as they asked,
    /// or it goes if nothing is. A request held by the GM stays held.
    pub(super) fn withdraw_time(&mut self, key: &Value, actor: &Actor, cause: u64) {
        let Some(request) = self.world.time.request.as_mut() else {
            return;
        };
        let (gone, kept): (Vec<Ask>, Vec<Ask>) = std::mem::take(&mut request.asks)
            .into_iter()
            .partition(|a| a.key.as_ref() == Some(key));
        if gone.is_empty() {
            request.asks = kept;
            return;
        }
        let was = request.amount;
        if kept.is_empty() {
            *self.world.time.request = None;
        } else {
            request.asks = kept;
            request.amount = 0;
            request.reasons.clear();
            request.asked_by.clear();
            request.round = true;
            for ask in &request.asks {
                if ask.amount > request.amount {
                    request.amount = ask.amount;
                    request.cause = ask.cause;
                    request.long = ask.long;
                }
                request.reasons.extend(ask.reason.clone());
                if let Some(who) = ask.asked_by
                    && !request.asked_by.contains(&who)
                {
                    request.asked_by.push(who);
                }
                request.round &= ask.round;
            }
        }
        self.push(
            actor,
            Some(cause),
            None,
            EntryKind::TimeAnswered {
                answer: TimeAnswer::Withdrawn,
                amount: gone.iter().map(|a| a.amount).max().unwrap_or(was),
            },
        );
    }

    /// Puts a message on the Timeline, with `ERROR` in place of any part
    /// which could not be worked out, and then each such error, caused by
    /// it, so a message never stops a tick (see Null in docs/dsl/language-rules.md).
    pub(super) fn say(
        &mut self,
        m: &Expr,
        scope: &Scope,
        actor: &Actor,
        cause: u64,
        target: Option<EntityId>,
    ) -> u64 {
        let eval = Eval::new(self.game, &self.world);
        let message = eval.message(m, scope);
        let errors = eval.take_message_errors();
        let id = self.push(actor, Some(cause), target, EntryKind::Message { message });
        self.message_errors(errors, id, target);
        id
    }

    /// Records errors in messages, which were shown as `ERROR`.
    pub(super) fn message_errors(
        &mut self,
        errors: Vec<EvalError>,
        cause: u64,
        target: Option<EntityId>,
    ) {
        for e in errors {
            let message = error_text(self.game, &e);
            self.push(
                &Actor::Engine,
                Some(cause),
                target,
                EntryKind::Error { message },
            );
        }
    }

    pub(super) fn push(
        &mut self,
        actor: &Actor,
        cause: Option<u64>,
        target: Option<EntityId>,
        kind: EntryKind,
    ) -> u64 {
        let id = self.written.next_id;
        self.written.next_id += 1;
        self.written.sequence += 1;
        let caused = cause.is_some_and(|c| self.secret.contains(&c));
        if crate::timeline::secret_in_run(&kind, caused) {
            self.secret.insert(id);
        }
        let subject = crate::timeline::subject_of(&kind, target);
        let (apart, present) = self.world.apart_from(self.game, subject);
        let apart = Some(apart);
        self.written.entries.push(Entry {
            id,
            tick: *self.world.tick,
            pass: self.pass,
            sequence: self.written.sequence,
            time: self.time,
            actor: actor.to_string(),
            cause,
            target,
            apart,
            present,
            kind,
        });
        id
    }

    pub(super) fn run_action(
        &mut self,
        name: &str,
        inputs: &BTreeMap<String, Value>,
        player: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let with = super::actions::with_in(inputs);
        let Some(action) = super::actions::as_taken(game, name, &with) else {
            if name == END_SUSTAIN {
                return self.stop_sustaining(inputs, player, cause);
            }
            return Ok(());
        };
        let mut scope = with_inputs(Scope::of_self(player), inputs);
        // Its settings, worked out before anything else, wherever it was
        // started from: taken, held or fired (see Settings in docs/dsl/actions.md)
        if scope.get(charming_rpg_dsl::model::SETTING).is_none()
            && let Some(settings) =
                super::actions::settings_value(&Eval::new(game, &self.world), action, &scope)?
        {
            scope.set(charming_rpg_dsl::model::SETTING, settings);
        }
        let actor = Actor::Action(name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        // Its `let` values which an input or a cost reads, before anything is
        // paid, so what it does reads what they were worked out from (see
        // Let values before and after rolls in docs/dsl/actions.md)
        let mut early = BTreeMap::new();
        if !action.early.is_empty() {
            let from = LetSource {
                source: &actor,
                cause,
                player,
            };
            self.work_out_lets(
                &action.lets,
                |n| action.early.iter().any(|e| e == n),
                &mut scope,
                &mut early,
                &from,
            )?;
        }
        // The time the action takes is worked out with the world as it was,
        // like its effects' arguments.
        let takes = match (&action.takes, &game.system.time) {
            (Some(t), _) => {
                let value = Eval::new(game, &self.world).eval(t, &scope)?;
                requested_time(&value, t.span, "`takes`", false)?
            }
            (None, Some(time)) => time.action,
            (None, None) => 0,
        };
        let paid = self.pay_for(action, &scope, player, &actor, cause)?;
        if !action.instead.is_empty() {
            scope.set(charming_rpg_dsl::model::PAID, Value::String(paid));
        }
        // A stopped act does nothing more, but its time still passes (see An
        // action's start in docs/engine/rolls.md).
        let mut input = scope.get("input").cloned().unwrap_or(Value::Null);
        // The modifiers it was taken with are not among its own inputs, but
        // what hears it start is told them
        if let Value::Object(input) = &mut input
            && !with.is_empty()
        {
            let with = with.iter().cloned().map(Value::String).collect();
            input.insert(charming_rpg_dsl::model::WITH.to_string(), Value::List(with));
        }
        if self.announce_start(action, player, input, &actor, cause)? {
            let eval = Eval::new(game, &self.world);
            let label = Some(eval.message(&action.label, &scope));
            drop(eval.take_message_errors());
            if self.world.time.turns.is_none() {
                self.request_time(takes, label, false, None, player.as_slice(), &actor, cause);
            }
            return Ok(());
        }
        let inner = self.work_out_after(early, action.body(), &mut scope, &actor, cause, player)?;
        // The reason for the time, shown to the GM: the action's label.
        let eval = Eval::new(game, &self.world);
        let label = Some(eval.message(&action.label, &scope));
        let errors = eval.take_message_errors();
        self.message_errors(errors, cause, player);
        if let Some(m) = &action.message {
            self.say(m, &scope, &actor, cause, player);
        }
        let steps = self.plan(&action.effects, &scope, &actor, cause, inner)?;
        self.apply_all(steps)?;
        self.action_taken(name, inputs, player, cause)?;
        // In turns, time passes when a round ends (see A round in docs/engine/turns.md).
        if self.world.time.turns.is_none() {
            self.request_time(takes, label, false, None, player.as_slice(), &actor, cause);
        }
        Ok(())
    }

    /// Runs a command for one entity, with the GM's values (see Commands in
    /// docs/engine/gm.md). A requirement which fails skips it, and says so.
    pub(super) fn run_command(
        &mut self,
        name: &str,
        id: EntityId,
        values: &BTreeMap<String, Value>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(command) = game.command(name) else {
            return Ok(());
        };
        let actor = Actor::Command(name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        // What the GM gave, held to the options and defaults which read `self`
        // as `id`'s own: where they fail, `id` is skipped, as for a `require`
        let own = super::commands::own_values(game, &self.world, command, id, values);
        let mut scope = Scope::of_self(Some(id)).with(
            "param",
            Value::Object(own.as_ref().unwrap_or(values).clone()),
        );
        let eval = Eval::new(game, &self.world);
        let failing = match own {
            Err(reason) => Some(vec![crate::timeline::Segment::Text(reason)]),
            Ok(_) => first_failing(&eval, &command.requires, &scope)?,
        };
        if let Some(reason) = failing {
            let errors = eval.take_message_errors();
            let skipped = EntryKind::CommandSkipped {
                command: name.to_string(),
                reason,
            };
            let at = self.push(&actor, Some(cause), Some(id), skipped);
            self.message_errors(errors, at, Some(id));
            return Ok(());
        }
        let inner = self.work_out(command.body(), &mut scope, &actor, cause, Some(id))?;
        if let Some(m) = &command.message {
            self.say(m, &scope, &actor, cause, Some(id));
        }
        let steps = self.plan(&command.effects, &scope, &actor, cause, inner)?;
        self.apply_all(steps)
    }

    /// Runs an ending's effects, its rewards, as the scenario ends, each
    /// change caused by the ending (see Endings in docs/dsl/scenarios.md).
    pub(super) fn run_ending(
        &mut self,
        ending: &'g charming_rpg_dsl::model::EndingDef,
        cause: u64,
    ) -> Result<(), Halt> {
        let actor = Actor::Ending(ending.name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        let mut scope = Scope::of_self(None);
        let inner = self.work_out(ending.body(), &mut scope, &actor, cause, None)?;
        let steps = self.plan(&ending.effects, &scope, &actor, cause, inner)?;
        self.apply_all(steps)?;
        self.process()
    }

    /// Works out an action's or procedure's values, rolls and calls, in
    /// their order (see Rolls in procedures in docs/dsl/procedures.md): `let` values which
    /// do not need a roll, the rolls, then the calls, each `let` value which
    /// needs them worked out as soon as what it reads is known, all in one
    /// moment. Gives the planned effects of each call,
    /// by the call's position among the effects.
    pub(super) fn work_out(
        &mut self,
        body: Body<'g>,
        scope: &mut Scope,
        actor: &Actor,
        cause: u64,
        roller: Option<EntityId>,
    ) -> Result<BTreeMap<usize, Vec<Step>>, Halt> {
        self.work_out_after(BTreeMap::new(), body, scope, actor, cause, roller)
    }

    /// Works out a body as `work_out` does, with the `let` values in `lets`
    /// known already.
    fn work_out_after(
        &mut self,
        mut lets: BTreeMap<String, Value>,
        body: Body<'g>,
        scope: &mut Scope,
        actor: &Actor,
        cause: u64,
        roller: Option<EntityId>,
    ) -> Result<BTreeMap<usize, Vec<Step>>, Halt> {
        let needs = body.lets_needing_rolls();
        let known: BTreeSet<String> = lets.keys().cloned().collect();
        let from = LetSource {
            source: actor,
            cause,
            player: roller,
        };
        self.work_out_lets(
            body.lets,
            |n| !needs.contains_key(n) && !known.contains(n),
            scope,
            &mut lets,
            &from,
        )?;
        let mut rolls = BTreeMap::new();
        for r in body.rolls {
            // A roll whose `when` is false is not made, and the Timeline
            // says so, as for an effect
            if let Some(when) = &r.when {
                let made = Eval::new(self.game, &self.world).condition(when, scope)?;
                self.push(
                    actor,
                    Some(cause),
                    None,
                    EntryKind::Condition {
                        effect: format!("roll {}", r.name),
                        value: made,
                    },
                );
                if !made {
                    let mut not_made = RollRecord::not_made(r.tags.clone());
                    if let Value::Object(fields) = &mut not_made {
                        fields.insert(ORIGIN.into(), self.origin_value(cause));
                    }
                    rolls.insert(r.name.clone(), not_made);
                    scope.set("roll", Value::Object(rolls.clone()));
                    continue;
                }
            }
            let record = self.roll(r, scope, actor, cause, roller)?;
            let origin = self.origin_value(cause);
            rolls.insert(r.name.clone(), record_value(&record, &origin));
            scope.set("roll", Value::Object(rolls.clone()));
        }
        let mut after = LetsAfter {
            defs: body.lets,
            stages: body.let_stages(),
            lets,
            from,
        };
        self.lets_at(&mut after, |s| s == 0, scope)?;
        let inner = self.calls_with(body.effects, scope, actor, cause, roller, Some(&mut after))?;
        // Any reading a call which is not there
        self.lets_at(&mut after, |s| s > body.effects.len(), scope)?;
        Ok(inner)
    }

    /// Works out those of `after`'s `let` values whose stage is wanted.
    fn lets_at(
        &mut self,
        after: &mut LetsAfter<'_>,
        wanted: impl Fn(usize) -> bool,
        scope: &mut Scope,
    ) -> Result<(), Halt> {
        let stages = &after.stages;
        let defs = after.defs;
        let from = LetSource { ..after.from };
        self.work_out_lets(
            defs,
            |n| stages.get(n).is_some_and(|s| wanted(*s)),
            scope,
            &mut after.lets,
            &from,
        )
    }

    /// Makes the calls to procedures among `effects`, in order, setting
    /// `call.<name>` to each named call's results as it is made, a list of
    /// them for one with `for_each`.
    pub(super) fn calls(
        &mut self,
        effects: &[EffectDef],
        scope: &mut Scope,
        actor: &Actor,
        cause: u64,
        roller: Option<EntityId>,
    ) -> Result<BTreeMap<usize, Vec<Step>>, Halt> {
        self.calls_with(effects, scope, actor, cause, roller, None)
    }

    /// Makes the calls, as `calls` does, working out each of `after`'s
    /// `let` values straight after the last call it reads.
    fn calls_with(
        &mut self,
        effects: &[EffectDef],
        scope: &mut Scope,
        actor: &Actor,
        cause: u64,
        roller: Option<EntityId>,
        mut after: Option<&mut LetsAfter<'_>>,
    ) -> Result<BTreeMap<usize, Vec<Step>>, Halt> {
        let game = self.game;
        let mut inner = BTreeMap::new();
        let mut results = BTreeMap::new();
        for (index, effect) in effects.iter().enumerate() {
            let EffectKind::Call {
                procedure, name, ..
            } = &effect.kind
            else {
                continue;
            };
            let Some(p) = game.procedure(procedure) else {
                continue;
            };
            // Once for each item of its `for_each`, as `each`, or once
            let items = match &effect.for_each {
                None => None,
                Some(list) => {
                    let eval = Eval::new(game, &self.world);
                    match eval.eval(list, scope)? {
                        Value::List(items) => Some(items),
                        Value::Null => Some(Vec::new()),
                        other => {
                            return Err(Halt::Error(EvalError {
                                message: format!(
                                    "`for_each` needs a list, but this is {}",
                                    other.type_name()
                                ),
                                span: list.span,
                            }));
                        }
                    }
                }
            };
            let mut made = None;
            match items {
                None => {
                    if let Some((steps, value)) =
                        self.one_call(index, effect, p, scope, actor, cause, roller)?
                    {
                        inner.insert(index, steps);
                        made = Some(value);
                    }
                }
                Some(items) => {
                    let mut steps = Vec::new();
                    let mut values = Vec::new();
                    for item in items {
                        let at = scope.clone().with("each", item);
                        if let Some((more, value)) =
                            self.one_call(index, effect, p, &at, actor, cause, roller)?
                        {
                            steps.extend(more);
                            values.push(value);
                        }
                    }
                    inner.insert(index, steps);
                    made = Some(Value::List(values));
                }
            }
            if let Some(n) = name {
                results.insert(n.clone(), made.unwrap_or(Value::Null));
                scope.set("call", Value::Object(results.clone()));
            }
            if let Some(after) = after.as_deref_mut() {
                self.lets_at(after, |s| s == index + 1, scope)?;
            }
        }
        Ok(inner)
    }

    /// Makes one call, if its `when` allows: its planned effects and its
    /// results, or `None` if it was left out or its requirements failed.
    #[allow(clippy::too_many_arguments)]
    fn one_call(
        &mut self,
        index: usize,
        effect: &EffectDef,
        p: &'g ProcedureDef,
        scope: &Scope,
        actor: &Actor,
        cause: u64,
        roller: Option<EntityId>,
    ) -> Result<Option<(Vec<Step>, Value)>, Halt> {
        let game = self.game;
        let EffectKind::Call {
            procedure,
            name,
            args,
        } = &effect.kind
        else {
            return Ok(None);
        };
        if let Some(when) = &effect.when {
            let run = Eval::new(game, &self.world).condition(when, scope)?;
            self.push(
                actor,
                Some(cause),
                None,
                EntryKind::Condition {
                    effect: format!("effect {} ({procedure})", index + 1),
                    value: run,
                },
            );
            if !run {
                return Ok(None);
            }
        }
        let eval = Eval::new(game, &self.world);
        let mut shown = Vec::new();
        let at = call_scope(&eval, p, args, scope, Some(&mut shown))?;
        let skipped = first_failing(&eval, &p.requires, &at)?;
        let errors = eval.take_message_errors();
        let id = self.push(
            actor,
            Some(cause),
            roller,
            EntryKind::Call {
                procedure: procedure.clone(),
                name: name.clone(),
                args: shown,
                skipped: skipped.clone(),
            },
        );
        self.message_errors(errors, id, roller);
        if skipped.is_some() {
            return Ok(None);
        }
        Ok(Some(self.run_procedure(p, at, id, roller)?))
    }

    /// Works out a procedure, giving its planned effects and its results.
    pub(super) fn run_procedure(
        &mut self,
        p: &'g ProcedureDef,
        mut scope: Scope,
        cause: u64,
        roller: Option<EntityId>,
    ) -> Result<(Vec<Step>, Value), Halt> {
        let actor = Actor::Procedure(p.name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        let inner = self.work_out(p.body(), &mut scope, &actor, cause, roller)?;
        let mut results = self.record_results(&p.results, &scope, &actor, cause, roller)?;
        results.insert(
            "roll".into(),
            scope
                .get("roll")
                .cloned()
                .unwrap_or(Value::Object(BTreeMap::new())),
        );
        let steps = self.plan(&p.effects, &scope, &actor, cause, inner)?;
        Ok((steps, Value::Object(results)))
    }

    /// Works out the `results` of a procedure or an ask, each recorded with
    /// what it read, once all are worked out.
    pub(super) fn record_results(
        &mut self,
        defs: &[(String, Expr)],
        scope: &Scope,
        actor: &Actor,
        cause: u64,
        player: Option<EntityId>,
    ) -> Result<BTreeMap<String, Value>, EvalError> {
        let mut results = BTreeMap::new();
        let mut worked_out = Vec::new();
        {
            let eval = Eval::new(self.game, &self.world);
            for (n, e) in defs {
                let v = eval.eval(e, scope)?;
                worked_out.push((format!("result {n}"), v.clone(), eval.reads(e, scope)));
                results.insert(n.clone(), v);
            }
        }
        for (name, value, reads) in worked_out {
            self.push(
                actor,
                Some(cause),
                player,
                EntryKind::Value { name, value, reads },
            );
        }
        Ok(results)
    }

    /// Works out the `let` values `wanted` names, in written order, each
    /// recorded with what it read.
    pub(super) fn work_out_lets(
        &mut self,
        let_defs: &[(String, Expr)],
        wanted: impl Fn(&str) -> bool,
        scope: &mut Scope,
        lets: &mut BTreeMap<String, Value>,
        from: &LetSource<'_>,
    ) -> Result<(), Halt> {
        let LetSource {
            source,
            cause,
            player,
        } = *from;
        let mut values = Vec::new();
        {
            let eval = Eval::new(self.game, &self.world);
            for (n, e) in let_defs.iter().filter(|(n, _)| wanted(n)) {
                let at = scope.clone().with("let", Value::Object(lets.clone()));
                let v = eval.eval(e, &at)?;
                values.push((n.clone(), v.clone(), eval.reads(e, &at)));
                lets.insert(n.clone(), v);
            }
        }
        for (name, value, reads) in values {
            self.push(
                source,
                Some(cause),
                player,
                EntryKind::Value { name, value, reads },
            );
        }
        scope.set("let", Value::Object(lets.clone()));
        Ok(())
    }

    /// Runs a rule's or watcher's effects: makes its calls, then plans and
    /// applies its effects (see When effect arguments are evaluated in docs/dsl/language-rules.md).
    pub(super) fn run_effects(
        &mut self,
        effects: &[EffectDef],
        scope: &Scope,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        self.run_body(effects, None, scope, actor, cause)
    }

    /// Runs a rule: makes its calls, writes its message, then plans and
    /// applies its effects, in the same order as an action.
    pub(super) fn run_rule(
        &mut self,
        rule: &'g RuleDef,
        scope: &Scope,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        self.run_body(&rule.effects, rule.message.as_ref(), scope, actor, cause)
    }

    /// A rule's or reaction's calls, message and effects, in that order.
    pub(super) fn run_body(
        &mut self,
        effects: &[EffectDef],
        message: Option<&Expr>,
        scope: &Scope,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        let mut scope = scope.clone();
        let this = match scope.get("self") {
            Some(Value::Entity(id)) => Some(*id),
            _ => None,
        };
        let inner = self.calls(effects, &mut scope, actor, cause, this)?;
        if let Some(m) = message {
            self.say(m, &scope, actor, cause, this);
        }
        let steps = self.plan(effects, &scope, actor, cause, inner)?;
        self.apply_all(steps)
    }

    /// Starts a status on each of `entities`, with the use it is kept up by,
    /// if it is sustained: room is made for a new use only once one will start.
    fn start_statuses(
        &mut self,
        status: &str,
        entities: Vec<EntityId>,
        mut sharing: Sharing,
        actor: &Actor,
        cause: u64,
        span: Option<Span>,
    ) -> Result<(), Halt> {
        if let Some(sustain) = &sharing.sustain
            && sharing.source.is_none()
        {
            return Err(Halt::Error(EvalError {
                message: format!("a status sustained as `{sustain}` needs a source to keep it up"),
                span,
            }));
        }
        // What one act starts, with the same sustain from the same source,
        // is one use, however many effects start it, e.g. a spell each
        // target saves against in a rule of its own (see Sustaining in
        // DSL.md)
        if let (Some(sustain), Some(source)) = (&sharing.sustain, sharing.source)
            && sharing.use_id.is_none()
        {
            sharing.use_id = self.act_use(sustain, source, cause);
        }
        // Room is made for a new use only once one will start:
        // with no targets, or only ones where it keeps, stacks
        // or lasts longer, nothing new is kept up.
        let mut room_made = sharing.use_id.is_some();
        for entity in entities {
            if !room_made
                && let (Some(sustain), Some(source)) = (&sharing.sustain, sharing.source)
                && would_start(self.game, &self.world, status, entity, sharing.source)
            {
                let sustain = sustain.clone();
                self.make_room(&sustain, source, actor, cause, span)?;
                room_made = true;
            }
            let entry = self.begin_status(status, entity, &sharing, actor, cause, span)?;
            if let Some(entry) = entry
                && sharing.use_id.is_none()
            {
                sharing.use_id = Some(entry);
                self.nested.making_uses.push(entry);
            }
        }
        self.use_made(sharing.use_id);
        Ok(())
    }

    /// The use the act behind `cause` already keeps up, of `sustain` from
    /// `source`, if it started one in this tick: a use is numbered by the
    /// entry of its first instance, so one this tick started is no older
    /// than the tick's first entry.
    fn act_use(&self, sustain: &str, source: EntityId, cause: u64) -> Option<u64> {
        let first = self.written.entries.first()?.id;
        let act = self.origin_of(cause)?;
        self.world
            .instances
            .iter()
            .filter(|i| {
                i.use_id >= first
                    && i.source == Some(source)
                    && i.sustain.as_deref() == Some(sustain)
            })
            .find(|i| self.origin_of(i.use_id).is_some_and(|o| o.id == act.id))
            .map(|i| i.use_id)
    }

    pub(super) fn apply_all(&mut self, steps: Vec<Step>) -> Result<(), Halt> {
        let mut plays = Vec::new();
        for step in steps {
            let _source = crate::budget::source(&step.actor);
            self.step()?;
            match step.planned {
                Planned::Play {
                    seat,
                    entity,
                    lasts,
                } => plays.push(PlannedPlay {
                    seat,
                    entity,
                    lasts,
                    actor: step.actor,
                    cause: step.cause,
                    span: step.span,
                }),
                Planned::StartStatus {
                    status,
                    entities,
                    source,
                    lasts,
                    sustain,
                    ends,
                    params,
                } => {
                    let sharing = Sharing {
                        lasts,
                        source,
                        use_id: None,
                        sustain,
                        ends,
                        params,
                    };
                    self.start_statuses(
                        &status,
                        entities,
                        sharing,
                        &step.actor,
                        step.cause,
                        step.span,
                    )?;
                }
                Planned::EndStatus {
                    status,
                    entity,
                    stacks,
                    from,
                } => {
                    let (actor, cause, span) = (&step.actor, step.cause, step.span);
                    match (stacks, from) {
                        // Only those from one source, each with its `on_end`
                        (_, Some(source)) => {
                            let ids: Vec<EntityId> = self
                                .endable(&status, entity, actor, cause)
                                .into_iter()
                                .filter(|id| {
                                    self.world
                                        .instances
                                        .iter()
                                        .any(|i| i.id == *id && i.source == source)
                                })
                                .collect();
                            for id in ids {
                                self.finish_instance(id, StatusEnd::Effect, actor, cause)?;
                            }
                        }
                        (Some(n), None) => {
                            self.lose_stacks(&status, entity, n, actor, cause, span)?;
                        }
                        (None, None) => {
                            let how = StatusEnd::Effect;
                            self.finish_status(&status, entity, how, actor, cause)?;
                        }
                    }
                }
                Planned::EndSustain { uses } => {
                    for use_id in uses {
                        let how = SustainEnd::Effect;
                        self.end_use(use_id, how, &step.actor, step.cause)?;
                    }
                }
                Planned::Create(create) => {
                    self.create_kept(*create, &step.actor, step.cause, step.span)?;
                }
                Planned::EndUse { use_id } => {
                    for id in self.instances_of_use(use_id) {
                        let how = StatusEnd::Effect;
                        self.finish_instance(id, how, &step.actor, step.cause)?;
                    }
                }
                Planned::Reroll { dice, keep } => {
                    self.apply_reroll(&dice, keep, &step.actor, step.cause)
                        .map_err(|h| at_span(h, step.span))?;
                }
                Planned::AddToRoll { add, source, tags } => {
                    self.add_to_roll(add, source, tags, &step.actor, step.cause)
                        .map_err(|h| at_span(h, step.span))?;
                }
                planned => {
                    self.apply(planned, &step.actor, step.cause)
                        .map_err(|e| e.or_at(step.span))?;
                }
            }
        }
        self.begin_plays(plays)
    }

    /// The rule runs one pending event or rule makes.
    fn runs_of(&self, pending: Pending, runs: &mut Vec<RuleRun>) {
        let game = self.game;
        match pending {
            Pending::Event {
                event,
                target,
                args,
                cause,
            } => {
                let everywhere = target.is_none() && reaches_everyone(game, &event);
                for (index, rule) in game.rules.iter().enumerate() {
                    if !matches!(&rule.trigger, RuleTrigger::On(on) if *on == *event) {
                        continue;
                    }
                    for (this, instance) in self.selves(rule, target, everywhere) {
                        runs.push(RuleRun {
                            priority: rule.priority,
                            index,
                            this,
                            cause,
                            trigger: Some(self.trigger_of(&event, target, &args, cause)),
                            instance,
                        });
                    }
                }
            }
            Pending::Rule {
                index,
                entity,
                cause,
            } => {
                // A `becomes` has no event, but has an origin: the act which
                // made what it noticed (rule 5 of Origins in docs/engine/timeline.md).
                let origin = self.origin_value(cause);
                runs.push(RuleRun {
                    priority: game.rules[index].priority,
                    index,
                    this: entity,
                    cause,
                    trigger: Some(Value::Object(BTreeMap::from([(
                        ORIGIN.to_string(),
                        origin,
                    )]))),
                    instance: None,
                });
            }
            // Taken out by `process`, which runs them in their place.
            Pending::Trigger(_) => {}
        }
    }

    /// Who a rule runs on, for an event sent to `target`, or to everyone:
    /// each entity it applies to, or for a status's rule, each instance whose
    /// target or source the event was sent to, with its target as `self`.
    pub(super) fn selves(
        &self,
        rule: &RuleDef,
        target: Option<EntityId>,
        everywhere: bool,
    ) -> Vec<(Option<EntityId>, Option<EntityId>)> {
        let game = self.game;
        if let Some(of) = &rule.status {
            return self
                .world
                .instances
                .iter()
                .filter(|i| i.status == of.status)
                .filter(|i| {
                    let whose = match of.of {
                        Whose::Target => Some(i.target),
                        Whose::Source => i.source,
                    };
                    everywhere || (whose.is_some() && whose == target)
                })
                .map(|i| (Some(i.target), Some(i.id)))
                .collect();
        }
        match &rule.applies_to {
            Some(t) if everywhere => self
                .world
                .entities
                .iter()
                .filter(|e| game.is_a(&e.entity_type, t))
                .map(|e| (Some(e.id), None))
                .collect(),
            Some(t) => match target.and_then(|id| self.world.entity(id)) {
                Some(e) if game.is_a(&e.entity_type, t) => vec![(Some(e.id), None)],
                _ => Vec::new(),
            },
            None => vec![(None, None)],
        }
    }

    /// The scope a rule runs in: `self`, and for a status's rule, the
    /// instance and its source. None, if the instance has gone since.
    pub(super) fn rule_scope(
        &self,
        this: Option<EntityId>,
        instance: Option<EntityId>,
    ) -> Option<Scope> {
        let mut scope = Scope::of_self(this);
        if let Some(id) = instance {
            let i = self.world.instance(id)?;
            scope.set("instance", Value::Entity(id));
            scope.set("source", i.source.map_or(Value::Null, Value::Entity));
        }
        Some(scope)
    }

    /// Runs one rule, if its `when` allows.
    fn run_queued(&mut self, run: RuleRun) -> Result<(), Halt> {
        let game = self.game;
        let RuleRun {
            index,
            this,
            cause,
            trigger,
            instance,
            ..
        } = run;
        let rule = &game.rules[index];
        let Some(mut scope) = self.rule_scope(this, instance) else {
            return Ok(());
        };
        if let Some(t) = trigger {
            scope.set("trigger", t);
        }
        let Some(lets) = self.rule_holds(rule, &mut scope)? else {
            return Ok(());
        };
        self.rule_runs(rule, this, &scope, cause, lets)
    }

    /// Whether a rule's `when` holds, and its `let` values (see `let` in
    /// rules and functions in MVP36.md). Those its `when` reads, directly or
    /// through another, are worked out before it; the rest only once it
    /// holds, so a value may read what the `when` checks first. The values
    /// are kept in `scope` as `let`, and given back in written order, with
    /// what each read, to be recorded as the rule runs; none, if its `when`
    /// does not hold.
    pub(super) fn rule_holds(
        &self,
        rule: &RuleDef,
        scope: &mut Scope,
    ) -> Result<Option<Vec<LetValue>>, Halt> {
        let eval = Eval::new(self.game, &self.world);
        let first = rule.lets_before_when();
        let mut lets = BTreeMap::new();
        let mut values = BTreeMap::new();
        let mut work_out = |before: bool, scope: &mut Scope| -> Result<(), Halt> {
            for (i, (n, e)) in rule.lets.iter().enumerate() {
                if first.contains(n) != before {
                    continue;
                }
                let at = scope.clone().with("let", Value::Object(lets.clone()));
                let v = eval.eval(e, &at)?;
                values.insert(i, (n.clone(), v.clone(), eval.reads(e, &at)));
                lets.insert(n.clone(), v);
            }
            if !rule.lets.is_empty() {
                scope.set("let", Value::Object(lets.clone()));
            }
            Ok(())
        };
        work_out(true, scope)?;
        if let Some(when) = &rule.when
            && !eval.condition(when, scope)?
        {
            return Ok(None);
        }
        work_out(false, scope)?;
        Ok(Some(values.into_values().collect()))
    }

    /// Runs a rule whose `when` holds: a step of the budget, and one of the
    /// rules run in this Pass, wherever it was triggered. Its `let` values,
    /// worked out by `rule_holds`, are recorded as it runs.
    pub(super) fn rule_runs(
        &mut self,
        rule: &'g RuleDef,
        this: Option<EntityId>,
        scope: &Scope,
        cause: u64,
        lets: Vec<LetValue>,
    ) -> Result<(), Halt> {
        let actor = Actor::Rule(rule.name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        self.ran_in_pass.push(actor.to_string());
        let id = self.push(
            &actor,
            Some(cause),
            this,
            EntryKind::RuleRun {
                rule: rule.name.clone(),
                // Filled in as the run ends, once every pin is known
                origin: None,
            },
        );
        // A status's rule acts for whoever uses it (rule 4 of Origins in docs/engine/timeline.md).
        if rule.status.is_some()
            && let Some(Value::Entity(instance)) = scope.get("instance")
            && let Some(target) = self
                .world
                .instances
                .iter()
                .find(|i| i.id == *instance)
                .map(|i| i.target)
        {
            let made_by = self.world.origins.get(instance).cloned();
            let woken_by = self.origin_of(cause);
            let acts_for = self.lasting_acts_for(target, made_by, woken_by);
            self.pin(id, acts_for);
        }
        for (name, value, reads) in lets {
            self.push(
                &actor,
                Some(id),
                this,
                EntryKind::Value { name, value, reads },
            );
        }
        self.run_rule(rule, scope, &actor, id)
    }

    /// Runs Passes until nothing is left to do, checking `becomes` conditions
    /// at the end of each.
    pub(super) fn process(&mut self) -> Result<(), Halt> {
        let game = self.game;
        loop {
            {
                let _source = crate::budget::source("`becomes` conditions");
                self.check_becomes()?;
            }
            {
                let _source = crate::budget::source("`until` conditions");
                self.check_until()?;
            }
            {
                let _source = crate::budget::source("sustained statuses");
                self.check_sustains()?;
            }
            {
                let _source = crate::budget::source("zones' statuses");
                let cause = self.written.entries.last().map_or(0, |e| e.id);
                self.settle_zone_statuses(cause)?;
            }
            {
                let _source = crate::budget::source("grants");
                self.check_grants()?;
                self.check_status_grants()?;
            }
            if self.queue.is_empty() {
                if self.walking.walks.is_empty() {
                    return Ok(());
                }
                self.walk_on()?;
                continue;
            }
            if self.pass - self.pass_base >= PASS_LIMIT {
                let mut involved = std::mem::take(&mut self.ran_in_pass);
                for p in &self.queue {
                    involved.push(match p {
                        Pending::Event { event, .. } => format!("event {event}"),
                        Pending::Rule { index, .. } => format!("rule {}", game.rules[*index].name),
                        Pending::Trigger(run) => run.actor.to_string(),
                    });
                }
                let mut seen = std::collections::BTreeSet::new();
                involved.retain(|name| seen.insert(name.clone()));
                return Err(Halt::PassLimit(involved));
            }
            self.pass += 1;
            self.step()?;
            self.written.sequence = 0;
            // Only the last few Passes are reported, which is enough to
            // include every rule in a loop.
            if self.pass - self.pass_base + REPORTED_PASSES <= PASS_LIMIT {
                self.ran_in_pass.clear();
            }
            // An event is heard as those which name it in their `on`, each
            // once, straight after it (see Events in docs/dsl/events.md)
            let mut pending = Vec::new();
            for p in std::mem::take(&mut self.queue) {
                let heard: Vec<Pending> = match &p {
                    Pending::Event {
                        event,
                        target,
                        args,
                        cause,
                    } => game
                        .heard_as(event)
                        .into_iter()
                        .map(|e| Pending::Event {
                            event: e.to_string(),
                            target: *target,
                            args: args.clone(),
                            cause: *cause,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                pending.push(p);
                pending.extend(heard);
            }
            let mut runs: Vec<RuleRun> = Vec::new();
            let mut offers = Vec::new();
            let mut turn_offers = Vec::new();
            let mut holds = Vec::new();
            let mut triggers = Vec::new();
            for p in pending {
                let p = match p {
                    Pending::Trigger(run) => {
                        triggers.push(run);
                        continue;
                    }
                    p => p,
                };
                if let Pending::Event {
                    event,
                    target,
                    args,
                    cause,
                } = &p
                {
                    if event == ENGINE_MOVED {
                        offers.push((*target, args.clone(), *cause));
                    }
                    // An event of the game's own, as a turn's, when a
                    // reaction is on it (see Reactions in docs/dsl/rolls.md)
                    if event == TURN_STARTED
                        || event == TURN_ENDED
                        || event == ACTION_STARTED
                        || (!event.starts_with("engine.")
                            && game.reactions.iter().any(|r| r.on == *event))
                    {
                        turn_offers.push((event.clone(), *target, args.clone(), *cause));
                    }
                    if self.waits_for(event) {
                        holds.push((event.clone(), *target, args.clone(), *cause));
                    }
                    self.ends_on(event, *target, *cause)?;
                    self.recharge_on(event, *target, *cause)?;
                    self.refill_on(event, *target, *cause)?;
                }
                self.runs_of(p, &mut runs);
            }
            // Highest priority first, then in the order rules are defined.
            runs.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.index.cmp(&b.index)));
            // A trigger's effects come after the rules of higher priority.
            let later = runs.iter().position(|r| r.priority <= Priority::Normal);
            let rest = runs.split_off(later.unwrap_or(runs.len()));
            for run in runs {
                self.run_queued(run)?;
            }
            for run in triggers {
                let _source = crate::budget::source(&run.actor);
                self.step()?;
                self.ran_in_pass.push(run.actor.to_string());
                self.run_effects(&run.effects, &run.scope, &run.actor, run.cause)?;
            }
            for run in rest {
                self.run_queued(run)?;
            }
            // As on a roll, those it may concern are asked once the rules
            // have run.
            for (target, args, cause) in offers {
                self.offer_moved(target, &args, cause)?;
            }
            // And those with a reaction on a turn's start or end (see
            // Reactions for creatures nobody plays in docs/engine/turns.md).
            for (event, target, args, cause) in turn_offers {
                self.offer_turn(&event, target, &args, cause)?;
            }
            // Then those holding an action for it (see Readied actions in
            // docs/engine/turns.md).
            for (event, target, args, cause) in holds {
                self.offer_held(&event, target, &args, cause)?;
            }
        }
    }

    /// Ends each instance with an `ends_on` for this event, sent to its
    /// target or source, in the order they started, before the rules on the
    /// event run (see How one ends in docs/dsl/statuses.md). An event sent to no one is
    /// sent to everyone.
    fn ends_on(&mut self, event: &str, target: Option<EntityId>, cause: u64) -> Result<(), Halt> {
        let game = self.game;
        let mut ending = Vec::new();
        for instance in &mut self.world.instances {
            let Some(def) = game.status(&instance.status) else {
                continue;
            };
            let mut ends = false;
            for (index, e) in def.ends_on.iter().chain(&instance.ends).enumerate() {
                let whose = match e.of {
                    Whose::Target => Some(instance.target),
                    Whose::Source => instance.source,
                };
                if e.event != event || whose.is_none() || target.is_some_and(|t| whose != Some(t)) {
                    continue;
                }
                if let Some(at) = instance.waits.iter().position(|w| *w == index) {
                    instance.waits.remove(at);
                    continue;
                }
                ends = true;
            }
            if ends {
                ending.push(instance.id);
            }
        }
        for id in ending {
            self.finish_instance(id, StatusEnd::EndsOn, &Actor::Engine, cause)?;
        }
        Ok(())
    }

    /// Ends each instance whose status's `until` is now true, in the order
    /// they started, with its `on_end` (see How one ends in docs/dsl/statuses.md).
    pub(super) fn check_until(&mut self) -> Result<(), Halt> {
        let game = self.game;
        let mut ending = Vec::new();
        for instance in &self.world.instances {
            let Some(until) = game.status(&instance.status).and_then(|d| d.until.as_ref()) else {
                continue;
            };
            let scope = Scope::of_self(Some(instance.target))
                .with("instance", Value::Entity(instance.id))
                .with("source", instance.source.map_or(Value::Null, Value::Entity));
            if Eval::new(game, &self.world).condition(until, &scope)? {
                ending.push((instance.id, instance.target));
            }
        }
        for (id, target) in ending {
            // Caused by what last changed its target, as a `becomes` is.
            let cause = self.last_change.get(&target).copied();
            let cause = cause
                .or_else(|| self.written.entries.last().map(|e| e.id))
                .unwrap_or(0);
            self.finish_instance(id, StatusEnd::Until, &Actor::Engine, cause)?;
        }
        Ok(())
    }

    /// Fires rules and watchers whose `becomes` condition has changed from
    /// false to true since it was last checked.
    pub(super) fn check_becomes(&mut self) -> Result<(), Halt> {
        let game = self.game;
        let states = becomes_states(game, &self.world)?;
        for Condition {
            key,
            value: now,
            becomer,
            entity,
        } in states
        {
            let before = *self.world.becomes.entry(key.clone()).or_insert(now);
            self.world.becomes.insert(key, now);
            if before || !now {
                continue;
            }
            let cause = entity
                .and_then(|id| self.last_change.get(&id).copied())
                .or_else(|| self.written.entries.last().map(|e| e.id));
            let name = match becomer {
                Becomer::Rule(i) => game.rules[i].name.clone(),
                Becomer::Watcher(i) => game.watchers[i].name.clone(),
            };
            let id = self.push(
                &Actor::Engine,
                cause,
                entity,
                EntryKind::BecameTrue { rule: name.clone() },
            );
            match becomer {
                Becomer::Rule(index) => self.queue.push(Pending::Rule {
                    index,
                    entity,
                    cause: id,
                }),
                Becomer::Watcher(index) => {
                    let effects = &game.watchers[index].effects;
                    self.run_effects(effects, &Scope::of_self(entity), &Actor::Watcher(name), id)?;
                }
            }
        }
        Ok(())
    }
}

/// A `let` value worked out, with its name and what it read, to be recorded.
pub(super) type LetValue = (String, Value, Vec<String>);

/// Whether an event sent to no entity reaches every one: the time event,
/// the start of a world or a chapter, and a clock filling (see Time in docs/dsl/time.md).
pub(super) fn reaches_everyone(game: &GameDefinition, event: &str) -> bool {
    game.heard_with(event)
        .into_iter()
        .any(|e| reaches_everyone_itself(game, e))
        || reaches_everyone_itself(game, event)
}

fn reaches_everyone_itself(game: &GameDefinition, event: &str) -> bool {
    event == CHAPTER_STARTED
        || event == WORLD_STARTED
        || event == charming_rpg_dsl::model::CLOCK_FILLED
        || game.system.time.as_ref().is_some_and(|t| t.event == event)
}

impl TickRun<'_> {
    /// What fills again on `event`, a budget's `refill`, for the entity it
    /// is sent to, or every one for an event which reaches them all, before
    /// the rules on it run: to its `to`, or its `max`, or its default. A
    /// value already there is left, and nothing is recorded (see Budgets in
    /// MVP36.md).
    pub(super) fn refill_on(
        &mut self,
        event: &str,
        target: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let ids: Vec<EntityId> = match target {
            Some(id) => vec![id],
            None if reaches_everyone(game, event) => self
                .world
                .entities
                .iter()
                .filter(|e| !e.is_instance())
                .map(|e| e.id)
                .collect(),
            None => return Ok(()),
        };
        let mut writes = Vec::new();
        {
            let eval = Eval::new(game, &self.world);
            for id in ids {
                let Some(e) = self.world.entity(id) else {
                    continue;
                };
                for a in game.attributes_of(&e.entity_type) {
                    let Some(refill) = &a.refill else {
                        continue;
                    };
                    if !refill.on.iter().any(|o| o == event) {
                        continue;
                    }
                    if let Some(value) = refill_value(&eval, a, id, e.stored.get(&a.name))?
                        && e.stored.get(&a.name) != Some(&value)
                    {
                        writes.push((id, a.name.clone(), value));
                    }
                }
            }
        }
        for (id, name, value) in writes {
            self.change_attribute(id, &name, None, value, &Actor::Engine, cause);
        }
        Ok(())
    }
}

/// What an attribute with a `refill` is worked to now, for the entity `id`
/// which holds `stored`: `refill_to`, or, with `by`, a number only that far
/// towards it. `None` if it is no budget, or says none.
pub(crate) fn refill_value(
    eval: &Eval<'_>,
    a: &charming_rpg_dsl::model::AttributeDef,
    id: EntityId,
    stored: Option<&Value>,
) -> Result<Option<Value>, EvalError> {
    let Some(to) = refill_to(eval, a, id)? else {
        return Ok(None);
    };
    let Some(by) = a.refill.as_ref().and_then(|r| r.by.as_ref()) else {
        return Ok(Some(to));
    };
    let Value::Number(target) = to else {
        return Ok(Some(to));
    };
    let Value::Number(by) = eval.eval(by, &Scope::of_self(Some(id)))? else {
        return Err(format!("`by` of the `refill` of `{}` is not a number", a.name).into());
    };
    let now = match stored {
        Some(v) => v.clone(),
        None => eval.attribute(None, id, &a.name)?,
    };
    let Value::Number(now) = now else {
        return Ok(Some(Value::Number(target)));
    };
    let by = by.max(charming_rpg_dsl::decimal::Decimal::ZERO);
    let moved = match now.cmp(&target) {
        std::cmp::Ordering::Less => now.checked_add(by).map_or(target, |n| n.min(target)),
        std::cmp::Ordering::Greater => now.checked_sub(by).map_or(target, |n| n.max(target)),
        std::cmp::Ordering::Equal => target,
    };
    Ok(Some(Value::Number(moved)))
}

/// What a budget fills again to, read on `id`: its `refill`'s `to`, or its
/// `max`, or its default for one of `id`'s type; `None` if it is no budget,
/// or says none.
pub(crate) fn refill_to(
    eval: &Eval<'_>,
    a: &charming_rpg_dsl::model::AttributeDef,
    id: EntityId,
) -> Result<Option<Value>, EvalError> {
    let Some(refill) = &a.refill else {
        return Ok(None);
    };
    let default = eval
        .world
        .entity(id)
        .and_then(|e| eval.game.default_of(&e.entity_type, &a.name))
        .or(a.default.as_ref());
    Ok(match (&refill.to, &a.max, default) {
        (Some(to), _, _) => Some(eval.eval(to, &Scope::of_self(Some(id)))?),
        (None, Some(_), _) => eval.limits(id, &a.name)?.1.map(Value::Number),
        (None, None, Some(d)) => Some(eval.eval(d, &Scope::new())?),
        (None, None, None) => None,
    })
}
