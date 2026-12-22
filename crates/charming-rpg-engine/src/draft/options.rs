//! A step's options, a page at a time, and what each would move or cost.

use super::*;

/// A page of a step's options.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft options", skip_all)
)]
pub fn options(
    game: &GameDefinition,
    draft: &Draft,
    step: &str,
    group: Option<&str>,
    query: Option<&str>,
    page: usize,
) -> Result<OptionsPage> {
    let w = work(game, draft)?;
    let def = w.step(step)?;
    let mut rows = match &def.kind {
        StepKind::Assign(a) => assign_rows(&w, a)?,
        StepKind::Choose(c) => choose_rows(&w, draft, def, c, None)?,
        _ => Vec::new(),
    };
    if let Some(g) = group {
        rows.retain(|r| r.group.as_deref() == Some(g));
    }
    if let Some(q) = query.map(str::to_lowercase).filter(|q| !q.is_empty()) {
        rows.retain(|r| {
            let short = r.short.as_deref().unwrap_or("");
            format!("{} {short}", r.label).to_lowercase().contains(&q)
        });
    }
    // A long list is sorted, by its group as the groups are first met, then
    // by name, before it is paged; a short one keeps its author's order
    if matches!(def.kind, StepKind::Choose(_)) && rows.len() > SORTED_ABOVE {
        let mut met: Vec<Option<String>> = Vec::new();
        for r in &rows {
            if !met.contains(&r.group) {
                met.push(r.group.clone());
            }
        }
        rows.sort_by_cached_key(|r| {
            (
                met.iter().position(|g| *g == r.group),
                r.label.to_lowercase(),
            )
        });
    }
    // What the scenario prefers comes first, the rest as they were
    if rows.iter().any(|r| r.preferred.is_some()) {
        rows.sort_by_key(|r| r.preferred.is_none());
    }
    let total = rows.len();
    let pages = total.div_ceil(PAGE_SIZE).max(1);
    let page = page.clamp(1, pages);
    let mut options: Vec<OptionView> = rows
        .into_iter()
        .skip((page - 1) * PAGE_SIZE)
        .take(PAGE_SIZE)
        .collect();
    // Only the page's, as a step may list hundreds
    if matches!(def.kind, StepKind::Choose(_)) {
        w.option_cards(&mut options)?;
    }
    Ok(OptionsPage {
        revision: draft.revision,
        page,
        pages,
        total,
        options,
    })
}

fn assign_rows(w: &Worked<'_>, a: &AssignStep) -> Result<Vec<OptionView>> {
    let spent = w.spent()?;
    let least = eval_number(&w.eval(), &a.min, &w.scope())?;
    let most = eval_number(&w.eval(), &a.max, &w.scope())?;
    let by = eval_number(&w.eval(), &a.step_by, &w.scope())?;
    let mut rows = Vec::new();
    for o in &a.options {
        if !w.assign_offered(o)? {
            continue;
        }
        let value = w.number(&o.attribute);
        let def = w.game.attribute(&w.process.creates, &o.attribute);
        let mut row = OptionView {
            id: o.attribute.clone(),
            label: w.option_label(o)?,
            short: w.text(
                o.short.as_ref().or(def.and_then(|d| d.short.as_ref())),
                &w.scope(),
            )?,
            help: w.prose(def.and_then(|d| d.help.as_ref()), &w.scope())?,
            image: None,
            image_focus: None,
            group: None,
            cost: None,
            chosen: false,
            invalid: false,
            unavailable: None,
            blocked_by: Vec::new(),
            preferred: None,
            value: value.map(|v| v.to_string()),
            min: Some(least.to_string()),
            max: Some(most.to_string()),
            raise: None,
            lower: None,
            taken: None,
            full: false,
            card: None,
            count: None,
        };
        if let Some(list) = &a.values {
            // Those with no copy left over, given to the others.
            let list = value_list(w, list)?;
            let others: Vec<Decimal> = a
                .options
                .iter()
                .filter(|x| x.attribute != o.attribute)
                .filter_map(|x| w.number(&x.attribute))
                .collect();
            let mut taken: Vec<String> = Vec::new();
            for v in &others {
                let copies = list.iter().filter(|x| *x == v).count();
                let given = others.iter().filter(|x| *x == v).count();
                if given >= copies && !taken.contains(&v.to_string()) {
                    taken.push(v.to_string());
                }
            }
            row.taken = Some(taken);
        } else if let Some(value) = value {
            row.raise = Some(raise_move(w, a, o, value, most, by, &spent)?);
            let down = value
                .checked_sub(by)
                .ok_or_else(|| too_large("a value or cost of this step"))?;
            row.lower = Some(Move {
                to: down.to_string(),
                cost: None,
                unavailable: (down < least).then(|| format!("{least} is the least")),
                blocked_by: Vec::new(),
            });
        }
        rows.push(row);
    }
    Ok(rows)
}

fn raise_move(
    w: &Worked<'_>,
    a: &AssignStep,
    o: &AssignOption,
    value: Decimal,
    most: Decimal,
    by: Decimal,
    spent: &BTreeMap<String, Decimal>,
) -> Result<Move> {
    let up = value
        .checked_add(by)
        .ok_or_else(|| too_large("a value or cost of this step"))?;
    let mut mv = Move {
        to: up.to_string(),
        cost: None,
        unavailable: None,
        blocked_by: Vec::new(),
    };
    if up > most {
        mv.unavailable = Some(format!("{most} is the most"));
        return Ok(mv);
    }
    let mut short = None;
    for (id, cost) in &a.cost {
        let Some(b) = w.process.budgets.iter().find(|b| &b.id == id) else {
            continue;
        };
        let now = eval_number(&w.eval(), cost, &w.assign_scope(value))?;
        let then = eval_number(&w.eval(), cost, &w.assign_scope(up))?;
        let more = then
            .checked_sub(now)
            .ok_or_else(|| too_large("a value or cost of this step"))?;
        mv.cost = Some(amount(w, b, more));
        let (_, left) = w.budget_left(b, spent)?;
        if more > left && short.is_none() {
            let shown = left.max(Decimal::ZERO);
            short = Some((
                format!(
                    "Needs {}, with {} left",
                    amount(w, b, more),
                    amount(w, b, shown)
                ),
                b,
            ));
        }
    }
    if let Some(r) = w.failing(&o.requires, &w.scope())? {
        let (reason, blockers) = w.refusal(r, &w.scope())?;
        mv.unavailable = Some(reason);
        mv.blocked_by = blockers;
    } else if let Some((reason, b)) = short {
        mv.unavailable = Some(reason);
        mv.blocked_by = vec![Blocker {
            label: b.label.clone(),
            needs: None,
            budget: true,
        }];
    }
    Ok(mv)
}

/// The options of a choice, as the page lists them, or only those named in
/// `only`, as checking a pick needs no more of the others.
pub(super) fn choose_rows(
    w: &Worked<'_>,
    draft: &Draft,
    def: &StepDef,
    c: &ChooseStep,
    only: Option<&[String]>,
) -> Result<Vec<OptionView>> {
    let spent = w.spent()?;
    let chosen = w.picked(draft, &def.id);
    let (_, most) = w.counts(c)?;
    // What other steps learnt from this step's source, which it cannot
    // give again.
    let source = if c.learns() { w.source_of(c)? } else { None };
    let elsewhere: Vec<&str> = if c.learns() {
        w.learnt
            .iter()
            .filter(|(s, _)| *s != def.id)
            .filter_map(|(_, id)| w.world.ability(*id))
            .filter(|k| k.source == source)
            .map(|k| k.ability.as_str())
            .collect()
    } else {
        Vec::new()
    };
    // A step which forgets offers what the character had as it found it,
    // each ability by its own entity; any other, definitions made for the
    // purpose, to be judged in a trial world.
    let (world, candidates, ids, made) = if c.forgets() {
        let before = w.forgotten_from(&def.id);
        let (world, held) = match before {
            Some(f) => (f.before.clone(), w.forgettable(&f.before, c)?),
            None => (w.world.clone(), Vec::new()),
        };
        let (candidates, ids): (Vec<_>, Vec<EntityId>) = options_of(w.game, c)
            .filter(|d| only.is_none_or(|names| names.contains(&d.name)))
            .filter_map(|d| {
                let id = held.iter().find(|(name, _)| *name == d.name)?.1;
                Some((d, id))
            })
            .unzip();
        (world, candidates, ids, BTreeMap::new())
    } else {
        let mut world = w.world.clone();
        // Readying chooses among what the character has learnt.
        let candidates: Vec<_> = options_of(w.game, c)
            .filter(|d| !c.readies_learnt() || w.has_learnt(&d.name).is_some())
            .filter(|d| only.is_none_or(|names| names.contains(&d.name)))
            .collect();
        let ids = add_definitions(w.game, &mut world, candidates.iter().copied())?;
        // What this step made of each definition it chose: a chosen option is
        // checked as the entity it made, as the draft's problems check it, so
        // a `require` that the character has it from elsewhere passes it
        let mut made: BTreeMap<String, EntityId> = BTreeMap::new();
        for e in w.chosen_in(def, c) {
            if let Some(d) = &e.definition {
                made.entry(d.clone()).or_insert(e.id);
            }
        }
        (world, candidates, ids, made)
    };
    let mut rows = Vec::new();
    let trial = w.with_world(world);
    for (d, id) in candidates.iter().zip(ids) {
        let on = chosen.contains(&d.name);
        let option = if on {
            made.get(&d.name).copied().unwrap_or(id)
        } else {
            id
        };
        let scope = trial.option_scope(option);
        // What is not offered is not listed, unless it is chosen, so it
        // can be taken off.
        let offered = trial.offers(c, &scope)?;
        if !offered && !on {
            continue;
        }
        let mut row = OptionView {
            id: d.name.clone(),
            label: trial.eval().name_or_error(id),
            short: Some(
                trial
                    .eval()
                    .description(id)
                    .map_err(|e| broken(e.message))?,
            ),
            help: trial.prose(d.help.as_ref(), &scope)?,
            image: d.image.clone(),
            image_focus: d.image_focus,
            group: trial.text(c.group.as_ref(), &scope)?,
            cost: None,
            chosen: on,
            invalid: false,
            unavailable: None,
            blocked_by: Vec::new(),
            preferred: trial.preferred(c, &scope)?,
            value: None,
            min: None,
            max: None,
            raise: None,
            lower: None,
            taken: None,
            full: false,
            card: None,
            count: c
                .repeat
                .then(|| chosen.iter().filter(|n| **n == d.name).count() as u64),
        };
        let failed = trial.failing(&c.requires, &scope)?;
        if !offered {
            row.invalid = true;
            row.unavailable = Some("Cannot be chosen now.".into());
        } else if let Some(r) = failed {
            let (reason, blockers) = trial.refusal(r, &scope)?;
            row.invalid = on;
            row.unavailable = Some(reason);
            row.blocked_by = blockers;
        } else if !on && elsewhere.contains(&d.name.as_str()) {
            row.unavailable = Some(w.already(&row.label, source));
        } else if c.learns()
            && let Some(step) = w.forgot_by(&d.name, source)
        {
            row.unavailable = Some(format!(
                "You forgot {} in {}, so choose another.",
                row.label, step.label
            ));
        }
        for (id, cost) in &c.cost {
            let Some(b) = w.process.budgets.iter().find(|b| &b.id == id) else {
                continue;
            };
            let price = eval_number(&trial.eval(), cost, &scope)?;
            // A price of nothing says nothing: "0 gp" on a kit's javelin
            // reads as what it is worth, not as why it is free
            row.cost = (price != Decimal::ZERO).then(|| amount(w, b, price));
            let (_, left) = w.budget_left(b, &spent)?;
            // With one pick, this replaces what is there, so that comes back.
            let back = if most == 1 && !on {
                paid_for(w, def, c, id)?
            } else {
                Decimal::ZERO
            };
            let can = left
                .checked_add(back)
                .ok_or_else(|| too_large("a value or cost of this step"))?;
            if !on && row.unavailable.is_none() && price > can {
                row.unavailable = Some(format!(
                    "Costs {}, with {} left",
                    amount(w, b, price),
                    amount(w, b, can.max(Decimal::ZERO))
                ));
                row.blocked_by = vec![Blocker {
                    label: b.label.clone(),
                    needs: None,
                    budget: true,
                }];
            }
        }
        if !on && row.unavailable.is_none() && most > 1 && chosen.len() as u64 >= most {
            row.unavailable = Some(format!("{most} are chosen. Take one off first"));
            row.full = true;
        }
        rows.push(row);
    }
    Ok(rows)
}

fn paid_for(w: &Worked<'_>, step: &StepDef, c: &ChooseStep, budget: &str) -> Result<Decimal> {
    let mut paid = Decimal::ZERO;
    for item in w.chosen_in(step, c) {
        for (_, cost) in c.cost.iter().filter(|(id, _)| id == budget) {
            let n = eval_number(&w.eval(), cost, &w.option_scope(item.id))?;
            paid = paid
                .checked_add(n)
                .ok_or_else(|| too_large("a value or cost of this step"))?;
        }
    }
    Ok(paid)
}
