//! What a scenario asks of the character made for it, and where this one goes
//! against it (see Characters fitting a scenario in docs/dsl/scenarios.md).

use super::*;

/// How a character, being made or made, stands with its scenario's
/// `character_rule`s and `starting_level`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fit {
    /// What does not fit and is refused: a chosen option which fails a
    /// requirement, or the wrong level, in words.
    pub needs: Vec<String>,
    /// What goes against what the scenario prefers, which is allowed: the
    /// GM sees it, and that is all.
    pub against: Vec<String>,
}

impl Fit {
    pub fn is_empty(&self) -> bool {
        self.needs.is_empty() && self.against.is_empty()
    }
}

impl Worked<'_> {
    /// The rules of the scenario for this draft's choices, as the draft's
    /// game has them.
    pub(super) fn fit(&self, draft: &Draft) -> Result<Fit> {
        let mut fit = Fit::default();
        for step in &self.live {
            let StepKind::Choose(c) = &step.kind else {
                continue;
            };
            if c.rules.is_empty() {
                continue;
            }
            let prefers: Vec<_> = c.rules.iter().filter(|r| !r.required).collect();
            for item in self.chosen_in(step, c) {
                let scope = self.option_scope(item.id);
                let name = self.eval().name_or_error(item.id);
                for rule in c.rules.iter().filter(|r| r.required) {
                    if !self
                        .eval()
                        .condition(&rule.condition, &scope)
                        .map_err(|e| broken(e.message))?
                    {
                        fit.needs
                            .push(format!("{name} ({}): {}", step.label, rule.reason));
                    }
                }
                if !prefers.is_empty() && self.preferred(c, &scope)?.is_none() {
                    let why: Vec<&str> = prefers.iter().map(|r| r.reason.as_str()).collect();
                    fit.against.push(format!(
                        "{name} ({}) is not what this scenario suits. {}",
                        step.label,
                        why.join(" ")
                    ));
                }
            }
        }
        if let Some(text) = level_problem(self.game, draft) {
            fit.needs.push(text);
        }
        Ok(fit)
    }
}

/// What is wrong with the level a draft is at, if its scenario says where its
/// characters start: a level too few is put right by adding one, so it does
/// not stop one being added.
pub(super) fn level_problem(game: &GameDefinition, draft: &Draft) -> Option<String> {
    let want = game.scenario.starting_level?;
    // A level being gained and an edit are of a character made already
    if draft.editing.is_some() || draft.base.is_some() {
        return None;
    }
    let have = u64::try_from(draft.levels.len()).unwrap_or(u64::MAX) + 1;
    let plural = |n: u64| if n == 1 { "level" } else { "levels" };
    match have.cmp(&want) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Less => Some(format!(
            "This scenario's characters start at level {want}, and this one is at level {have}: add {} {}",
            want - have,
            plural(want - have)
        )),
        std::cmp::Ordering::Greater => Some(format!(
            "This scenario's characters start at level {want}, and this one is at level {have}: take {} {} off",
            have - want,
            plural(have - want)
        )),
    }
}

/// How a character made by `draft` stands with the rules of the game's
/// scenario: for a library character offered to a world, worked out under
/// the world's own game.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft fit", skip_all)
)]
pub fn fit(game: &GameDefinition, draft: &Draft) -> Result<Fit> {
    work(game, draft)?.fit(draft)
}

/// Whether the game's scenario asks anything of its characters: a rule of
/// its own for a step, or a level to start at.
pub fn asks_of_characters(game: &GameDefinition) -> bool {
    game.scenario.starting_level.is_some()
        || game.choice_process.as_ref().is_some_and(|p| {
            p.steps
                .iter()
                .any(|s| matches!(&s.kind, StepKind::Choose(c) if !c.rules.is_empty()))
        })
}

/// How a library character stands with what the world's scenario asks of
/// its characters, said in words; nothing where the scenario asks nothing.
/// One whose choices are not kept cannot be told, and says so.
pub fn fit_of_library(game: &GameDefinition, name: &str, made_from: Option<&Draft>) -> Fit {
    if !asks_of_characters(game) {
        return Fit::default();
    }
    let unknown = |why: String| Fit {
        needs: Vec::new(),
        against: vec![why],
    };
    match made_from {
        None => unknown(format!(
            "{name} was not made by the character maker, so what this scenario asks of its characters could not be checked"
        )),
        Some(d) => fit(game, d).unwrap_or_else(|e| {
            unknown(format!(
                "{name} could not be checked against what this scenario asks of its characters: {e}"
            ))
        }),
    }
}
