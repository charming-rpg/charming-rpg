//! The draft's page: its steps, budgets and problems, and the rows of its own
//! sheet.

use super::*;
use charming_rpg_dsl::model::PanelDef;

impl Worked<'_> {
    /// The game's own sheet, as rows. An item explains itself.
    /// The rows of the view the process shows, and why any value in them
    /// could not be worked out, once each. One which cannot shows "—", and
    /// the rest are shown, as on a sheet (see One value fails one cell in
    /// docs/engine/sheets.md): while a character is made, much of it is not yet given.
    pub(super) fn sheet(&self) -> (Vec<SheetRow>, Vec<String>) {
        let game = self.game;
        let eval = self.eval();
        let scope = self.scope().with("subject", Value::Entity(self.hero));
        let scope = scope.with("viewer", Value::Entity(self.hero));
        let viewer = scope.clone();
        let seen = |v: &Option<Expr>| {
            v.as_ref()
                .is_none_or(|e| eval.condition(e, &viewer).unwrap_or(false))
        };
        let mut errors: Vec<String> = Vec::new();
        let mut failed = |label: &str, why: String| {
            let error = format!("{label}: {why}");
            if !errors.contains(&error) {
                errors.push(error);
            }
        };
        let Some(entity) = self.world.entity(self.hero) else {
            return (Vec::new(), errors);
        };
        let text = |label: &str, e: Option<&Expr>, failed: &mut dyn FnMut(&str, String)| {
            self.text(e, &scope).unwrap_or_else(|err| {
                failed(label, err.to_string());
                None
            })
        };
        let prose = |label: &str, e: Option<&Expr>, failed: &mut dyn FnMut(&str, String)| {
            self.prose(e, &scope).unwrap_or_else(|err| {
                failed(label, err.to_string());
                None
            })
        };
        let mut rows = Vec::new();
        let view = game.view(&self.process.sheet);
        for panel in view
            .iter()
            .flat_map(|v| &v.panels)
            .filter_map(|c| game.panel(c))
        {
            match panel.kind {
                PanelKind::Attributes => {
                    for a in game.attributes_of(&entity.entity_type) {
                        if a.hidden || !seen(&a.visible) {
                            continue;
                        }
                        let label = a.label.clone().unwrap_or_else(|| a.name.clone());
                        let value = entity.stored.get(&a.name).cloned().unwrap_or(Value::Null);
                        rows.push(SheetRow {
                            attribute: Some(a.name.clone()),
                            value: format_value(&eval, &value),
                            short: text(&label, a.short.as_ref(), &mut failed),
                            help: prose(&label, a.help.as_ref(), &mut failed),
                            label,
                        });
                    }
                    for d in game.derived_of(&entity.entity_type) {
                        if d.hidden || !seen(&d.visible) {
                            continue;
                        }
                        let label = d.label.clone().unwrap_or_else(|| d.name.clone());
                        let value = match eval.attribute(None, self.hero, &d.name) {
                            Ok(value) => format_value(&eval, &value),
                            Err(e) => {
                                failed(&label, crate::game::error_text(game, &e));
                                crate::sheet::NO_VALUE.into()
                            }
                        };
                        rows.push(SheetRow {
                            attribute: Some(d.name.clone()),
                            value,
                            short: text(&label, d.short.as_ref(), &mut failed),
                            help: prose(&label, d.help.as_ref(), &mut failed),
                            label,
                        });
                    }
                }
                PanelKind::EntityList => {
                    rows.extend(self.list_rows(&eval, &scope, panel, &mut failed));
                }
                _ => {}
            }
        }
        (rows, errors)
    }

    /// The rows of an entity list panel: each list's entities by name, and
    /// what each says about itself.
    fn list_rows(
        &self,
        eval: &Eval,
        scope: &Scope,
        panel: &PanelDef,
        failed: &mut dyn FnMut(&str, String),
    ) -> Vec<SheetRow> {
        let game = self.game;
        let mut rows = Vec::new();
        for l in &panel.lists {
            let ids = match eval.source(&l.source, scope) {
                Ok(ids) => ids,
                Err(e) => {
                    failed(&l.label, crate::game::error_text(game, &e));
                    rows.push(SheetRow {
                        attribute: None,
                        label: l.label.clone(),
                        value: crate::sheet::NO_VALUE.into(),
                        short: None,
                        help: None,
                    });
                    continue;
                }
            };
            let names: Vec<String> = ids.iter().map(|id| eval.name_or_error(*id)).collect();
            let mut about = Vec::new();
            for id in &ids {
                match self.about_item(*id) {
                    Ok(Some(line)) => about.push(line),
                    Ok(None) => {}
                    Err(e) => failed(&l.label, e.to_string()),
                }
            }
            rows.push(SheetRow {
                attribute: None,
                label: l.label.clone(),
                value: if names.is_empty() {
                    "none".into()
                } else {
                    names.join(", ")
                },
                short: None,
                help: Some(if about.is_empty() {
                    "Nothing yet.".into()
                } else {
                    about.join(" ")
                }),
            });
        }
        rows
    }
}

pub(super) fn options_of<'g>(
    game: &'g GameDefinition,
    c: &ChooseStep,
) -> impl Iterator<Item = &'g charming_rpg_dsl::model::DefinitionDef> {
    let from = c.from.clone();
    game.definitions
        .iter()
        .filter(move |d| game.is_a(&d.entity_type, &from))
}

/// `2 points`, `1 point`, `3 coin`.
pub(super) fn amount(w: &Worked<'_>, b: &BudgetDef, n: Decimal) -> String {
    if let Some(show) = &b.show {
        let this = BTreeMap::from([("amount".to_string(), Value::Number(n))]);
        let scope = w.with_this(this);
        if let Ok(text) = w.eval().text(show, &scope) {
            return text;
        }
    }
    let one = Decimal::from_int(1).unwrap_or(Decimal::ZERO);
    format!("{n} {}", if n == one { &b.unit } else { &b.units })
}

fn review_step(reached: bool) -> StepView {
    StepView {
        id: "review".into(),
        label: "Review".into(),
        kind: StepViewKind::Review,
        short: Some("Check everything. Finishing adds this character to your library.".into()),
        help: None,
        reached,
        is_new: false,
        problems: Vec::new(),
        unfinished: Vec::new(),
        groups: Vec::new(),
        text: None,
        picture: None,
        offered: Vec::new(),
        max_length: None,
        required: None,
        multiline: false,
        values: None,
        format: None,
        min: None,
        max: None,
        chosen: None,
        taken_off: Vec::new(),
        taken_for: Vec::new(),
        roll: None,
        revisit: String::new(),
        scenario: Vec::new(),
        fixed: false,
        spends: Vec::new(),
        repeat: false,
        suggested: Vec::new(),
    }
}

/// Everything the page shows of a draft, but its options.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft view", skip_all)
)]
pub fn view(game: &GameDefinition, draft: &Draft) -> Result<DraftView> {
    let w = work(game, draft)?;
    let mut problems = w.problems(draft)?;
    // Where it starts, as its scenario says
    if let Some(text) = fit::level_problem(game, draft) {
        problems.push(Problem::new("review".to_string(), text, false).at_level());
    }
    let fit = w.fit(draft)?;
    // What a change breaks in the levels gained after, shown at review
    if !draft.levels.is_empty() {
        let (_, later) = levelled(game, draft, &w)?;
        problems.extend(
            later
                .into_iter()
                .map(|p| Problem::new("review".to_string(), p, false)),
        );
    }
    let furthest = w
        .live
        .iter()
        .rposition(|s| draft.reached.contains(&s.id))
        .unwrap_or(0);
    let reviewed = draft.reached.iter().any(|r| r == "review");
    let mut steps = Vec::new();
    for (i, step) in w.live.iter().enumerate() {
        let mut v = review_step(i <= furthest || reviewed);
        v.id = step.id.clone();
        v.label = step.label.clone();
        v.short = w.text(step.short.as_ref(), &w.scope())?;
        v.help = w.text(step.help.as_ref(), &w.scope())?;
        v.is_new = step.when.is_some() && !draft.reached.contains(&step.id);
        v.revisit = step.revisit.text().to_string();
        v.fixed = draft.fixed(step);
        v.spends = match &step.kind {
            StepKind::Assign(a) => a.cost.iter().map(|(id, _)| id.clone()).collect(),
            StepKind::Choose(c) => c.cost.iter().map(|(id, _)| id.clone()).collect(),
            _ => Vec::new(),
        };
        let own = problems.iter().filter(|p| p.step == step.id);
        v.problems = own.clone().map(|p| p.text.clone()).collect();
        v.unfinished = own
            .filter(|p| p.stops_next)
            .map(|p| p.text.clone())
            .collect();
        match &step.kind {
            StepKind::Text {
                max_length,
                required,
                multiline,
                ..
            } => {
                v.kind = StepViewKind::Text;
                v.text = Some(match draft.choices.get(&step.id) {
                    Some(Choice::Text(t)) => t.clone(),
                    _ => String::new(),
                });
                v.max_length = Some(*max_length);
                v.required = Some(*required);
                v.multiline = *multiline;
            }
            StepKind::Assign(a) => {
                v.kind = StepViewKind::Assign;
                if a.format == charming_rpg_dsl::model::ValueFormat::Signed {
                    v.format = Some("signed".into());
                }
                v.values = a
                    .values
                    .as_ref()
                    .map(|e| value_list(&w, e))
                    .transpose()?
                    .map(|l| l.iter().map(Decimal::to_string).collect());
                // What "Choose for me" gives: a number for each option the
                // object names, in the step's order. Anything else, or a
                // value which cannot be worked out, suggests nothing
                if let Some(e) = &a.suggest
                    && let Ok(Value::Object(by)) = w.eval().eval(e, &w.scope())
                {
                    v.suggested = a
                        .options
                        .iter()
                        .filter_map(|o| match by.get(&o.attribute) {
                            Some(Value::Number(n)) => Some((o.attribute.clone(), n.to_string())),
                            _ => None,
                        })
                        .collect();
                }
            }
            StepKind::Choose(c) => {
                v.kind = StepViewKind::Choose;
                v.scenario = c.rules.iter().map(|r| r.reason.clone()).collect();
                let (least, most) = w.counts(c)?;
                v.min = Some(least);
                v.max = Some(most);
                v.groups = w.groups(c)?;
                v.repeat = c.repeat;
                v.chosen = Some(w.picked(draft, &step.id).to_vec());
                // Named as the step's options are, by a stand-in of each
                let gone: Vec<&String> = w.taken_off.get(&step.id).into_iter().flatten().collect();
                let mut trial = w.world.clone();
                let made = work::add_definitions(
                    game,
                    &mut trial,
                    options_of(game, c).filter(|d| gone.contains(&&d.name)),
                )?;
                // And what is chosen in their place, if anything is
                let picked = w.picked(draft, &step.id);
                let instead = if gone.is_empty() {
                    Vec::new()
                } else {
                    work::add_definitions(
                        game,
                        &mut trial,
                        options_of(game, c).filter(|d| picked.contains(&d.name)),
                    )?
                };
                let eval = Eval::new(game, &trial);
                v.taken_off = made.iter().map(|id| eval.name_or_error(*id)).collect();
                v.taken_for = instead.iter().map(|id| eval.name_or_error(*id)).collect();
            }
            StepKind::Picture => {
                v.kind = StepViewKind::Picture;
                v.offered = w.picture_offers(step)?;
                // One of the game's own which the choices since no longer
                // offer is not shown as chosen: finishing leaves it out too
                v.picture = match draft.choices.get(&step.id) {
                    Some(Choice::Picture(id))
                        if !id.starts_with(ART_PREFIX) || v.offered.iter().any(|o| &o.id == id) =>
                    {
                        Some(id.clone())
                    }
                    _ => None,
                };
            }
            StepKind::Roll(r) => {
                v.kind = StepViewKind::Roll;
                let dice = w.dice(r)?;
                let result = draft.rolls.get(&step.id).cloned();
                let used = result.as_ref().map_or(0, |x| x.rerolls_used);
                v.roll = Some(RollView {
                    stale: !draft.fixed(step) && result.as_ref().is_some_and(|x| x.dice != dice),
                    due: result.is_none(),
                    dice,
                    unit: r.unit.clone(),
                    because: w.text(r.because.as_ref(), &w.scope())?,
                    result,
                    rerolls_left: r.rerolls.saturating_sub(used),
                    ordered: r.in_order,
                });
            }
        }
        steps.push(v);
    }
    let mut review = review_step(reviewed);
    // Made for a design, it goes there (see For a design in docs/page/making-a-character.md)
    if draft.design.is_some() {
        review.short =
            Some("Check everything. Finishing puts this character in the design.".into());
    }
    if let Some(e) = &draft.editing {
        review.short = Some(format!(
            "Check what changes. Nothing on {} changes until the edit is applied.",
            e.name
        ));
    }
    steps.push(review);
    let label_of = |id: &str| {
        steps
            .iter()
            .find(|s| s.id == id)
            .map_or_else(String::new, |s| s.label.clone())
    };
    let character = match w.live.iter().find_map(|s| match &s.kind {
        StepKind::Text { attribute, .. } if attribute == "name" => draft.choices.get(&s.id),
        _ => None,
    }) {
        Some(Choice::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
        // A level being gained has no name to choose: the character's own
        _ => w
            .world
            .entity(w.hero)
            .is_some_and(|e| e.name.is_some())
            .then(|| w.eval().name_or_error(w.hero)),
    };
    let (sheet, errors) = w.sheet();
    Ok(DraftView {
        revision: draft.revision,
        system: game.system.id.clone(),
        name: game.system.name.clone(),
        version: game.system.version.clone(),
        character,
        budgets: w.budgets()?,
        sheet,
        errors,
        can_finish: problems.is_empty(),
        problems: problems
            .iter()
            .map(|p| ProblemView {
                step: p.step.clone(),
                label: label_of(&p.step),
                text: p.text.clone(),
                level: p.level,
            })
            .collect(),
        against: fit.against,
        log: draft.log.clone(),
        form: game.process_sheet(w.process).map(|s| s.name.clone()),
        steps,
    })
}

impl Worked<'_> {
    /// The game system's own pictures a `picture` step offers as the draft
    /// is now: those of what its `of` names, each once, then the `art` files
    /// it names, with a name for each (see A character's portrait in
    /// docs/engine/characters.md).
    pub(super) fn picture_offers(&self, step: &StepDef) -> Result<Vec<PictureOffer>> {
        let Some(offers) = &step.pictures else {
            return Ok(Vec::new());
        };
        let mut out: Vec<PictureOffer> = Vec::new();
        let mut add = |image: &str, label: String| {
            if !out.iter().any(|o| o.image == image) {
                out.push(PictureOffer {
                    id: format!("{ART_PREFIX}{image}"),
                    image: image.to_string(),
                    label,
                });
            }
        };
        if let Some(e) = &offers.of {
            let eval = self.eval();
            let value = eval.eval(e, &self.scope()).map_err(|e| broken(e.message))?;
            let items = match value {
                Value::List(items) => items,
                single @ Value::Entity(_) => vec![single],
                _ => Vec::new(),
            };
            for item in items {
                let Value::Entity(id) = item else {
                    continue;
                };
                let image = self
                    .world
                    .entity(id)
                    .and_then(|e| e.definition.as_deref())
                    .and_then(|d| self.game.definition(d))
                    .and_then(|d| d.image.clone());
                if let Some(image) = image {
                    add(&image, eval.name_or_error(id));
                }
            }
        }
        for file in &offers.art {
            add(file, art_label(file));
        }
        Ok(out)
    }
}

/// What an `art` file is called, as its name is written: `class_rogue.webp`
/// is "Class rogue".
fn art_label(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let words = stem.replace(['_', '-'], " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub(super) fn value_list(w: &Worked<'_>, e: &Expr) -> Result<Vec<Decimal>> {
    match w
        .eval()
        .eval(e, &w.scope())
        .map_err(|e| broken(e.message))?
    {
        Value::List(items) => Ok(items
            .iter()
            .filter_map(|v| match v {
                Value::Number(n) => Some(*n),
                _ => None,
            })
            .collect()),
        other => Err(broken(format!(
            "`values` must be a list, not {}",
            other.type_name()
        ))),
    }
}
