//! Changing a draft: choosing, previewing, taking off what breaks, reaching and
//! rolling.

use super::*;

/// Writes a request into a draft, with no checks. `w` is the draft worked
/// out as it is, which the caller has already.
pub(super) fn apply_unchecked(
    w: &Worked<'_>,
    draft: &mut Draft,
    step: &str,
    request: &Request,
) -> Result<()> {
    let def = w.step(step)?;
    match (&def.kind, request) {
        (StepKind::Text { .. }, Request::Text { text }) => {
            draft
                .choices
                .insert(step.to_string(), Choice::Text(text.clone()));
        }
        (StepKind::Picture, Request::Picture { asset }) => match asset {
            Some(id) => {
                draft
                    .choices
                    .insert(step.to_string(), Choice::Picture(id.clone()));
            }
            None => {
                draft.choices.remove(step);
            }
        },
        (StepKind::Assign(a), Request::Value { id, value }) => {
            let mut values: BTreeMap<String, Option<Decimal>> = match draft.choices.get(step) {
                Some(Choice::Values(v)) => v.clone(),
                _ => a
                    .options
                    .iter()
                    .map(|o| (o.attribute.clone(), w.number(&o.attribute)))
                    .collect(),
            };
            if let Some(list) = &a.values {
                // Choosing a value already given swaps the two, unless the
                // list has it again: a roll can give two 12s.
                let copies = value_list(w, list)?.iter().filter(|v| *v == value).count();
                let given = values
                    .iter()
                    .filter(|(k, v)| *k != id && **v == Some(*value))
                    .count();
                let other = values
                    .iter()
                    .find(|(k, v)| *k != id && **v == Some(*value) && given >= copies)
                    .map(|(k, _)| k.clone());
                if let Some(other) = other {
                    let mine = values.get(id).copied().flatten();
                    values.insert(other, mine);
                }
            }
            values.insert(id.clone(), Some(*value));
            draft
                .choices
                .insert(step.to_string(), Choice::Values(values));
        }
        (StepKind::Choose(_), Request::Picked { chosen }) => {
            draft
                .choices
                .insert(step.to_string(), Choice::Picked(chosen.clone()));
        }
        _ => {
            return Err(DraftError::Refused(
                "that is not a choice this step can make".into(),
            ));
        }
    }
    Ok(())
}

/// What a choice would make of the budgets and sheet. Nothing is changed.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft preview", skip_all)
)]
pub fn preview(
    game: &GameDefinition,
    draft: &Draft,
    step: &str,
    request: &Request,
) -> Result<Preview> {
    preview_from(game, &work(game, draft)?, draft, step, request)
}

/// What each of several choices of one step would make of the budgets and
/// sheet, as `preview` gives it, or `None` for one which cannot be worked
/// out. The draft is worked out once for them all: the page previews every
/// option of a step it shows, and working the draft out is the cost.
pub fn previews(
    game: &GameDefinition,
    draft: &Draft,
    step: &str,
    requests: &[Request],
) -> Result<Vec<Option<Preview>>> {
    // Each choice's options made once for them all
    let _kept = keep_stand_ins(game);
    let w = work(game, draft)?;
    Ok(requests
        .iter()
        .map(|request| preview_from(game, &w, draft, step, request).ok())
        .collect())
}

/// A choice's preview, from the draft as `w` works it out.
fn preview_from(
    game: &GameDefinition,
    w: &Worked<'_>,
    draft: &Draft,
    step: &str,
    request: &Request,
) -> Result<Preview> {
    let mut trial = draft.clone();
    apply_unchecked(w, &mut trial, step, request)?;
    let w = work(game, &trial)?;
    Ok(Preview {
        budgets: w
            .budgets()?
            .into_iter()
            .map(|b| (b.id, b.left_shown.unwrap_or(b.left)))
            .collect(),
        rows: w
            .sheet()
            .0
            .into_iter()
            .map(|r| (r.label, r.value))
            .collect(),
    })
}

/// Makes a choice, if the game's rules allow it. Spending can only go below
/// zero through an earlier change, never directly, and a requirement is only
/// asked of what is being raised or added.
/// What making this choice would take off: the later choices it leaves
/// impossible. Nothing is changed, so the player can be asked first.
pub fn takes_off(
    game: &GameDefinition,
    draft: &Draft,
    step: &str,
    request: &Request,
) -> Result<Vec<TakenOff>> {
    let mut trial = draft.clone();
    choose(game, &mut trial, step, request)
}

/// Makes a step's choice, and takes off every other choice it leaves
/// impossible: one in a step which no longer applies, or of an option which
/// can no longer be chosen. Says what was taken off.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft choice", skip_all)
)]
pub fn choose(
    game: &GameDefinition,
    draft: &mut Draft,
    step: &str,
    request: &Request,
) -> Result<Vec<TakenOff>> {
    let before = work(game, draft)?;
    let def = before.step(step)?;
    refuse_fixed(draft, def)?;
    let spent = before.spent()?;
    let refuse = |m: String| Err(DraftError::Refused(m));
    // Several lines are kept as a player's notes are, with a new line sent
    // as `\r\n` or `\r` kept as `\n` (see Notes in docs/engine/sheets.md)
    let kept;
    let request = match (&def.kind, request) {
        (
            StepKind::Text {
                multiline: true,
                max_length,
                ..
            },
            Request::Text { text },
        ) => {
            let most = usize::try_from(*max_length).unwrap_or(usize::MAX);
            kept = Request::Text {
                text: crate::written::plain_text_within(text, &def.label, most)
                    .map_err(DraftError::Refused)?,
            };
            &kept
        }
        _ => request,
    };
    match (&def.kind, request) {
        (
            StepKind::Text {
                multiline: true, ..
            },
            Request::Text { .. },
        ) => {}
        (StepKind::Text { max_length, .. }, Request::Text { text }) => {
            if text.chars().count() as u64 > *max_length {
                return refuse(format!("{} is at most {max_length} characters", def.label));
            }
            // Plain text: no markup, which another client might show as
            // such, and no control characters, which show as nothing.
            if text.contains(['<', '>']) {
                return refuse(format!("{} cannot have < or > in it", def.label));
            }
            if text.chars().any(char::is_control) {
                return refuse(format!(
                    "{} is one line of text, without tabs or other control characters",
                    def.label
                ));
            }
        }
        (StepKind::Assign(a), Request::Value { id, value }) => {
            let Some(option) = a.options.iter().find(|o| &o.attribute == id) else {
                return refuse(format!("`{id}` is not an option here"));
            };
            if !before.assign_offered(option)? {
                return refuse(format!("`{id}` is not an option here"));
            }
            let label = before.option_label(option)?;
            if let Some(list) = &a.values {
                if !value_list(&before, list)?.contains(value) {
                    return refuse(format!("{value} is not one of the values to give"));
                }
                // A value handed out is not raised, so its option's `require` is asked of the
                // draft as it would be once it is given (and what it swaps with)
                if !option.requires.is_empty() {
                    let mut trial = draft.clone();
                    apply_unchecked(&before, &mut trial, step, request)?;
                    let after = work(game, &trial)?;
                    if let Some(r) = after.failing(&option.requires, &after.scope())? {
                        return refuse(after.refusal(r, &after.scope())?.0);
                    }
                }
            } else {
                let least = eval_number(&before.eval(), &a.min, &before.scope())?;
                let most = eval_number(&before.eval(), &a.max, &before.scope())?;
                if *value < least || *value > most {
                    return refuse(format!("{label} is from {least} to {most}"));
                }
                let now = before.number(id).unwrap_or(least);
                if *value > now
                    && let Some(r) = before.failing(&option.requires, &before.scope())?
                {
                    return refuse(before.refusal(r, &before.scope())?.0);
                }
            }
        }
        (StepKind::Choose(c), Request::Picked { chosen }) => {
            let was: &[String] = before.picked(draft, step);
            let (_, most) = before.counts(c)?;
            if chosen.len() as u64 > most {
                return refuse(format!("{most} can be chosen at most"));
            }
            let unique: BTreeSet<&String> = chosen.iter().collect();
            if unique.len() != chosen.len() && !c.repeat {
                return refuse("each can be chosen once".into());
            }
            // Only the picks which are new are looked at
            let new: Vec<String> = chosen
                .iter()
                .filter(|n| !was.contains(n))
                .cloned()
                .collect();
            let page = choose_rows(&before, draft, def, c, Some(&new))?;
            for name in &new {
                match page.iter().find(|r| &r.id == name) {
                    None => return refuse(format!("`{name}` is not an option here")),
                    // Replacing the one pick is allowed, whatever the count.
                    Some(row) => {
                        if let Some(why) = &row.unavailable
                            && !row.full
                        {
                            return refuse(why.clone());
                        }
                    }
                }
            }
        }
        // Which picture it is, and whether it is the player's, the server
        // knows: it keeps the library
        (StepKind::Picture, Request::Picture { asset }) => {
            if let Some(id) = asset
                && (id.is_empty() || id.chars().count() > 100 || id.chars().any(char::is_control))
            {
                return refuse(format!("{} is a picture of your library", def.label));
            }
            // One of the game's own is one the step offers now
            if let Some(id) = asset
                && id.starts_with(ART_PREFIX)
                && !before.picture_offers(def)?.iter().any(|o| &o.id == id)
            {
                return refuse(format!(
                    "{} does not offer that picture of the game as things are chosen now",
                    def.label
                ));
            }
        }
        _ => return refuse("that is not a choice this step can make".into()),
    }
    let mut trial = draft.clone();
    apply_unchecked(&before, &mut trial, step, request)?;
    let after = work(game, &trial)?;
    let then = after.spent()?;
    // Only what this step spends: lowering Wits may overspend skills, which
    // is then flagged, and not refused.
    let own: &[(String, Expr)] = match &def.kind {
        StepKind::Assign(a) => &a.cost,
        StepKind::Choose(c) => &c.cost,
        _ => &[],
    };
    for b in after
        .process
        .budgets
        .iter()
        .filter(|b| own.iter().any(|(id, _)| *id == b.id))
    {
        let (_, was) = before.budget_left(b, &spent)?;
        let (_, now) = after.budget_left(b, &then)?;
        if now < Decimal::ZERO && now < was {
            return refuse(format!("That needs more {} than are left", b.units));
        }
    }
    let taken = take_off_broken(game, &mut trial, step, after)?;
    trial.revision += 1;
    *draft = trial;
    Ok(taken)
}

/// Takes off the choices of other steps which can no longer be made, until
/// none is left: taking one off can break another, as a lineage the spells
/// it gives. A fixed step keeps its choice, and a step which learns or
/// readies what was learnt, or gains a level, is left to its problems.
fn take_off_broken<'g>(
    game: &'g GameDefinition,
    draft: &mut Draft,
    changed: &str,
    worked: Worked<'g>,
) -> Result<Vec<TakenOff>> {
    let mut taken: Vec<TakenOff> = Vec::new();
    let mut note =
        |step: &StepDef, names: Vec<String>| match taken.iter_mut().find(|t| t.step == step.id) {
            Some(t) => t.chosen.extend(names),
            None => taken.push(TakenOff {
                step: step.id.clone(),
                label: step.label.clone(),
                chosen: names,
            }),
        };
    // Each round takes off at least one choice, so there are at most as
    // many rounds as steps
    // The first round has the draft as it is worked out already
    let mut rounds = 0;
    let mut first = Some(worked);
    loop {
        rounds += 1;
        let w = match first.take() {
            Some(w) => w,
            None => work(game, draft)?,
        };
        let mut any = false;
        // The draft's own process: creation, or the advancement of a level
        let steps: Vec<&StepDef> = w
            .process
            .steps
            .iter()
            .filter(|s| s.id != changed && !draft.fixed(s))
            .collect();
        for step in steps {
            let live = w.live.iter().any(|l| l.id == step.id);
            let choice = draft.choices.get(&step.id).cloned();
            match (&step.kind, choice) {
                (StepKind::Choose(c), Some(Choice::Picked(picked)))
                    if !picked.is_empty()
                        && !c.readies_learnt()
                        && !c.advances()
                        && !c.forgets() =>
                {
                    let gone: Vec<String> = if live {
                        let mut gone = Vec::new();
                        for item in w.chosen_in(step, c) {
                            let scope = w.option_scope(item.id);
                            if !w.offers(c, &scope)? || w.failing(&c.requires, &scope)?.is_some() {
                                gone.extend(item.definition.clone());
                            }
                        }
                        gone
                    } else {
                        picked.clone()
                    };
                    if gone.is_empty() {
                        continue;
                    }
                    let kept: Vec<String> = picked
                        .iter()
                        .filter(|p| !gone.contains(p))
                        .cloned()
                        .collect();
                    note(
                        step,
                        gone.iter().map(|d| definition_name(game, d)).collect(),
                    );
                    draft.choices.insert(step.id.clone(), Choice::Picked(kept));
                    any = true;
                }
                (StepKind::Assign(a), Some(Choice::Values(values))) => {
                    let (gone, now) = take_off_assigned(&w, step, a, values, live, any, draft)?;
                    any = now;
                    if !gone.is_empty() {
                        note(step, gone);
                    }
                }
                _ => {}
            }
        }
        if !any || rounds > w.process.steps.len() {
            break;
        }
    }
    Ok(taken)
}

/// Takes off the values an assign step has given which can no longer be
/// given, and says what it took off, and whether anything has been taken
/// off in this round (`any`, which it was given as it stood).
fn take_off_assigned(
    w: &Worked,
    step: &StepDef,
    a: &AssignStep,
    mut values: BTreeMap<String, Option<Decimal>>,
    live: bool,
    mut any: bool,
    draft: &mut Draft,
) -> Result<(Vec<String>, bool)> {
    let least = if live {
        eval_number(&w.eval(), &a.min, &w.scope())?
    } else {
        Decimal::ZERO
    };
    let mut gone = Vec::new();
    for o in &a.options {
        let Some(Some(v)) = values.get(&o.attribute) else {
            continue;
        };
        let broken = if !live || !w.assign_offered(o)? {
            true
        } else {
            // A value handed out from a list is checked by the
            // list, not here
            a.values.is_none() && *v > least && w.failing(&o.requires, &w.scope())?.is_some()
        };
        if broken {
            // A value no more than the least takes nothing
            // away, so goes without a word
            if *v > least {
                gone.push(format!("{} {v}", w.option_label(o)?));
            }
            values.remove(&o.attribute);
            any = true;
        }
    }
    if !gone.is_empty() || any {
        if values.is_empty() {
            draft.choices.remove(&step.id);
        } else {
            draft
                .choices
                .insert(step.id.clone(), Choice::Values(values));
        }
    }
    let any = any || !gone.is_empty();
    Ok((gone, any))
}

/// Records that the player has been to a step. Only the next step can be
/// reached, once the steps before it are finished.
pub fn reach(game: &GameDefinition, draft: &mut Draft, step: &str) -> Result<()> {
    let w = work(game, draft)?;
    if draft.reached.iter().any(|r| r == step) {
        return Ok(());
    }
    let problems = w.problems(draft)?;
    let unfinished = |id: &str| problems.iter().find(|p| p.step == id && p.stops_next);
    let index = match w.live.iter().position(|s| s.id == step) {
        Some(i) => i,
        None if step == "review" => w.live.len(),
        None => {
            return Err(DraftError::Refused(format!(
                "there is no step `{step}` now"
            )));
        }
    };
    for earlier in w.live.iter().take(index) {
        if let Some(p) = unfinished(&earlier.id) {
            return Err(DraftError::Refused(p.text.clone()));
        }
    }
    draft.reached.push(step.to_string());
    Ok(())
}

/// Rolls a step's dice, if they are due, or keeps what was rolled. Only the
/// server does this.
pub fn roll(game: &GameDefinition, draft: &mut Draft, step: &str, keep: bool) -> Result<()> {
    let w = work(game, draft)?;
    let def = w.step(step)?;
    refuse_fixed(draft, def)?;
    let StepKind::Roll(r) = &def.kind else {
        return Err(DraftError::Refused("there is nothing to roll here".into()));
    };
    let dice = w.dice(r)?;
    let old = draft.rolls.get(step).cloned();
    if keep {
        let Some(mut old) = old else {
            return Err(DraftError::Refused("nothing has been rolled yet".into()));
        };
        let kept = match r.times {
            Some(_) => old.totals(r.in_order).join(", "),
            None => old.total.to_string(),
        };
        draft
            .log
            .push(format!("Kept {kept} {}, rolled as {}", r.unit, old.dice));
        old.dice = dice;
        draft.rolls.insert(step.to_string(), old);
        draft.revision += 1;
        return Ok(());
    }
    let (rerolls_used, replaced) = match &old {
        None => (0, 0),
        // A change to the dice owes one more roll.
        Some(o) if o.dice != dice => (o.rerolls_used, o.replaced + 1),
        Some(o) if o.rerolls_used < r.rerolls => (o.rerolls_used + 1, o.replaced),
        Some(_) => return Err(DraftError::Refused("that has been rolled already".into())),
    };
    let parsed = Dice::parse(&dice)
        .and_then(|d| d.check(|n| game.die_faces(n)).map(|()| d))
        .map_err(broken)?;
    let mut faces = Vec::new();
    let mut each = Vec::new();
    for _ in 0..r.times.unwrap_or(1) {
        let mut thrown = Vec::new();
        throw::surely(throw::throw(
            &mut throw::Generator(&mut draft.rng),
            game,
            &parsed,
            throw::For::default(),
            &mut thrown,
        ));
        let total = thrown
            .iter()
            .filter(|d| d.kept)
            .try_fold(0i64, |sum, d| sum.checked_add(d.face))
            .and_then(Decimal::from_int)
            .unwrap_or(Decimal::ZERO);
        faces.extend(thrown.iter().map(|d| d.face));
        each.push(EachRoll {
            shown: thrown.iter().map(DieRecord::text).collect(),
            kept: thrown.iter().map(|d| d.kept).collect(),
            total,
        });
    }
    // A die not kept is in brackets: "6, 5, 3, (1) = 14".
    let said: Vec<String> = each
        .iter()
        .map(|e| {
            let dice: Vec<String> = e
                .shown
                .iter()
                .zip(&e.kept)
                .map(|(s, k)| if *k { s.clone() } else { format!("({s})") })
                .collect();
            format!("{} = {}", dice.join(", "), e.total)
        })
        .collect();
    let total = each
        .iter()
        .try_fold(Decimal::ZERO, |sum, e| sum.checked_add(e.total))
        .unwrap_or(Decimal::ZERO);
    match r.times {
        Some(n) => draft
            .log
            .push(format!("Rolled {dice} {n} times: {}", said.join("; "))),
        None => draft
            .log
            .push(format!("Rolled {dice}: {}", said.join("; "))),
    }
    let shown = each.iter().flat_map(|e| e.shown.clone()).collect();
    if r.times.is_none() {
        each.clear();
    }
    draft.rolls.insert(
        step.to_string(),
        DraftRoll {
            dice,
            faces,
            shown,
            total,
            rerolls_used,
            replaced,
            each,
        },
    );
    draft.revision += 1;
    Ok(())
}
