//! Sheets: each component held to its form, and to the sheet's theme (see
//! Sheets in docs/dsl/sheets.md).

use std::collections::BTreeSet;

use super::Checker;
use super::exprs::{row_shape, table_name};
use super::shapes::{Kind, Scope, Shape};
use crate::diag::{Diagnostic, Span};
use crate::expr::{BinaryOp, Expr, ExprKind};
use crate::model::{
    ButtonDoes, Component, ComponentKind, EmbedDef, FigureDef, FormKind, PlaceName, SheetButton,
    SheetDef, SheetForm, SheetGroup, SheetList, SheetPart, ThemeDef,
};

/// The most columns a list in a `card` form has, so it stays small.
pub const MAX_CARD_LIST_COLUMNS: usize = 3;

impl Checker<'_> {
    pub(super) fn check_sheets(&mut self) {
        let game = self.game;
        for sheet in &game.sheets {
            self.check_sheet_def(sheet);
        }
        self.check_one_sheet_a_type();
        self.check_details();
        for v in &game.views {
            let Some(name) = &v.sheet else {
                continue;
            };
            let Some(sheet) = game.sheet(name) else {
                continue;
            };
            if let Some(t) = &v.subject_type
                && !game.is_a(t, &sheet.subject_type)
            {
                self.error(
                    v.span,
                    format!(
                        "view `{}` shows {t} entities, and sheet `{name}` shows {} entities",
                        v.name, sheet.subject_type
                    ),
                );
            }
        }
    }

    /// What every expression of a sheet can read: the entity shown, who is
    /// looking, and whether it is being made.
    fn sheet_scope(&self, sheet: &SheetDef) -> Scope {
        let mut scope = Scope::new();
        scope.insert("subject".into(), Shape::Entity(sheet.subject_type.clone()));
        scope.insert("viewer".into(), Shape::Unknown);
        scope.insert("drafting".into(), Shape::Value(Kind::Bool));
        scope.insert("draft".into(), Shape::Unknown);
        // Null in a page, which no place draws.
        scope.insert("place".into(), place_shape());
        scope
    }

    fn check_sheet_def(&mut self, sheet: &SheetDef) {
        let mark = self.diags.len();
        let scope = self.sheet_scope(sheet);
        let theme = sheet.theme.as_deref().and_then(|t| self.game.theme(t));
        if let Some(e) = &sheet.summary {
            self.expr(e, &scope);
        }
        let mut pages = BTreeSet::new();
        for page in &sheet.pages {
            if !pages.insert(page.name.as_str()) {
                self.error(
                    page.span,
                    format!(
                        "sheet `{}` has two pages called `{}`",
                        sheet.name, page.name
                    ),
                );
            }
            if let Some(kind) = FormKind::named(&page.name) {
                self.diags.push(
                    Diagnostic::new(page.span, format!("a page cannot be called `{}`, as its values' paths would be the form's", kind.noun()))
                        .with_help("a sheet's `line`, `card` and `badge` are its forms; give the page another name"),
                );
            }
            for e in page.when.iter().chain(&page.visible) {
                self.condition(e, &scope, "a page's `when` and `visible`");
            }
            let mut groups = BTreeSet::new();
            for group in page.columns.iter().flat_map(|c| &c.groups) {
                if !groups.insert(group.name.as_str()) {
                    self.error(
                        group.span,
                        format!(
                            "page `{}` has two groups called `{}`",
                            page.name, group.name
                        ),
                    );
                }
                self.check_group(sheet, theme, group, &scope);
            }
        }
        let scope = self.form_scope(sheet);
        for form in &sheet.forms {
            self.check_form(sheet, theme, form, &scope);
        }
        // A form's parts are a group's too where it shows that form, so what
        // is wrong with one is said once
        let mut said: Vec<Diagnostic> = Vec::new();
        for d in self.diags.split_off(mark) {
            if !said.contains(&d) {
                said.push(d);
            }
        }
        self.diags.extend(said);
    }

    /// What a form can read: the entity drawn, and who is looking. A form
    /// is drawn in play, never of a draft.
    fn form_scope(&self, sheet: &SheetDef) -> Scope {
        let mut scope = Scope::new();
        scope.insert("subject".into(), Shape::Entity(sheet.subject_type.clone()));
        scope.insert("viewer".into(), Shape::Unknown);
        scope.insert("place".into(), place_shape());
        scope
    }

    /// `place.name` is compared with a place there is, e.g. `place.name ==
    /// "turns"`: a name misspelt would never be true.
    pub(super) fn check_place_name(&mut self, a: &Expr, b: &Expr, scope: &Scope) {
        if !matches!(scope.get("place"), Some(Shape::Fields(_))) {
            return;
        }
        let is_name = |e: &Expr| {
            matches!(&e.kind, ExprKind::GetAttr(owner, attr)
                if attr == "name" && matches!(&owner.kind, ExprKind::Var(v) if v == "place"))
        };
        let text = match (&a.kind, &b.kind) {
            (ExprKind::String(s), _) if is_name(b) => Some((s, a.span)),
            (_, ExprKind::String(s)) if is_name(a) => Some((s, b.span)),
            _ => None,
        };
        if let Some((name, span)) = text
            && PlaceName::named(name).is_none()
        {
            let names: Vec<String> = PlaceName::ALL
                .iter()
                .map(|p| format!("\"{}\"", p.noun()))
                .collect();
            self.diags.push(
                Diagnostic::new(span, format!("there is no place `{name}`"))
                    .with_help(format!("the places are {}", names.join(", "))),
            );
        }
    }

    /// `previous_ending()` compared with an ending's key which the
    /// scenario's `follows` does not list, where it says (see Endings in
    /// DSL.md): an ending renamed in the scenario it follows is caught here.
    pub(super) fn check_previous_ending(&mut self, a: &Expr, b: &Expr) {
        let Some(follows) = &self.game.scenario.follows else {
            return;
        };
        let is_previous = |e: &Expr| matches!(&e.kind, ExprKind::Call(f, args) if f == "previous_ending" && args.is_empty());
        let text = match (&a.kind, &b.kind) {
            (ExprKind::String(s), _) if is_previous(b) => Some((s, a.span)),
            (_, ExprKind::String(s)) if is_previous(a) => Some((s, b.span)),
            _ => None,
        };
        if let Some((key, span)) = text
            && !follows.endings.contains(key)
        {
            let keys: Vec<String> = follows.endings.iter().map(|k| format!("\"{k}\"")).collect();
            let of = &follows.scenario;
            let help = match keys.len() {
                0 => format!("`follows` lists no endings of {of}; add those this scenario follows"),
                _ => format!(
                    "it follows {} of {of}; if {of} has \"{key}\", add it to `follows`",
                    keys.join(", ")
                ),
            };
            self.diags.push(
                Diagnostic::new(
                    span,
                    format!("\"{key}\" is not an ending this scenario follows"),
                )
                .with_help(help),
            );
        }
    }

    /// A form holds what its size can draw (see Forms in docs/dsl/sheets.md).
    fn check_form(
        &mut self,
        sheet: &SheetDef,
        theme: Option<&ThemeDef>,
        form: &SheetForm,
        scope: &Scope,
    ) {
        self.check_parts(sheet, theme, &form.parts, scope, form.span);
        self.check_form_parts(form.kind, &form.parts, form.span);
        if form.kind == FormKind::Badge {
            for noun in ["track", "chips"] {
                let count = form
                    .parts
                    .iter()
                    .filter(|p| matches!(p, SheetPart::Component(c) if c.kind.noun() == noun))
                    .count();
                if count > 1 {
                    self.diags.push(
                        Diagnostic::new(form.span, format!("the `badge` of sheet `{}` has {count} `{noun}`s", sheet.name))
                            .with_help("a badge is one bar and up to three marks: one `track` and one `chips` at most"),
                    );
                }
            }
        }
    }

    fn check_form_parts(&mut self, kind: FormKind, parts: &[SheetPart], span: Option<Span>) {
        let holds: &[&str] = match kind {
            FormKind::Line => &["stat", "row", "track", "chips", "text", "actions"],
            FormKind::Card => &[
                "stat", "row", "track", "chips", "text", "actions", "card", "list", "sheet",
            ],
            FormKind::Badge => &["track", "chips"],
        };
        let noun = kind.noun();
        for part in parts {
            match part {
                SheetPart::Repeat { parts, span, .. } => {
                    if kind == FormKind::Badge {
                        self.diags.push(
                            Diagnostic::new(*span, "a `badge` cannot hold a `repeat`").with_help(
                                "a badge is one bar and up to three marks: a `track` and a `chips`",
                            ),
                        );
                    } else {
                        self.check_form_parts(kind, parts, *span);
                    }
                }
                SheetPart::Component(c) => {
                    let what = c.kind.noun();
                    if !holds.contains(&what) {
                        self.diags.push(
                            Diagnostic::new(
                                c.span.or(span),
                                format!("a `{noun}` cannot hold a `{what}`"),
                            )
                            .with_help(format!("a `{noun}` holds {}", holds.join(", "))),
                        );
                        continue;
                    }
                    match &c.kind {
                        ComponentKind::Card { parts } => {
                            self.check_form_parts(kind, parts, c.span.or(span));
                        }
                        ComponentKind::List(list) if list.columns.len() > MAX_CARD_LIST_COLUMNS => {
                            self.diags.push(
                                Diagnostic::new(c.span.or(span), format!("a list in a `card` has at most {MAX_CARD_LIST_COLUMNS} columns, and this has {}", list.columns.len()))
                                    .with_help("a card is small; show the rest on a page of the sheet"),
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// The sheet an entity is drawn by is the nearest on its type's chain,
    /// so a type has at most one.
    fn check_one_sheet_a_type(&mut self) {
        let game = self.game;
        for (i, sheet) in game.sheets.iter().enumerate() {
            if let Some(first) = game.sheets[..i]
                .iter()
                .find(|s| s.subject_type == sheet.subject_type)
            {
                self.diags.push(
                    Diagnostic::new(
                        sheet.span,
                        format!(
                            "sheets `{}` and `{}` both show {} entities",
                            first.name, sheet.name, sheet.subject_type
                        ),
                    )
                    .with_help("an entity is drawn by the one sheet of its type; make one a page of the other, or give it a type of its own"),
                );
            }
        }
    }

    fn check_group(
        &mut self,
        sheet: &SheetDef,
        theme: Option<&ThemeDef>,
        group: &SheetGroup,
        scope: &Scope,
    ) {
        for e in group.label.iter().chain(&group.help) {
            self.expr(e, scope);
        }
        for e in group.when.iter().chain(&group.visible) {
            self.condition(e, scope, "a group's `when` and `visible`");
        }
        self.check_parts(sheet, theme, &group.parts, scope, group.span);
    }

    fn check_parts(
        &mut self,
        sheet: &SheetDef,
        theme: Option<&ThemeDef>,
        parts: &[SheetPart],
        scope: &Scope,
        span: Option<Span>,
    ) {
        let mut names = BTreeSet::new();
        for part in parts {
            match part {
                SheetPart::Repeat {
                    for_each,
                    select,
                    parts,
                    span,
                } => {
                    let each = match select {
                        Some(s) => match self
                            .source(&crate::model::EntitySource::Select(s.clone()), scope)
                        {
                            Shape::Entities(t) => Shape::Entity(t),
                            _ => Shape::Unknown,
                        },
                        None => self.each_of(for_each, scope),
                    };
                    let mut inner = scope.clone();
                    inner.insert("each".into(), each);
                    self.check_parts(sheet, theme, parts, &inner, *span);
                }
                SheetPart::Component(c) => {
                    if let Some(n) = &c.name
                        && !names.insert(n.as_str())
                    {
                        self.error(c.span.or(span), format!("two parts here are called `{n}`; each part's name is its place in the sheet's paths"));
                    }
                    self.check_component(sheet, theme, c, scope);
                }
            }
        }
    }

    /// What `each` is, in a `repeat` over this: an entity, a row of a
    /// table, or a value.
    fn each_of(&mut self, for_each: &Expr, scope: &Scope) -> Shape {
        if let Some(t) = table_name(for_each, scope) {
            let game = self.game;
            self.expr(for_each, scope);
            return game.table(t).map_or(Shape::Unknown, row_shape);
        }
        match self.expr(for_each, scope) {
            Shape::Entities(t) => Shape::Entity(t),
            Shape::Instances => Shape::Instance(None),
            Shape::Value(Kind::List) | Shape::Unknown => Shape::Unknown,
            other => {
                self.diags.push(
                    Diagnostic::new(
                        for_each.span,
                        format!(
                            "`for_each` goes over a list, a table or a selector, but this is {}",
                            other.describe()
                        ),
                    )
                    .with_help("e.g. `for_each = table.abilities` or `for_each = subject.pack`"),
                );
                Shape::Unknown
            }
        }
    }

    /// Whether `e` reads an attribute which has a `max`, as a track with
    /// none of its own takes it.
    pub(super) fn reads_a_limited_attribute(&mut self, e: &Expr, scope: &Scope) -> bool {
        let ExprKind::GetAttr(owner, attr) = &e.kind else {
            return false;
        };
        let (diags, warnings) = (self.diags.len(), self.warnings.len());
        let shape = self.expr(owner, scope);
        self.diags.truncate(diags);
        self.warnings.truncate(warnings);
        match shape {
            Shape::Entity(t) => self
                .game
                .attribute(&t, attr)
                .is_some_and(|a| a.max.is_some()),
            // Read where it cannot be known: in play, a track with no most
            // shows none
            Shape::Unknown => true,
            _ => false,
        }
    }

    fn check_component(
        &mut self,
        sheet: &SheetDef,
        theme: Option<&ThemeDef>,
        c: &Component,
        scope: &Scope,
    ) {
        let game = self.game;
        // A part drawn only in the place `"option"` reads a definition
        let drawn;
        let scope = match (scope.get("subject"), &c.when) {
            (Some(Shape::Entity(t)), Some(when)) if only_in_option(when) => {
                let mut inner = scope.clone();
                inner.insert("subject".into(), Shape::Specimen(t.clone()));
                drawn = inner;
                &drawn
            }
            _ => scope,
        };
        for e in c.label.iter().chain(&c.help) {
            self.expr(e, scope);
        }
        for e in c.when.iter().chain(&c.visible) {
            self.condition(e, scope, "a component's `when` and `visible`");
        }
        match &c.kind {
            ComponentKind::Card { parts } => self.check_parts(sheet, theme, parts, scope, c.span),
            ComponentKind::Stat {
                value,
                small,
                shape,
                source,
                opens,
                ..
            } => {
                for e in std::iter::once(value).chain(small) {
                    self.expr(e, scope);
                }
                self.check_source(source.as_ref(), scope);
                self.check_opens(sheet, opens.as_deref(), c.span);
                if let Some(shape) = shape {
                    self.check_stat_shape(sheet, theme, shape, c.span);
                }
            }
            ComponentKind::Row {
                value,
                mark,
                source,
                opens,
                ..
            } => {
                self.expr(value, scope);
                self.check_mark(theme, mark.as_ref(), scope);
                self.check_source(source.as_ref(), scope);
                self.check_opens(sheet, opens.as_deref(), c.span);
            }
            ComponentKind::Track {
                value, max, back, ..
            } => self.check_track(value, max.as_ref(), back.as_ref(), scope),
            ComponentKind::Chips {
                items,
                source,
                mark,
                empty,
            } => {
                let each = self.each_of(items, scope);
                let mut inner = scope.clone();
                inner.insert("each".into(), each);
                self.check_mark(theme, mark.as_ref(), &inner);
                self.check_source(source.as_ref(), &inner);
                if let Some(e) = empty {
                    self.expr(e, scope);
                }
            }
            ComponentKind::Text { value } => {
                self.expr(value, scope);
            }
            ComponentKind::List(list) => self.check_list(c, list, theme, scope),
            ComponentKind::Abilities { of, kind, empty } => {
                if let Some(of) = of {
                    self.expr(of, scope);
                }
                if let Some(e) = empty {
                    self.expr(e, scope);
                }
                if let Some(k) = kind
                    && game.ability_of(k).is_none()
                {
                    self.diags.push(
                        Diagnostic::new(c.span, format!("`{k}` is not an Ability Kind"))
                            .with_help("an Ability Kind is an entity type with an `ability` block (see Abilities in docs/dsl/abilities.md)"),
                    );
                }
            }
            ComponentKind::Figure(figure) => self.check_figure(sheet, theme, c, figure, scope),
            ComponentKind::Actions { buttons } => self.check_buttons(sheet, c, buttons, scope),
            ComponentKind::Journal { about, .. } => {
                let shape = self.expr(about, scope);
                if matches!(shape, Shape::Value(_)) {
                    self.error(
                        about.span,
                        format!(
                            "a journal is about an entity, but this is {}",
                            shape.describe()
                        ),
                    );
                }
            }
            ComponentKind::Seats => {}
            ComponentKind::Preview { rows, .. } => {
                for r in rows {
                    self.expr(r, scope);
                }
            }
            ComponentKind::Sheet(embed) => self.check_embedded_sheet(sheet, c, embed, scope),
        }
    }

    /// A stat's `shape`, which its sheet's theme has.
    fn check_stat_shape(
        &mut self,
        sheet: &SheetDef,
        theme: Option<&ThemeDef>,
        shape: &str,
        span: Option<Span>,
    ) {
        match theme {
            Some(t) if t.shapes.iter().any(|s| s.name == *shape) => {}
            Some(t) => self.error(span, format!("theme `{}` has no shape `{shape}`", t.name)),
            None => self.diags.push(
                Diagnostic::new(
                    span,
                    format!(
                        "shape `{shape}` needs a theme, and sheet `{}` has none",
                        sheet.name
                    ),
                )
                .with_help("give the sheet a `theme` with this shape, or leave `shape` out"),
            ),
        }
    }

    fn check_track(
        &mut self,
        value: &Expr,
        max: Option<&Expr>,
        back: Option<&Expr>,
        scope: &Scope,
    ) {
        for (e, what) in [(Some(value), "a track's `value`"), (max, "a track's `max`")] {
            let Some(e) = e else {
                continue;
            };
            self.number(e, scope, what);
        }
        // With no `max`, it is the `max` of the attribute it shows
        if max.is_none() && !self.reads_a_limited_attribute(value, scope) {
            self.diags.push(
                Diagnostic::new(
                    value.span,
                    "a track needs `max`, unless what it shows is an attribute with a `max`",
                )
                .with_help(
                    "give the track `max`, or the attribute one, e.g. `max = self.MAX_COOL`",
                ),
            );
        }
        if let Some(b) = back {
            self.expr(b, scope);
        }
    }

    /// A list: what each entry is, its filters, the action it gives entries
    /// to, and the sheet it opens.
    fn check_list(
        &mut self,
        c: &Component,
        list: &SheetList,
        theme: Option<&ThemeDef>,
        scope: &Scope,
    ) {
        let game = self.game;
        let each = self.each_of(&list.items, scope);
        let mut inner = scope.clone();
        inner.insert("each".into(), each.clone());
        for e in list
            .group_by
            .iter()
            .chain(list.columns.iter().map(|c| &c.value))
        {
            self.expr(e, &inner);
        }
        for f in &list.filters {
            self.condition(&f.when, &inner, "a filter's `when`");
        }
        self.check_mark(theme, list.mark.as_ref(), &inner);
        self.check_source(list.source.as_ref(), &inner);
        if let Some(action) = list.action.as_deref().and_then(|a| game.action(a)) {
            let first = action.inputs.first().and_then(|i| i.source.as_ref());
            if action.ability.is_none() && first.is_none() {
                self.diags.push(
                    Diagnostic::new(c.span, format!("action `{}` has no input to give each entry to", action.name))
                        .with_help("a list's `action` takes the entry as its first input, or uses the entry as its ability (see What can be done in docs/engine/sheets.md)"),
                );
            }
        }
        if let (Some(detail), Shape::Entity(t)) = (&list.detail, &each)
            && let Some(d) = game.sheet(detail)
            && !game.related(t, &d.subject_type)
        {
            self.error(
                c.span,
                format!(
                    "sheet `{detail}` shows {} entities, and this list holds {t} entities",
                    d.subject_type
                ),
            );
        }
    }

    /// Checks a figure: the sheet's theme has its picture, and each slot is held by an expression and anchored to an element of it.
    fn check_figure(
        &mut self,
        sheet: &SheetDef,
        theme: Option<&ThemeDef>,
        c: &Component,
        figure: &FigureDef,
        scope: &Scope,
    ) {
        let Some(theme) = theme else {
            self.diags.push(
                Diagnostic::new(
                    c.span,
                    format!(
                        "a figure is a picture of the sheet's theme, and sheet `{}` has none",
                        sheet.name
                    ),
                )
                .with_help("give the sheet a `theme` with the figure's SVG"),
            );
            return;
        };
        let picture = theme.pictures.iter().find(|p| p.file == figure.image);
        let Some(picture) = picture else {
            self.error(
                c.span,
                format!("theme `{}` has no picture `{}`", theme.name, figure.image),
            );
            return;
        };
        let mut slots = BTreeSet::new();
        for slot in &figure.slots {
            if !slots.insert(slot.name.as_str()) {
                self.error(
                    c.span,
                    format!("the figure has two slots called `{}`", slot.name),
                );
            }
            self.expr(&slot.holds, scope);
            if let Some(l) = &slot.label {
                self.expr(l, scope);
            }
            if !picture.ids.contains(&slot.anchor) {
                self.diags.push(
                    Diagnostic::new(slot.holds.span.or(c.span), format!("`{}` has no element with id `{}`, for slot `{}`", figure.image, slot.anchor, slot.name))
                        .with_help("`anchor` is the `id` of an element of the picture, where the slot's line points"),
                );
            }
            if let Some(worn) = &slot.worn
                && !theme.pictures.iter().any(|p| p.file == *worn)
            {
                self.error(
                    c.span,
                    format!("theme `{}` has no picture `{worn}`", theme.name),
                );
            }
        }
    }

    /// Checks the buttons of an `actions` component: what each does exists, is for the sheet's subject, and is given only the inputs it has.
    fn check_buttons(
        &mut self,
        sheet: &SheetDef,
        c: &Component,
        buttons: &[SheetButton],
        scope: &Scope,
    ) {
        let game = self.game;
        for b in buttons {
            if let Some(l) = &b.label {
                self.expr(l, scope);
            }
            for (_, e) in &b.inputs {
                self.expr(e, scope);
            }
            let (what, named, given): (&str, &str, Vec<&str>) = match &b.does {
                ButtonDoes::Action(a) => {
                    let Some(action) = game.action(a) else {
                        continue;
                    };
                    (
                        "action",
                        a,
                        action.inputs.iter().map(|i| i.name.as_str()).collect(),
                    )
                }
                ButtonDoes::Command(cmd) => {
                    let Some(command) = game.command(cmd) else {
                        continue;
                    };
                    // A command in a sheet runs on its subject, so it
                    // must be for whatever the sheet shows.
                    if !game.is_a(&sheet.subject_type, &command.on) {
                        self.diags.push(
                            Diagnostic::new(c.span, format!("command `{cmd}` is for {} entities, and sheet `{}` shows {} entities", command.on, sheet.name, sheet.subject_type))
                                .with_help("a command in a sheet runs on the sheet's subject; use one whose `for` is the sheet's `subject_type`, or a type it extends"),
                        );
                    }
                    (
                        "command",
                        cmd,
                        command.params.iter().map(|p| p.name.as_str()).collect(),
                    )
                }
                ButtonDoes::Ask(name) => {
                    let Some(ask) = game.ask(name) else {
                        continue;
                    };
                    // Asked of its subject, as a command is run on it.
                    if !game.is_a(&sheet.subject_type, &ask.on) {
                        self.diags.push(
                            Diagnostic::new(c.span, format!("ask `{name}` is for {} entities, and sheet `{}` shows {} entities", ask.on, sheet.name, sheet.subject_type))
                                .with_help("an ask in a sheet is of the sheet's subject; use one whose `for` is the sheet's `subject_type`, or a type it extends"),
                        );
                    }
                    (
                        "ask",
                        name,
                        ask.params.iter().map(|p| p.name.as_str()).collect(),
                    )
                }
            };
            for (name, e) in &b.inputs {
                if !given.contains(&name.as_str()) {
                    let has = if what == "action" { "input" } else { "param" };
                    self.error(e.span, format!("{what} `{named}` has no {has} `{name}`"));
                }
            }
        }
    }

    /// Checks a sheet shown inside another: it shows an entity of a type the sheet is for, on a page it has.
    fn check_embedded_sheet(
        &mut self,
        sheet: &SheetDef,
        c: &Component,
        embed: &EmbedDef,
        scope: &Scope,
    ) {
        let game = self.game;
        let Some(shown) = game.sheet(&embed.sheet) else {
            return;
        };
        // What it shows: an entity of a type the sheet is for.
        let of = match &embed.of {
            Some(e) => self.expr(e, scope),
            None => Shape::Entity(sheet.subject_type.clone()),
        };
        match &of {
            Shape::Entity(t) if !game.related(t, &shown.subject_type) => {
                self.diags.push(
                    Diagnostic::new(
                        c.span,
                        format!(
                            "sheet `{}` shows {} entities, and this is {t} entities",
                            shown.name, shown.subject_type
                        ),
                    )
                    .with_help("`of` is the entity it shows, the subject if it does not say"),
                );
            }
            Shape::Value(_) => self.error(
                embed.of.as_ref().and_then(|e| e.span).or(c.span),
                format!(
                    "`of` is the entity sheet `{}` shows, but this is {}",
                    shown.name,
                    of.describe()
                ),
            ),
            _ => {}
        }
        if let Some(page) = &embed.page
            && !shown.pages.iter().any(|p| p.name == *page)
        {
            let names: Vec<&str> = shown.pages.iter().map(|p| p.name.as_str()).collect();
            self.diags.push(
                Diagnostic::new(
                    c.span,
                    format!("sheet `{}` has no page `{page}`", shown.name),
                )
                .with_help(format!("its pages are {}", names.join(", "))),
            );
        }
    }

    /// `opens` names a page of the sheet the value is on, which pressing it
    /// shows.
    fn check_opens(&mut self, sheet: &SheetDef, opens: Option<&str>, span: Option<Span>) {
        let Some(page) = opens else {
            return;
        };
        if !sheet.pages.iter().any(|p| p.name == page) {
            let names: Vec<&str> = sheet.pages.iter().map(|p| p.name.as_str()).collect();
            self.diags.push(
                Diagnostic::new(
                    span,
                    format!(
                        "`opens` names page `{page}`, and sheet `{}` has none",
                        sheet.name
                    ),
                )
                .with_help(format!("its pages are {}", names.join(", "))),
            );
        }
    }

    /// A mark names one of the theme's, or nothing. Each name written in it
    /// is checked, as what it gives is one of them.
    fn check_mark(&mut self, theme: Option<&ThemeDef>, mark: Option<&Expr>, scope: &Scope) {
        let Some(mark) = mark else {
            return;
        };
        self.expr(mark, scope);
        let Some(theme) = theme else {
            return;
        };
        let mut names = Vec::new();
        texts(mark, &mut names);
        for (name, span) in names {
            if !theme.marks.iter().any(|m| m.name == name) {
                let known: Vec<&str> = theme.marks.iter().map(|m| m.name.as_str()).collect();
                self.diags.push(
                    Diagnostic::new(span, format!("theme `{}` has no mark `{name}`", theme.name))
                        .with_help(if known.is_empty() {
                            "the theme has no marks; add a `mark` block to it".to_string()
                        } else {
                            format!("its marks are {}", known.join(", "))
                        }),
                );
            }
        }
    }

    fn check_source(&mut self, source: Option<&Expr>, scope: &Scope) {
        let Some(source) = source else {
            return;
        };
        let shape = self.expr(source, scope);
        if matches!(shape, Shape::Value(_)) {
            self.diags.push(
                Diagnostic::new(
                    source.span,
                    format!(
                        "`source` is the entity something came from, but this is {}",
                        shape.describe()
                    ),
                )
                .with_help("e.g. `source = subject.race`, or `null`"),
            );
        }
    }

    /// A `detail` or an embedded sheet names a sheet, which must not come
    /// back to itself.
    fn check_details(&mut self) {
        let game = self.game;
        for sheet in &game.sheets {
            let mut seen = vec![sheet.name.as_str()];
            let mut next = details(sheet);
            while let Some(d) = next.pop() {
                if d == sheet.name {
                    self.diags.push(
                        Diagnostic::new(
                            sheet.span,
                            format!(
                                "sheet `{}` shows itself, through {}",
                                sheet.name,
                                seen.join(" → ")
                            ),
                        )
                        .with_help(
                            "a detail or an embedded sheet shows another sheet; it cannot show the sheet it is in",
                        ),
                    );
                    break;
                }
                if seen.contains(&d) {
                    continue;
                }
                seen.push(d);
                if let Some(s) = game.sheet(d) {
                    next.extend(details(s));
                }
            }
        }
    }
}

/// Whether a `when` says its part is drawn in the place `"option"`: it is
/// `place.name == "option"`, or a conjunction with it among its terms.
fn only_in_option(when: &Expr) -> bool {
    match &when.kind {
        ExprKind::Binary(BinaryOp::And, a, b) => only_in_option(a) || only_in_option(b),
        ExprKind::Binary(BinaryOp::Eq, a, b) => {
            let is_name = |e: &Expr| {
                matches!(&e.kind, ExprKind::GetAttr(owner, attr)
                    if attr == "name" && matches!(&owner.kind, ExprKind::Var(v) if v == "place"))
            };
            let is_option = |e: &Expr| matches!(&e.kind, ExprKind::String(s) if s == "option");
            (is_name(a) && is_option(b)) || (is_name(b) && is_option(a))
        }
        _ => false,
    }
}

/// What `place` holds: where a form is drawn, and what the place knows
/// (see Forms in docs/dsl/sheets.md). A field a place does not have is null.
fn place_shape() -> Shape {
    let mut fields = std::collections::BTreeMap::new();
    fields.insert("name".to_string(), Shape::Value(Kind::Text));
    fields.insert("slot".to_string(), Shape::Value(Kind::Number));
    fields.insert("up".to_string(), Shape::Value(Kind::Bool));
    fields.insert("next".to_string(), Shape::Value(Kind::Bool));
    fields.insert("initiative".to_string(), Shape::Value(Kind::Number));
    fields.insert("ranked".to_string(), Shape::Value(Kind::Text));
    fields.insert("actor".to_string(), Shape::Unknown);
    fields.insert("action".to_string(), Shape::Value(Kind::Text));
    Shape::Fields(fields)
}

/// The sheets a sheet's lists name as details, and those it embeds.
fn details(sheet: &SheetDef) -> Vec<&str> {
    let mut out = Vec::new();
    fn walk<'s>(parts: &'s [SheetPart], out: &mut Vec<&'s str>) {
        for p in parts {
            match p {
                SheetPart::Repeat { parts, .. } => walk(parts, out),
                SheetPart::Component(c) => match &c.kind {
                    ComponentKind::Card { parts } => walk(parts, out),
                    ComponentKind::List(l) => out.extend(l.detail.as_deref()),
                    ComponentKind::Sheet(e) => out.push(e.sheet.as_str()),
                    _ => {}
                },
            }
        }
    }
    for g in sheet
        .pages
        .iter()
        .flat_map(|p| &p.columns)
        .flat_map(|c| &c.groups)
    {
        walk(&g.parts, &mut out);
    }
    for f in &sheet.forms {
        walk(&f.parts, &mut out);
    }
    out
}

/// The text written in an expression, as a mark gives, e.g. `"trained"` in
/// `ready ? "trained" : null`.
fn texts(e: &Expr, out: &mut Vec<(String, Option<Span>)>) {
    match &e.kind {
        ExprKind::String(s) => out.push((s.clone(), e.span)),
        ExprKind::Cond(_, a, b) => {
            texts(a, out);
            texts(b, out);
        }
        ExprKind::Call(f, args) if f == "default" || f == "try" => {
            for a in args {
                texts(a, out);
            }
        }
        _ => {}
    }
}
