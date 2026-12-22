//! Deciding a roll: the GM turns the latest roll's outcome into a success or
//! a failure, or a grade, and the action is taken again with it (see
//! Deciding a roll in docs/engine/gm.md).

use super::{Game, GameError, Outcome};
use crate::storage::Storage;
use crate::timeline::{Answerer, Entry, EntryKind};
use crate::world::{Edit, EntityId, Inputs};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One grade the GM may decide a graded roll came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecidableGrade {
    pub grade: String,
    pub label: String,
    pub succeeds: bool,
}

/// What it takes to decide a roll, once it can be.
struct Deciding {
    rolled: Entry,
    began: Entry,
    /// The outcome's grades, for a graded roll.
    grades: Vec<DecidableGrade>,
    /// For a secret ask, what the GM chose for each answered, which is asked
    /// again the same.
    answers: BTreeMap<EntityId, Inputs>,
}

impl<S: Storage> Game<S> {
    /// Whether the roll at Timeline entry `entry` can be decided, and with
    /// which grades if it is graded (none for success or failure), or why it
    /// cannot, in the table's words.
    pub fn roll_deciding(
        &mut self,
        entry: u64,
    ) -> Result<Result<Vec<DecidableGrade>, String>, GameError> {
        Ok(self.deciding(entry)?.map(|d| d.grades))
    }

    fn deciding(&mut self, entry: u64) -> Result<Result<Deciding, String>, GameError> {
        let no = |reason: String| Ok(Err(reason));
        if let Some(why) = self.prompt_refusal() {
            return no(why);
        }
        let Some(rolled) = self
            .timeline
            .get(entry, &self.storage)?
            .map(|e| e.into_owned())
        else {
            return no("There is no such roll.".into());
        };
        let EntryKind::Roll { name, record, .. } = &rolled.kind else {
            return no("That is not a roll.".into());
        };
        if rolled.target.is_none() {
            return no(format!("The {name} roll has no roller to decide it for."));
        }
        if record.succeeded.is_none() && record.grade.is_none() {
            return no(format!("The {name} roll has no outcome to decide."));
        }
        if record.dice.iter().any(|d| d.entered.is_some()) {
            return no(format!(
                "The {name} roll was thrown with the player's own dice, which cannot be thrown again the same. Undo it, and have it rolled again."
            ));
        }
        let mut grades = Vec::new();
        if let Some(shown) = &record.grade {
            let Some(outcome) = self.game.outcome(&shown.outcome) else {
                return no(format!("The {name} roll's outcome is not in the game."));
            };
            grades = outcome
                .grades
                .iter()
                .map(|g| DecidableGrade {
                    grade: g.name.clone(),
                    label: g.label.clone().unwrap_or_else(|| g.name.clone()),
                    succeeds: outcome.succeeds(&g.name),
                })
                .collect();
        }
        let kept = self.storage.kept_ticks()?;
        if !kept.contains(&rolled.tick) {
            return no(
                "That roll can no longer be undone, so it cannot be decided: undo goes back only a few ticks.".into(),
            );
        }
        // What began its tick, and any later roll, which would be undone too
        let mut began: Option<Entry> = None;
        let mut answers = BTreeMap::new();
        for e in self.timeline.back(&self.storage) {
            let e = e?.into_owned();
            if e.tick < rolled.tick {
                break;
            }
            // A secret ask is answered in the tick it is asked in, so what
            // began it is the ask, and the answers are the GM's to give again
            if e.tick == rolled.tick
                && let (EntryKind::AskAnswered { inputs, by, .. }, Some(who)) = (&e.kind, e.target)
                && *by == Answerer::Gm
            {
                answers.insert(who, inputs.clone());
            }
            if e.tick == rolled.tick
                && matches!(
                    e.kind,
                    EntryKind::Action { .. }
                        | EntryKind::Command { .. }
                        | EntryKind::AskAnswered { .. }
                        | EntryKind::Asked { secret: true, .. }
                )
            {
                began = Some(e);
            } else if e.tick > rolled.tick
                && kept.contains(&e.tick)
                && matches!(e.kind, EntryKind::Roll { .. })
            {
                return no(
                    "A later roll has been made. Only the latest roll can be decided; undo goes back through the later ones.".into(),
                );
            }
        }
        let Some(began) = began else {
            return no(format!(
                "The {name} roll was not made by an action, a command or an answer to an ask, so it cannot be done again with the outcome decided. Undo it, and do it again."
            ));
        };
        Ok(Ok(Deciding {
            rolled,
            began,
            grades,
            answers,
        }))
    }

    /// Decides the roll at Timeline entry `entry`, the latest made: its tick
    /// is undone, the GM's decision is recorded as an edit, and what began
    /// the tick is done again, so the same dice come and the rules go on
    /// from the outcome decided. A graded roll takes the grade to decide.
    pub fn decide_roll(
        &mut self,
        entry: u64,
        succeeded: bool,
        grade: Option<String>,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        let Deciding {
            rolled,
            began,
            grades,
            answers,
        } = match self.deciding(entry)? {
            Ok(d) => d,
            Err(reason) => return rejected(reason),
        };
        let EntryKind::Roll { name, .. } = &rolled.kind else {
            return rejected("That is not a roll.".into());
        };
        let Some(roller) = rolled.target else {
            return rejected(format!("The {name} roll has no roller to decide it for."));
        };
        // The grade, and so whether it succeeds, for a graded roll
        let (succeeded, grade) = if grades.is_empty() {
            (succeeded, None)
        } else {
            match grades.iter().find(|g| Some(&g.grade) == grade.as_ref()) {
                Some(g) => (g.succeeds, grade.clone()),
                None => {
                    let names: Vec<&str> = grades.iter().map(|g| g.grade.as_str()).collect();
                    return rejected(format!(
                        "The {name} roll is graded: choose one of {}.",
                        names.join(", ")
                    ));
                }
            }
        };
        let name = name.clone();
        let undone = self.undo(rolled.tick)?;
        if !matches!(undone, Outcome::Accepted { .. }) {
            return Ok(undone);
        }
        let decided = self.edit(
            Edit::DecideRoll {
                roller,
                roll: name,
                succeeded,
                grade,
            },
            None,
        )?;
        if !matches!(decided, Outcome::Accepted { .. }) {
            return Ok(decided);
        }
        // The same again, which makes the same dice
        match began.kind {
            EntryKind::Action { action, inputs } => {
                self.submit_as(began.target, &action, &inputs, Answerer::Player)
            }
            EntryKind::Command {
                command,
                on,
                values,
                secret,
            } => {
                if secret {
                    self.run_command_secretly(&command, &on, values)
                } else {
                    self.run_command(&command, &on, values)
                }
            }
            EntryKind::Asked {
                ask,
                on,
                values,
                secret: true,
            } => self.ask_secretly(&ask, &on, values, &answers),
            EntryKind::AskAnswered {
                asked, inputs, by, ..
            } => match began.target {
                Some(who) => self.answer_ask(asked, who, &inputs, by),
                None => Ok(Outcome::Rejected {
                    reason: "The answer had no one it was for.".into(),
                }),
            },
            _ => Ok(decided),
        }
    }
}
