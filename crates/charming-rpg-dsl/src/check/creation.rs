//! Checking a game system's `choice_process` block (see Creation in docs/engine/characters.md).

use std::collections::{BTreeMap, BTreeSet};

use super::shapes::{Kind, Scope, Shape, scope_with_self};
use super::{Checker, holder_names};
use crate::diag::{Diagnostic, Span, unknown_help};
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AssignStep, AttrType, BudgetDef, ChoiceProcessDef, ChooseStep, EditPolicy, GameDefinition,
    MAX_MULTILINE, PanelKind, RequireDef, Revisit, RollStep, StepDef, StepKind,
};

impl Checker<'_> {
    pub(super) fn check_choice_process(&mut self) {
        let game = self.game;
        for t in &game.entity_types {
            let scope = scope_with_self(Shape::Entity(t.name.clone()));
            let attributes = t.attributes.iter().map(|a| (&a.short, &a.help));
            for (short, help) in attributes.chain(t.derived.iter().map(|d| (&d.short, &d.help))) {
                for e in short.iter().chain(help.iter()) {
                    self.expr(e, &scope);
                }
            }
            // What is said of a cost it cannot pay: text, read on the one who pays
            for e in t.attributes.iter().filter_map(|a| a.unpaid.as_ref()) {
                let shape = self.expr(e, &scope);
                self.text(e, &shape, "`unpaid`");
            }
        }
        if let Some(process) = &game.choice_process {
            self.check_process(process);
        }
        if let Some(process) = &game.advancement {
            self.check_process(process);
        }
    }

    /// Creation's process, or an advancement's: the same steps, but an
    /// advancement starts with an `advance` step, and later steps read
    /// `this.class`, the class it chose, or has none, and levels the
    /// character itself (see Advancement in docs/engine/characters.md).
    fn check_process(&mut self, process: &ChoiceProcessDef) {
        let game = self.game;
        self.check_sheet(process);
        let mut scope = scope_with_self(Shape::Entity(process.creates.clone()));
        let mut budgets = BTreeSet::new();
        for b in &process.budgets {
            if !budgets.insert(b.id.as_str()) {
                self.error(b.span, format!("two budgets are called `{}`", b.id));
            }
            self.check_budget(b, &scope);
        }
        let mut steps = BTreeSet::new();
        let mut pictures: Vec<&str> = Vec::new();
        let mut names = false;
        let mut spent = BTreeSet::new();
        let advance_first = process
            .steps
            .first()
            .is_some_and(|s| matches!(&s.kind, StepKind::Choose(c) if c.advances()));
        if let Some(e) = &process.available {
            self.condition(e, &scope, "an advancement's `available`");
        }
        if let Some(level) = &process.level {
            self.check_target(process, process.span, level, &AttrType::Number);
        }
        // An advancement with no `advance` step levels the character itself
        if process.advances && !advance_first && !process.classless() {
            self.error(
                process.span,
                format!("advancement `{}` has an `advance` step, which chooses the class gaining the level, so it must be its first step", process.name),
            );
        }
        for (i, s) in process.steps.iter().enumerate() {
            if !steps.insert(s.id.as_str()) {
                self.error(s.span, format!("two steps are called `{}`", s.id));
            }
            if let StepKind::Choose(c) = &s.kind
                && c.advances()
                && (!process.advances || i > 0)
            {
                self.error(
                    s.span,
                    format!("step `{}` is an `advance` step, which only the first step of an advancement can be", s.id),
                );
            }
            for e in s.short.iter().chain(s.help.iter()).chain(s.when.iter()) {
                self.expr(e, &scope);
            }
            match &s.kind {
                StepKind::Text {
                    attribute,
                    required,
                    multiline,
                    max_length,
                } => {
                    names |= attribute == "name" && *required;
                    if attribute != "name" {
                        self.check_target(process, s.span, attribute, &AttrType::String);
                    }
                    if *multiline && attribute == "name" {
                        self.diags.push(
                            Diagnostic::new(s.span, format!("step `{}` writes a name in several lines, but a name is one line", s.id))
                                .with_help("leave out `multiline`, or write a string attribute"),
                        );
                    }
                    if *multiline && *max_length > MAX_MULTILINE {
                        self.diags.push(
                            Diagnostic::new(s.span, format!("step `{}` takes up to {max_length} characters, but a world keeps at most {MAX_MULTILINE} that a player writes", s.id))
                                .with_help(format!("make `max_length` {MAX_MULTILINE} or less")),
                        );
                    }
                }
                StepKind::Assign(a) => {
                    self.check_assign_step(process, s, a, &scope, &budgets, &mut spent)
                }
                StepKind::Choose(c) => {
                    self.check_choose_step(process, s, c, &mut scope, &budgets, &mut spent)
                }
                StepKind::Roll(r) => self.check_roll_step(process, s, r, &scope),
                StepKind::Picture => {
                    if process.advances {
                        self.diags.push(
                            Diagnostic::new(s.span, format!("step `{}` asks for a picture, but a level gained has no portrait to choose", s.id))
                                .with_help("put the `picture` step in the process which creates the character"),
                        );
                    }
                    if let Some(first) = pictures.first() {
                        self.diags.push(
                            Diagnostic::new(s.span, format!("step `{}` asks for a picture, as `{first}` does, and a character has one portrait", s.id))
                                .with_help("keep one `picture` step"),
                        );
                    }
                    pictures.push(s.id.as_str());
                    if let Some(e) = s.pictures.as_ref().and_then(|p| p.of.as_ref()) {
                        self.expr(e, &scope);
                    }
                }
            }
        }
        if !names && !process.advances {
            self.diags.push(
                Diagnostic::new(process.span, "no step gives the character a name")
                    .with_help("add a required `text` step with `attribute = self.name`, as a library needs a name"),
            );
        }
        for b in &process.budgets {
            if !spent.contains(b.id.as_str()) {
                self.error(b.span, format!("nothing spends budget `{}`", b.id));
            }
        }
        let left = process
            .budgets
            .iter()
            .map(|b| (b.id.clone(), Shape::Value(Kind::Number)));
        let finishing = this(&[("left", Shape::Fields(left.collect()))], &scope);
        for (name, value) in &process.finish {
            match game.attribute(&process.creates, name) {
                Some(_) => {
                    self.expr(value, &finishing);
                }
                None => self.diags.push(
                    Diagnostic::new(
                        value.span,
                        format!("`{}` has no attribute `{name}`", process.creates),
                    )
                    .with_help(unknown_help(
                        name,
                        game.attributes_of(&process.creates)
                            .iter()
                            .map(|a| a.name.as_str()),
                        &format!("attributes of a {}", process.creates),
                    )),
                ),
            }
        }
        self.check_on_edit(process);
    }

    fn check_budget(&mut self, b: &BudgetDef, scope: &Scope) {
        if b.short.is_none() {
            self.needs_short(b.span, &format!("budget `{}`", b.id));
        }
        self.expr(&b.total, scope);
        for e in b.short.iter().chain(b.help.iter()).chain(b.when.iter()) {
            self.expr(e, scope);
        }
        if let Some(e) = &b.show {
            self.expr(e, &this(&[("amount", Shape::Value(Kind::Number))], scope));
        }
    }

    /// Checks an `assign` step: what it costs and suggests, and the
    /// attributes its options set.
    fn check_assign_step<'p>(
        &mut self,
        process: &'p ChoiceProcessDef,
        s: &'p StepDef,
        a: &'p AssignStep,
        scope: &Scope,
        budgets: &BTreeSet<&str>,
        spent: &mut BTreeSet<&'p str>,
    ) {
        let game = self.game;
        let value = this(&[("value", Shape::Value(Kind::Number))], scope);
        for e in [&a.min, &a.max, &a.step_by] {
            self.expr(e, scope);
        }
        if let Some(v) = &a.values {
            self.expr(v, scope);
        }
        if let Some(v) = &a.suggest {
            self.expr(v, scope);
        }
        self.check_costs(&a.cost, &value, budgets, spent);
        if a.options.is_empty() {
            self.error(a.span, format!("step `{}` has no options", s.id));
        }
        for o in &a.options {
            self.check_target(process, o.span, &o.attribute, &AttrType::Number);
            self.check_requires(&o.requires, scope);
            if let Some(w) = &o.when {
                self.condition(w, scope, "an option's `when`");
            }
            for e in o.label.iter().chain(&o.short) {
                self.expr(e, scope);
            }
            let attribute = game.attribute(&process.creates, &o.attribute);
            if o.short.is_none() && attribute.is_some_and(|d| d.short.is_none()) {
                self.needs_short(o.span, &format!("attribute `{}`", o.attribute));
            }
        }
    }

    fn check_roll_step(
        &mut self,
        process: &ChoiceProcessDef,
        s: &StepDef,
        r: &RollStep,
        scope: &Scope,
    ) {
        self.expr(&r.dice, scope);
        self.notation(&r.dice);
        if let Some(e) = &r.because {
            self.expr(e, scope);
        }
        let ty = match r.times {
            Some(_) => AttrType::List(Box::new(AttrType::Number)),
            None => AttrType::Number,
        };
        let Some(on) = &r.on else {
            for name in std::iter::once(&r.attribute).chain(&r.also) {
                self.check_target(process, r.span, name, &ty);
            }
            return;
        };
        // A companion's value (see Companions in docs/dsl/choice-processes.md)
        let before = process.steps.iter().take_while(|p| p.id != s.id);
        let made = before.filter(|p| p.id == *on).find_map(|p| match &p.kind {
            StepKind::Choose(c) if c.makes_companions() => Some(c),
            _ => None,
        });
        let Some(c) = made else {
            self.error(
                r.span,
                format!(
                    "step `{}` rolls `on` `{on}`, which is no `companion` step before it",
                    s.id
                ),
            );
            return;
        };
        if r.times.is_some() {
            self.error(
                r.span,
                format!(
                    "step `{}` is `on` a companion, so it rolls once: it has no `times`",
                    s.id
                ),
            );
        }
        // One companion to roll for, so which one is plain
        let one = matches!(&c.max.kind, ExprKind::Number(n) if *n <= crate::decimal::Decimal::from_int(1).unwrap_or_default())
            && !c.repeat
            && !c.all;
        if !one {
            self.error(
                r.span,
                format!(
                    "step `{}` rolls for the companion of `{on}`, which may make more than one: give `{on}` a `max` of 1, without `repeat` or `all`",
                    s.id
                ),
            );
        }
        let companion = self.game.entity_type(&c.from);
        for name in std::iter::once(&r.attribute).chain(&r.also) {
            let found = companion.and_then(|_| self.game.attribute(&c.from, name));
            match found {
                Some(a) if a.ty == ty => {}
                Some(a) => self.error(
                    r.span,
                    format!(
                        "`{name}` of a {} is {}, so this step cannot set it",
                        c.from,
                        a.ty.describe()
                    ),
                ),
                None => self.error(r.span, format!("`{}` has no attribute `{name}`", c.from)),
            }
        }
    }

    /// A step which makes companions chooses from a type whose entities go
    /// with their commander, and is given the attribute which names it (see
    /// Companions in docs/dsl/choice-processes.md).
    fn check_companion_step(&mut self, process: &ChoiceProcessDef, step: &StepDef, c: &ChooseStep) {
        let game = self.game;
        if !game.is_companion(&c.from) {
            self.diags.push(
                Diagnostic::new(
                    c.span,
                    format!(
                        "step `{}` makes companions, but `{}` is not a `companion` type",
                        step.id, c.from
                    ),
                )
                .with_help(format!(
                    "give entity type `{}` `companion = true`, with a `commanded_by` such as `self.OWNER`",
                    c.from
                )),
            );
            return;
        }
        let Some(attribute) = game.companion_attribute(&c.from) else {
            self.diags.push(
                Diagnostic::new(
                    c.span,
                    format!(
                        "step `{}` makes companions of `{}`, whose `commanded_by` is not an attribute of its own",
                        step.id, c.from
                    ),
                )
                .with_help("write `commanded_by = self.OWNER`, so the engine can name the character in it"),
            );
            return;
        };
        match game.attribute(&c.from, attribute) {
            Some(a) if matches!(&a.ty, AttrType::Entity(of) if game.is_a(&process.creates, of)) => {}
            _ => self.error(
                c.span,
                format!(
                    "`{attribute}` of a {} must be an attribute of type `{}`, as it names the character the step's companions go with",
                    c.from, process.creates
                ),
            ),
        }
    }

    /// Checks a `choose` or `advance` step: what it costs, requires and offers, and how it learns, readies or holds what is chosen. An `advance` step makes the class it chose `this.class` for the steps after it.
    fn check_choose_step<'p>(
        &mut self,
        process: &'p ChoiceProcessDef,
        s: &'p StepDef,
        c: &'p ChooseStep,
        scope: &mut Scope,
        budgets: &BTreeSet<&str>,
        spent: &mut BTreeSet<&'p str>,
    ) {
        let game = self.game;
        let option = this(&[("option", Shape::Entity(c.from.clone()))], scope);
        if c.advances() {
            // Later steps, and `finish`, read the class it chose
            *scope = this(&[("class", Shape::Entity(c.from.clone()))], scope);
        }
        if c.forgets() {
            // Later steps, and `finish`, read how many it took away, by step
            let mut forgot = match scope.get("this") {
                Some(Shape::Fields(had)) => match had.get("forgot") {
                    Some(Shape::Fields(forgot)) => forgot.clone(),
                    _ => BTreeMap::new(),
                },
                _ => BTreeMap::new(),
            };
            forgot.insert(s.id.clone(), Shape::Value(Kind::Number));
            let mut now = scope.clone();
            if let Some(Shape::Fields(had)) = now.get_mut("this") {
                had.remove("forgot");
            }
            *scope = this(&[("forgot", Shape::Fields(forgot))], &now);
        }
        self.check_costs(&c.cost, &option, budgets, spent);
        self.check_requires(&c.requires, &option);
        // A scenario's preferences read what a `where` does (a requirement is
        // in `requires` too, and checked there)
        for rule in c.rules.iter().filter(|r| !r.required) {
            self.expr(&rule.condition, &option);
        }
        if let Some(g) = &c.group {
            self.expr(g, &option);
        }
        if let Some(w) = &c.offered {
            self.expr(w, &option);
        }
        if let Some(d) = &c.default {
            self.expr(d, &option);
        }
        if let Some(n) = &c.count {
            self.expr(n, &option);
        }
        for e in [&c.min, &c.max] {
            self.expr(e, scope);
        }
        if let (ExprKind::Number(min), ExprKind::Number(max)) = (&c.min.kind, &c.max.kind)
            && min > max
        {
            self.error(c.span, format!("step `{}` has `min` above `max`", s.id));
        }
        if c.makes_companions() {
            self.check_companion_step(process, s, c);
        } else if c.readies_learnt() {
            self.check_readier(process, s, c);
        } else if c.learns() {
            self.check_learner(process, s, c, scope);
        } else if c.forgets() {
            self.check_forgetter(process, s, c, scope);
        } else {
            self.check_holder(process, c.span, &c.to, &c.from);
            if c.source.is_some() {
                self.error(
                    c.span,
                    format!(
                        "step `{}` has `source`, which only a step which learns has: one choosing from an Ability Kind, with no `to`",
                        s.id
                    ),
                );
            }
        }
        let options = game
            .definitions
            .iter()
            .filter(|d| game.is_a(&d.entity_type, &c.from));
        let options: Vec<_> = options.collect();
        if options.is_empty() {
            self.error(
                c.span,
                format!(
                    "no definition is a `{}`, so step `{}` has no options",
                    c.from, s.id
                ),
            );
        }
        for d in options {
            if d.description.is_none() {
                self.needs_short(
                    d.span,
                    &format!("definition `{}`, in its `description`,", d.name),
                );
            }
        }
    }

    /// Each line of `on_edit` names a stored attribute of the type made, and
    /// `add` only a number (see Editing a character in play in docs/engine/characters.md).
    fn check_on_edit(&mut self, process: &ChoiceProcessDef) {
        let game = self.game;
        let mut seen = BTreeSet::new();
        for o in &process.on_edit {
            let name = &o.attribute;
            if !seen.insert(name.as_str()) {
                self.error(o.span, format!("`on_edit` names `{name}` twice"));
            }
            if game.derived(&process.creates, name).is_some() {
                self.diags.push(
                    Diagnostic::new(
                        o.span,
                        format!("`{name}` is derived, so an edit does not change it"),
                    )
                    .with_help("a derived value is worked out again from what the edit changes; take this line out"),
                );
                continue;
            }
            match game.attribute(&process.creates, name) {
                None => self.diags.push(
                    Diagnostic::new(
                        o.span,
                        format!("`{}` has no attribute `{name}`", process.creates),
                    )
                    .with_help(unknown_help(
                        name,
                        game.attributes_of(&process.creates)
                            .iter()
                            .map(|a| a.name.as_str()),
                        &format!("attributes of a {}", process.creates),
                    )),
                ),
                Some(a)
                    if matches!(o.policy, EditPolicy::Add | EditPolicy::Raise)
                        && a.ty != AttrType::Number =>
                {
                    let what = if o.policy == EditPolicy::Add {
                        "add to it"
                    } else {
                        "raise it"
                    };
                    self.diags.push(
                        Diagnostic::new(
                            o.span,
                            format!("`{name}` is {}, so an edit cannot {what}", a.ty.describe()),
                        )
                        .with_help("use \"replace\" or \"keep\""),
                    );
                }
                Some(_) => {}
            }
        }
    }

    /// A draft is in no place and takes no action, so its sheet cannot use
    /// panels which need them.
    fn check_sheet(&mut self, process: &ChoiceProcessDef) {
        let game = self.game;
        if let Some(sheet) = game.process_sheet(process) {
            if !game.is_a(&process.creates, &sheet.subject_type) {
                self.error(
                    process.span,
                    format!(
                        "sheet `{}` shows {} entities, and this process makes a {}",
                        sheet.name, sheet.subject_type, process.creates
                    ),
                );
            }
            for step in &process.steps {
                let Some(group) = &step.group else {
                    continue;
                };
                let known = sheet
                    .pages
                    .iter()
                    .flat_map(|p| &p.columns)
                    .flat_map(|c| &c.groups)
                    .any(|g| g.name == *group);
                if !known {
                    self.error(
                        step.span,
                        format!("sheet `{}` has no group `{group}`", sheet.name),
                    );
                }
            }
            for page in &process.sheet_pages {
                if !sheet.pages.iter().any(|p| p.name == *page) {
                    self.error(
                        process.span,
                        format!("sheet `{}` has no page `{page}`", sheet.name),
                    );
                }
            }
            return;
        }
        if let Some(step) = process.steps.iter().find(|s| s.group.is_some()) {
            self.error(
                step.span,
                "`group` names a group of a `sheet`, and this process shows a view",
            );
        }
        if !process.sheet_pages.is_empty() {
            self.error(
                process.span,
                "`sheet_pages` names pages of a `sheet`, and this process shows a view",
            );
        }
        let Some(view) = game.view(&process.sheet) else {
            return;
        };
        for c in view.panels.iter().filter_map(|c| game.panel(c)) {
            if !matches!(c.kind, PanelKind::Attributes | PanelKind::EntityList) {
                self.diags.push(
                    Diagnostic::new(
                        process.span,
                        format!(
                            "the sheet shows panel `{}`, which a character being made cannot have",
                            c.name
                        ),
                    )
                    .with_help("a sheet can use `attributes` and `entity_list` panels"),
                );
            }
        }
    }

    fn needs_short(&mut self, span: Option<Span>, what: &str) {
        self.diags.push(
            Diagnostic::new(
                span,
                format!("{what} needs `short` help, as a player must choose it"),
            )
            .with_help("one line, always shown, e.g. `short = \"Keeps you standing.\"`"),
        );
    }

    fn check_target(
        &mut self,
        process: &ChoiceProcessDef,
        span: Option<Span>,
        name: &str,
        ty: &AttrType,
    ) {
        match self.game.attribute(&process.creates, name) {
            Some(a)
                if a.ty == *ty
                    || (*ty == AttrType::String && matches!(a.ty, AttrType::Enum(_))) => {}
            Some(a) => self.error(
                span,
                format!(
                    "`{name}` is {}, so this step cannot set it",
                    a.ty.describe()
                ),
            ),
            None => self.diags.push(
                Diagnostic::new(
                    span,
                    format!("`{}` has no attribute `{name}`", process.creates),
                )
                .with_help(unknown_help(
                    name,
                    self.game
                        .attributes_of(&process.creates)
                        .iter()
                        .map(|a| a.name.as_str()),
                    &format!("attributes of a {}", process.creates),
                )),
            ),
        }
    }

    /// What is chosen must fit the slot or container it goes in.
    /// A step with no `to` learns: it chooses from an Ability Kind which
    /// the character made can have (see Abilities chosen as a character is made in docs/engine/characters.md).
    fn check_learner(
        &mut self,
        process: &ChoiceProcessDef,
        step: &StepDef,
        c: &ChooseStep,
        scope: &Scope,
    ) {
        let game = self.game;
        match game.ability_of(&c.from) {
            None => self.error(
                c.span,
                format!(
                    "step `{}` needs `to`, the slot or container what is chosen goes in. Only a step choosing from an Ability Kind leaves it out, and learns what is chosen; `{}` is not one",
                    step.id, c.from
                ),
            ),
            Some(a) if !game.is_a(&process.creates, &a.holder) => self.error(
                c.span,
                format!(
                    "step `{}` learns {} abilities, which only a {} can have, and this makes a {}",
                    step.id, c.from, a.holder, process.creates
                ),
            ),
            Some(_) => {}
        }
        if let Some(source) = &c.source {
            self.expr(source, scope);
        }
    }

    /// A `forget` step takes away abilities of a kind which the character
    /// made can have: what it has learnt, from `source` if it says.
    fn check_forgetter(
        &mut self,
        process: &ChoiceProcessDef,
        step: &StepDef,
        c: &ChooseStep,
        scope: &Scope,
    ) {
        let game = self.game;
        match game.ability_of(&c.from) {
            None => self.error(
                c.span,
                format!(
                    "step `{}` is a `forget` step, which takes away what the character has learnt, so `from` must be an Ability Kind; `{}` is not one",
                    step.id, c.from
                ),
            ),
            Some(a) if !game.is_a(&process.creates, &a.holder) => self.error(
                c.span,
                format!(
                    "step `{}` forgets {} abilities, which only a {} can have, and this makes a {}",
                    step.id, c.from, a.holder, process.creates
                ),
            ),
            Some(_) => {}
        }
        if !process.advances {
            self.error(
                c.span,
                format!(
                    "step `{}` is a `forget` step, which only an advancement can have: a character being made has learnt nothing to take away yet",
                    step.id
                ),
            );
        }
        if let Some(source) = &c.source {
            self.expr(source, scope);
        }
    }

    /// A step with `ready` readies abilities of a kind which has `ready`,
    /// which the character made can have (see Abilities chosen as a character is made in docs/engine/characters.md).
    fn check_readier(&mut self, process: &ChoiceProcessDef, step: &StepDef, c: &ChooseStep) {
        let game = self.game;
        match game.ability_of(&c.from) {
            Some(a) if a.ready.is_some() && game.is_a(&process.creates, &a.holder) => {}
            Some(a) if a.ready.is_some() => self.error(
                c.span,
                format!(
                    "step `{}` readies {} abilities, which only a {} can have, and this makes a {}",
                    step.id, c.from, a.holder, process.creates
                ),
            ),
            _ => self.error(
                c.span,
                format!(
                    "step `{}` has `ready`, but `{}` is not an Ability Kind with `ready`, so nothing of it is readied",
                    step.id, c.from
                ),
            ),
        }
    }

    fn check_holder(
        &mut self,
        process: &ChoiceProcessDef,
        span: Option<Span>,
        to: &str,
        from: &str,
    ) {
        let game = self.game;
        let chain = game.type_chain(&process.creates);
        let holder = chain
            .iter()
            .flat_map(|t| t.slots.iter().chain(t.containers.iter()))
            .find(|h| h.name == to);
        match holder {
            Some(h) if game.is_a(from, &h.holds) => {}
            Some(h) => self.error(
                span,
                format!("`{to}` holds {} entities, not {from}", h.holds),
            ),
            None => self.diags.push(
                Diagnostic::new(
                    span,
                    format!("`{}` has no slot or container `{to}`", process.creates),
                )
                .with_help(unknown_help(
                    to,
                    holder_names(game, &process.creates),
                    &format!("slots and containers of a {}", process.creates),
                )),
            ),
        }
    }

    fn check_requires(&mut self, requires: &[RequireDef], scope: &Scope) {
        for r in requires {
            self.expr(&r.condition, scope);
            self.expr(&r.reason, scope);
        }
    }

    fn check_costs<'p>(
        &mut self,
        costs: &'p [(String, Expr)],
        scope: &Scope,
        budgets: &BTreeSet<&str>,
        spent: &mut BTreeSet<&'p str>,
    ) {
        for (budget, cost) in costs {
            if !budgets.contains(budget.as_str()) {
                self.error(cost.span, format!("there is no budget `{budget}`"));
            }
            spent.insert(budget);
            self.expr(cost, scope);
        }
    }
}

/// The scope with `this`, holding these fields, beside any `this` holds
/// already, e.g. an advancement's `this.class`.
fn this(fields: &[(&str, Shape)], scope: &Scope) -> Scope {
    let mut fields: BTreeMap<String, Shape> = fields
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    if let Some(Shape::Fields(had)) = scope.get("this") {
        for (k, v) in had {
            fields.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    let mut out = scope.clone();
    out.insert("this".into(), Shape::Fields(fields));
    out
}

/// A process which can never be edited, or a name which can never change, is
/// allowed, but likely not meant (see Editing a character in
/// DSL.md).
pub(super) fn fixed_steps(game: &GameDefinition) -> Vec<Diagnostic> {
    let Some(process) = &game.choice_process else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if !process.steps.is_empty() && process.steps.iter().all(|s| s.revisit == Revisit::Never) {
        out.push(
            Diagnostic::new(
                process.span,
                format!("every step of `{}` is `revisit = \"never\"`, so a character it makes can never be edited", process.name),
            )
            .with_help("let some step be revisited, with `revisit = \"gm\"` where the GM should approve"),
        );
    }
    for s in &process.steps {
        if s.revisit == Revisit::Never
            && matches!(&s.kind, StepKind::Text { attribute, .. } if attribute == "name")
        {
            out.push(
                Diagnostic::new(
                    s.span,
                    format!("step `{}` names the character, and is `revisit = \"never\"`, so a name can never be mended", s.id),
                )
                .with_help("leave `revisit` out, or use \"gm\""),
            );
        }
    }
    out
}
