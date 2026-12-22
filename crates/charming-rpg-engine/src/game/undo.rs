//! Undo: the GM puts the world back as it was before the last few ticks
//! (see Undo in docs/engine/gm.md). The world before each tick is kept, and putting
//! one back is a tick of its own. Nothing leaves the Timeline.

use crate::actor::Actor;
use crate::words::possessive;
use serde::{Deserialize, Serialize};

use charming_rpg_dsl::model::RuleTrigger;

use super::{Game, GameError, Outcome};
use crate::entries::TurnMark;
use crate::reading::Reading;
use crate::storage::{Storage, UNDO_LIMIT, Undo};
use crate::timeline::{Entry, EntryKind, TurnEntry};
use crate::view::Viewer;
use crate::world::{EntityId, TurnCommand};

/// At most how many of the turns the rules took are told (see What the rules did, said in docs/engine/gm.md).
pub const MAX_RULES_TURNS: usize = 20;

/// A turn the rules took, and what it did, as the Event Log says it: what
/// the GM's column shows (see What the rules did, said in docs/engine/gm.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesTurn {
    /// Whose turn it was.
    pub who: EntityId,
    /// The tick it was taken in, which undoing puts back.
    pub tick: u64,
    /// The Event Log's lines between the turn's start and its end.
    pub lines: Vec<String>,
    /// Why the rules did nothing, in game terms, when `lines` is empty: what
    /// the engine knows of the game's rules for a turn (see What the rules
    /// did, said in docs/engine/gm.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nothing: Option<String>,
    /// Whether the tick can still be undone, and what the tick was, which
    /// undoing it undoes too, e.g. "ending a turn".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo: Option<String>,
}

/// A tick the GM can undo, and what it was, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undoable {
    pub tick: u64,
    pub what: String,
}

impl<S: Storage> Game<S> {
    /// What the GM can undo, newest first. Undoing one undoes those before
    /// it in this list too.
    pub fn undoable(&mut self) -> Result<Vec<Undoable>, GameError> {
        let ticks = self.storage.kept_ticks()?;
        let gm = Viewer::gm(None);
        Ok(ticks
            .into_iter()
            .rev()
            .filter_map(|tick| {
                let start = self.tick_start(tick)?;
                Some(Undoable {
                    tick,
                    what: self.what_tick_was(&start, gm),
                })
            })
            .collect())
    }
    /// The turns the rules took since a turn was last ended by someone
    /// else, since the last Encounter ended, oldest first, each with the Event Log's
    /// lines for it, as `viewer` reads them, and whether it can be undone.
    /// What was undone is left out, and at most `MAX_RULES_TURNS` are told.
    pub fn rules_did(&mut self, viewer: Viewer) -> Result<Vec<RulesTurn>, GameError> {
        let kept = self.storage.kept_ticks()?;
        let mut undone: Vec<(u64, u64)> = Vec::new();
        let mut ends = Vec::new();
        // Only undos, the rules' ends of turns and what stops the looking
        // change what is found, so only they are read, from the index
        for (id, mark) in self.timeline.turn_marks() {
            if undone
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&id))
            {
                continue;
            }
            match mark {
                TurnMark::Undone(first, last) => undone.push((first, last)),
                TurnMark::RulesEnded(who) => {
                    ends.push((id, who));
                    if ends.len() == MAX_RULES_TURNS {
                        break;
                    }
                }
                TurnMark::Stop => break,
            }
        }
        let gm = Viewer::gm(None);
        let mut turns = Vec::new();
        for (end, who) in ends.into_iter().rev() {
            if !self.can_see(who, viewer) {
                continue;
            }
            let Some(ended) = self.timeline.get(end, &self.storage)? else {
                continue;
            };
            // What the rules did: from the turn's start, or from the
            // start of the tick they took it in, if that is later, as
            // when the GM handed it to them part way through.
            // A start before the tick's is not read, as the tick's is later.
            let mut tick_first = 1;
            let mut started = None;
            for e in self.timeline.back_from(end, &self.storage) {
                let e = e?;
                if matches!(&e.kind, EntryKind::Turn {
                    what: TurnEntry::Started { who: w },
                } if w.contains(&who))
                {
                    started = Some(e.id);
                    break;
                }
                if e.tick != ended.tick {
                    tick_first = e.id + 1;
                    break;
                }
            }
            let start = started.map_or(tick_first, |i| tick_first.max(i + 1));
            let undo = kept
                .contains(&ended.tick)
                .then(|| self.tick_start(ended.tick))
                .flatten()
                .map(|first| self.what_tick_was(&first, gm));
            let lines = self.timeline.between(start, end - 1, &self.storage)?;
            let lines = self.log_lines(lines.iter(), viewer);
            let nothing = lines.is_empty().then(|| self.why_rules_did_nothing(who));
            turns.push(RulesTurn {
                who,
                tick: self.seen_tick(ended.tick, viewer),
                lines,
                nothing,
                undo: undo.filter(|_| viewer.gm),
            });
        }
        Ok(turns)
    }
    /// Why the rules had nothing to do on a turn for `who`, from what the
    /// game declares: no `event` for a turn, no rule on it, rules which are
    /// for another kind of creature, or rules whose conditions did not hold.
    fn why_rules_did_nothing(&self, who: EntityId) -> String {
        let name = self.name(who);
        let Some(event) = self
            .game
            .system
            .turns
            .as_ref()
            .and_then(|t| t.event.as_deref())
        else {
            return format!(
                "The rules have nothing to do for {name}: this game names no event for a turn, so they only end it."
            );
        };
        let on = RuleTrigger::On(event.to_string());
        let rules: Vec<_> = self.game.rules.iter().filter(|r| r.trigger == on).collect();
        if rules.is_empty() {
            return format!(
                "The rules have nothing to do for {name}: no rule is on {event}, so they only end the turn."
            );
        }
        let kind = self
            .world
            .entity(who)
            .map(|e| e.entity_type.clone())
            .unwrap_or_default();
        let fits = |r: &&&charming_rpg_dsl::model::RuleDef| {
            r.applies_to
                .as_deref()
                .is_none_or(|t| self.game.is_a(&kind, t))
        };
        if !rules.iter().any(|r| fits(&r)) {
            return format!(
                "The rules have nothing to do for {name}: the rules on {event} are not for a {kind}, so they only end the turn."
            );
        }
        format!(
            "The rules had nothing to do for {name}: no rule on {event} found anything it could do just now."
        )
    }
    /// Puts the world back as it was before tick `to`, undoing it and every
    /// tick after it. The random generator goes back too, so the same
    /// action taken again rolls the same.
    pub fn undo(&mut self, to: u64) -> Result<Outcome, GameError> {
        let kept = self.storage.kept_ticks()?;
        let start = self.tick_start(to).map(|e| e.id);
        let world = match (kept.contains(&to), start) {
            (true, Some(_)) => self.storage.kept_before(to)?,
            _ => None,
        };
        let (Some(mut world), Some(first)) = (world, start) else {
            return Ok(Outcome::Rejected {
                reason: format!(
                    "Tick {to} can no longer be undone. Undo goes back {UNDO_LIMIT} ticks, and not past a restart or the start of a chapter."
                ),
            });
        };
        let last = self.timeline.last().map_or(first, |e| e.id);
        let abandoned = self.abandoned();
        // Ticks and ids go on counting, so neither is used twice.
        *world.tick = *self.world.tick + 1;
        *world.time.next_entity = (*world.time.next_entity).max(*self.world.time.next_entity);
        world.stopped = None;
        let mut entry = self.entry(
            &Actor::Gm,
            None,
            None,
            EntryKind::Undone {
                from: to,
                to: *self.world.tick,
                first,
                last,
            },
        );
        entry.tick = *world.tick;
        entry.id += u64::from(abandoned.is_some());
        let tick = *world.tick;
        let remembered = self.remember_after(&mut world, &entry);
        let entries: Vec<Entry> = abandoned
            .into_iter()
            .chain(std::iter::once(entry))
            .chain(remembered)
            .collect();
        self.storage
            .commit_tick(&world, &entries, Undo::ForgetFrom(to))?;
        // A tick stopped at a Prompt is abandoned.
        self.stopped_run.clear();
        self.world = world;
        self.timeline.extend(entries);
        Ok(Outcome::Accepted { tick })
    }
    /// The first entry of tick `tick`, since the last restart. Ticks count
    /// up from a restart, so the Timeline is read back only while they are
    /// no earlier. A halted tick moves the world's tick on not at all, so
    /// its entries share the number of the tick which next goes through,
    /// and come before it: that tick starts after them.
    fn tick_start(&self, tick: u64) -> Option<Entry> {
        self.timeline
            .back(&self.storage)
            .map_while(Result::ok)
            .take_while(|e| e.tick >= tick)
            .filter(|e| e.tick == tick)
            .take_while(|e| !matches!(e.kind, EntryKind::Halted { .. }))
            .last()
            .map(crate::entries::EntryRef::into_owned)
    }
    /// What a tick was, from its first entry, as `viewer` may be told: "Throw,
    /// by Uugh", "an edit by the GM", "time passing".
    pub(crate) fn what_tick_was(&self, start: &Entry, viewer: Viewer) -> String {
        let name = |id| self.name(id);
        match &start.kind {
            EntryKind::Action { .. } | EntryKind::Command { .. } => self.cause_of(start, viewer),
            EntryKind::Edited { reason, .. } => match reason.as_ref().filter(|_| viewer.gm) {
                Some(r) => format!("an edit by the GM: {r}"),
                None => "an edit by the GM".into(),
            },
            EntryKind::TimePassed { .. } => "time passing".into(),
            // e.g. "asking for Ability check", "Red's answer to Ability check"
            EntryKind::Asked { ask, .. } => format!("asking for {}", self.ask_label(ask)),
            EntryKind::AskAnswered { ask, .. } => match start.target {
                Some(id) => format!(
                    "{} answer to {}",
                    possessive(&name(id)),
                    self.ask_label(ask)
                ),
                None => format!("an answer to {}", self.ask_label(ask)),
            },
            EntryKind::AskWithdrawn { ask, .. } => {
                format!("withdrawing {}", self.ask_label(ask))
            }
            EntryKind::AskRequested { ask, .. } => {
                format!("asking the GM for {}", self.ask_label(ask))
            }
            EntryKind::AskRequestAnswered { ask, .. } => {
                format!("the GM's answer to asking for {}", self.ask_label(ask))
            }
            EntryKind::ChapterEvent { .. } => "the chapter's start".into(),
            EntryKind::SessionStarted { session, .. } => format!("starting session {session}"),
            EntryKind::SessionEnded { session, .. } => format!("ending session {session}"),
            EntryKind::Turn {
                what: TurnEntry::Asked { command },
            } => match command {
                TurnCommand::Start { .. } => "starting an Encounter".into(),
                TurnCommand::StartPrepared { encounter, .. } => {
                    format!("starting encounter {encounter}")
                }
                TurnCommand::Stop => "ending the Encounter".into(),
                TurnCommand::End => "ending a turn".into(),
                TurnCommand::HandOn { next } => format!("handing the turn on to {}", name(*next)),
                TurnCommand::Rules => "the rules taking a turn".into(),
                TurnCommand::Join { who } => format!("{} joining", name(*who)),
                TurnCommand::Leave { who } => format!("{} leaving", name(*who)),
                TurnCommand::Move { .. } => "moving a slot".into(),
                TurnCommand::Now { slot } => format!("bringing {} up now", name(*slot)),
                TurnCommand::Delay { .. } => "delaying a turn".into(),
                TurnCommand::Give { who } => format!("giving {} an action", name(*who)),
                TurnCommand::TakeBack { who } => {
                    format!("taking back {} action", possessive(&name(*who)))
                }
                TurnCommand::Refuse { who, .. } => {
                    format!("refusing {} action", possessive(&name(*who)))
                }
                TurnCommand::Ready { who, .. } => format!("{} readying an action", name(*who)),
                TurnCommand::Fire { who } => format!("{} held action", possessive(&name(*who))),
            },
            _ => "the game's rules".into(),
        }
    }
    /// An ask's label, or its name if the game has no such ask now.
    fn ask_label(&self, ask: &str) -> String {
        super::ask_label(&self.game, ask)
    }
    /// The Event Log's line for an undo, as `viewer` may read it.
    pub(crate) fn undo_line(&self, first: u64, last: u64, viewer: Viewer) -> Option<String> {
        let undone = self
            .timeline
            .between(first, last, &self.storage)
            .unwrap_or_default();
        let mut ticks = Vec::new();
        let mut whats = Vec::new();
        for e in undone.iter() {
            if ticks.contains(&e.tick) {
                continue;
            }
            ticks.push(e.tick);
            let secret = self.secret_entry(e.id);
            let shown = matches!(
                e.kind,
                EntryKind::Action { .. }
                    | EntryKind::Command { .. }
                    | EntryKind::Asked { .. }
                    | EntryKind::AskAnswered { .. }
                    | EntryKind::AskWithdrawn { .. }
                    | EntryKind::AskRequested { .. }
                    | EntryKind::AskRequestAnswered { .. }
                    | EntryKind::Edited { .. }
                    | EntryKind::TimePassed { .. }
                    | EntryKind::Turn { .. }
            );
            if !shown || (secret && !viewer.gm) {
                continue;
            }
            // A reason is for the Timeline alone (see GM edits in docs/engine/gm.md).
            whats.push(match e.kind {
                EntryKind::Edited { .. } => "an edit by the GM".into(),
                _ => self.what_tick_was(e, viewer),
            });
        }
        if whats.is_empty() {
            return None;
        }
        Some(format!("(The GM undid {}.)", whats.join("; ")))
    }
}

impl<'a> Reading<'a> {
    /// The entries undone, as ranges of their ids, first to last.
    pub(crate) fn undone(&self) -> Vec<(u64, u64)> {
        self.timeline.undone()
    }
}
