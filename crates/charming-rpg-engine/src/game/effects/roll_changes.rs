//! Changing a roll in its moment: rerolling, adding to it, and setting or
//! replacing its outcome (see Rolls in docs/engine/rolls.md).

use super::*;
use crate::actor::Actor;

impl<'g> TickRun<'g> {
    /// Throws the chosen dice again, with their explosions. A die which
    /// compounds is thrown again whole; dice a re-thrown die added are no
    /// longer part of the roll, and stay in its record (see Changing a roll of declared and exploding dice
    /// in docs/engine/rolls.md).
    pub(in crate::game) fn apply_reroll(
        &mut self,
        dice: &[bool],
        keep: RerollKeep,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        // Taken off while its dice are thrown, which may be by hand.
        let Some(Rolling {
            name,
            mut record,
            roller,
        }) = self.rolling.pop()
        else {
            return Err(Halt::Error(NOT_ROLLING.into()));
        };
        let done = self.reroll(&mut record, dice, keep, (roller, &name));
        self.rolling.push(Rolling {
            name,
            record,
            roller,
        });
        let Some(detail) = done? else {
            return Ok(());
        };
        self.roll_changed(
            RollStepKind::Rerolled,
            actor.to_string(),
            detail,
            actor,
            cause,
        )
        .map_err(Halt::Error)
    }

    /// Throws the chosen dice of `record` again, as `apply_reroll` says.
    /// Gives the step's detail, or none if nothing was thrown.
    fn reroll(
        &mut self,
        record: &mut RollRecord,
        dice: &[bool],
        keep: RerollKeep,
        (roller, roll): (Option<EntityId>, &str),
    ) -> Result<Option<String>, Halt> {
        let game = self.game;
        // A roll whose terms are all numbers has no dice to throw again.
        if record.notation.is_empty() {
            return Ok(None);
        }
        let notation = Dice::parse(&record.notation).map_err(|e| Halt::Error(e.into()))?;
        let own: Vec<usize> = (0..record.dice.len())
            .filter(|i| record.dice[*i].own())
            .collect();
        let mut changed = Vec::new();
        let mut stopped = false;
        for (i, _) in own.into_iter().zip(dice).filter(|(_, r)| **r) {
            // An explosion of a die thrown again just now is gone already.
            if record.dice[i].dropped {
                continue;
            }
            let group = record.dice[i].group as usize;
            let Some(term) = notation.terms.get(group) else {
                return Err(Halt::Error(
                    format!("the roll has no dice at term {group}").into(),
                ));
            };
            let old = record.dice[i].clone();
            let at = throw::For {
                term: old.term.as_deref(),
                group: old.group,
                ..Default::default()
            };
            // The limit counts what the roll has thrown already, so the new
            // throw goes on the end of it, and is taken off again.
            let before = record.dice.len();
            stopped |= throw::throw_die(
                &mut self.hands(roller, roll),
                game,
                term,
                at,
                MOST_THROWN,
                &mut record.dice,
                Err(throw::Throwing::Again),
            )?;
            let mut new = record.dice.split_off(before);
            let first = new.remove(0);
            let take_new = match keep {
                RerollKeep::New => true,
                RerollKeep::Higher => first.face > old.face,
                RerollKeep::Lower => first.face < old.face,
            };
            changed.push(format!("{} -> {}", old.text(), first.text()));
            // Explosions the new throw added follow on from this die.
            let base = record.dice.len();
            for mut d in new {
                d.exploded_from = Some(match d.exploded_from {
                    Some(p) if p > before => base + p - before - 1,
                    _ => i,
                });
                d.dropped = !take_new;
                d.kept = false;
                record.dice.push(d);
            }
            let die = &mut record.dice[i];
            die.rerolls.push(old.face);
            if take_new {
                die.face = first.face;
                die.symbols = first.symbols;
                die.no_number = first.no_number;
                die.parts = first.parts;
                // What the old throw exploded into is no longer part of it.
                let mut gone = vec![i];
                for (j, d) in record.dice.iter_mut().enumerate().take(base).skip(i + 1) {
                    if d.exploded_from.is_some_and(|p| gone.contains(&p)) {
                        d.dropped = true;
                        d.kept = false;
                        gone.push(j);
                    }
                }
            }
        }
        if changed.is_empty() {
            return Ok(None);
        }
        // Which dice are kept may change, e.g. for advantage.
        for (g, term) in notation.terms.iter().enumerate() {
            let mut group: Vec<DieRecord> = Vec::new();
            let places: Vec<usize> = (0..record.dice.len())
                .filter(|j| {
                    let d = &record.dice[*j];
                    d.source.is_none() && d.group as usize == g
                })
                .collect();
            for j in &places {
                group.push(record.dice[*j].clone());
            }
            throw::keep(term, &mut group);
            for (j, d) in places.into_iter().zip(group) {
                record.dice[j].kept = d.kept && !d.dropped;
            }
        }
        record
            .recount()
            .ok_or_else(|| Halt::Error(TOO_LARGE.into()))?;
        let keep = match keep {
            RerollKeep::New => "new",
            RerollKeep::Higher => "higher",
            RerollKeep::Lower => "lower",
        };
        let mut detail = format!("{} (keep {keep})", changed.join(", "));
        if stopped {
            detail.push_str(&format!("; stopped exploding at {MOST_THROWN} dice"));
        }
        Ok(Some(detail))
    }

    /// Adds dice or a number to the roll being made, as a part of its own,
    /// with its tags or the first term's (see A roll's parts in docs/dsl/rolls.md).
    pub(in crate::game) fn add_to_roll(
        &mut self,
        add: Value,
        source: Option<EntityId>,
        tags: Option<Vec<String>>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let by = self.change_source(actor, source);
        let Some(Rolling {
            name: roll,
            record,
            roller,
        }) = self.rolling.last()
        else {
            return Err(Halt::Error(NOT_ROLLING.into()));
        };
        let tags = tags.unwrap_or_else(|| {
            record
                .parts
                .first()
                .map(|p| p.tags.clone())
                .unwrap_or_default()
        });
        let place = record.parts.len();
        let start = record.dice.len();
        // Thrown onto a copy, as the dice may be thrown by hand.
        let mut dice = record.dice.clone();
        let roll = roll.clone();
        let roller = *roller;
        let (amount, detail, shown, fixed) = match add {
            Value::Number(n) => (n, format!("{n}{}", tags_text(&tags)), n.to_string(), n),
            Value::String(text) => {
                let addition = Addition::parse(&text).map_err(|e| Halt::Error(e.into()))?;
                let mut src = self.hands(roller, &roll);
                let (amount, detail) =
                    throw_addition(&mut src, game, &addition, &tags, &by, &mut dice)?;
                (amount, detail, addition.to_string(), Decimal::ZERO)
            }
            other => {
                return Err(Halt::Error(
                    format!(
                        "`add` must be dice or a number, but is {}",
                        other.type_name()
                    )
                    .into(),
                ));
            }
        };
        let Some(Rolling { record, .. }) = self.rolling.last_mut() else {
            return Err(Halt::Error(NOT_ROLLING.into()));
        };
        record.dice = dice;
        for d in &mut record.dice[start..] {
            d.part = place;
        }
        // Named by the rule or reaction which added it.
        let name = actor.name();
        record.parts.push(RollPart {
            name,
            dice: shown,
            total: amount,
            tags,
            source,
            fixed,
            own: false,
        });
        record.total = record
            .total
            .checked_add(amount)
            .ok_or_else(|| Halt::Error(TOO_LARGE.into()))?;
        // A scale or floor counts after every addition, this one too
        record
            .adjust()
            .ok_or_else(|| Halt::Error(TOO_LARGE.into()))?;
        record.count_symbols();
        self.roll_changed(RollStepKind::Added, by, detail, actor, cause)
            .map_err(Halt::Error)
    }

    /// Decides the roll's outcome, whatever its dice: worked out again, it
    /// keeps this. Only for a roll which says what success is.
    pub(in crate::game) fn set_outcome(
        &mut self,
        succeeded: bool,
        source: Option<EntityId>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let source = self.change_source(actor, source);
        let Some(Rolling { record, .. }) = self.rolling.last_mut() else {
            return Err(NOT_ROLLING.into());
        };
        if record.grade.is_some() {
            return Err(
                "a graded roll's outcome is its grade, which `set_outcome` cannot choose yet"
                    .into(),
            );
        }
        record.decided = Some(succeeded);
        record.succeeded = Some(succeeded);
        let detail = if succeeded { "success" } else { "failure" };
        self.roll_changed(RollStepKind::Decided, source, detail.into(), actor, cause)
    }

    pub(in crate::game) fn replace_roll(
        &mut self,
        value: Decimal,
        source: Option<EntityId>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let source = self.change_source(actor, source);
        let Some(Rolling { record, .. }) = self.rolling.last_mut() else {
            return Err(NOT_ROLLING.into());
        };
        let additions = additions_of(record)?;
        let old = record.natural;
        record.natural = value;
        record.total = value.checked_add(additions).ok_or(TOO_LARGE)?;
        record.replace_own(value).ok_or(TOO_LARGE)?;
        record.adjust().ok_or(TOO_LARGE)?;
        self.roll_changed(
            RollStepKind::Replaced,
            source,
            format!("{old} -> {value}"),
            actor,
            cause,
        )
    }

    /// Records a change just made to the roll being made.
    pub(in crate::game) fn roll_changed(
        &mut self,
        kind: RollStepKind,
        source: String,
        detail: String,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(Rolling { name, record, .. }) = self.rolling.last_mut() else {
            return Err(NOT_ROLLING.into());
        };
        let step = RollStep {
            kind,
            source,
            detail,
        };
        record.steps.push(step.clone());
        let (roll, total) = (name.clone(), record.total);
        self.push(
            actor,
            Some(cause),
            None,
            EntryKind::RollChanged { roll, step, total },
        );
        Ok(())
    }
}
