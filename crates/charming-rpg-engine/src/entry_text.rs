//! Timeline entries in words, for the TTY's `timeline` command and the
//! API's Timeline (see Entries in docs/engine/timeline.md).

use crate::words::possessive;
use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;

use crate::game::Game;
use crate::storage::Storage;
use crate::timeline::{
    Entry, EntryKind, Lifecycle, RollRecord, RollStepKind, StatusEnd, SustainEnd, TimeAnswer,
    TurnEntry,
};
use crate::world::{EntityId, Input, Inputs, TurnCommand, Value};

/// What a status holds, e.g. ` (LIF = 3)`, or nothing if it holds nothing.
fn held_values(stored: &BTreeMap<String, Value>, value: &dyn Fn(&Value) -> String) -> String {
    if stored.is_empty() {
        return String::new();
    }
    let held: Vec<String> = stored
        .iter()
        .map(|(k, v)| format!("{k} = {}", value(v)))
        .collect();
    format!(" ({})", held.join(", "))
}

/// The origin an entry records, for the kinds which record one: its act's
/// entry, or none. None for the other kinds.
fn recorded_origin(e: &Entry) -> Option<Option<u64>> {
    match &e.kind {
        EntryKind::Event { origin, .. }
        | EntryKind::RuleRun { origin, .. }
        | EntryKind::Roll { origin, .. } => Some(*origin),
        _ => None,
    }
}

/// What an entry's words need: the game, and the names, values and inputs
/// it shows (see Entries in docs/engine/timeline.md).
struct Words<'a, S: Storage> {
    game: &'a Game<S>,
}

impl<S: Storage> Words<'_, S> {
    /// An instance is named by what it is on, as it may have gone.
    fn name(&self, id: EntityId) -> String {
        match self.game.instance_of(id) {
            Some(_) => self.game.logged_name(id),
            None => self.game.name(id),
        }
    }

    /// A value in words, an entity by its name.
    fn value(&self, v: &Value) -> String {
        match v {
            Value::Entity(id) => self.name(*id),
            other => self.game.read_text(other),
        }
    }

    /// A point as `(x, y)`.
    fn spot(p: &Point) -> String {
        format!("({}, {})", p.x, p.y)
    }

    /// An action's or answer's inputs, each as ` <name>=<value>`.
    fn inputs(&self, inputs: &Inputs) -> String {
        inputs
            .iter()
            .map(|(k, v)| {
                let shown = match v {
                    Input::Entity(id) => self.name(*id),
                    Input::Path { path, .. } => {
                        path.iter().map(Self::spot).collect::<Vec<_>>().join(" ")
                    }
                    Input::Point { point, .. } => Self::spot(point),
                    Input::Area { area, .. } => Self::spot(area),
                    Input::Value { value: v } => self.value(v),
                    Input::List(items) => items
                        .iter()
                        .filter_map(Input::value)
                        .map(|v| self.value(&v))
                        .collect::<Vec<_>>()
                        .join(","),
                };
                format!(" {k}={shown}")
            })
            .collect::<String>()
    }

    /// Where something is, as `<name>.<holder>`, or nowhere.
    fn place(&self, id: Option<EntityId>, holder: &Option<String>) -> String {
        match (id, holder) {
            (Some(id), Some(h)) => format!("{}.{h}", self.name(id)),
            (Some(id), None) => self.name(id),
            (None, _) => "nowhere".into(),
        }
    }

    /// What the GM ran or asked, with what values, and `word` whom, e.g.
    /// `bonk {amount: 2} on Uugh, Rabbit, secretly`.
    fn asked_of(
        &self,
        name: &str,
        word: &str,
        whom: &[EntityId],
        values: &BTreeMap<String, Value>,
        secret: bool,
    ) -> String {
        let values: Vec<String> = values
            .iter()
            .map(|(k, v)| format!("{k}: {}", self.value(v)))
            .collect();
        let whom: Vec<String> = whom.iter().map(|id| self.name(*id)).collect();
        let how = if secret { ", secretly" } else { "" };
        format!(
            "{name} {{{}}} {word} {}{how}",
            values.join(", "),
            whom.join(", ")
        )
    }

    /// What a status holds, as `held_values` says it.
    fn held(&self, stored: &BTreeMap<String, Value>) -> String {
        held_values(stored, &|v| self.value(v))
    }

    /// An entry's details, by the family of its kind. Every kind is named
    /// here, so a new one does not compile until it is given a family.
    fn details(&self, kind: &EntryKind) -> String {
        use EntryKind as K;
        let words = match kind {
            K::Roll { .. } | K::RollChanged { .. } | K::Turn { .. } => self.rolls(kind),
            K::ScheduledDropped { .. }
            | K::Unscheduled { .. }
            | K::Action { .. }
            | K::RejectedAction { .. }
            | K::Command { .. }
            | K::CommandSkipped { .. }
            | K::Asked { .. }
            | K::AskOpened { .. }
            | K::AskRequested { .. }
            | K::AskRequestAnswered { .. }
            | K::AskSkipped { .. }
            | K::AskAnswered { .. }
            | K::AskWithdrawn { .. }
            | K::Together { .. }
            | K::Message { .. }
            | K::Event { .. }
            | K::RuleRun { .. }
            | K::BecameTrue { .. }
            | K::Call { .. }
            | K::Reminded { .. }
            | K::TriggerFired { .. }
            | K::ZoneFired { .. }
            | K::TriggerEdited { .. }
            | K::Prompted { .. }
            | K::Answered { .. }
            | K::Reaction { .. }
            | K::ActStopped { .. }
            | K::Scheduled { .. } => self.acts(kind),
            K::Lifecycle { .. }
            | K::LayersChanged { .. }
            | K::ChapterStarted { .. }
            | K::SessionStarted { .. }
            | K::SessionEnded { .. }
            | K::EndAsked { .. }
            | K::TreasureAsked { .. }
            | K::TableAsked { .. }
            | K::Renamed { .. }
            | K::EditRolled { .. }
            | K::EditSentBack { .. }
            | K::ChapterEvent { .. }
            | K::Seed { .. }
            | K::Halted { .. }
            | K::Error { .. }
            | K::TimeRequested { .. }
            | K::TimeAnswered { .. }
            | K::TimePassed { .. }
            | K::Edited { .. }
            | K::Undone { .. }
            | K::FreeMoveSet { .. }
            | K::Abandoned { .. }
            | K::OwnDiceSet { .. }
            | K::SeatChanged { .. }
            | K::Shown { .. }
            | K::Hidden { .. }
            | K::PortraitSet { .. }
            | K::GrantRevealed { .. }
            | K::AcceptDiceSet { .. }
            | K::RollDecided { .. }
            | K::TimeRunsSet { .. }
            | K::GmSet { .. }
            | K::RulesPlaySet { .. } => self.admin(kind),
            K::ClockChanged { .. }
            | K::AttributeChanged { .. }
            | K::StatusStarted { .. }
            | K::AbilityGained { .. }
            | K::AbilityLost { .. }
            | K::AbilityReadied { .. }
            | K::AbilityUsed { .. }
            | K::UseRecovered { .. }
            | K::Recovered { .. }
            | K::StatusLonger { .. }
            | K::PlayStarted { .. }
            | K::PlayEnded { .. }
            | K::StatusesLeaving { .. }
            | K::SustainEnded { .. }
            | K::UseEnded { .. }
            | K::StatusEnded { .. }
            | K::Value { .. }
            | K::Condition { .. }
            | K::StatusRefused { .. }
            | K::EntityCreated { .. }
            | K::EntityRemoved { .. } => self.state(kind),
            K::Moved { .. }
            | K::Shuffled { .. }
            | K::Drawn { .. }
            | K::Walk { .. }
            | K::WalkEnded { .. }
            | K::SiteEntered { .. }
            | K::SiteLeft { .. }
            | K::SiteFound { .. }
            | K::MapChanged { .. }
            | K::WallAdded { .. }
            | K::WallRemoved { .. } => self.places(kind),
        };
        words.unwrap_or_default()
    }

    /// The details of a roll or a turn.
    fn rolls(&self, kind: &EntryKind) -> Option<String> {
        Some(match kind {
            EntryKind::Roll {
                name,
                record,
                outcome_reads,
                ..
            } => self.roll_words(name, record, outcome_reads),
            EntryKind::RollChanged { roll, step, total } => format!(
                "{roll} {} {} from {} (total {total})",
                step.kind, step.detail, step.source
            ),
            EntryKind::Turn { what } => self.turn_words(what),
            _ => return None,
        })
    }

    /// The details of the kinds which ask, answer, call and fire: actions, commands, asks, reactions, events, rules and triggers.
    fn acts(&self, kind: &EntryKind) -> Option<String> {
        let game = self.game;
        Some(match kind {
            EntryKind::ScheduledDropped { event, due } => format!("{event}, due at {due}"),
            EntryKind::Unscheduled { event, due } => format!("{event}, due at {due}"),
            EntryKind::Action { action, inputs: i } => format!("{action}{}", self.inputs(i)),
            EntryKind::ActStopped { act, refunded } if refunded.is_empty() => {
                format!("act #{act} stopped")
            }
            EntryKind::ActStopped { act, refunded } => {
                format!("act #{act} stopped, giving back {}", refunded.join(", "))
            }
            EntryKind::RejectedAction {
                action,
                inputs: i,
                reason,
                ..
            } => {
                format!("{action}{}: {}", self.inputs(i), game.render(reason))
            }
            // e.g. `command bonk {amount: 2} on Uugh, Rabbit, secretly`
            EntryKind::Command {
                command,
                on,
                values,
                secret,
            } => self.asked_of(command, "on", on, values, *secret),
            EntryKind::CommandSkipped { command, reason } => {
                format!("{command}: {}", game.render(reason))
            }
            // e.g. `check {dc: 15, skill: "Perception"} of Red, Sable`
            EntryKind::Asked {
                ask,
                on,
                values,
                secret,
            } => self.asked_of(ask, "of", on, values, *secret),
            EntryKind::AskOpened { ask, question } => {
                format!("{ask}: \"{}\"", game.render(question))
            }
            EntryKind::AskSkipped { ask, reason } => {
                format!("{ask}: {}", game.render(reason))
            }
            // e.g. `check, asked at 41, by the player {with: "Salt"}`
            EntryKind::AskAnswered {
                ask,
                asked,
                by,
                inputs: i,
            } => {
                let by = by.text();
                format!("{ask}, asked at {asked}, by {by}{}", self.inputs(i))
            }
            // e.g. `check {skill: "Insight"}, "to read Hssik"`
            EntryKind::AskRequested { ask, values, note } => {
                let values: Vec<String> = values
                    .iter()
                    .map(|(k, v)| format!("{k}: {}", self.value(v)))
                    .collect();
                let note = if note.is_empty() {
                    String::new()
                } else {
                    format!(", \"{note}\"")
                };
                format!("{ask} {{{}}}{note}", values.join(", "))
            }
            // e.g. `check, requested at 41, approved {dc: 15}`
            EntryKind::AskRequestAnswered {
                ask,
                requested,
                approved,
                values,
                reason,
            } => {
                let values: Vec<String> = values
                    .iter()
                    .map(|(k, v)| format!("{k}: {}", self.value(v)))
                    .collect();
                let how = if *approved {
                    format!("approved {{{}}}", values.join(", "))
                } else if reason.is_empty() {
                    "refused".to_string()
                } else {
                    format!("refused: {reason}")
                };
                format!("{ask}, requested at {requested}, {how}")
            }
            EntryKind::AskWithdrawn { ask, asked } | EntryKind::Together { ask, asked } => {
                format!("{ask}, asked at {asked}")
            }
            EntryKind::Message { message } => format!("\"{}\"", game.render(message)),
            EntryKind::Event { event, args, .. } if args.is_empty() => event.clone(),
            EntryKind::Event { event, args, .. } => format!("{event} ({})", args.join(", ")),
            EntryKind::RuleRun { rule, .. } | EntryKind::BecameTrue { rule } => rule.clone(),
            // e.g. `skill_check throw (skill = THROW of Uugh = 40, modifier = 0)`
            EntryKind::Call {
                procedure,
                name,
                args,
                skipped,
            } => {
                let called = name.as_ref().map(|n| format!(" {n}")).unwrap_or_default();
                let args = if args.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", args.join(", "))
                };
                let skipped = skipped
                    .as_ref()
                    .map(|r| format!(" skipped: {}", game.render(r)))
                    .unwrap_or_default();
                format!("{procedure}{called}{args}{skipped}")
            }
            EntryKind::Reminded { note } => note.clone(),
            EntryKind::TriggerFired { name, .. } => name.clone(),
            EntryKind::ZoneFired { bearer, name } => format!("{name} of {}", game.name(*bearer)),
            EntryKind::TriggerEdited { trigger, what, .. } => format!("trigger {trigger} {what}"),
            EntryKind::Prompted { reaction, question } => {
                format!("{reaction}: {}", game.render(question))
            }
            // e.g. `engine.dice: 14, 3 (by player)`
            EntryKind::Answered {
                reaction,
                by,
                faces,
                generator,
                ..
            } if !faces.is_empty() || *generator => {
                let by = by.text();
                let faces: Vec<String> = faces.iter().map(u32::to_string).collect();
                let what = if *generator {
                    "the generator".to_string()
                } else {
                    faces.join(", ")
                };
                format!("{reaction}: {what} (by {by})")
            }
            EntryKind::Answered {
                reaction,
                yes,
                by,
                inputs: chosen,
                ..
            }
            | EntryKind::Reaction {
                reaction,
                yes,
                by,
                inputs: chosen,
            } => {
                let by = by.text();
                format!(
                    "{reaction}: {}{} (by {by})",
                    if *yes { "yes" } else { "no" },
                    self.inputs(chosen)
                )
            }
            EntryKind::Scheduled { event, args, due } if args.is_empty() => {
                format!("{event} at {due}")
            }
            EntryKind::Scheduled { event, args, due } => {
                format!("{event} ({}) at {due}", args.join(", "))
            }
            _ => return None,
        })
    }

    /// The details of the kinds about the world itself: its life, chapters, edits, time, settings and errors.
    fn admin(&self, kind: &EntryKind) -> Option<String> {
        let game = self.game;
        Some(match kind {
            EntryKind::Lifecycle { what } => match what {
                Lifecycle::WorldCreated => "world created".to_string(),
                Lifecycle::GameResumed => "game resumed".into(),
                Lifecycle::ScenarioEnded => "scenario ended".into(),
                Lifecycle::Restarted => "restarted".into(),
            },
            EntryKind::ChapterStarted {
                chapter,
                scenario,
                scenario_version,
                system,
                system_version,
                follows,
                reached,
                ..
            } => {
                let started =
                    format!("{chapter}: {scenario} {scenario_version} ({system} {system_version})");
                // Which ending it follows from, and the GM's choice, where
                // it is not the one reached
                let following = match (follows, reached) {
                    (None, None) => String::new(),
                    (Some(f), r) if Some(f) == r.as_ref() => format!(", following {f}"),
                    (Some(f), Some(r)) => format!(", following {f}, chosen over {r}"),
                    (Some(f), None) => format!(", following {f}, chosen"),
                    (None, Some(r)) => format!(", following no ending, chosen over {r}"),
                };
                format!("{started}{following}")
            }
            // Never in the browser's module, whose games have no layers
            #[cfg(target_arch = "wasm32")]
            EntryKind::LayersChanged { .. } => "layers".into(),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::LayersChanged { layers } if layers.is_empty() => "no layers".into(),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::LayersChanged { layers } => {
                let named = |over: bool| {
                    layers
                        .iter()
                        .filter(|l| l.over == over)
                        .map(|l| match l.version.as_str() {
                            "" => l.name.clone(),
                            v => format!("{} {v}", l.name),
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let (under, over) = (named(false), named(true));
                match (under.is_empty(), over.is_empty()) {
                    (false, true) => format!("layers {under}, under the scenario"),
                    (true, false) => format!("layers {over}, over the scenario"),
                    _ => format!("layers {under} under the scenario, and {over} over it"),
                }
            }
            EntryKind::TableAsked { table, secret } => {
                let name = table_name(&self.game.game, table);
                if *secret {
                    format!("on {name}, secretly")
                } else {
                    format!("on {name}")
                }
            }
            EntryKind::TreasureAsked { encounter } => {
                let label = self
                    .game
                    .game
                    .encounter(encounter)
                    .map_or(encounter.as_str(), |e| e.label());
                format!("the treasure of {label}")
            }
            EntryKind::EndAsked { ending } => match ending {
                Some(e) => format!("ending {e}"),
                None => "with no ending".into(),
            },
            EntryKind::Renamed { before, after } => format!("{before} is now {after}"),
            EntryKind::EditRolled { line } => line.clone(),
            EntryKind::EditSentBack { reason } => format!("sent back: {reason}"),
            EntryKind::ChapterEvent { chapter } => format!("chapter {chapter}"),
            EntryKind::SessionStarted { session, .. } => format!("session {session} started"),
            EntryKind::SessionEnded { session, played } => {
                let names: Vec<String> = played.iter().map(|id| self.name(*id)).collect();
                if names.is_empty() {
                    format!("session {session} ended, counted for nobody")
                } else {
                    format!("session {session} ended, counted for {}", names.join(", "))
                }
            }
            EntryKind::Seed { seed } => format!("random seed {seed}"),
            EntryKind::Halted { reason } => reason.clone(),
            EntryKind::Error { message } => message.clone(),
            EntryKind::TimeRequested { amount, reason } => match reason {
                Some(r) => format!("{} ({})", game.time_amount(*amount), game.render(r)),
                None => game.time_amount(*amount),
            },
            EntryKind::TimeAnswered { answer, amount } => {
                let answer = match answer {
                    TimeAnswer::Approved => "approved",
                    TimeAnswer::Advanced => "advanced",
                    TimeAnswer::Held => "held",
                    TimeAnswer::Withdrawn => "withdrawn",
                };
                format!("{answer} {}", game.time_amount(*amount))
            }
            EntryKind::TimePassed { now } => format!("time is now {now}"),
            EntryKind::Edited { reason, .. } => reason.clone().unwrap_or_default(),
            EntryKind::Undone { from, to, .. } if from == to => format!("tick {from}"),
            EntryKind::Undone { from, to, .. } => format!("ticks {from} to {to}"),
            EntryKind::FreeMoveSet { on } => match on {
                Some(true) => "on".to_string(),
                Some(false) => "off".to_string(),
                None => "as the rules say".to_string(),
            },
            EntryKind::Abandoned { start, .. } => match &**start {
                crate::world::TickStart::Action { action, .. } => format!("action {action}"),
                crate::world::TickStart::Command { command, .. } => format!("command {command}"),
                crate::world::TickStart::Ask { ask, .. } => format!("ask {ask}"),
                crate::world::TickStart::Answer { .. } => "an answer to an ask".to_string(),
                crate::world::TickStart::Turns { .. } => "the turns".to_string(),
                crate::world::TickStart::Time { .. } => "time passing".to_string(),
                _ => "a tick".to_string(),
            },
            EntryKind::SeatChanged { change } => match change {
                crate::world::SeatChange::Add => "added as a seat".to_string(),
                crate::world::SeatChange::Aside => "set aside".to_string(),
                crate::world::SeatChange::Back => "brought back".to_string(),
            },
            EntryKind::OwnDiceSet { on: true }
            | EntryKind::AcceptDiceSet { on: true }
            | EntryKind::TimeRunsSet { on: true } => "on".to_string(),
            EntryKind::OwnDiceSet { on: false }
            | EntryKind::AcceptDiceSet { on: false }
            | EntryKind::TimeRunsSet { on: false } => "off".to_string(),
            EntryKind::GmSet { mode } => match mode {
                charming_rpg_dsl::model::GmMode::Auto => "automatic".to_string(),
                charming_rpg_dsl::model::GmMode::Manual => "manual".to_string(),
            },
            EntryKind::RulesPlaySet { on: true } => "played by the rules".to_string(),
            EntryKind::RulesPlaySet { on: false } => "no longer played by the rules".to_string(),
            EntryKind::GrantRevealed { grant } => format!("grant {grant}"),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::Shown { label, to, .. } => match to {
                crate::world::ShownTo::Everyone => format!("{label}, to everyone"),
                crate::world::ShownTo::Seats(seats) => format!(
                    "{label}, to {}",
                    seats
                        .iter()
                        .map(|s| self.name(*s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            },
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::Hidden { label, from, .. } => match from {
                None => format!("{label}, from everyone"),
                Some(seats) => format!(
                    "{label}, from {}",
                    seats
                        .iter()
                        .map(|s| self.name(*s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            },
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::PortraitSet {
                asset: Some(_),
                label,
            } => label.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::PortraitSet { asset: None, .. } => "none".to_string(),
            _ => return None,
        })
    }

    /// The details of the kinds which change what an entity has: attributes, clocks, statuses, abilities, plays, values and entities.
    fn state(&self, kind: &EntryKind) -> Option<String> {
        if let Some(text) = self.abilities(kind).or_else(|| self.statuses(kind)) {
            return Some(text);
        }
        Some(match kind {
            EntryKind::ClockChanged {
                clock,
                before,
                after,
            } => format!("clock {clock} {before} -> {after}"),
            EntryKind::AttributeChanged {
                attribute,
                before,
                after,
                held_from,
                ..
            } => format!(
                "{attribute} {} -> {}{}",
                self.value(before),
                self.value(after),
                crate::game::log::held_text(*held_from, after)
            ),
            EntryKind::Value {
                name,
                value: v,
                reads,
            } => {
                if reads.is_empty() {
                    format!("{name} = {}", self.value(v))
                } else {
                    format!("{name} = {} (from {})", self.value(v), reads.join(", "))
                }
            }
            EntryKind::Condition { effect, value: v } => format!("{effect} when = {v}"),
            EntryKind::EntityCreated {
                name,
                definition,
                values,
            } => match definition {
                Some(definition) => {
                    let values = self.held(values);
                    format!("{name}, from {definition}{values}")
                }
                None => name.clone(),
            },
            EntryKind::EntityRemoved { name, .. } => name.clone(),
            _ => return None,
        })
    }

    /// The details of the kinds which change what an entity can do: abilities gained, lost, readied and used.
    fn abilities(&self, kind: &EntryKind) -> Option<String> {
        Some(match kind {
            // The module knows no abilities (see What the module carries in docs/page/module.md).
            #[cfg(target_arch = "wasm32")]
            EntryKind::AbilityGained { .. }
            | EntryKind::AbilityLost { .. }
            | EntryKind::AbilityReadied { .. }
            | EntryKind::AbilityUsed { .. }
            | EntryKind::UseRecovered { .. }
            | EntryKind::Recovered { .. } => String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityGained {
                ability,
                source,
                source_name,
                ready,
                used,
                ..
            } => {
                let from = match (source, source_name) {
                    (Some(s), _) => format!(" from {}", self.game.name(*s)),
                    (None, Some(name)) => format!(" from {name}"),
                    (None, None) => String::new(),
                };
                let ready = if *ready { ", ready" } else { "" };
                let used = if *used > 0 {
                    format!(", {used} used")
                } else {
                    String::new()
                };
                format!("{ability}{from}{ready}{used}")
            }
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityLost { ability, .. } => ability.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityReadied { ability, ready, .. } => {
                format!("{ability} {}", if *ready { "ready" } else { "not ready" })
            }
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityUsed { ability, left, .. } => format!("{ability}, {left} left"),
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::UseRecovered { ability, left, .. } => {
                format!("{ability}, a use back, {left} left")
            }
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::Recovered { recovery } => recovery.clone(),
            _ => return None,
        })
    }

    /// The details of the kinds which change what is on an entity: statuses, plays and sustains.
    fn statuses(&self, kind: &EntryKind) -> Option<String> {
        let game = self.game;
        Some(match kind {
            EntryKind::StatusStarted {
                status,
                stored,
                due,
                ..
            } => {
                let until = due.map_or(String::new(), |d| format!(" until {d}"));
                format!("{status}{}{until}", self.held(stored))
            }
            EntryKind::StatusLonger {
                status,
                before,
                due,
                ..
            } => {
                let at = |d: &Option<u64>| d.map_or("until ended".to_string(), |d| d.to_string());
                format!("{status} until {} (was {})", at(due), at(before))
            }
            EntryKind::PlayStarted { seat, entity, due } => {
                let until = due.map_or(String::new(), |d| format!(" until {d}"));
                let what = entity.map_or("nothing".to_string(), |e| game.name(e));
                format!("{} plays {what}{until}", game.name(*seat))
            }
            EntryKind::PlayEnded { seat, entity, how } => {
                let what = entity.map_or("nothing".to_string(), |e| game.name(e));
                format!("{} stops playing {what} ({})", game.name(*seat), how.text())
            }
            EntryKind::StatusesLeaving { how } => match how {
                StatusEnd::Chapter => "for a new chapter".to_string(),
                StatusEnd::Layers => "for a change of house rules".to_string(),
                _ => "for a library".to_string(),
            },
            EntryKind::SustainEnded {
                sustain,
                source,
                use_id,
                how,
            } => {
                let how = match how {
                    SustainEnd::Effect => "ended",
                    SustainEnd::Full => "ended to make room",
                    SustainEnd::Chosen => "chosen to end, to make room",
                    SustainEnd::While => "ended, as its `while` was false",
                    SustainEnd::Limit => "ended, over its limit",
                    SustainEnd::Removed => "ended with its source",
                    SustainEnd::Gm => "ended by the GM",
                };
                format!(
                    "{} stops {sustain} for use {use_id}: {how}",
                    game.name(*source)
                )
            }
            EntryKind::UseEnded {
                use_id,
                status,
                source,
                sustain,
            } => {
                let from = source.map_or(String::new(), |s| format!(" from {}", game.name(s)));
                let kept = sustain
                    .as_ref()
                    .map_or(String::new(), |s| format!(", kept up by {s}"));
                if status.is_empty() {
                    format!("use {use_id}{from}{kept} ended, with nothing it made left")
                } else {
                    format!("{status} use {use_id}{from}{kept} ended, with no instances left")
                }
            }
            EntryKind::StatusEnded {
                status,
                instance,
                how,
                stored,
            } => {
                let how = how.text();
                format!("{status} {} {how}{}", instance.0, self.held(stored))
            }
            EntryKind::StatusRefused { status, reason } => format!("{status}: {reason}"),
            _ => return None,
        })
    }

    /// The details of the kinds which move things: moves, shuffles, draws, walks, maps and walls.
    fn places(&self, kind: &EntryKind) -> Option<String> {
        let game = self.game;
        Some(match kind {
            EntryKind::Moved {
                from,
                from_holder,
                to,
                to_holder,
                from_at,
                to_at,
                cost,
                free,
                forced,
            } => {
                let at = |p: &Option<Point>| {
                    p.map(|p| format!(" ({}, {})", p.x, p.y))
                        .unwrap_or_default()
                };
                let cost = cost.map(|c| format!(", cost {c}")).unwrap_or_default();
                let free = if *free { ", free move" } else { "" };
                let forced = forced
                    .as_ref()
                    .map(|why| format!(", forced by the GM past: {why}"))
                    .unwrap_or_default();
                format!(
                    "from {}{} to {}{}{cost}{free}{forced}",
                    self.place(*from, from_holder),
                    at(from_at),
                    match to {
                        Some(_) => self.place(*to, to_holder),
                        None => "the Off Map".into(),
                    },
                    at(to_at),
                )
            }
            EntryKind::Shuffled { holder, order, .. } => {
                let shown: Vec<String> = order.iter().map(|id| game.name(*id)).collect();
                format!("{holder}: {}", shown.join(", "))
            }
            EntryKind::Drawn {
                holder,
                to,
                to_holder,
                asked,
                drawn,
                stopped,
            } => {
                let asked = asked.map(|n| format!(" of {n}")).unwrap_or_default();
                let stopped = stopped
                    .as_ref()
                    .map(|why| format!(": {why}"))
                    .unwrap_or_default();
                let to = self.place(Some(*to), &Some(to_holder.clone()));
                format!("{drawn}{asked} from {holder} to {to}{stopped}")
            }
            EntryKind::Walk {
                path,
                forced,
                with,
                left_out,
            } => {
                let shown: Vec<String> =
                    path.iter().map(|p| format!("({}, {})", p.x, p.y)).collect();
                let how = if *forced { "forced " } else { "" };
                let names = |ids: &[EntityId]| {
                    let names: Vec<String> = ids.iter().map(|id| game.name(*id)).collect();
                    and_list(&names)
                };
                let with = if with.is_empty() {
                    String::new()
                } else {
                    format!(", with {}", names(with))
                };
                let left_out = if left_out.is_empty() {
                    String::new()
                } else {
                    format!("; {} not on the same cell, so left behind", names(left_out))
                };
                format!("{how}route {}{with}{left_out}", shown.join(", "))
            }
            EntryKind::SiteEntered {
                map,
                site,
                to,
                with,
            } => {
                let names: Vec<String> = with.iter().map(|id| game.name(*id)).collect();
                let with = if names.is_empty() {
                    String::new()
                } else {
                    format!(", with {}", and_list(&names))
                };
                format!(
                    "went into {} by site {site} of {}{with}",
                    game.name(*to),
                    game.name(*map)
                )
            }
            EntryKind::SiteLeft {
                map,
                site,
                from,
                with,
            } => {
                let names: Vec<String> = with.iter().map(|id| game.name(*id)).collect();
                let with = if names.is_empty() {
                    String::new()
                } else {
                    format!(", with {}", and_list(&names))
                };
                format!(
                    "came out of {} by site {site} of {}{with}",
                    game.name(*from),
                    game.name(*map)
                )
            }
            EntryKind::SiteFound { map, site, group } => {
                format!("found {site} on {}, for {group}", game.name(*map))
            }
            EntryKind::WalkEnded { steps, stopped } => match stopped {
                Some(why) => format!("after {steps} steps: {why}"),
                None => format!("after {steps} steps"),
            },
            EntryKind::MapChanged { what, .. } => what.clone(),
            EntryKind::WallAdded { wall, .. } | EntryKind::WallRemoved { wall, .. } => {
                format!("wall {wall}")
            }
            _ => return None,
        })
    }

    /// The details of a roll: every step which made the result, with its
    /// source, then the outcome (see Rolls and values in docs/engine/timeline.md).
    fn roll_words(&self, name: &str, record: &RollRecord, outcome_reads: &[String]) -> String {
        let game = self.game;
        // Every step which made the result, with its source, then the
        // outcome (see Rolls and values in docs/engine/timeline.md).
        let mut details = Vec::new();
        // One die of `NdM` says no more than the total does.
        let says_more = record.dice.len() > 1
            || !record.terms.is_empty()
            || record
                .dice
                .iter()
                .any(|d| d.die.is_some() || !d.parts.is_empty());
        for step in &record.steps {
            match step.kind {
                RollStepKind::Rolled if says_more => {
                    details.push(crate::game::log::dice_said_in(&step.detail));
                }
                RollStepKind::Rolled => {}
                RollStepKind::Kept => details.push(format!("kept {}", step.detail)),
                _ => details.push(format!("{} from {}", step.detail, step.source)),
            }
        }
        // Each symbol the kept dice show, in the order the game
        // declares them (see Dice in docs/dsl/dice.md).
        let symbols: Vec<String> = game
            .game
            .symbols
            .iter()
            .filter_map(|s| match record.symbols.get(&s.name) {
                Some(n) if *n > 0 => Some(format!("{} {n}", s.name)),
                _ => None,
            })
            .collect();
        if !symbols.is_empty() {
            details.push(format!("symbols {}", symbols.join(", ")));
        }
        let because = if outcome_reads.is_empty() {
            String::new()
        } else {
            format!(" (from {})", outcome_reads.join(", "))
        };
        // The grade, or success, then the extras which show, and
        // the margin (see Outcomes in docs/dsl/rolls.md).
        let mut said: Vec<String> = Vec::new();
        match (&record.grade, record.succeeded) {
            (Some(g), _) => said.push(g.grade.clone()),
            (None, Some(true)) => said.push("succeeded".into()),
            (None, Some(false)) => said.push("failed".into()),
            (None, None) => {}
        }
        // Extras in the order their outcome declares them, and any
        // it no longer has after them, by name (see Ordering in
        // DSL.md).
        let declared: Vec<&str> = record
            .grade
            .as_ref()
            .and_then(|g| game.game.outcome(&g.outcome))
            .map(|o| o.extras.iter().map(|x| x.name.as_str()).collect())
            .unwrap_or_default();
        let mut extras: Vec<(&String, &Value)> = record.extras.iter().collect();
        extras.sort_by_key(|(n, _)| {
            declared
                .iter()
                .position(|d| d == n)
                .unwrap_or(declared.len())
        });
        for (extra, value) in extras {
            match value {
                Value::Bool(true) => said.push(extra.clone()),
                Value::Number(n) if *n != Decimal::ZERO => said.push(format!("{extra} {n}")),
                _ => {}
            }
        }
        if let Some(m) = record.margin {
            said.push(format!("margin {m}"));
        }
        let mut outcome = if said.is_empty() {
            String::new()
        } else {
            format!(" {}{because}", said.join(", "))
        };
        // The row it chose of a random table (see Random tables in docs/dsl/tables.md)
        if let Some(t) = &record.table {
            for (i, t) in t.chain().into_iter().enumerate() {
                let then = if i == 0 { "" } else { ", then" };
                outcome.push_str(&format!(
                    "{then}, on {}: {}",
                    table_name(&game.game, &t.table),
                    t.said
                ));
            }
        }
        if details.is_empty() {
            format!(
                "{name} {} = {}{outcome}",
                crate::game::log::dice_said(&record.notation),
                record.total
            )
        } else {
            format!(
                "{name} {} = {} ({}){outcome}",
                crate::game::log::dice_said(&record.notation),
                record.total,
                details.join("; ")
            )
        }
    }

    /// The details of a turn entry: what was asked of the turns, and what
    /// came of it.
    fn turn_words(&self, what: &TurnEntry) -> String {
        let game = self.game;
        let names = |ids: &[EntityId]| {
            let names: Vec<String> = ids.iter().map(|id| game.name(*id)).collect();
            names.join(", ")
        };
        match what {
            TurnEntry::Asked { command } => match command {
                TurnCommand::Start { with: None } => "start".into(),
                TurnCommand::Start { with: Some(with) } => {
                    format!("start with {}", names(with))
                }
                TurnCommand::StartPrepared {
                    encounter, with, ..
                } => match with {
                    Some(with) if !with.is_empty() => {
                        format!("start encounter {encounter} with {}", names(with))
                    }
                    _ => format!("start encounter {encounter}"),
                },
                TurnCommand::Stop => "stop".into(),
                TurnCommand::End => "end".into(),
                TurnCommand::HandOn { next } => {
                    format!("end, handed on to {}", game.name(*next))
                }
                TurnCommand::Rules => "rules".into(),
                TurnCommand::Join { who } => format!("join {}", game.name(*who)),
                TurnCommand::Leave { who } => format!("leave {}", game.name(*who)),
                TurnCommand::Move { slot, after: None } => {
                    format!("move {} first", game.name(*slot))
                }
                TurnCommand::Move {
                    slot,
                    after: Some(after),
                } => format!("move {} after {}", game.name(*slot), game.name(*after)),
                TurnCommand::Delay { after } => {
                    format!("delay after {}", game.name(*after))
                }
                TurnCommand::Now { slot } => format!("now {}", game.name(*slot)),
                TurnCommand::Give { who } => format!("give {}", game.name(*who)),
                TurnCommand::TakeBack { who } => format!("take back {}", game.name(*who)),
                TurnCommand::Refuse { who, action } => {
                    format!("refuse {} {action}", game.name(*who))
                }
                TurnCommand::Ready {
                    who, action, ready, ..
                } => format!("{} readies {action} for {ready}", game.name(*who)),
                TurnCommand::Fire { who } => format!("fire {}", game.name(*who)),
            },
            TurnEntry::Order { slots } => format!("order {}", names(slots)),
            TurnEntry::Ranked { who, rank, says } => {
                let key: Vec<String> = rank.iter().map(ToString::to_string).collect();
                match says {
                    Some(says) => format!("{} ranks {}: {says}", game.name(*who), key.join(", ")),
                    None => format!("{} ranks {}", game.name(*who), key.join(", ")),
                }
            }
            TurnEntry::Started { who } => format!("turn of {}", names(who)),
            TurnEntry::Ended {
                who: Some(id),
                by_rules: false,
            } => format!("{} done", game.name(*id)),
            TurnEntry::Ended {
                who: Some(id),
                by_rules: true,
            } => format!("{} done, by the rules", game.name(*id)),
            TurnEntry::Ended { who: None, .. } => "turn done".into(),
            TurnEntry::Skipped { rolled_by } => {
                format!("skipped {}", game.name(*rolled_by))
            }
            TurnEntry::RoundOver => "round over".into(),
            TurnEntry::Finished => "turns ended".into(),
            TurnEntry::Joined { who, slot } => {
                format!("{} joined, slot {}", game.name(*who), slot + 1)
            }
            TurnEntry::Left { who } => format!("{} left", game.name(*who)),
            TurnEntry::Delayed { who } => format!("{} delayed", game.name(*who)),
            TurnEntry::Given { who } => format!("{} given an action", game.name(*who)),
            TurnEntry::TakenBack { who } => {
                format!("{} action taken back", possessive(&game.name(*who)))
            }
            TurnEntry::Refused { who, action } => {
                let label = game
                    .game
                    .action(action)
                    .map_or_else(|| action.clone(), |a| game.action_label(a, Some(*who)));
                format!("The GM refused {} {label}", possessive(&game.name(*who)))
            }
            TurnEntry::Allowed { who } => format!("{} allowed", game.name(*who)),
            TurnEntry::Readied { who, action, ready } => {
                format!("{} holds {action} for {ready}", game.name(*who))
            }
            TurnEntry::Fired { who, action } => {
                format!("{} takes held {action}", game.name(*who))
            }
            TurnEntry::HoldEnded { who, action } => {
                format!(
                    "{} held {action} ended unused",
                    possessive(&game.name(*who))
                )
            }
        }
    }
}

impl<S: Storage> Game<S> {
    /// The act an entry was done for, if its causes do not say so already:
    /// the nearest of them which records an origin has another, or none, or
    /// the chain ends before the act. So a status's rule acting for whoever
    /// started the status, and a scheduled event for whoever scheduled it,
    /// name their act, and what follows from them does not name it again
    /// (see Entries in docs/engine/timeline.md).
    fn unexplained_origin(&self, e: &Entry) -> Option<u64> {
        let origin = recorded_origin(e)??;
        let mut at = e.cause;
        while let Some(id) = at {
            if id == origin {
                return None;
            }
            let reading = self.reading();
            let cause = reading.entries().get(id, reading.stored).ok()??;
            if let Some(theirs) = recorded_origin(&cause) {
                return (theirs != Some(origin)).then_some(origin);
            }
            at = cause.cause;
        }
        Some(origin)
    }

    /// An act in a few words, by its entry, e.g. `Imp's poison`, for the
    /// entries done for it.
    fn act_words(&self, id: u64) -> String {
        let reading = self.reading();
        let Ok(Some(act)) = reading.entries().get(id, reading.stored) else {
            return String::new();
        };
        let by = |what: &str| match act.target {
            Some(who) => format!("{} {what}", possessive(&self.name(who))),
            None => what.to_string(),
        };
        match &act.kind {
            EntryKind::Action { action, .. } => by(action),
            EntryKind::Reaction { reaction, .. } => by(&self.reaction_name(reaction)),
            EntryKind::Command { command, .. } => format!("command {command}"),
            EntryKind::AskAnswered { ask, .. } => by(&format!("answer to {ask}")),
            EntryKind::Together { ask, .. } => format!("{ask} together"),
            EntryKind::TriggerFired { name, .. } => format!("trigger {name}"),
            EntryKind::Event { .. } => by("turn"),
            other => other.name().to_string(),
        }
    }

    /// One Timeline entry in words, as
    /// `#<id> t<tick>.p<pass>.<sequence> <kind> <details> [<target>] (cause #<id>) (for #<id> <act>) by <actor>`,
    /// e.g. for the TTY's `timeline` command and the API's Timeline. With
    /// `with_time`, the real time it was recorded, as `@<milliseconds>`.
    pub fn entry_text(&self, e: &Entry, with_time: bool) -> String {
        let words = Words { game: self };
        let name = |id: EntityId| words.name(id);
        let details = words.details(&e.kind);
        let target = e
            .target
            .map(|t| format!(" [{}]", name(t)))
            .unwrap_or_default();
        let cause = e
            .cause
            .map(|c| format!(" (cause #{c})"))
            .unwrap_or_default();
        let done_for = self
            .unexplained_origin(e)
            .map(|o| format!(" (for #{o} {})", self.act_words(o)))
            .unwrap_or_default();
        let time = if with_time {
            format!(" @{}", e.time)
        } else {
            String::new()
        };
        format!(
            "#{} t{}.p{}.{} {} {}{target}{cause}{done_for}{time} by {}",
            e.id,
            e.tick,
            e.pass,
            e.sequence,
            e.kind.name(),
            details,
            e.actor
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S: Storage> Game<S> {
    /// An entry as the table says it, in a line, or nothing if it changes
    /// nothing the table would name: a value worked out, a condition read, a
    /// call, a rule run, an event sent, a seed, an attribute set to what it
    /// was. The GM's Timeline folds those by default, and shows them on
    /// asking, as nothing may be lost (see The Timeline in PAGE.md). Words
    /// are what the game labels, or the engine's own plain ones; keys are
    /// never shown where a label exists.
    pub fn entry_words(&self, e: &Entry) -> Option<String> {
        use EntryKind as K;
        let words = Words { game: self };
        let who = e.target.map(|id| words.name(id));
        let by = |line: String| match &who {
            Some(who) => format!("{who}: {line}"),
            None => line,
        };
        Some(match &e.kind {
            K::Condition { .. }
            | K::Value { .. }
            | K::Call { .. }
            | K::RuleRun { .. }
            | K::BecameTrue { .. }
            | K::Event { .. }
            | K::Seed { .. }
            | K::Scheduled { .. }
            | K::Unscheduled { .. }
            | K::ScheduledDropped { .. } => return None,
            K::Edited { reason: None, .. } => return None,
            K::Edited {
                reason: Some(reason),
                ..
            } => format!("The GM edits: {reason}"),
            K::Message { message } => {
                let said = self.render(message);
                if said.is_empty() {
                    return None;
                }
                said
            }
            K::AttributeChanged {
                attribute,
                before,
                after,
                held_from,
                ..
            } => {
                if before == after {
                    return None;
                }
                let ty = e
                    .target
                    .and_then(|id| self.world.entity(id))
                    .map(|entity| entity.entity_type.clone())
                    .unwrap_or_default();
                let label = crate::explain::label_of(&self.game, &ty, attribute);
                by(format!(
                    "{label} {} to {}{}",
                    words.value(before),
                    words.value(after),
                    crate::game::log::held_text(*held_from, after)
                ))
            }
            K::Action { action, inputs } => {
                let label = self.game.action(action).map_or_else(
                    || crate::explain::spoken_key(action),
                    |a| self.action_label(a, e.target),
                );
                let said: Vec<String> = inputs
                    .values()
                    .filter_map(|i| match i {
                        Input::Entity(id) => Some(words.name(*id)),
                        Input::Value { value } => Some(words.value(value)),
                        _ => None,
                    })
                    .collect();
                if said.is_empty() {
                    by(label)
                } else {
                    by(format!("{label} ({})", said.join(", ")))
                }
            }
            // One line for a roll, with all it was made of: the three events
            // the engine sends as it is made are folded
            K::Roll {
                name,
                record,
                outcome_reads,
                ..
            } => by(format!(
                "roll {}",
                held_not_made(&words.roll_words(name, record, outcome_reads))
            )),
            K::RollChanged { roll, step, total } => by(format!(
                "{roll} changed: {} from {} (total {total})",
                step.detail,
                held_not_made(&step.source)
            )),
            K::StatusStarted { status, .. } => {
                by(format!("gains {}", self.status_words(status, e.target)))
            }
            K::StatusEnded { status, .. } => {
                by(format!("loses {}", self.status_words(status, e.target)))
            }
            K::Moved { .. } => by(format!("moves {}", words.details(&e.kind))),
            K::Command { command, on, .. } => {
                let on: Vec<String> = on.iter().map(|id| words.name(*id)).collect();
                format!(
                    "The GM: {} on {}",
                    crate::explain::spoken_key(command),
                    on.join(", ")
                )
            }
            K::Turn { what } => words.turn_words(what),
            // A reaction is named as a thing, "Cast Shield", not asked
            K::Answered {
                reaction,
                yes,
                by: answerer,
                inputs: chosen,
                ..
            }
            | K::Reaction {
                reaction,
                yes,
                by: answerer,
                inputs: chosen,
            } => by(format!(
                "{}: {}{} (by {})",
                self.reaction_name(reaction),
                if *yes { "yes" } else { "no" },
                words.inputs(chosen),
                answerer.text()
            )),
            other => {
                let said = words.details(other);
                let kind = crate::explain::spoken_key(other.name());
                by(if said.is_empty() {
                    kind
                } else {
                    format!("{kind}: {said}")
                })
            }
        })
    }

    /// A status as its label says it, or its key spoken.
    fn status_words(&self, status: &str, on: Option<EntityId>) -> String {
        self.game
            .status(status)
            .and_then(|s| {
                self.eval()
                    .text(&s.label, &crate::eval::Scope::of_self(on))
                    .ok()
            })
            .unwrap_or_else(|| crate::explain::spoken_key(status))
    }
}

/// A roll's words with what gave each step named as a table knows it: "roll
/// modifier blessed on Blessed" is "Blessed", what holds it, not the
/// program's name for a modifier. The record keeps the exact words (see
/// Rolls in the Event Log in docs/engine/timeline.md).
#[cfg(not(target_arch = "wasm32"))]
fn held_not_made(text: &str) -> String {
    const MARK: &str = "roll modifier ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        out.push_str(&rest[..at]);
        let after = &rest[at + MARK.len()..];
        let end = after.find([';', ')', ',']).unwrap_or(after.len());
        let (made, tail) = after.split_at(end);
        match made.split_once(" on ") {
            Some((_, holder)) => out.push_str(holder),
            None => out.push_str(made),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// Names in a list as a sentence says them: "Bryn", "Bryn and Tolan", or
/// "Ash, Bryn and Tolan".
pub(crate) fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A random table as words say it: its label, else its name.
pub(crate) fn table_name(game: &charming_rpg_dsl::model::GameDefinition, name: &str) -> String {
    game.table(name)
        .and_then(|t| t.label.clone())
        .unwrap_or_else(|| name.to_string())
}
