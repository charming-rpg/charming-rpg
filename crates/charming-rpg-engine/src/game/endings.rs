//! Endings: the ways a scenario can end, each with what the GM reads out,
//! its rewards in words, and the effects it runs as the scenario ends (see
//! Endings in docs/dsl/scenarios.md).

use serde::Serialize;

use super::{Game, GameError, Outcome};
use crate::eval::Scope;
use crate::storage::Storage;
use crate::world::TickStart;

/// An ending as the GM is offered it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndingOffer {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_aloud: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewards: Option<String>,
    /// What went wrong working out its words, for the GM, each with where it
    /// is written. The words read `ERROR` there and are otherwise as written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// Whether its `likely` holds on the world as it is. It decides
    /// nothing; one which cannot be worked out is not likely.
    pub likely: bool,
}

impl<S: Storage> Game<S> {
    /// The scenario's endings, in the order written, for the GM.
    pub fn endings(&self) -> Vec<EndingOffer> {
        let eval = self.eval();
        self.game
            .endings
            .iter()
            .map(|e| {
                // Worked out as they are shown: a renamed character is named
                // as they are now (see Endings in docs/dsl/scenarios.md)
                let mut problems = Vec::new();
                let mut shown = |words: &Option<charming_rpg_dsl::expr::Expr>, prose: bool| {
                    let (text, errors) = words
                        .as_ref()
                        .map(|w| eval.shown(w, &Scope::new(), prose))?;
                    problems.extend(errors.iter().map(|e| self.error_text(e)));
                    Some(text)
                };
                EndingOffer {
                    read_aloud: shown(&e.read_aloud, true),
                    notes: shown(&e.notes, true),
                    rewards: shown(&e.rewards, false),
                    problems,
                    name: e.name.clone(),
                    label: e.label().to_string(),
                    likely: e
                        .likely
                        .as_ref()
                        .is_some_and(|l| eval.condition(l, &Scope::new()).unwrap_or(false)),
                }
            })
            .collect()
    }

    /// The ending the scenario ended with, if it has ended with one. A
    /// world whose chapter started before chapters forgot it may still
    /// hold the last chapter's, which is not this one's.
    pub fn ending(&self) -> Option<EndingOffer> {
        self.world.ended.as_ref()?;
        let name = self.world.ending.as_ref()?;
        self.endings().into_iter().find(|e| &e.name == name)
    }

    /// The GM ends the scenario with `ending`, or with none: its rewards
    /// are given as it ends, through the game's rules.
    pub fn end_scenario(&mut self, ending: Option<&str>) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        if let Some(name) = ending
            && self.game.ending(name).is_none()
        {
            return rejected(format!("This scenario has no ending `{name}`."));
        }
        if self.world.ended.is_some() {
            return rejected("The scenario has ended already.".into());
        }
        if let Some(reason) = self.prompt_refusal() {
            return rejected(reason);
        }
        let start = TickStart::End {
            ending: ending.map(str::to_string),
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }
}
