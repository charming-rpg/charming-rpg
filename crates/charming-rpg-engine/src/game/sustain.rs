//! Sustaining: effort a source keeps up, with a limit (see Sustaining in
//! DSL.md).

use crate::actor::Actor;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::expr::Expr;
use std::collections::BTreeMap;

use charming_rpg_dsl::model::{END_SUSTAIN, EffectDef, EffectKind, SustainDef, WhenFull};

use super::effects::would_start;
use super::tick::{Halt, TickRun};
use super::{ActionOption, Game};
use crate::eval::{Eval, EvalError, Scope};
use crate::storage::Storage;
use crate::timeline::{EntryKind, Message, Segment, StatusEnd, SustainEnd};
use crate::view::Viewer;
use crate::world::{Answer, EntityId, Input, Inputs, Prompt, PromptKey, Value, World};

/// The uses a source keeps up of a sustain, oldest first.
pub(crate) fn uses_of(world: &World, source: EntityId, sustain: &str) -> Vec<u64> {
    let uses = world.uses_by(source, |u| u.sustain == Some(sustain));
    uses.iter().map(|u| u.id).collect()
}

/// Every use a source keeps up, of any sustain, oldest first.
pub(crate) fn sustained_by(world: &World, source: EntityId) -> Vec<u64> {
    let uses = world.uses_by(source, |u| u.sustain.is_some());
    uses.iter().map(|u| u.id).collect()
}

impl<S: Storage> Game<S> {
    /// What the engine offers a character for each use it keeps up: to stop
    /// it, at any time, with no cost (see Sustaining in docs/dsl/statuses.md). The input
    /// is the use's first instance, or else the first thing it made.
    pub(super) fn stop_options(&self, player: EntityId) -> Vec<ActionOption> {
        let mut out = Vec::new();
        let uses = self.world.uses_by(player, |u| u.sustain.is_some());
        for u in uses {
            let Some(handle) = u.handle() else {
                continue;
            };
            let label = format!("Stop {}", self.use_text(u.id));
            out.push(ActionOption {
                action: END_SUSTAIN.to_string(),
                inputs: Inputs::from([("use".to_string(), Input::Entity(handle))]),
                wants: BTreeMap::new(),
                label,
                unavailable: None,
                reason: None,
                actor: None,
                same_as: None,
                note: None,
                housekeeping: false,
                in_sight: false,
                ask: None,
                costs: Vec::new(),
            });
        }
        out
    }

    /// A use in words, e.g. "Concentrating: Blessed (2 targets, 3 rounds
    /// left)", or for what it made, "Concentrating: Moonbeam (10 rounds
    /// left)".
    pub fn use_text(&self, use_id: u64) -> String {
        let eval = self.eval();
        let Some(u) = self.world.use_of(use_id) else {
            return String::new();
        };
        let sustain = u.sustain.and_then(|s| self.game.sustain(s));
        let kind = sustain
            .and_then(|s| eval.text(&s.label, &Scope::of_self(u.source)).ok())
            .unwrap_or_default();
        let what = match (u.instances.first(), u.made.first()) {
            (Some(first), _) => self
                .game
                .status(&first.status)
                .and_then(|d| {
                    eval.text(&d.label, &Scope::of_self(Some(first.target)))
                        .ok()
                })
                .unwrap_or_else(|| first.status.clone()),
            (None, Some(made)) => self.name(made.id),
            (None, None) => String::new(),
        };
        let mut about = Vec::new();
        if u.instances.len() > 1 {
            about.push(format!("{} targets", u.instances.len()));
        }
        if u.made.len() > 1 {
            about.push(format!("{} made", u.made.len()));
        }
        if let (Some(due), Some(time)) = (u.due, &self.game.system.time) {
            crate::budget::note_time_read();
            let left = due.saturating_sub(*self.world.time.now);
            let unit = if left == 1 {
                time.unit.clone()
            } else {
                format!("{}s", time.unit)
            };
            about.push(format!("{left} {unit} left"));
        }
        let about = if about.is_empty() {
            String::new()
        } else {
            format!(" ({})", about.join(", "))
        };
        if kind.is_empty() {
            format!("{what}{about}")
        } else {
            format!("{kind}: {what}{about}")
        }
    }

    /// What an action's sustained statuses would do to the uses their
    /// source keeps up, before the player commits: the names of those which
    /// would end, as far as `looking` can see them, and why it would be
    /// refused, for `"refuse"`. A Prompt asks for `"choose"`.
    pub(super) fn sustain_preview(
        &self,
        effects: &[EffectDef],
        scope: &Scope,
        player: EntityId,
        looking: Viewer,
    ) -> (Vec<String>, Option<Message>) {
        let game = &self.game;
        let eval = self.eval();
        let mut ends = Vec::new();
        for effect in effects {
            // A sustained status, or something made and kept up, which always
            // starts a use (see Zones in docs/dsl/maps.md).
            let (sustain, kept, source, starting) = match &effect.kind {
                EffectKind::StartStatus {
                    status,
                    target,
                    many,
                    sustain: Some(sustain),
                    sustain_when,
                    source,
                    ..
                } => {
                    let starting = (status.named(), target, *many);
                    (sustain, sustain_when, source, Some(starting))
                }
                EffectKind::Create(c) => match &c.sustain {
                    Some(sustain) => (sustain, &c.sustain_when, &c.source, None),
                    None => continue,
                },
                _ => continue,
            };
            let held = |w: &Expr| eval.condition(w, scope).unwrap_or(false);
            if !effect.when.iter().chain(kept).all(held) {
                continue;
            }
            let source = match source {
                Some(s) => match eval.eval(s, scope) {
                    Ok(Value::Entity(id)) => id,
                    _ => continue,
                },
                None => player,
            };
            // Only a use which starts needs room (see `apply_all`).
            if let Some((status, target, many)) = starting {
                let targets = match eval.eval(target, scope) {
                    Ok(Value::Entity(id)) if !many => vec![id],
                    Ok(Value::List(list)) if many => list
                        .iter()
                        .filter_map(|v| match v {
                            Value::Entity(id) => Some(*id),
                            _ => None,
                        })
                        .collect(),
                    _ => continue,
                };
                // A status an expression gives is not known yet, so makes no room.
                let Some(status) = status else {
                    continue;
                };
                let starts = targets
                    .into_iter()
                    .any(|t| would_start(game, &self.world, status, t, Some(source)));
                if !starts {
                    continue;
                }
            }
            let Some(def) = game.sustain(sustain) else {
                continue;
            };
            let Some(limit) = &def.limit else {
                continue;
            };
            let limit = match eval.eval(limit, &Scope::of_self(Some(source))) {
                Ok(Value::Number(n)) => n.to_int().and_then(|n| usize::try_from(n).ok()),
                _ => None,
            };
            let Some(limit) = limit else {
                continue;
            };
            let uses = uses_of(&self.world, source, sustain);
            if uses.len() < limit {
                continue;
            }
            // A limit of 0 has no room to make, however full is handled.
            let when_full = if limit == 0 {
                WhenFull::Refuse
            } else {
                def.when_full
            };
            match when_full {
                WhenFull::EndOldest => {
                    for use_id in &uses[..=uses.len() - limit] {
                        let first = self.world.instances.iter().find(|i| i.use_id == *use_id);
                        let name = first.filter(|i| self.can_see(i.id, looking)).and_then(|i| {
                            let label = &game.status(&i.status)?.label;
                            eval.text(label, &Scope::of_self(Some(i.target))).ok()
                        });
                        let made = self.world.made.iter().find(|m| m.use_id == *use_id);
                        let made = made
                            .filter(|m| self.can_see(m.id, looking))
                            .map(|m| self.name(m.id));
                        let name = name.or(made);
                        ends.push(name.unwrap_or_else(|| "something".to_string()));
                    }
                }
                WhenFull::Refuse => {
                    let label = eval
                        .text(&def.label, &Scope::of_self(Some(source)))
                        .unwrap_or_else(|_| sustain.clone());
                    let reason = format!("{label} is full");
                    return (ends, Some(vec![Segment::Text(reason)]));
                }
                WhenFull::Choose => {}
            }
        }
        (ends, None)
    }
}

impl<'g> TickRun<'g> {
    /// A sustain's limit, read on its source, or none.
    fn limit_of(&self, def: &SustainDef, source: EntityId) -> Result<Option<usize>, Halt> {
        let Some(limit) = &def.limit else {
            return Ok(None);
        };
        let scope = Scope::of_self(Some(source));
        let value = Eval::new(self.game, &self.world).eval(limit, &scope)?;
        let n = match &value {
            Value::Number(n) => n.to_int().filter(|n| *n >= 0),
            _ => None,
        };
        let Some(n) = n else {
            return Err(Halt::Error(EvalError {
                message: format!(
                    "the `limit` of sustain `{}` must be a whole number, 0 or more, but is {}",
                    def.name,
                    value.type_name()
                ),
                span: limit.span,
            }));
        };
        Ok(Some(usize::try_from(n).unwrap_or(usize::MAX)))
    }

    /// Makes room for one more use of a sustain before it starts, by its
    /// `when_full`: the oldest ends, the source chooses through Prompts, or
    /// the effect is refused.
    pub(super) fn make_room(
        &mut self,
        sustain: &str,
        source: EntityId,
        actor: &Actor,
        cause: u64,
        span: Option<Span>,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(def) = game.sustain(sustain) else {
            return Ok(());
        };
        let Some(limit) = self.limit_of(def, source)? else {
            return Ok(());
        };
        let uses = uses_of(&self.world, source, sustain);
        if uses.len() < limit {
            return Ok(());
        }
        let name = self.name_of(source);
        let full = || {
            Halt::Error(EvalError {
                message: format!(
                    "{name} already keeps up as many uses of `{sustain}` as it can ({limit})"
                ),
                span,
            })
        };
        if limit == 0 {
            // No use can be kept up, so there is no room to make.
            return Err(full());
        }
        match def.when_full {
            WhenFull::Refuse => Err(full()),
            WhenFull::EndOldest => {
                for use_id in &uses[..=uses.len() - limit] {
                    if uses_of(&self.world, source, sustain).len() < limit {
                        break;
                    }
                    self.end_use(*use_id, SustainEnd::Full, actor, cause)?;
                }
                Ok(())
            }
            WhenFull::Choose => {
                for use_id in uses {
                    if self.ask_to_end(sustain, source, use_id, cause)? {
                        self.end_use(use_id, SustainEnd::Chosen, actor, cause)?;
                        if uses_of(&self.world, source, sustain).len() < limit {
                            return Ok(());
                        }
                    }
                }
                Err(full())
            }
        }
    }

    /// Asks the source, through a Prompt, whether to end a use to make room,
    /// and records the answer.
    fn ask_to_end(
        &mut self,
        sustain: &str,
        source: EntityId,
        use_id: u64,
        cause: u64,
    ) -> Result<bool, Halt> {
        let game = self.game;
        let instances: Vec<(String, EntityId)> = self
            .world
            .instances
            .iter()
            .filter(|i| i.use_id == use_id)
            .map(|i| (i.status.clone(), i.target))
            .collect();
        let key = PromptKey {
            index: self.replay.prompts,
            reaction: format!("sustain {sustain}"),
            actor: source,
            roll: format!("use {use_id}"),
        };
        self.replay.prompts += 1;
        let (yes, by) = match self.replay.answers.get(key.index) {
            Some(Answer {
                key: k, yes, by, ..
            }) if *k == key => (*yes, *by),
            Some(a) => {
                return Err(Halt::Error(EvalError {
                    message: format!(
                        "the tick was run again with its answers, but reached a different question ({} on {}) from the one answered ({} on {}), so it was abandoned",
                        key.reaction, key.roll, a.key.reaction, a.key.roll
                    ),
                    span: None,
                }));
            }
            None => {
                let label = match (game.sustain(sustain), instances.first()) {
                    (Some(def), _) => {
                        let scope = Scope::of_self(Some(source));
                        Eval::new(game, &self.world).text(&def.label, &scope)?
                    }
                    _ => sustain.to_string(),
                };
                let mut question = vec![Segment::Text(format!("{label} is full. End "))];
                if let Some((status, _)) = instances.first() {
                    let label = game.status(status).map(|d| &d.label);
                    let name = match label {
                        Some(l) => {
                            let scope = Scope::of_self(instances.first().map(|i| i.1));
                            Eval::new(game, &self.world).text(l, &scope)?
                        }
                        None => status.clone(),
                    };
                    question.push(Segment::Text(format!("{name} on ")));
                }
                for (n, (_, target)) in instances.iter().enumerate() {
                    if n > 0 {
                        question.push(Segment::Text(", ".into()));
                    }
                    question.push(Segment::Entity(*target));
                }
                question.push(Segment::Text("?".into()));
                return Err(Halt::Prompt(Box::new(Prompt {
                    key,
                    question,
                    inputs: Vec::new(),
                    dice: Vec::new(),
                    gm: false,
                    required: false,
                    errors: Vec::new(),
                })));
            }
        };
        self.push(
            &Actor::Sustain(sustain.to_string()),
            Some(cause),
            Some(source),
            EntryKind::Reaction {
                reaction: format!("sustain {sustain}"),
                yes,
                by,
                inputs: crate::world::Inputs::new(),
            },
        );
        Ok(yes)
    }

    /// The engine's `end_sustain` action: the one taking it stops keeping up
    /// the use of the instance it names, if it is theirs.
    pub(super) fn stop_sustaining(
        &mut self,
        inputs: &BTreeMap<String, Value>,
        player: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let handle = match inputs.get("use") {
            Some(Value::Entity(id)) => *id,
            _ => return Ok(()),
        };
        // An instance of the use, or something it made.
        let instance = self.world.instance(handle);
        let made = self.world.made.iter().find(|m| m.id == handle);
        let found = instance
            .map(|i| (i.use_id, i.sustain.is_some(), i.source))
            .or_else(|| made.map(|m| (m.use_id, m.sustain.is_some(), m.source)));
        let Some((use_id, sustained, source)) = found else {
            return Ok(());
        };
        if !sustained || (player.is_some() && source != player) {
            return Err(Halt::Error(EvalError {
                message: "only its source can stop keeping up a sustained use".into(),
                span: None,
            }));
        }
        self.end_use(
            use_id,
            SustainEnd::Effect,
            &Actor::Action(END_SUSTAIN.to_string()),
            cause,
        )
    }

    /// The source stops keeping up a use: the Timeline says so, its
    /// instances end, each with its `on_end`, and what it made goes.
    pub(super) fn end_use(
        &mut self,
        use_id: u64,
        how: SustainEnd,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        let Some(entry) = self.sustain_ended(use_id, how, actor, cause) else {
            return Ok(());
        };
        for id in self.instances_of_use(use_id) {
            self.finish_instance(id, StatusEnd::Sustain, actor, entry)?;
        }
        self.made_goes(use_id, actor, entry)
    }

    /// As `end_use`, with nothing set off, as for a GM's edit. What it made
    /// goes as it always does, which sets nothing off.
    pub(super) fn end_use_quietly(
        &mut self,
        use_id: u64,
        how: SustainEnd,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(entry) = self.sustain_ended(use_id, how, actor, cause) else {
            return Ok(());
        };
        for id in self.instances_of_use(use_id) {
            self.end_instance(id, StatusEnd::Sustain, actor, entry);
        }
        self.made_goes(use_id, actor, entry).map_err(|h| match h {
            Halt::Error(e) => e,
            _ => EvalError::from("what the use made could not go"),
        })
    }

    /// Records that a sustained use ended, if it is one still going.
    fn sustain_ended(
        &mut self,
        use_id: u64,
        how: SustainEnd,
        actor: &Actor,
        cause: u64,
    ) -> Option<u64> {
        let u = self.world.use_of(use_id)?;
        let (sustain, source) = (u.sustain?.to_string(), u.source?);
        Some(self.push(
            actor,
            Some(cause),
            Some(source),
            EntryKind::SustainEnded {
                sustain,
                source,
                use_id,
                how,
            },
        ))
    }

    /// At the end of a Pass, a source whose `while` is false stops keeping
    /// up all its uses of that kind, and one whose limit has fallen below
    /// the uses it keeps up ends the oldest until it is within it.
    pub(super) fn check_sustains(&mut self) -> Result<(), Halt> {
        let game = self.game;
        for def in &game.sustains {
            if def.while_true.is_none() && def.limit.is_none() {
                continue;
            }
            let mut sources: Vec<EntityId> = Vec::new();
            for u in self.world.uses(|u| u.sustain == Some(def.name.as_str())) {
                if let Some(s) = u.source
                    && !sources.contains(&s)
                {
                    sources.push(s);
                }
            }
            for source in sources {
                let cause = self.written.entries.last().map_or(0, |e| e.id);
                let uses = uses_of(&self.world, source, &def.name);
                let keeps = match &def.while_true {
                    Some(w) => {
                        let scope = Scope::of_self(Some(source));
                        Eval::new(game, &self.world).condition(w, &scope)?
                    }
                    None => true,
                };
                if !keeps {
                    for use_id in uses {
                        self.end_use(use_id, SustainEnd::While, &Actor::Engine, cause)?;
                    }
                    continue;
                }
                if let Some(limit) = self.limit_of(def, source)?
                    && uses.len() > limit
                {
                    for use_id in &uses[..uses.len() - limit] {
                        self.end_use(*use_id, SustainEnd::Limit, &Actor::Engine, cause)?;
                    }
                }
            }
        }
        Ok(())
    }
}
