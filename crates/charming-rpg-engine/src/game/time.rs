//! Game Time: requests for it, and letting it pass (see Time in docs/engine/time.md).

use crate::actor::Actor;
use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::{
    AUTO_TIME_LIMIT, Game, GameError, MAX_LONG_TIME, MAX_TIME_AT_ONCE, Outcome, SURE_TIME_LIMIT,
};
use crate::storage::{Storage, UNDO_LIMIT, Undo};
use crate::timeline::{Entry, EntryKind, TimeAnswer};
use crate::trace::{Phase, PhaseSpan};
use crate::world::{TickStart, TimeRequest, World};

/// A stretch of time passing, whose ticks are stored together as it ends,
/// as one transaction, not each as it is made: a Long Rest is thousands of
/// them, and each written on its own held its world for a minute (see Time
/// passing in docs/engine/time.md). Its entries are the Timeline's since it began.
pub(super) struct Held {
    /// The world as it began, or as its last part stored left it, which it
    /// goes back to if it cannot be stored.
    since: World,
    /// How long the Timeline was then.
    timeline: usize,
    /// The world before each of its last ticks, oldest first, for undo,
    /// which goes no further back than these. They are stored as it ends,
    /// not with each part, as each is a whole world.
    kept: VecDeque<(u64, World)>,
}

impl Held {
    fn new(since: World, timeline: usize) -> Self {
        Held {
            since,
            timeline,
            kept: VecDeque::new(),
        }
    }

    /// Keeps the world before `tick`, forgetting the oldest beyond undo's
    /// reach.
    pub(super) fn keep(&mut self, tick: u64, before: World) {
        if self.kept.len() == UNDO_LIMIT {
            self.kept.pop_front();
        }
        self.kept.push_back((tick, before));
    }
}

/// A stretch of time passed a part at a time, the world's other requests
/// served between its parts (see Time passing in docs/engine/time.md).
pub(super) struct Stretch {
    amount: u64,
    passed: u64,
    /// The answer which passes it, the cause of each unit.
    cause: u64,
    /// How its last unit went.
    last: Outcome,
    then: Then,
}

/// What comes once a stretch of time has passed: what would have come
/// straight after it, had it passed at once.
#[derive(Debug, Clone)]
pub(super) enum Then {
    /// Nothing: the GM passed it.
    Nothing,
    /// The automatic GM answers what was asked for while it passed, having
    /// passed this much towards its limit, for what asked for the time,
    /// which went so (see `answer_automatically`).
    Auto(u64, Outcome),
    /// What follows a tick, for the tick before it: one whose Prompt was
    /// answered, with the time it had still to pass.
    AfterTick(Outcome),
}

/// How far a stretch of time passing in parts has got (see Time passing in
/// docs/engine/time.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passing {
    /// The units of the stretch.
    pub amount: u64,
    /// How many have passed.
    pub passed: u64,
    /// The same in the game's words, e.g. "2 hours of 8 hours".
    pub text: String,
}

/// Whether the entries of a unit of time passing are only the time passing
/// and the time event, no rule having run for it, and in order, so a unit
/// with them alone is repeated by shifting them.
fn only_time_passed(entries: &[Entry]) -> bool {
    let [passed, event] = entries else {
        return false;
    };
    matches!(passed.kind, EntryKind::TimePassed { .. })
        && matches!(&event.kind, EntryKind::Event { args, origin: None, .. } if args.is_empty())
        && event.id == passed.id + 1
        && event.cause == Some(passed.id)
}

/// What the GM may do with an amount of time at once (see Time passing in
/// docs/engine/time.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeCheck {
    /// It passes.
    Fine,
    /// It passes only once the GM has said they are sure, for this reason.
    NotSure(String),
    /// It never passes at once, for this reason.
    TooMuch(String),
}

impl TimeCheck {
    /// Why the time does not pass, if it does not, for a GM who is sure or not.
    pub fn refusal(self, sure: bool) -> Option<String> {
        match self {
            TimeCheck::Fine => None,
            TimeCheck::NotSure(reason) => (!sure).then_some(reason),
            TimeCheck::TooMuch(reason) => Some(reason),
        }
    }
}

impl<S: Storage> Game<S> {
    /// Sets whether a stretch of time with nothing in it passes in one step
    /// (see Time passing in docs/engine/time.md). It does, but for a test which
    /// compares it with each unit passed on its own.
    pub fn set_jumping(&mut self, on: bool) {
        self.jumping = on;
    }

    /// Sets whether a stretch of more than `SURE_TIME_LIMIT` units passes a
    /// part at a time, the API server serving the world's other requests
    /// between its parts (see Time passing in docs/engine/time.md). Off, it passes as
    /// it is answered, as the terminal and tests have it.
    pub fn set_parts(&mut self, on: bool) {
        self.in_parts = on;
    }

    /// How far the stretch of time passing in parts has got, while it does.
    /// Only reads may be made of the world meanwhile; anything else waits
    /// until it has passed (`pass_part`).
    pub fn passing(&self) -> Option<Passing> {
        self.stretch.as_ref().map(|s| Passing {
            amount: s.amount,
            passed: s.passed,
            text: format!(
                "{} of {}",
                self.time_amount(s.passed),
                self.time_amount(s.amount)
            ),
        })
    }

    /// The Timeline entry which asked for the stretch of time passing in
    /// parts, if one is: it tells a stretch from another in the same
    /// world, and every part of it has it (see Traces, logs and metrics
    /// in docs/server/api-server.md).
    pub fn passing_cause(&self) -> Option<u64> {
        self.stretch.as_ref().map(|s| s.cause)
    }

    /// Why nothing which changes the world can be done now, if time is
    /// passing in parts: it is done once it has passed (see `pass_part`).
    pub(super) fn passing_refusal(&self) -> Option<String> {
        self.passing()
            .map(|p| format!("Time is passing: {}. Try again once it has passed.", p.text))
    }

    /// How many units of time have passed in one step, as nothing was in
    /// them, rather than each as a tick, since this game was made.
    pub fn units_jumped(&self) -> u64 {
        self.jumped
    }

    /// The request for time waiting for the GM, if there is one.
    pub fn time_request(&self) -> Option<&TimeRequest> {
        self.world.time.request.as_ref()
    }

    /// The GM approves the request for time, which then passes, as long as it
    /// is not more than the GM may pass without saying they are sure (see
    /// Time passing in docs/engine/time.md).
    pub fn approve_time(&mut self) -> Result<Outcome, GameError> {
        self.approve_time_as(false)
    }

    /// As `approve_time`, when the GM has said they are sure.
    pub fn approve_time_sure(&mut self) -> Result<Outcome, GameError> {
        self.approve_time_as(true)
    }

    fn approve_time_as(&mut self, sure: bool) -> Result<Outcome, GameError> {
        if let Some(waiting) = self.waiting().or_else(|| self.passing_refusal()) {
            return Ok(Outcome::Rejected { reason: waiting });
        }
        if let Some(request) = self.world.time.request.as_ref()
            && let Some(reason) = self.check_request(request).refusal(sure)
        {
            return Ok(Outcome::Rejected { reason });
        }
        self.approve(&Actor::Gm, Then::Nothing)
    }

    /// The GM passes `amount` units of time, whether or not any was
    /// requested, e.g. skipping ahead. Any request is answered by it. More
    /// than the GM may pass without saying they are sure is refused.
    pub fn advance_time(&mut self, amount: u64) -> Result<Outcome, GameError> {
        self.advance_time_as(amount, false)
    }

    /// As `advance_time`, when the GM has said they are sure.
    pub fn advance_time_sure(&mut self, amount: u64) -> Result<Outcome, GameError> {
        self.advance_time_as(amount, true)
    }

    fn advance_time_as(&mut self, amount: u64, sure: bool) -> Result<Outcome, GameError> {
        if let Some(waiting) = self.waiting().or_else(|| self.passing_refusal()) {
            return Ok(Outcome::Rejected { reason: waiting });
        }
        if let Some(reason) = self.check_time(amount).refusal(sure) {
            return Ok(Outcome::Rejected { reason });
        }
        let cause = self.answer_time(&Actor::Gm, TimeAnswer::Advanced, amount)?;
        self.pass_time(amount, cause, Then::Nothing)
    }

    /// What the GM may do with a request for time: as `check_time`, but a
    /// long request, asked for at length on purpose, never needs the GM to
    /// be sure.
    pub fn check_request(&self, request: &TimeRequest) -> TimeCheck {
        if request.long && request.amount <= MAX_LONG_TIME {
            return TimeCheck::Fine;
        }
        self.check_time(request.amount)
    }

    /// What the GM may do with `amount` units of time at once: pass it, pass
    /// it once sure, or not at all (see Time passing in docs/engine/time.md).
    pub fn check_time(&self, amount: u64) -> TimeCheck {
        if amount > MAX_TIME_AT_ONCE {
            TimeCheck::TooMuch(format!(
                "{} is more than can pass at once, which is at most {}; pass it in parts",
                self.time_amount(amount),
                self.time_amount(MAX_TIME_AT_ONCE)
            ))
        } else if amount > SURE_TIME_LIMIT {
            TimeCheck::NotSure(format!(
                "{} would pass, which is more than the {} which pass at once without saying you are sure",
                self.time_amount(amount),
                self.time_amount(SURE_TIME_LIMIT)
            ))
        } else {
            TimeCheck::Fine
        }
    }

    /// The GM holds the request for time; no time passes, and it waits, held,
    /// for the GM to approve it later.
    pub fn hold_time(&mut self) -> Result<Outcome, GameError> {
        if let Some(reason) = self.passing_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let Some(request) = (*self.world.time.request).clone() else {
            return Ok(Outcome::Rejected {
                reason: "No time has been requested.".into(),
            });
        };
        if request.held {
            return Ok(Outcome::Rejected {
                reason: "The request for time is held already.".into(),
            });
        }
        let tick = *self.world.tick;
        let entry = self.entry(
            &Actor::Gm,
            Some(request.cause),
            None,
            EntryKind::TimeAnswered {
                answer: TimeAnswer::Held,
                amount: request.amount,
            },
        );
        if let Some(request) = self.world.time.request.as_mut() {
            request.held = true;
        }
        let entries = vec![entry];
        self.storage.commit(&self.world, &entries)?;
        self.timeline.extend(entries);
        Ok(Outcome::Accepted { tick })
    }

    /// Approves requests for time as an automatic GM does (see Time in docs/engine/time.md),
    /// including those made while the time passes, up to the limit.
    pub(super) fn answer_automatically(&mut self, outcome: Outcome) -> Result<Outcome, GameError> {
        self.answer_automatically_from(outcome, 0)
    }

    /// As `answer_automatically`, having passed `passed` units towards the
    /// limit already.
    fn answer_automatically_from(
        &mut self,
        outcome: Outcome,
        mut passed: u64,
    ) -> Result<Outcome, GameError> {
        while let Some(request) = (*self.world.time.request).clone() {
            if self.world.ended.is_some() || self.world.stopped.is_some() || request.held {
                break;
            }
            // Time running while exploring stops as a fight begins
            if super::turns::gm_mode(&self.game, &self.world)
                != charming_rpg_dsl::model::GmMode::Auto
                && !self.time_runs_now()
            {
                break;
            }
            // A long request is not limited, but by what may pass at once,
            // and does not count towards the limit for those after it
            let over = if request.long {
                request.amount > MAX_LONG_TIME
            } else {
                passed + request.amount > AUTO_TIME_LIMIT
            };
            if over {
                let reasons: Vec<String> = request.reasons.iter().map(|r| self.render(r)).collect();
                let cause = self.answer_time(&Actor::AutoGm, TimeAnswer::Held, request.amount)?;
                let reason = format!(
                    "the automatic GM stopped after {}, as time kept being requested; the last request was for {}: {}",
                    self.time_amount(passed),
                    self.time_amount(request.amount),
                    reasons.join(", ")
                );
                let halted = self.entry(
                    &Actor::Engine,
                    Some(cause),
                    None,
                    EntryKind::Halted {
                        reason: reason.clone(),
                    },
                );
                self.storage.append(std::slice::from_ref(&halted))?;
                self.timeline.push(halted);
                return Ok(Outcome::Halted { reason });
            }
            if !request.long {
                passed += request.amount;
            }
            let o = self.approve(&Actor::AutoGm, Then::Auto(passed, outcome.clone()))?;
            if !matches!(o, Outcome::Accepted { .. }) {
                return Ok(o);
            }
        }
        Ok(outcome)
    }

    /// Approves the request for time, which passes, and `then` comes after
    /// it.
    pub(super) fn approve(&mut self, by: &Actor, then: Then) -> Result<Outcome, GameError> {
        let Some(request) = (*self.world.time.request).clone() else {
            return Ok(Outcome::Rejected {
                reason: "No time has been requested.".into(),
            });
        };
        let cause = self.answer_time(by, TimeAnswer::Approved, request.amount)?;
        self.pass_time(request.amount, cause, then)
    }

    /// Records an answer to the request for time, which no longer waits.
    /// Gives the answer's entry, the cause of any time which passes.
    pub(super) fn answer_time(
        &mut self,
        by: &Actor,
        answer: TimeAnswer,
        amount: u64,
    ) -> Result<u64, GameError> {
        let request = self.world.time.request.take();
        let entry = self.entry(
            by,
            request.map(|r| r.cause),
            None,
            EntryKind::TimeAnswered { answer, amount },
        );
        let id = entry.id;
        let entries = vec![entry];
        self.storage.commit(&self.world, &entries)?;
        self.timeline.extend(entries);
        Ok(id)
    }

    /// Passes `amount` units of Game Time, each as its own tick (see Time
    /// passing in docs/engine/time.md). Stops if a tick is halted or stopped at a
    /// Prompt, or the scenario ends. `then` is what comes after it, which
    /// the caller does, unless it passes in parts, when it waits for the
    /// last part (`pass_part`), and this gives `Outcome::Passing`.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(
            level = "info",
            name = "time passes",
            skip_all,
            fields(
                charming.units = crate::trace::number(amount),
                charming.ticks = tracing::field::Empty,
                charming.jumped = tracing::field::Empty,
                charming.copy_ms = tracing::field::Empty,
                charming.rules_ms = tracing::field::Empty,
                charming.store_ms = tracing::field::Empty,
            )
        )
    )]
    pub(super) fn pass_time(
        &mut self,
        amount: u64,
        cause: u64,
        then: Then,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.passing_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        // Its ticks' phases summed on its span, as it ends however it ends
        let _stretch = crate::trace::Stretch::start();
        // Its ticks held, and stored together as it ends, however it ends
        let holding = self.held.is_none();
        if holding {
            self.held = Some(Held::new(self.world.clone(), self.timeline.len()));
            // A long stretch, out of a fight, passes in parts, its answer
            // given now (see Time passing in docs/engine/time.md)
            if self.in_parts && amount > SURE_TIME_LIMIT && self.world.time.turns.is_none() {
                self.stretch = Some(Stretch {
                    amount,
                    passed: 0,
                    cause,
                    last: Outcome::Accepted {
                        tick: *self.world.tick,
                    },
                    then,
                });
                return Ok(Outcome::Passing {
                    tick: *self.world.tick,
                    amount,
                    text: self.time_amount(amount),
                });
            }
        }
        let jumped = self.jumped;
        let passed = self.pass_units(amount, cause);
        #[cfg(feature = "trace")]
        tracing::Span::current().record(
            "charming.jumped",
            crate::trace::number(self.jumped - jumped),
        );
        #[cfg(not(feature = "trace"))]
        let _ = jumped;
        let stored = if holding { self.store_held() } else { Ok(()) };
        let outcome = passed?;
        stored?;
        Ok(outcome)
    }

    /// Passes the next part of the stretch of time passing in parts, if
    /// there is one: a unit at a time, until `more` says to stop, which it
    /// is asked after each, or the stretch ends. The part is stored, as one
    /// transaction, so the world in memory and in its file are the same
    /// between parts, at the end of a unit, and what was read then is never
    /// taken back. Once the stretch ends, what would have come after it
    /// comes (`Then`), which may begin another. Gives `Outcome::Passing`
    /// while time is still passing, and otherwise how it ended.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(
            level = "info",
            name = "time passes, a part",
            skip_all,
            fields(
                charming.ticks = tracing::field::Empty,
                charming.jumped = tracing::field::Empty,
                charming.copy_ms = tracing::field::Empty,
                charming.rules_ms = tracing::field::Empty,
                charming.store_ms = tracing::field::Empty,
            )
        )
    )]
    pub fn pass_part(&mut self, more: &mut dyn FnMut() -> bool) -> Result<Outcome, GameError> {
        let Some(mut stretch) = self.stretch.take() else {
            return Ok(Outcome::Accepted {
                tick: *self.world.tick,
            });
        };
        let _stretch = crate::trace::Stretch::start();
        let jumped = self.jumped;
        let ended = loop {
            if stretch.passed >= stretch.amount || self.world.ended.is_some() {
                break Ok(stretch.last.clone());
            }
            match self.pass_unit(stretch.passed, stretch.amount, stretch.cause) {
                Ok((last @ Outcome::Accepted { .. }, units)) => {
                    stretch.passed += units;
                    stretch.last = last;
                }
                other => break other.map(|(o, _)| o),
            }
            if stretch.passed < stretch.amount && !more() {
                self.store_part(false)?;
                let passing = Outcome::Passing {
                    tick: *self.world.tick,
                    amount: stretch.amount,
                    text: self.time_amount(stretch.amount),
                };
                self.stretch = Some(stretch);
                return Ok(passing);
            }
        };
        #[cfg(feature = "trace")]
        tracing::Span::current().record(
            "charming.jumped",
            crate::trace::number(self.jumped - jumped),
        );
        #[cfg(not(feature = "trace"))]
        let _ = jumped;
        let stored = self.store_held();
        let outcome = ended?;
        stored?;
        if !matches!(outcome, Outcome::Accepted { .. }) {
            return Ok(outcome);
        }
        match stretch.then {
            Then::Nothing => Ok(outcome),
            Then::Auto(passed, asked) => self.answer_automatically_from(asked, passed),
            Then::AfterTick(tick) => self.after_tick(tick),
        }
    }

    /// Stops the stretch of time passing in parts where it has got to, as
    /// the world closes, e.g. as the server stops, saying so on the
    /// Timeline: `why`, and how much passed. The GM passes the rest again.
    pub fn stop_passing(&mut self, why: &str) -> Result<(), GameError> {
        let Some(stretch) = self.stretch.take() else {
            return Ok(());
        };
        let reason = format!(
            "time stopped passing after {} of {}, as {why}; the GM can pass the rest",
            self.time_amount(stretch.passed),
            self.time_amount(stretch.amount)
        );
        let halted = self.entry(
            &Actor::Engine,
            Some(stretch.cause),
            None,
            EntryKind::Halted { reason },
        );
        self.timeline.push(halted);
        self.store_held()
    }

    /// Stores what the stretch held has passed since it began, or since its
    /// last part was stored, and goes on holding it. The worlds kept for
    /// undo are stored only with the `last` part, as each is a whole world,
    /// and a part need not wait for them: until then, those kept before the
    /// stretch stay, each still the world before its tick.
    fn store_part(&mut self, last: bool) -> Result<(), GameError> {
        let Some(held) = self.held.as_mut() else {
            return Ok(());
        };
        let entries = self.timeline.since(held.timeline);
        let kept: &[(u64, World)] = if last {
            held.kept.make_contiguous()
        } else {
            &[]
        };
        if entries.is_empty() && kept.is_empty() {
            return Ok(());
        }
        let storing = PhaseSpan::start(Phase::Store);
        let undo = if last {
            Undo::KeepEach(kept)
        } else {
            Undo::Same
        };
        let stored = self.storage.commit_tick(&self.world, entries, undo);
        storing.end();
        if let Err(e) = stored {
            // The world goes back to as it was last stored, and the
            // stretch ends there
            if let Some(held) = self.held.take() {
                self.world = held.since;
                self.timeline.truncate(held.timeline);
                let last = self.timeline.last().map_or(0, |e| e.id);
                self.secrets
                    .get_mut()
                    .forget_after(last, self.timeline.held());
            }
            self.stretch = None;
            self.stopped_run.clear();
            return Err(e.into());
        }
        held.since = self.world.clone();
        held.timeline = self.timeline.len();
        Ok(())
    }

    /// Stores the ticks of the stretch held, as one transaction: the world
    /// as it is now, every entry since it began, or since its last part was
    /// stored, and the world before each of its last ticks, for undo. If it
    /// cannot be stored, the world and its Timeline go back to how they
    /// were then.
    fn store_held(&mut self) -> Result<(), GameError> {
        let stored = self.store_part(true);
        self.held = None;
        stored
    }

    /// Passes `amount` units, each as its own tick, while the stretch is
    /// held.
    fn pass_units(&mut self, amount: u64, cause: u64) -> Result<Outcome, GameError> {
        let mut outcome = Outcome::Accepted {
            tick: *self.world.tick,
        };
        let mut passed = 0;
        while passed < amount {
            if self.world.ended.is_some() {
                break;
            }
            let units;
            (outcome, units) = self.pass_unit(passed, amount, cause)?;
            if !matches!(outcome, Outcome::Accepted { .. }) {
                break;
            }
            passed += units;
        }
        Ok(outcome)
    }

    /// Passes the next unit of a stretch of `amount` of which `passed` have
    /// passed, and any quiet units after it in one step, and gives how it
    /// went and how many units passed.
    fn pass_unit(
        &mut self,
        passed: u64,
        amount: u64,
        cause: u64,
    ) -> Result<(Outcome, u64), GameError> {
        let context = format!(
            " ({} of {} passed)",
            self.time_amount(passed),
            self.time_amount(amount)
        );
        let first = self.timeline.len();
        crate::budget::take_time_read();
        let outcome = self.run_tick(
            &TickStart::Time { cause },
            Vec::new(),
            &context,
            amount - passed - 1,
        )?;
        if !matches!(outcome, Outcome::Accepted { .. }) {
            return Ok((outcome, 0));
        }
        Ok((outcome, 1 + self.jump_quiet(first, amount - passed - 1)))
    }

    /// After a unit of time which changed nothing but the time, passes as
    /// many of the `left` units as are the same, in one step, and gives how
    /// many it passed (see Time passing in docs/engine/time.md).
    ///
    /// A unit is a tick, which works out the same from the same world: so if
    /// the unit just passed left the world as it was but for the time, read
    /// the time nowhere, and wrote only the entries of time passing, each
    /// unit after it is the same until something comes due, which is the
    /// only way the time itself matters to a tick (`World::next_due`). Each
    /// unit's entries, and the world before each of the last few, are made
    /// as the tick would have, so the world and the Timeline are as if each
    /// had been passed, and the GM, who sees only those, takes nothing from
    /// it. Anything in doubt passes none, and each unit is run.
    fn jump_quiet(&mut self, first: usize, left: u64) -> u64 {
        if left == 0 || !self.jumping || crate::budget::take_time_read() {
            return 0;
        }
        let world = &self.world;
        if world.ended.is_some() || world.stopped.is_some() || world.time.turns.is_some() {
            return 0;
        }
        let now = *world.time.now;
        let quiet = world.next_due().map_or(left, |d| d.saturating_sub(now + 1));
        let jump = left.min(quiet);
        let Some(held) = self.held.as_mut() else {
            return 0;
        };
        let template = self.timeline.since(first);
        let Some(before) = held.kept.back_mut() else {
            return 0;
        };
        let (tick, before) = (before.0, &mut before.1);
        if jump == 0 || tick != *self.world.tick || !only_time_passed(template) {
            return 0;
        }
        // The world before the unit, as it would be but for the time
        let (was_now, was_tick) = (*before.time.now, *before.tick);
        *before.time.now = *self.world.time.now;
        *before.tick = *self.world.tick;
        let same = *before == self.world;
        *before.time.now = was_now;
        *before.tick = was_tick;
        if !same {
            return 0;
        }
        let at = self.clock.now();
        let size = template.len() as u64;
        let base = template[0].id;
        let mut made = Vec::with_capacity(template.len() * jump as usize);
        for j in 1..=jump {
            for e in template {
                let mut e = e.clone();
                e.id += size * j;
                e.tick += j;
                e.time = at;
                e.cause = e.cause.map(|c| if c >= base { c + size * j } else { c });
                if let EntryKind::TimePassed { now } = &mut e.kind {
                    *now += j;
                }
                made.push(e);
            }
        }
        self.timeline.extend(made);
        // Undo reaches back only so far, so only the last units are kept
        let kept_from = jump.saturating_sub(UNDO_LIMIT as u64 - 1).max(1);
        let (tick, now) = (*self.world.tick, *self.world.time.now);
        for j in kept_from..=jump {
            let mut world = self.world.clone();
            *world.tick = tick + j - 1;
            *world.time.now = now + j - 1;
            held.keep(tick + j, world);
        }
        *self.world.tick += jump;
        *self.world.time.now += jump;
        self.jumped += jump;
        jump
    }

    /// An amount of Game Time in the game system's words: its unit, e.g.
    /// "3 rounds", and any larger units it declares, the two largest which
    /// are not nought, e.g. "8 hours" or "1 day and 2 hours" (see Time in
    /// DSL.md).
    pub fn time_amount(&self, amount: u64) -> String {
        self.time_said(amount, false, 2)
    }

    /// How long a world has been going, as its header says it: the largest
    /// unit which is not nought, and the one just below it where that is not
    /// nought, e.g. "8 hours" for 8 hours and 3 rounds, as the rounds of a
    /// fight long over are not worth saying beside the hours which followed.
    pub fn time_elapsed(&self, amount: u64) -> String {
        self.time_said(amount, true, 2)
    }

    /// An amount of Game Time with every unit which is not nought, e.g.
    /// "1 hour, 4 minutes and 5 rounds", for a tooltip on the header's age.
    pub fn time_exact(&self, amount: u64) -> String {
        self.time_said(amount, false, usize::MAX)
    }

    fn time_said(&self, amount: u64, adjacent: bool, most: usize) -> String {
        crate::words::time_said(&self.game, amount, adjacent, most)
    }

    /// The game system's larger units of time, smallest first, each with how
    /// many of the smallest it holds.
    pub fn time_units(&self) -> Vec<crate::summary::TimeUnit> {
        let mut out: Vec<crate::summary::TimeUnit> = Vec::new();
        for larger in self.game.system.time.iter().flat_map(|t| &t.larger) {
            let below = out.last().map_or(1, |u| u.of);
            out.push(crate::summary::TimeUnit {
                unit: larger.name.clone(),
                of: below.saturating_mul(larger.of),
            });
        }
        out
    }

    /// The game system's smallest unit of time, in the singular.
    pub fn time_unit(&self) -> String {
        self.game
            .system
            .time
            .as_ref()
            .map_or("unit", |t| t.unit.as_str())
            .to_string()
    }
}
