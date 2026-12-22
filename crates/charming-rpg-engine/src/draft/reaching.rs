//! What a change of rules reaches in a character already made: the steps it
//! was made by, as they are now, set beside the steps as they were (see
//! Characters made before the rules changed in docs/engine/characters.md).
//!
//! Nothing here changes a character. A character keeps what its player chose,
//! whatever the rules now say of it; this says what it may now take up, and
//! what it must answer or put right when its player next changes it.

use super::*;

/// What a change of rules reaches in one character, step by step. Empty if
/// it reaches none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reach {
    pub steps: Vec<StepReach>,
}

/// What a change of rules does to one step of a character's making.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StepReach {
    pub step: String,
    pub label: String,
    /// Options the step now has, which the game did not have before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
    /// Options the game had which the character could not take, and now can.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opened: Vec<String>,
    /// How many it may choose, `[least, most]`, before and now, where they
    /// differ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allows: Option<Allows>,
    /// How many the character has chosen here, and how many it may now.
    pub have: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<u64>,
    /// The step is new to the character, and not answered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_step: bool,
    /// The step no longer applies: what it chose, by name, stays in play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<String>,
    /// What is wrong here now which was not before, as a draft says it:
    /// a choice the step no longer offers, or too many or too few.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// The step's `revisit`: `never` means the GM, not the player, changes it.
    pub revisit: String,
}

/// How many a step lets be chosen, before a change of rules and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allows {
    pub was_least: u64,
    pub was_most: u64,
    pub least: u64,
    pub most: u64,
}

impl Reach {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// What it says to the player or the GM, a line to each thing. `source`
    /// is what changed the rules, as the sentence begins: "The house rules".
    pub fn lines(&self, source: &str) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.steps {
            s.say(source, &mut out);
        }
        out
    }
}

fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

impl StepReach {
    fn say(&self, source: &str, out: &mut Vec<String>) {
        let label = &self.label;
        let who = if self.revisit == "never" {
            " The GM changes this step, as you cannot."
        } else {
            ""
        };
        let now_have = |n: u64| format!("{n} {}", if n == 1 { "choice" } else { "choices" });
        for (list, verb) in [(&self.added, "add"), (&self.opened, "now offer")] {
            if list.is_empty() {
                continue;
            }
            let them = if list.len() == 1 { "it" } else { "them" };
            let mut line = format!(
                "{source} {verb} {}: you may choose {them} under {label}.",
                names(list)
            );
            let raised = self.allows.is_some_and(|a| a.most > a.was_most);
            match self.most {
                Some(most) if self.have >= most => line.push_str(&format!(
                    " You have all {most} it allows, so taking {them} gives up another."
                )),
                Some(most) if raised => line.push_str(&format!(
                    " It allows {most} now, so taking {them} gives up nothing."
                )),
                _ => {}
            }
            line.push_str(who);
            out.push(line);
        }
        if self.added.is_empty()
            && self.opened.is_empty()
            && let Some(a) = self.allows
        {
            out.push(format!(
                "{label}: {source} change how many you may choose, from {} to {}. You have {}.{who}",
                count(a.was_least, a.was_most),
                count(a.least, a.most),
                now_have(self.have)
            ));
        }
        if self.new_step {
            out.push(format!(
                "{label}: {source} give you a new choice, which you have not made.{who}"
            ));
        }
        if !self.gone.is_empty() {
            out.push(format!(
                "{label}: {source} take this step away. You keep {}.",
                names(&self.gone)
            ));
        }
        if !self.new_step {
            for p in &self.problems {
                out.push(format!(
                    "{label}: {p}. You keep what you chose until you change this step.{who}"
                ));
            }
        }
    }
}

fn count(least: u64, most: u64) -> String {
    if least == most {
        most.to_string()
    } else {
        format!("{least} to {most}")
    }
}

/// What the rules of `new` reach in a character made by `draft` and played
/// by the rules of `old`: for each step of the process which differs, what
/// it adds, how many it allows, what it newly asks, and what the character
/// chose which it no longer allows. `old` and `new` are the same game
/// system, with other layers or another scenario.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft reaching", skip_all)
)]
pub fn reaching(old: &GameDefinition, new: &GameDefinition, draft: &Draft) -> Result<Reach> {
    let was = work(old, draft)?;
    let now = work(new, draft)?;
    let was_problems = was.problems(draft)?;
    let now_problems = now.problems(draft)?;
    let mut steps = Vec::new();
    for step in &now.live {
        let before = was.live.iter().find(|s| s.id == step.id).copied();
        let mut r = StepReach {
            step: step.id.clone(),
            label: step.label.clone(),
            revisit: step.revisit.text().to_string(),
            ..StepReach::default()
        };
        let answered = draft.choices.contains_key(&step.id) || draft.rolls.contains_key(&step.id);
        if let StepKind::Choose(c) = &step.kind {
            r.have = u64::try_from(now.picked(draft, &step.id).len()).unwrap_or(u64::MAX);
            let (least, most) = now.counts(c)?;
            r.most = Some(most);
            let offered_now = takeable(&now, draft, step, c)?;
            let (offered_was, was_counts) = match before.map(|b| &b.kind) {
                Some(StepKind::Choose(b)) => {
                    let old_step = before.unwrap_or(step);
                    (takeable(&was, draft, old_step, b)?, Some(was.counts(b)?))
                }
                _ => (Vec::new(), None),
            };
            for (name, label) in offered_now {
                if offered_was.iter().any(|(n, _)| *n == name) {
                    continue;
                }
                if old.definition(&name).is_none() {
                    r.added.push(label);
                } else {
                    r.opened.push(label);
                }
            }
            if let Some((was_least, was_most)) = was_counts
                && (was_least, was_most) != (least, most)
            {
                r.allows = Some(Allows {
                    was_least,
                    was_most,
                    least,
                    most,
                });
            }
            // A step which came in with this change, and a character with
            // nothing chosen in it
            r.new_step = before.is_none() && !answered && (least > 0 || !r.added.is_empty());
        } else {
            r.new_step = before.is_none() && !answered;
        }
        r.problems = now_problems
            .iter()
            .filter(|p| p.step == step.id)
            .filter(|p| {
                !was_problems
                    .iter()
                    .any(|q| q.step == step.id && q.text == p.text)
            })
            .map(|p| {
                // A choice the rules took away is named as the player knew
                // it, by the game it was made by, not by its key
                let mut text = p.text.clone();
                for name in now.picked(draft, &step.id) {
                    if new.definition(name).is_none() {
                        text = text.replace(
                            &format!("{name} is no longer"),
                            &format!("{} is no longer", definition_name(old, name)),
                        );
                    }
                }
                text
            })
            .collect();
        if r.added.is_empty()
            && r.opened.is_empty()
            && r.allows.is_none()
            && !r.new_step
            && r.problems.is_empty()
        {
            continue;
        }
        steps.push(r);
    }
    // A step which no longer applies, and what the character chose in it
    for step in &was.live {
        if now.live.iter().any(|s| s.id == step.id) {
            continue;
        }
        if !matches!(step.kind, StepKind::Choose(_)) {
            continue;
        }
        let gone: Vec<String> = was
            .picked(draft, &step.id)
            .iter()
            .map(|n| definition_name(old, n))
            .collect();
        if gone.is_empty() || !draft.choices.contains_key(&step.id) {
            continue;
        }
        steps.push(StepReach {
            step: step.id.clone(),
            label: step.label.clone(),
            gone,
            revisit: step.revisit.text().to_string(),
            ..StepReach::default()
        });
    }
    Ok(Reach { steps })
}

/// What a character could take in a choose step as it stands: each option
/// not chosen, which is offered, by definition and by name, in the step's
/// order. An option unavailable only as the step is full is one it could
/// take, giving up another.
fn takeable(
    w: &Worked<'_>,
    draft: &Draft,
    step: &StepDef,
    c: &ChooseStep,
) -> Result<Vec<(String, String)>> {
    Ok(options::choose_rows(w, draft, step, c, None)?
        .into_iter()
        .filter(|r| !r.chosen && (r.unavailable.is_none() || r.full))
        .map(|r| (r.id, r.label))
        .collect())
}
