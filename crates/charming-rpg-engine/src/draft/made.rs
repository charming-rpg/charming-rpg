//! Characters a scenario writes as the choices they were made by (see
//! Characters made by choices in docs/dsl/scenarios.md). Each is a draft, worked out by the
//! same code as a library character is finished, into the entity's values, what
//! it holds and what it learnt, before the world is made.

use charming_rpg_dsl::diag::{Diagnostic, Span};
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{ChoicesDef, LearntDef, StepChoice, StepChoiceDef};

use super::*;

/// The draft a `choices` block says: its steps, its rolls as written, and
/// its levels. Rolls are the totals written; nothing is rolled.
pub fn from_choices(game: &GameDefinition, made: &ChoicesDef) -> Result<Draft> {
    let (choices, rolls) = given(&made.steps);
    let levels = made
        .levels
        .iter()
        .map(|steps| {
            let (choices, rolls) = given(steps);
            Level { choices, rolls }
        })
        .collect();
    let mut draft = Draft {
        system: game.system.id.clone(),
        version: made.version.clone(),
        revision: 1,
        choices,
        rolls,
        rng: 0,
        // A finished character has been through every step, Review too, as
        // an edit's has, so the character maker opens it at Review
        reached: process(game)?
            .steps
            .iter()
            .map(|s| s.id.clone())
            .chain(["review".to_string()])
            .collect(),
        log: Vec::new(),
        editing: None,
        levels,
        base: None,
        design: None,
        // Made by the game's own rules, with its house rules under the
        // scenario (see Content Layers in docs/dsl/content-layers.md)
        layers: game
            .layers
            .iter()
            .filter(|l| !l.over)
            .map(|l| l.id.clone())
            .collect(),
        world: None,
    };
    settle_dice(game, &mut draft)?;
    Ok(draft)
}

fn given(steps: &[StepChoiceDef]) -> (BTreeMap<String, Choice>, BTreeMap<String, DraftRoll>) {
    let mut choices = BTreeMap::new();
    let mut rolls = BTreeMap::new();
    for s in steps {
        match &s.choice {
            StepChoice::Text(t) => {
                choices.insert(s.step.clone(), Choice::Text(t.clone()));
            }
            StepChoice::Values(v) => {
                let v = v.iter().map(|(id, n)| (id.clone(), Some(*n))).collect();
                choices.insert(s.step.clone(), Choice::Values(v));
            }
            StepChoice::Chosen(c) => {
                choices.insert(s.step.clone(), Choice::Picked(c.clone()));
            }
            StepChoice::Rolled(totals) => {
                rolls.insert(s.step.clone(), written_roll(totals));
            }
        }
    }
    (choices, rolls)
}

/// A roll as written: each total, with no dice, as they were thrown at the
/// table or in the character maker, which keeps them in a comment.
fn written_roll(totals: &[Decimal]) -> DraftRoll {
    let each = if totals.len() > 1 {
        totals
            .iter()
            .map(|t| EachRoll {
                shown: Vec::new(),
                kept: Vec::new(),
                total: *t,
            })
            .collect()
    } else {
        Vec::new()
    };
    DraftRoll {
        dice: String::new(),
        faces: Vec::new(),
        shown: Vec::new(),
        total: totals
            .iter()
            .try_fold(Decimal::ZERO, |sum, t| sum.checked_add(*t))
            .unwrap_or(Decimal::ZERO),
        rerolls_used: 0,
        replaced: 0,
        each,
    }
}

/// Each roll's dice, as its step says now, so a roll written is not taken
/// for one whose dice have changed since.
fn settle_dice(game: &GameDefinition, draft: &mut Draft) -> Result<()> {
    let w = work(game, draft)?;
    let dice = rolled_dice(&w, &draft.rolls);
    for (step, d) in dice {
        if let Some(r) = draft.rolls.get_mut(&step) {
            r.dice = d;
        }
    }
    if draft.levels.is_empty() {
        return Ok(());
    }
    let advancing = advancement(game)?;
    let mut last: Option<Worked> = None;
    for i in 0..draft.levels.len() {
        let (world, prior) = last.as_ref().unwrap_or(&w).settle()?;
        let level = &draft.levels[i];
        let lw = work_on(
            game,
            advancing,
            world,
            w.hero,
            prior,
            &level.choices,
            &level.rolls,
        )?;
        let dice = rolled_dice(&lw, &level.rolls);
        for (step, d) in dice {
            if let Some(r) = draft.levels[i].rolls.get_mut(&step) {
                r.dice = d;
            }
        }
        last = Some(lw);
    }
    Ok(())
}

fn rolled_dice(w: &Worked, rolls: &BTreeMap<String, DraftRoll>) -> Vec<(String, String)> {
    rolls
        .keys()
        .filter_map(|step| {
            let StepKind::Roll(r) = &w.step(step).ok()?.kind else {
                return None;
            };
            Some((step.clone(), w.dice(r).ok()?))
        })
        .collect()
}

/// Everything wrong with each entity's choices, at the line of the step it
/// is in, in the game's words, as Review lists them; none for a game whose
/// entities have none.
pub fn choices_problems(game: &GameDefinition) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for e in &game.entities {
        let Some(made) = &e.choices else {
            continue;
        };
        let who = e.key.as_str();
        let draft = match from_choices(game, made) {
            Ok(d) => d,
            Err(err) => {
                out.push(Diagnostic::new(
                    made.span,
                    format!("the choices of `{who}` cannot be worked out: {err}"),
                ));
                continue;
            }
        };
        let at = |step: &str, levels: Option<usize>| -> Option<Span> {
            let steps = match levels {
                Some(i) => made.levels.get(i).map(Vec::as_slice).unwrap_or_default(),
                None => &made.steps,
            };
            steps
                .iter()
                .find(|s| s.step == step)
                .and_then(|s| s.span)
                .or(made.span)
        };
        let w = match work(game, &draft) {
            Ok(w) => w,
            Err(err) => {
                out.push(Diagnostic::new(
                    made.span,
                    format!("the choices of `{who}` cannot be worked out: {err}"),
                ));
                continue;
            }
        };
        let label =
            |w: &Worked, step: &str| w.step(step).map_or(step.to_string(), |s| s.label.clone());
        match w.problems(&draft) {
            Ok(problems) => {
                for Problem { step, text, .. } in problems {
                    out.push(Diagnostic::new(
                        at(&step, None),
                        format!("`{who}`'s {}: {text}", label(&w, &step)),
                    ));
                }
            }
            Err(err) => out.push(Diagnostic::new(made.span, err.to_string())),
        }
        for s in &made.steps {
            if !w.live.iter().any(|l| l.id == s.step) {
                out.push(
                    Diagnostic::new(
                        s.span,
                        format!(
                            "`{who}`'s step `{}` does not apply to it, as its other choices are, so what it was given is not used",
                            s.step
                        ),
                    )
                    .with_help("take it out"),
                );
            }
        }
        // Each level, worked out on the one before (see Advancement in
        // docs/engine/characters.md)
        let Ok(advancing) = advancement(game) else {
            continue;
        };
        let mut last: Option<Worked> = None;
        for (i, level) in draft.levels.iter().enumerate() {
            let Ok((world, prior)) = last.as_ref().unwrap_or(&w).settle() else {
                break;
            };
            let lw = match work_on(
                game,
                advancing,
                world,
                w.hero,
                prior,
                &level.choices,
                &level.rolls,
            ) {
                Ok(lw) => lw,
                Err(err) => {
                    out.push(Diagnostic::new(
                        made.span,
                        format!(
                            "`{who}`'s {} level cannot be worked out: {err}",
                            ordinal(i + 1)
                        ),
                    ));
                    break;
                }
            };
            if let Ok(problems) = lw.problems(&draft.kept_level(level)) {
                for Problem { step, text, .. } in problems {
                    out.push(Diagnostic::new(
                        at(&step, Some(i)),
                        format!(
                            "`{who}`'s {} level, {}: {text}",
                            ordinal(i + 1),
                            label(&lw, &step)
                        ),
                    ));
                }
            }
            last = Some(lw);
        }
    }
    out
}

/// Works out each entity's choices into what it starts with: its name, if
/// it is not written, the values they give which it does not write, an
/// entity for each thing it holds, and the abilities it learnt. Each is
/// worked out once, so a definition worked out already is left as it is.
pub fn work_out_choices(game: &mut GameDefinition) -> std::result::Result<(), String> {
    let mut i = 0;
    while i < game.entities.len() {
        let Some(made) = game.entities[i].choices.clone() else {
            i += 1;
            continue;
        };
        if made.worked_out {
            i += 1;
            continue;
        }
        let key = game.entities[i].key.clone();
        let finished = from_choices(game, &made)
            .and_then(|d| finish_unchecked(game, &d))
            .map_err(|e| format!("the choices of `{key}` cannot be worked out: {e}"))?;
        let (companions, rest): (Vec<&HeldItem>, Vec<&HeldItem>) =
            finished.items.iter().partition(|item| item.companion);
        let (abilities, items): (Vec<&HeldItem>, Vec<&HeldItem>) =
            rest.into_iter().partition(|item| is_ability(game, item));
        let stored: Vec<String> = game
            .attributes_of(&finished.entity_type)
            .iter()
            .map(|a| a.name.clone())
            .collect();
        let mut held = Vec::new();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for item in &items {
            let n = counts.entry(item.holder.as_str()).or_insert(0);
            *n += 1;
            // A slot holds one thing: what the scenario writes into it for
            // this character wins over what the choices put there
            let is_slot = game
                .type_chain(&finished.entity_type)
                .iter()
                .any(|t| t.slots.iter().any(|s| s.name == item.holder));
            if is_slot
                && game.entities.iter().any(|e| {
                    e.location.as_deref() == Some(key.as_str())
                        && e.holder.as_deref() == Some(item.holder.as_str())
                })
            {
                continue;
            }
            let made_key = format!("{key}_{}_{n}", item.holder);
            if game.entities.iter().any(|e| e.key == made_key) {
                continue;
            }
            let Some(def) = game.definition(&item.definition) else {
                return Err(format!(
                    "`{key}` holds `{}`, which the game has no definition of",
                    item.definition
                ));
            };
            let mut thing = work::entity_def(made_key, &def.entity_type, Some(&item.definition));
            thing.location = Some(key.clone());
            thing.holder = Some(item.holder.clone());
            thing.span = made.span;
            held.push(thing);
        }
        // Its companions, beside it, each commanded by it, with what each held
        // (see Companions in docs/engine/characters.md)
        let (place, at) = (game.entities[i].location.clone(), game.entities[i].at);
        for (n, item) in companions.iter().enumerate() {
            let made_key = format!("{key}_companion_{}", n + 1);
            if game.entities.iter().any(|e| e.key == made_key) {
                continue;
            }
            let Some(def) = game.definition(&item.definition) else {
                return Err(format!(
                    "`{key}` has the companion `{}`, which the game has no definition of",
                    item.definition
                ));
            };
            let mut companion =
                work::entity_def(made_key.clone(), &def.entity_type, Some(&item.definition));
            companion.location.clone_from(&place);
            companion.at = at;
            companion.span = made.span;
            // `entity.<key>`, as a scenario writes the character
            let owner = Expr {
                kind: ExprKind::GetAttr(
                    Box::new(Expr {
                        kind: ExprKind::Var("entity".into()),
                        span: None,
                    }),
                    key.clone(),
                ),
                span: None,
            };
            for name in &item.of_holder {
                companion.values.push((name.clone(), owner.clone()));
            }
            for (name, value) in &item.values {
                if let Some(expr) = literal(value) {
                    companion.values.push((name.clone(), expr));
                }
            }
            held.push(companion);
            held_inside(game, &made_key, &item.inside, made.span, &mut held)?;
        }
        let e = &mut game.entities[i];
        e.entity_type.clone_from(&finished.entity_type);
        if e.display_name.is_none() {
            e.display_name = Some(
                literal(&Value::String(finished.name.clone())).unwrap_or(Expr {
                    kind: ExprKind::Null,
                    span: None,
                }),
            );
        }
        for (name, value) in &finished.attributes {
            if !stored.contains(name) || e.values.iter().any(|(n, _)| n == name) {
                continue;
            }
            if let Some(expr) = literal(value) {
                e.values.push((name.clone(), expr));
            }
        }
        e.learnt = abilities
            .iter()
            .map(|a| LearntDef {
                definition: a.definition.clone(),
                holder: a.holder.clone(),
                from: a.from.clone(),
                from_item: a.from_item.clone(),
                from_name: a.from_name.clone(),
                used: a.used,
            })
            .collect();
        if let Some(c) = &mut e.choices {
            c.worked_out = true;
        }
        let n = held.len();
        game.entities.splice(i + 1..i + 1, held);
        i += n + 1;
    }
    game.forget_names();
    Ok(())
}

/// What a companion held, as entities in their holders, and what that held
/// in turn, keyed by their holder's key and their place there.
fn held_inside(
    game: &GameDefinition,
    holder: &str,
    inside: &[HeldItem],
    span: Option<Span>,
    out: &mut Vec<charming_rpg_dsl::model::EntityDef>,
) -> std::result::Result<(), String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for item in inside {
        let n = counts.entry(item.holder.as_str()).or_insert(0);
        *n += 1;
        let key = format!("{holder}_{}_{n}", item.holder);
        let Some(def) = game.definition(&item.definition) else {
            return Err(format!(
                "`{holder}` holds `{}`, which the game has no definition of",
                item.definition
            ));
        };
        let mut thing = work::entity_def(key.clone(), &def.entity_type, Some(&item.definition));
        thing.location = Some(holder.to_string());
        thing.holder = Some(item.holder.clone());
        thing.span = span;
        for (name, value) in &item.values {
            if let Some(expr) = literal(value) {
                thing.values.push((name.clone(), expr));
            }
        }
        out.push(thing);
        held_inside(game, &key, &item.inside, span, out)?;
    }
    Ok(())
}

/// The draft an entity was made by, for the world to keep beside it, so
/// it can be edited and levelled in play (see Where a character's choices
/// live in docs/engine/characters.md).
pub fn made_draft(game: &GameDefinition, made: &ChoicesDef) -> Option<Draft> {
    let mut draft = from_choices(game, made).ok()?;
    draft.version.clone_from(&game.system.version);
    Some(draft)
}

/// A value written as the language would write it, or `None` for one which
/// names something of a world, which a scenario cannot.
fn literal(value: &Value) -> Option<Expr> {
    let kind = match value {
        Value::Null => ExprKind::Null,
        Value::Bool(b) => ExprKind::Bool(*b),
        Value::Number(n) => ExprKind::Number(*n),
        Value::String(s) => ExprKind::String(s.clone()),
        Value::List(items) => ExprKind::Array(items.iter().map(literal).collect::<Option<_>>()?),
        Value::Object(fields) => ExprKind::Object(
            fields
                .iter()
                .map(|(k, v)| Some((k.clone(), literal(v)?)))
                .collect::<Option<_>>()?,
        ),
        Value::Point(Point { x, y }) => ExprKind::Call(
            "point".into(),
            vec![literal(&Value::Number(*x))?, literal(&Value::Number(*y))?],
        ),
        Value::Block { kind, name } => {
            let mut e = Expr {
                kind: ExprKind::Var(kind.root().into()),
                span: None,
            };
            for part in name.split('.') {
                e = Expr {
                    kind: ExprKind::GetAttr(Box::new(e), part.into()),
                    span: None,
                };
            }
            return Some(e);
        }
        Value::Entity(_) | Value::Area(_) => return None,
    };
    Some(Expr { kind, span: None })
}

/// A game loaded, held to its characters' choices too, which only the
/// engine can work out: what is wrong with them is a failure to load, as
/// any other mistake is, so `charming-rpg check` and the workshop say it.
pub fn checked(
    loaded: std::result::Result<GameDefinition, charming_rpg_dsl::Failure>,
) -> std::result::Result<GameDefinition, charming_rpg_dsl::Failure> {
    let game = loaded?;
    let diagnostics = choices_problems(&game);
    if diagnostics.is_empty() {
        return Ok(game);
    }
    Err(charming_rpg_dsl::Failure {
        sources: game.sources,
        diagnostics,
    })
}

/// As `charming_rpg_dsl::check_dirs`, holding each character's choices to the
/// game's process as well.
pub fn check_dirs(
    dirs: &[std::path::PathBuf],
) -> std::result::Result<Vec<String>, charming_rpg_dsl::Failure> {
    check_dirs_with(dirs, &charming_rpg_dsl::Layers::default())
}

/// As `check_dirs`, with Content Layers under and over the scenario (see
/// Content Layers in docs/dsl/content-layers.md).
pub fn check_dirs_with(
    dirs: &[std::path::PathBuf],
    layers: &charming_rpg_dsl::Layers,
) -> std::result::Result<Vec<String>, charming_rpg_dsl::Failure> {
    let game = checked(charming_rpg_dsl::load_dirs_with(dirs, layers))?;
    Ok(charming_rpg_dsl::warnings_of(&game))
}

/// A draft written as an entity's `choices` block, indented to go in its
/// entity's block: its version, each step chosen in the order the process
/// has them, and each level, as the character maker made them. What the
/// dice showed is kept in a comment above a roll, as the block keeps only
/// its totals.
pub fn choices_hcl(game: &GameDefinition, draft: &Draft) -> Result<String> {
    let mut out = String::from("  choices {\n");
    out.push_str(&format!(
        "    version = {}\n",
        charming_rpg_dsl::structure::quoted(&game.system.version)
    ));
    let creating = process(game)?;
    let w = work(game, draft)?;
    let steps = written_steps(
        creating,
        &live_ids(&w),
        &draft.choices,
        &draft.rolls,
        "    ",
    );
    if !steps.is_empty() {
        out.push('\n');
        out.push_str(&steps);
    }
    if !draft.levels.is_empty() {
        let advancing = advancement(game)?;
        // Each level, worked out on the one before, as `choices_problems`
        // holds it
        let mut last: Option<Worked> = None;
        for level in &draft.levels {
            let (world, prior) = last.as_ref().unwrap_or(&w).settle()?;
            let lw = work_on(
                game,
                advancing,
                world,
                w.hero,
                prior,
                &level.choices,
                &level.rolls,
            )?;
            out.push_str("\n    level {\n");
            out.push_str(&written_steps(
                advancing,
                &live_ids(&lw),
                &level.choices,
                &level.rolls,
                "      ",
            ));
            out.push_str("    }\n");
            last = Some(lw);
        }
    }
    out.push_str("  }\n");
    Ok(out)
}

/// An entity made by a draft, for a design which has none of it yet: its
/// key, where it is, and its choices.
pub fn entity_hcl(
    game: &GameDefinition,
    key: &str,
    location: Option<&str>,
    draft: &Draft,
) -> Result<String> {
    let mut out = format!("entity \"{key}\" {{\n");
    if let Some(l) = location {
        out.push_str(&format!("  location = {l}\n\n"));
    }
    out.push_str(&choices_hcl(game, draft)?);
    out.push_str("}\n");
    Ok(out)
}

/// The ids of the steps which apply to the character as worked out.
fn live_ids(w: &Worked<'_>) -> BTreeSet<String> {
    w.live.iter().map(|s| s.id.clone()).collect()
}

/// The steps of a process which apply (`live`) and have been chosen or
/// rolled, as `step` blocks. A step which does not apply is not written,
/// whatever the draft still holds for it, as `charming-rpg check` refuses it: a
/// step which learns what another learnt keeps its choices when the class
/// changes, to be put right, and they are not the character's.
fn written_steps(
    process: &ChoiceProcessDef,
    live: &BTreeSet<String>,
    choices: &BTreeMap<String, Choice>,
    rolls: &BTreeMap<String, DraftRoll>,
    indent: &str,
) -> String {
    let mut out = String::new();
    for step in process.steps.iter().filter(|s| live.contains(&s.id)) {
        if let Some(roll) = rolls.get(&step.id) {
            let totals: Vec<Decimal> = if roll.each.is_empty() {
                vec![roll.total]
            } else {
                roll.each.iter().map(|e| e.total).collect()
            };
            let said = thrown(roll);
            if !said.is_empty() {
                out.push_str(&format!("{indent}# {said}\n"));
            }
            let totals: Vec<String> = totals.iter().map(Decimal::to_string).collect();
            out.push_str(&format!(
                "{indent}step \"{}\" {{ rolled = [{}] }}\n",
                step.id,
                totals.join(", ")
            ));
        }
        let Some(choice) = choices.get(&step.id) else {
            continue;
        };
        let given = match choice {
            Choice::Text(t) => format!("text = {}", charming_rpg_dsl::structure::quoted(t)),
            Choice::Values(v) => {
                let given: Vec<String> = v
                    .iter()
                    .filter_map(|(id, n)| Some(format!("{} = {}", name(id), (*n)?)))
                    .collect();
                format!("values = {{ {} }}", given.join(", "))
            }
            Choice::Picked(p) => {
                let names: Vec<String> = p.iter().map(|n| name(n)).collect();
                format!("chosen = [{}]", names.join(", "))
            }
            // A library's picture means nothing in a scenario's file
            Choice::Picture(_) => continue,
        };
        out.push_str(&format!("{indent}step \"{}\" {{ {given} }}\n", step.id));
    }
    out
}

/// A name bare where HCL takes it so, or in quotes.
fn name(n: &str) -> String {
    let mut chars = n.chars();
    let bare = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !matches!(n, "true" | "false" | "null");
    if bare {
        n.to_string()
    } else {
        charming_rpg_dsl::structure::quoted(n)
    }
}

/// What the dice showed, a die not kept in brackets, e.g. "4d6kh3: 6 5 4
/// (1); 5 5 3 (2)", or nothing for a roll written by hand.
fn thrown(roll: &DraftRoll) -> String {
    let each: Vec<(&[String], &[bool])> = if roll.each.is_empty() {
        vec![(roll.shown.as_slice(), &[][..])]
    } else {
        roll.each
            .iter()
            .map(|e| (e.shown.as_slice(), e.kept.as_slice()))
            .collect()
    };
    if each.iter().all(|(shown, _)| shown.is_empty()) {
        return String::new();
    }
    let said: Vec<String> = each
        .iter()
        .map(|(shown, kept)| {
            shown
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    if kept.get(i).copied().unwrap_or(true) {
                        s.clone()
                    } else {
                        format!("({s})")
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    format!("{}: {}", roll.dice, said.join("; "))
}
