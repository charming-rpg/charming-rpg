//! What is wrong with a draft, step by step (see Changing your mind in
//! docs/engine/characters.md).

use super::*;

/// Something wrong with the choices of a step.
pub(super) struct Problem {
    pub step: String,
    pub text: String,
    /// It stops Next, not only Finish.
    pub stops_next: bool,
    /// Adding a level puts it right (see `ProblemView`).
    pub level: bool,
}

impl Problem {
    pub(super) fn new(step: String, text: impl Into<String>, stops_next: bool) -> Self {
        Problem {
            step,
            text: text.into(),
            stops_next,
            level: false,
        }
    }

    /// The starting level the scenario asks for, which adding a level meets.
    pub(super) fn at_level(mut self) -> Self {
        self.level = true;
        self
    }
}

impl Worked<'_> {
    /// What is wrong with the choices which count: by step, each with
    /// whether it stops Next.
    pub(super) fn problems(&self, draft: &Draft) -> Result<Vec<Problem>> {
        let spent = self.spent()?;
        let mut out = Vec::new();
        for step in &self.live {
            let id = step.id.clone();
            match &step.kind {
                StepKind::Text { required, .. } => {
                    let text = match draft.choices.get(&step.id) {
                        Some(Choice::Text(t)) => t.trim(),
                        _ => "",
                    };
                    if *required && text.is_empty() {
                        out.push(Problem::new(id, format!("{} is needed", step.label), true));
                    }
                }
                // Always optional: a portrait may be left for later
                StepKind::Picture => {}
                StepKind::Assign(a) => self.assign_problems(step, a, draft, &mut out)?,
                StepKind::Choose(c) => self.choose_problems(step, c, draft, &mut out)?,
                StepKind::Roll(r) => match draft.rolls.get(&step.id) {
                    None => out.push(Problem::new(id, "Not rolled yet", true)),
                    // A fixed step keeps its roll, whatever its dice are now.
                    Some(_) if draft.fixed(step) => {}
                    Some(roll) => {
                        let dice = self.dice(r)?;
                        if roll.dice != dice {
                            out.push(Problem::new(
                                id,
                                format!(
                                    "{} was rolled as {}, and is now {dice}",
                                    step.label, roll.dice
                                ),
                                false,
                            ));
                        }
                    }
                },
            }
        }
        for b in &self.process.budgets {
            let (_, left) = self.budget_left(b, &spent)?;
            let Some(step) = self.step_spending(&b.id) else {
                continue;
            };
            if left < Decimal::ZERO {
                let over = left.checked_neg().unwrap_or(Decimal::ZERO);
                out.push(Problem::new(
                    step,
                    format!("{} overspent", amount(self, b, over)),
                    false,
                ));
            } else if left > Decimal::ZERO && b.unspent == Unspent::MustSpend {
                out.push(Problem::new(
                    step,
                    format!("{} still to spend", amount(self, b, left)),
                    true,
                ));
            }
        }
        Ok(out)
    }

    fn step_spending(&self, budget: &str) -> Option<String> {
        self.live
            .iter()
            .find(|s| match &s.kind {
                StepKind::Assign(a) => a.cost.iter().any(|(b, _)| b == budget),
                StepKind::Choose(c) => c.cost.iter().any(|(b, _)| b == budget),
                _ => false,
            })
            .map(|s| s.id.clone())
    }

    fn assign_problems(
        &self,
        step: &StepDef,
        a: &AssignStep,
        draft: &Draft,
        out: &mut Vec<Problem>,
    ) -> Result<()> {
        let values = match draft.choices.get(&step.id) {
            Some(Choice::Values(v)) => Some(v),
            _ => None,
        };
        if let Some(values) = values {
            for name in values.keys() {
                if !a.options.iter().any(|o| &o.attribute == name) {
                    out.push(Problem::new(
                        step.id.clone(),
                        format!("{name} is no longer in this game"),
                        false,
                    ));
                }
            }
        }
        if let Some(list) = &a.values {
            let given = a
                .options
                .iter()
                .filter(|o| self.number(&o.attribute).is_some());
            let missing = a.options.len() - given.count();
            if missing > 0 {
                out.push(Problem::new(
                    step.id.clone(),
                    format!("{missing} still to give"),
                    true,
                ));
            }
            // The list can change, as when it is rolled again: each value
            // given must still be in it, as often as it is given.
            let list = value_list(self, list)?;
            let mut left = list;
            for o in &a.options {
                let Some(v) = self.number(&o.attribute) else {
                    continue;
                };
                match left.iter().position(|x| *x == v) {
                    Some(i) => {
                        left.remove(i);
                    }
                    None => {
                        let label = self.option_label(o)?;
                        out.push(Problem::new(
                            step.id.clone(),
                            format!("{label}: {v} is not one of the values to give now"),
                            false,
                        ));
                    }
                }
            }
            return Ok(());
        }
        let least = eval_number(&self.eval(), &a.min, &self.scope())?;
        for o in &a.options {
            if self.number(&o.attribute).is_some_and(|v| v > least)
                && let Some(r) = self.failing(&o.requires, &self.scope())?
            {
                let (reason, _) = self.refusal(r, &self.scope())?;
                let label = self.option_label(o)?;
                out.push(Problem::new(
                    step.id.clone(),
                    format!("{label}: {reason}"),
                    false,
                ));
            }
        }
        Ok(())
    }

    fn choose_problems(
        &self,
        step: &StepDef,
        c: &ChooseStep,
        draft: &Draft,
        out: &mut Vec<Problem>,
    ) -> Result<()> {
        let chosen = self.picked(draft, &step.id);
        for name in chosen {
            if self.game.definition(name).is_none() {
                out.push(Problem::new(
                    step.id.clone(),
                    format!("{name} is no longer in this game"),
                    false,
                ));
            }
        }
        let have = u64::try_from(self.chosen_in(step, c).len()).unwrap_or(u64::MAX);
        let (least, most) = self.counts(c)?;
        if have < least {
            out.push(Problem::new(
                step.id.clone(),
                format!("Choose {} more", least - have),
                true,
            ));
        }
        // An earlier choice can lower how many may be chosen here.
        if have > most {
            out.push(Problem::new(
                step.id.clone(),
                format!("Only {most} can be chosen now: take {} off", have - most),
                false,
            ));
        }
        // What a step took away is judged as the character it found
        let before = match self.forgotten_from(&step.id) {
            Some(f) if c.forgets() => Some(self.with_world(f.before.clone())),
            _ => None,
        };
        let judge = before.as_ref().unwrap_or(self);
        for item in self.chosen_in(step, c) {
            let scope = judge.option_scope(item.id);
            if !judge.offers(c, &scope)? {
                let name = judge.eval().name_or_error(item.id);
                out.push(Problem::new(
                    step.id.clone(),
                    format!("{name} cannot be chosen now"),
                    false,
                ));
            } else if let Some(r) = judge.failing(&c.requires, &scope)? {
                let (reason, _) = judge.refusal(r, &scope)?;
                let name = judge.eval().name_or_error(item.id);
                out.push(Problem::new(
                    step.id.clone(),
                    format!("{name}: {reason}"),
                    false,
                ));
            }
        }
        // Taking away what the character has not learnt
        if c.forgets() {
            let taken: Vec<String> = self
                .chosen_in(step, c)
                .iter()
                .filter_map(|e| e.definition.clone())
                .collect();
            for name in chosen.iter().filter(|n| !taken.contains(n)) {
                let name = definition_name(self.game, name);
                out.push(Problem::new(
                    step.id.clone(),
                    format!("{name} is not one you have"),
                    false,
                ));
            }
        }
        // Readying what the character no longer learns.
        if c.readies_learnt() {
            for (s, d) in &self.readied {
                if *s == step.id && self.has_learnt(d).is_none() {
                    let name = definition_name(self.game, d);
                    out.push(Problem::new(
                        step.id.clone(),
                        format!("{name} is not one you have"),
                        false,
                    ));
                }
            }
        }
        // The same ability from the same source, learnt by an earlier step,
        // which a seat could not learn twice.
        if c.learns() {
            for (i, (s, id)) in self.learnt.iter().enumerate() {
                if *s != step.id {
                    continue;
                }
                let Some(known) = self.world.ability(*id) else {
                    continue;
                };
                let earlier = self.learnt[..i].iter().any(|(other, o)| {
                    *other != step.id && self.same_ability(*o, &known.ability, known.source)
                });
                if earlier {
                    let name = self.eval().name_or_error(*id);
                    let have = self.already(&name, known.source);
                    out.push(Problem::new(
                        step.id.clone(),
                        format!("{name}: {have}"),
                        false,
                    ));
                }
                // What a step forgot, taken again: nothing was forgotten
                if let Some(forgot) = self.forgot_by(&known.ability, known.source) {
                    let name = self.eval().name_or_error(*id);
                    out.push(Problem::new(
                        step.id.clone(),
                        format!(
                            "{name}: you forgot it in {}, so choose another",
                            forgot.label
                        ),
                        false,
                    ));
                }
            }
        }
        Ok(())
    }
}
