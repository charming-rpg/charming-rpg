//! Statuses (see Statuses in docs/engine/statuses.md).

use hcl_edit::structure::{Attribute, Block};

use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::diag::Diagnostic;
use crate::expr::{Expr, ExprKind};
use crate::model::{
    BonusDef, Combine, EndsOnDef, Repeat, StackingDef, StatusDef, StatusHookDef, SustainDef,
    TURN_ENDED, TURN_STARTED, WhenFull, Whose,
};
use crate::shapes;

impl Loader {
    pub(super) fn read_status(&mut self, file: u32, block: &Block) -> Option<StatusDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("status `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::STATUS_DEF, None);
        let applies_to = r.attribute("applies_to");
        let label = r.attribute("label");
        let group = r.attribute("group");
        let counts_as = r.attribute("counts_as");
        let refuses = r.attribute("refuses");
        let require = r.blocks("require");
        let repeat = r.attribute("repeat");
        let max = r.attribute("max");
        let per_source = r.attribute("per_source");
        let charges = r.attribute("charges");
        let until = r.attribute("until");
        let ends_on = r.blocks("ends_on");
        let description = r.attribute("description");
        let condition = r.attribute("condition");
        let stops_acting = r.attribute("stops_acting");
        let modifiers = r.blocks("roll_modifier");
        let visible = r.attribute("visible");
        let closes = r.attribute("closes");
        let pins = r.attribute("pins");
        let carried_by = r.attribute("carried_by");
        let carried_in = r.attribute("carried_in");
        let removes = r.attribute("removes");
        let adds = r.attribute("adds");
        let values = r.blocks("values");
        let stores = r.blocks("stores");
        let params = r.blocks("param");
        let bonuses = r.blocks("bonus");
        let finals = r.blocks("final");
        let on_start = r.blocks("on_start");
        let on_end = r.blocks("on_end");
        let rules = r.blocks("rule");
        let zones = r.blocks("zone");
        r.finish(&mut self.diags);
        if zones.len() > 1 {
            let span = self.span(file, zones[1]);
            self.error(span, format!("{what} has at most one `zone` block"));
        }
        let zone = zones.first().and_then(|b| self.read_zone(file, b));

        if applies_to.is_none() {
            self.missing(
                file,
                block,
                "applies_to",
                format!("{what} needs `applies_to`"),
            );
        }
        let applies_to = self.reference(file, applies_to, &[Kind::EntityType]);
        let label = self.required_expr(file, label, block, "label", &what);
        let span = self.span(file, block);
        let words = [
            ("restart", Repeat::Restart),
            ("keep", Repeat::Keep),
            ("longest", Repeat::Longest),
            ("stack", Repeat::Stack),
            ("separate", Repeat::Separate),
        ];
        let repeat = self
            .keyword(file, repeat, "repeat", &words)
            .unwrap_or(Repeat::Restart);
        let max = match max {
            Some(m) => self.count(file, m, "`max` must be a whole number, 1 or more"),
            None => None,
        };
        let per_source = match per_source {
            Some(p) => self.count(file, p, "`per_source` must be a whole number, 1 or more"),
            None => None,
        };
        if repeat == Repeat::Separate && max.is_none() {
            self.diags.push(
                Diagnostic::new(span, format!("{what} has `repeat = \"separate\"`, so it needs `max`"))
                    .with_help("each instance is an entity, and nothing else stops a tick making them without end"),
            );
        }
        if per_source.is_some() && repeat != Repeat::Separate {
            self.error(
                span,
                format!("{what}: `per_source` is only for `repeat = \"separate\"`"),
            );
        }
        let charges = match charges {
            Some(c) => self.count(file, c, "`charges` must be a whole number, 1 or more"),
            None => None,
        };
        let applies = applies_to?;
        for b in &rules {
            if let Some(rule) = self.read_rule_in(file, b, Some((&name, &applies))) {
                self.status_rules.push(rule);
            }
        }
        let roll_modifiers = modifiers
            .iter()
            .filter_map(|b| self.read_status_modifier(file, b, &name, &applies))
            .collect();
        Some(StatusDef {
            repeat,
            max,
            per_source,
            charges,
            roll_modifiers,
            until: self.expr(file, until),
            ends_on: ends_on
                .iter()
                .filter_map(|b| self.read_ends_on(file, b, &what))
                .collect(),
            description: self.expr(file, description),
            condition: self.bool(file, condition),
            stops_acting: self.bool(file, stops_acting),
            applies_to: applies,
            label: label?,
            group: match group {
                Some(g) => Some(self.declared(file, g, Kind::Group)?),
                None => None,
            },
            counts_as: {
                let items = self.name_items(file, counts_as);
                items
                    .iter()
                    .filter_map(|item| self.resolve_expr(item, &[Kind::Status]))
                    .collect()
            },
            refuses: {
                let items = self.name_items(file, refuses);
                items
                    .iter()
                    .filter_map(|item| self.resolve_expr(item, &[Kind::Status]))
                    .collect()
            },
            require: self.read_requires(file, &require),
            visible: self.expr(file, visible),
            values: self.status_values(file, &values, "values", &what),
            stores: self.status_values(file, &stores, "stores", &what),
            params: self.read_params_for(file, &params, None),
            bonuses: bonuses
                .iter()
                .map(|b| self.read_bonus(file, b, &what))
                .collect(),
            finals: self.status_values(file, &finals, "final", &what),
            closes: self.holder_names(file, closes),
            pins: self.expr(file, pins),
            carried_by: match carried_by {
                Some(c) => Some(self.reference(file, Some(c), &[Kind::Definition])?),
                None => None,
            },
            carried_in: match self.expr(file, carried_in) {
                Some(Expr {
                    kind: ExprKind::Var(name),
                    ..
                }) => Some(name),
                Some(e) => {
                    self.error(
                        e.span,
                        "expected the name of a slot or container, e.g. `conditions`",
                    );
                    None
                }
                None => None,
            },
            removes: self.action_names(file, removes),
            adds: self.action_names(file, adds),
            on_start: self.status_hook(file, &on_start, "on_start", &what),
            on_end: self.status_hook(file, &on_end, "on_end", &what),
            zone,
            span: self.span(file, block),
            name,
        })
    }

    /// An `ends_on` block: an event which ends an instance, sent to its
    /// target or its source. `turn_start` and `turn_end` are short for the
    /// engine's turn events (see How one ends in docs/dsl/statuses.md).
    fn read_ends_on(&mut self, file: u32, block: &Block, what: &str) -> Option<EndsOnDef> {
        let mut r = Reader::new(file, &block.body, format!("`ends_on` of {what}"))
            .shaped(&shapes::ENDS_ON, Some("status"));
        let turn_start = r.attribute("turn_start");
        let turn_end = r.attribute("turn_end");
        let event = r.attribute("event");
        let of = r.attribute("of");
        let next = r.attribute("next");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if event.is_none() && of.is_some() {
            self.error(
                span,
                "`of` is only for `event`: write `turn_end = source` instead",
            );
        }
        let whose = |this: &mut Self, attr: Option<&Attribute>| match this.expr(file, attr) {
            None => Some(Whose::Target),
            Some(e) => match &e.kind {
                ExprKind::Var(v) if v == "target" => Some(Whose::Target),
                ExprKind::Var(v) if v == "source" => Some(Whose::Source),
                _ => {
                    this.error(e.span, "write `target` or `source`: whose event ends it");
                    None
                }
            },
        };
        let (event, of) = match (turn_start, turn_end, event) {
            (Some(t), None, None) => (TURN_STARTED.to_string(), whose(self, Some(t))?),
            (None, Some(t), None) => (TURN_ENDED.to_string(), whose(self, Some(t))?),
            (None, None, Some(e)) => {
                let e = self.expr(file, Some(e))?;
                (self.trigger_event(&e)?, whose(self, of)?)
            }
            _ => {
                self.diags.push(
                    Diagnostic::new(span, format!("an `ends_on` of {what} needs one of `turn_start`, `turn_end` or `event`"))
                        .with_help("e.g. `turn_end = source`, or `event = woken` with `of = target`"),
                );
                return None;
            }
        };
        let next_given = next.is_some();
        let next = self.bool(file, next);
        if next_given && event != TURN_ENDED {
            self.error(
                span,
                "`next` is only for `turn_end`: a turn which has started has no start to come",
            );
        }
        Some(EndsOnDef {
            event,
            of,
            next,
            span,
        })
    }

    /// A `sustain` block: a kind of effort a source keeps up (see Sustaining
    /// in docs/dsl/statuses.md).
    pub(super) fn read_sustain(&mut self, file: u32, block: &Block) -> Option<SustainDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("sustain `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::SUSTAIN, None);
        let applies_to = r.attribute("applies_to");
        let label = r.attribute("label");
        let limit = r.attribute("limit");
        let when_full = r.attribute("when_full");
        let while_true = r.attribute("while");
        r.finish(&mut self.diags);
        if applies_to.is_none() {
            self.missing(
                file,
                block,
                "applies_to",
                format!("{what} needs `applies_to`"),
            );
        }
        let applies_to = self.reference(file, applies_to, &[Kind::EntityType]);
        let label = self.required_expr(file, label, block, "label", &what);
        let span = self.span(file, block);
        let words = [
            ("end_oldest", WhenFull::EndOldest),
            ("choose", WhenFull::Choose),
            ("refuse", WhenFull::Refuse),
        ];
        let when_full = self
            .keyword(file, when_full, "when_full", &words)
            .unwrap_or(WhenFull::EndOldest);
        Some(SustainDef {
            applies_to: applies_to?,
            label: label?,
            limit: self.expr(file, limit),
            when_full,
            while_true: self.expr(file, while_true),
            span,
            name,
        })
    }

    /// A `stacking` block: how numbers from different sources combine.
    pub(super) fn read_stacking(&mut self, file: u32, block: &Block) -> Option<StackingDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("stacking `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::STACKING, None);
        let combine = r.attribute("combine");
        let cap = r.attribute("cap");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        let combine = match self.string(file, combine).as_deref() {
            Some("highest") => Combine::Highest,
            Some("sum") => Combine::Sum,
            Some("first") => Combine::First,
            _ => {
                self.diags.push(
                    Diagnostic::new(span, format!("{what} needs `combine`: \"highest\", \"sum\" or \"first\""))
                        .with_help("\"highest\" counts the best bonus and the worst penalty once, \"sum\" adds them all, and \"first\" counts the first"),
                );
                return None;
            }
        };
        let cap = self.expr(file, cap);
        if cap.is_some() && combine != Combine::Sum {
            self.error(span, format!("{what}: only a \"sum\" can have a `cap`"));
        }
        Some(StackingDef {
            name,
            combine,
            cap,
            span,
        })
    }

    /// A `bonus` block: its own arguments in lower case, and each attribute
    /// it adds to in capitals, as `values` and `final` are written.
    fn read_bonus(&mut self, file: u32, block: &Block, what: &str) -> BonusDef {
        let mut r = Reader::new(file, &block.body, format!("`bonus` of {what}"))
            .shaped(&shapes::BONUS, Some("status"));
        let stacking = r.attribute("stacking");
        let live = r.attribute("live");
        let attributes = r.remaining_attributes();
        r.finish(&mut self.diags);
        let stacking = match stacking {
            Some(s) => self.declared(file, s, Kind::Stacking),
            None => None,
        };
        let mut values = Vec::new();
        for a in attributes {
            if let Some(e) = self.expr(file, Some(a)) {
                values.push((a.key.as_str().to_string(), e));
            }
        }
        BonusDef {
            stacking,
            live: self.bool(file, live),
            values,
            span: self.span(file, block),
        }
    }

    /// The one block which may be there, reporting any others.
    fn only_one<'a>(
        &mut self,
        file: u32,
        blocks: &[&'a Block],
        ident: &str,
        what: &str,
    ) -> Option<&'a Block> {
        for extra in blocks.iter().skip(1) {
            let span = self.span(file, *extra);
            self.error(span, format!("{what} has more than one `{ident}` block"));
        }
        blocks.first().copied()
    }

    /// The attributes in `values` or `stores`, with what each is.
    fn status_values(
        &mut self,
        file: u32,
        blocks: &[&Block],
        ident: &str,
        what: &str,
    ) -> Vec<(String, Expr)> {
        let Some(block) = self.only_one(file, blocks, ident, what) else {
            return Vec::new();
        };
        let shape = match ident {
            "stores" => &shapes::STORES,
            "final" => &shapes::FINAL,
            _ => &shapes::VALUES,
        };
        let mut r = Reader::new(file, &block.body, format!("`{ident}` of {what}"))
            .shaped(shape, Some("status"));
        let attributes = r.remaining_attributes();
        r.finish(&mut self.diags);
        let mut out: Vec<(String, Expr)> = Vec::new();
        for a in attributes {
            let name = a.key.as_str().to_string();
            if let Some(e) = self.expr(file, Some(a)) {
                out.push((name, e));
            }
        }
        out
    }

    fn status_hook(
        &mut self,
        file: u32,
        blocks: &[&Block],
        ident: &str,
        what: &str,
    ) -> StatusHookDef {
        let Some(block) = self.only_one(file, blocks, ident, what) else {
            return StatusHookDef::default();
        };
        let shape = match ident {
            "on_end" => &shapes::ON_END,
            _ => &shapes::ON_START,
        };
        let mut r = Reader::new(file, &block.body, format!("`{ident}` of {what}"))
            .shaped(shape, Some("status"));
        let message = r.attribute("message");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        StatusHookDef {
            message: self.expr(file, message),
            effects: self.read_effects(file, &effects),
        }
    }

    /// The items of a list of names, e.g. `[hand]`.
    pub(super) fn name_items(&mut self, file: u32, attr: Option<&Attribute>) -> Vec<Expr> {
        match self.expr(file, attr) {
            Some(Expr {
                kind: ExprKind::Array(items),
                ..
            }) => items,
            Some(e) => {
                self.diags.push(
                    Diagnostic::new(e.span, "expected a list of names, e.g. `[hand]`")
                        .with_help("even one name goes in square brackets"),
                );
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    fn holder_names(&mut self, file: u32, attr: Option<&Attribute>) -> Vec<String> {
        let mut out = Vec::new();
        for item in self.name_items(file, attr) {
            match item.kind {
                ExprKind::Var(name) => out.push(name),
                _ => self.error(item.span, "expected the name of a slot or container"),
            }
        }
        out
    }

    fn action_names(&mut self, file: u32, attr: Option<&Attribute>) -> Vec<String> {
        let items = self.name_items(file, attr);
        items
            .iter()
            .filter_map(|item| self.resolve_expr(item, &[Kind::Action]))
            .collect()
    }
}
