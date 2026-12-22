//! Selecting entities, requirements, rolls and roll modifiers.

use hcl_edit::structure::{Attribute, Block};

use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::diag::{Diagnostic, closest};
use crate::dice::{Face, MOST_FACE};
use crate::expr::{Expr, ExprKind};
use crate::model::RoundTo;
use crate::model::{
    DieDef, EntitySource, ExtraDef, GradeDef, Holder, ModifierEffect, NameDef, OutcomeDef,
    RequireDef, RollDef, RollModifierDef, SelectDef, TermDef,
};
use crate::shapes;

impl Loader {
    pub(super) fn read_select(&mut self, file: u32, block: &Block) -> SelectDef {
        let mut r = Reader::new(file, &block.body, "a select block").shaped(&shapes::SELECT, None);
        let from = r.attribute("from");
        let inside = r.attribute("in");
        let area = r.attribute("within");
        let blocked_by = r.attribute("blocked_by");
        let visible_to = r.attribute("visible_to");
        let filter = r.attribute("where");
        let exclude = r.attribute("exclude");
        let order_by = r.attribute("order_by");
        let descending = r.attribute("descending");
        let limit = r.attribute("limit");
        r.finish(&mut self.diags);
        SelectDef {
            from: self.reference(file, from, &[Kind::EntityType]),
            inside: self.expr(file, inside),
            area: self.expr(file, area),
            blocked_by: self.string(file, blocked_by),
            visible_to: self.expr(file, visible_to),
            filter: self.expr(file, filter),
            exclude: self.expr(file, exclude),
            order_by: self.expr(file, order_by),
            descending: self.expr(file, descending),
            limit: self.expr(file, limit),
            span: self.span(file, block),
        }
    }

    /// Reads `items = ...` / `options = ...` or a `select` block.
    pub(super) fn read_source(
        &mut self,
        file: u32,
        block: &Block,
        items_key: &'static str,
        what: &str,
    ) -> Option<EntitySource> {
        let mut r =
            Reader::new(file, &block.body, what.to_string()).shaped(&shapes::PANEL_LIST, None);
        let items = r.attribute(items_key);
        let selects = r.blocks("select");
        r.finish(&mut self.diags);
        match (items, selects.as_slice()) {
            (Some(a), []) => Some(EntitySource::Items(self.expr(file, Some(a))?)),
            (None, [s]) => Some(EntitySource::Select(Box::new(self.read_select(file, s)))),
            _ => {
                let span = self.span(file, block);
                self.error(
                    span,
                    format!("{what} needs either `{items_key}` or one `select` block"),
                );
                None
            }
        }
    }

    /// Whose a roll modifier's or rule's tags are: the roller's, unless it
    /// says.
    fn holder(&mut self, file: u32, holder: Option<&Attribute>) -> Holder {
        let words = [
            ("rolling", Holder::Rolling),
            ("rolled_against", Holder::RolledAgainst),
        ];
        self.keyword(file, holder, "holder", &words)
            .unwrap_or(Holder::Rolling)
    }

    pub(super) fn read_requires(&mut self, file: u32, blocks: &[&Block]) -> Vec<RequireDef> {
        let mut out = Vec::new();
        for b in blocks {
            let mut r =
                Reader::new(file, &b.body, "a require block").shaped(&shapes::REQUIRE, None);
            let condition = r.attribute("condition");
            let reason = r.attribute("reason");
            r.finish(&mut self.diags);
            let condition = self.required_expr(file, condition, b, "condition", "require");
            let reason = self.required_expr(file, reason, b, "reason", "require");
            if let (Some(condition), Some(reason)) = (condition, reason) {
                out.push(RequireDef {
                    condition,
                    reason,
                    span: self.span(file, *b),
                });
            }
        }
        out
    }

    pub(super) fn read_rolls(&mut self, file: u32, blocks: &[&Block]) -> Vec<RollDef> {
        let mut out: Vec<RollDef> = Vec::new();
        for b in blocks {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let what = format!("roll `{name}`");
            let mut r = Reader::new(file, &b.body, what.clone()).shaped(&shapes::ROLL, None);
            let label = r.attribute("label");
            let dice = r.attribute("dice");
            let table = r.attribute("table");
            let tags = r.attribute("tags");
            let against = r.attribute("against");
            let opposed_by = r.attribute("opposed_by");
            let opposed_dice = r.attribute("opposed_dice");
            let when = r.attribute("when");
            let succeeds = r.attribute("succeeds");
            let margin = r.attribute("margin");
            let outcome = r.attribute("outcome");
            let grades = r.blocks("grades");
            let extras = r.blocks("extras");
            let old_terms = r.blocks("terms");
            let term_blocks = r.blocks("term");
            r.finish(&mut self.diags);
            let label = self.string(file, label);
            if let Some(first) = old_terms.first() {
                let span = self.span(file, *first);
                self.diags.push(
                    Diagnostic::new(span, format!("{what} writes its terms as `term` blocks"))
                        .with_help("e.g. `term \"wild\" { dice = \"1d6!!\" }`, one block for each term (see A roll's parts in docs/dsl/rolls.md)"),
                );
            }
            let span = self.span(file, *b);
            let outcome = match outcome {
                Some(o) => self.declared(file, o, Kind::Outcome),
                None => None,
            };
            if outcome.is_some() && succeeds.is_some() {
                self.error(
                    span,
                    format!("{what} has both `outcome` and `succeeds`; a graded roll says what success is in its outcome's `succeeds_from`"),
                );
            }
            for (key, blocks) in [("grades", &grades), ("extras", &extras)] {
                if blocks.len() > 1 {
                    let span = self.span(file, blocks[1]);
                    self.error(span, format!("{what} has at most one `{key}` block"));
                }
                if let Some(first) = blocks.first()
                    && outcome.is_none()
                {
                    let span = self.span(file, *first);
                    self.diags.push(
                        Diagnostic::new(span, format!("`{key}` needs the roll to have an `outcome`"))
                            .with_help("name the outcome whose grades and extras these are, e.g. `outcome = move`"),
                    );
                }
            }
            let grades = self.read_lets(file, &grades, "a grades block");
            let extras = self.read_lets(file, &extras, "an extras block");
            if out.iter().any(|x| x.name == name) {
                let span = self.span(file, *b);
                self.error(
                    span,
                    format!("there is already a roll called `{name}` here"),
                );
            }
            let terms = self.read_terms(file, &term_blocks, &what);
            // A roll on a random table throws the table's dice (see Random
            // tables in docs/dsl/tables.md)
            let (table, table_dice) = match table {
                Some(t) => {
                    let span = self.span(file, t);
                    if dice.is_some() || !terms.is_empty() || !old_terms.is_empty() {
                        self.error(
                            span,
                            format!("{what} rolls on a table, so throws its dice, and has no `dice` or `term` blocks of its own"),
                        );
                        continue;
                    }
                    let Some(name) = self.random_table(file, t) else {
                        continue;
                    };
                    let notation = self
                        .tables
                        .iter()
                        .find(|x| x.name == name)
                        .and_then(|x| x.dice.clone())
                        .unwrap_or_default();
                    (
                        Some(name),
                        Some(Expr::new(ExprKind::String(notation), span)),
                    )
                }
                None => (None, None),
            };
            let dice = match (dice, terms.is_empty() && old_terms.is_empty()) {
                _ if table_dice.is_some() => table_dice,
                (Some(_), false) => {
                    self.error(
                        span,
                        format!(
                            "{what} has both `dice` and `term` blocks; write its dice in one or the other"
                        ),
                    );
                    continue;
                }
                (None, true) => {
                    self.diags.push(
                        Diagnostic::new(span, format!("{what} needs `dice`, `term` blocks, or a `table` to roll on"))
                            .with_help("e.g. `dice = \"1d20\"`, or `term \"trait\" { dice = \"1d8!!\" }` and `term \"wild\" { dice = \"1d6!!\" }` to read each term apart"),
                    );
                    continue;
                }
                (dice, _) => self.expr(file, dice),
            };
            for e in dice.iter().chain(terms.iter().map(|t| &t.dice)) {
                if let ExprKind::String(text) = &e.kind
                    && let Err(message) = crate::dice::Dice::parse(text)
                {
                    self.error(e.span, message);
                }
            }
            // Tags named in a list are known at load time; others, e.g. from
            // a procedure's parameters, when the roll is made.
            let (tag_list, tags_expr) = self.roll_tags(file, tags);
            // An opposed roll (see Opposed rolls in MVP36.md): with nothing
            // else said, the higher total wins, and a tie fails
            let opposed_by = self.expr(file, opposed_by);
            let opposed_dice = self.expr(file, opposed_dice);
            if opposed_by.is_none()
                && let Some(d) = &opposed_dice
            {
                self.error(
                    d.span,
                    format!("{what} has `opposed_dice`, so needs `opposed_by`, who rolls them"),
                );
            }
            let mut succeeds = self.expr(file, succeeds);
            if opposed_by.is_some() && succeeds.is_none() && outcome.is_none() {
                let path = |names: &[&str]| {
                    names
                        .iter()
                        .skip(1)
                        .fold(Expr::new(ExprKind::Var(names[0].into()), span), |e, n| {
                            Expr::new(ExprKind::GetAttr(Box::new(e), (*n).into()), span)
                        })
                };
                succeeds = Some(Expr::new(
                    ExprKind::Binary(
                        crate::expr::BinaryOp::Greater,
                        Box::new(path(&["this", "total"])),
                        Box::new(path(&["this", "opposed", "total"])),
                    ),
                    span,
                ));
            }
            out.push(RollDef {
                label,
                opposed_by,
                opposed_dice,
                dice,
                terms,
                table,
                tags: tag_list,
                tags_expr,
                against: self.expr(file, against),
                when: self.expr(file, when),
                succeeds,
                margin: self.expr(file, margin),
                outcome,
                grades,
                extras,
                span,
                name,
            });
        }
        out
    }

    /// The random table a roll's `table` names, e.g. `table.trinkets`, by
    /// its name, if it is one (see Random tables in docs/dsl/tables.md).
    pub(super) fn random_table(&mut self, file: u32, attr: &Attribute) -> Option<String> {
        let e = self.expr(file, Some(attr))?;
        let name = match &e.kind {
            ExprKind::GetAttr(root, name) if matches!(&root.kind, ExprKind::Var(v) if v == "table") => {
                name.clone()
            }
            _ => {
                self.diags.push(
                    Diagnostic::new(e.span, "`table` names a random table, e.g. `table.trinkets`")
                        .with_help("a table is a random table when it has `dice` (see Random tables in docs/dsl/tables.md)"),
                );
                return None;
            }
        };
        let Some(t) = self.tables.iter().find(|t| t.name == name) else {
            let mut d = Diagnostic::new(e.span, format!("there is no table `{name}`"));
            if let Some(c) = closest(&name, self.tables.iter().map(|t| t.name.as_str())) {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
            return None;
        };
        if t.dice.is_none() {
            self.diags.push(
                Diagnostic::new(e.span, format!("table `{name}` is not a random table, as it has no `dice`"))
                    .with_help(format!("give it the dice which choose its row, e.g. `dice = \"1d10\"`, or look its row up with `lookup(table.{name}, <number>)`")),
            );
            return None;
        }
        Some(name)
    }

    /// Tags named in a list, known at load time, or else the expression
    /// which works them out when the roll is made, e.g. from a procedure's
    /// parameters.
    fn roll_tags(&mut self, file: u32, attr: Option<&Attribute>) -> (Vec<String>, Option<Expr>) {
        let Some(mut e) = self.expr(file, attr) else {
            return (Vec::new(), None);
        };
        self.name_roll_tags(&mut e);
        match &e.kind {
            ExprKind::Array(items) if items.iter().all(|i| roll_tag_of(i).is_some()) => {
                (items.iter().filter_map(roll_tag_of).collect(), None)
            }
            _ => (Vec::new(), Some(e)),
        }
    }

    /// A roll's `term` blocks, in the order written: each has `dice`, notation
    /// or a number, and may have `tags` (see A roll's parts in docs/dsl/rolls.md). A name used twice is
    /// refused.
    fn read_terms(&mut self, file: u32, blocks: &[&Block], what: &str) -> Vec<TermDef> {
        let mut out: Vec<TermDef> = Vec::new();
        for b in blocks {
            let span = self.span(file, *b);
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let mut r = Reader::new(file, &b.body, format!("term `{name}` of {what}"))
                .shaped(&shapes::TERM, Some("roll"));
            let dice = r.attribute("dice");
            let tags = r.attribute("tags");
            r.finish(&mut self.diags);
            if out.iter().any(|t| t.name == name) {
                self.error(span, format!("{what} already has a term called `{name}`"));
                continue;
            }
            let Some(dice) = self.expr(file, dice) else {
                self.diags.push(
                    Diagnostic::new(span, format!("term `{name}` of {what} needs `dice`"))
                        .with_help("dice notation, e.g. `dice = \"1d8\"`, or a number, e.g. `dice = self.STR_MOD`"),
                );
                continue;
            };
            let (tags, tags_expr) = self.roll_tags(file, tags);
            out.push(TermDef {
                name,
                dice,
                tags,
                tags_expr,
                span,
            });
        }
        out
    }

    /// A status's own `roll_modifier`: it has no name or `applies_to`, as it
    /// is active while the status lasts, for its target (see A status's own roll modifiers and charges
    /// in docs/dsl/statuses.md), and while its `when` holds, if it has one (see
    /// Statuses in docs/dsl/statuses.md).
    pub(super) fn read_status_modifier(
        &mut self,
        file: u32,
        block: &Block,
        status: &str,
        applies_to: &str,
    ) -> Option<RollModifierDef> {
        let what = format!("a roll modifier of status `{status}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::STATUS_ROLL_MODIFIER, Some("status"));
        let holder = r.attribute("holder");
        let rolls = r.attribute("rolls");
        let rolls_by = r.attribute("rolls_by");
        let stacking = r.attribute("stacking");
        let flag = r.attribute("flag");
        let add = r.attribute("add");
        let tags = r.attribute("tags");
        let when = r.attribute("when");
        let scale = r.attribute("scale");
        let round = r.attribute("round");
        let at_least = r.attribute("at_least");
        let maximise = r.attribute("maximise");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        let tags = self.part_tags(file, tags, add.is_some(), &what);
        let (scale, at_least, adjusts) =
            self.read_adjust(file, (scale, round, at_least), flag.is_some(), span, &what);
        let maximises = self.read_maximise(
            file,
            maximise,
            (flag.is_some() || add.is_some() || adjusts, span),
            &what,
        );
        let holder = self.holder(file, holder);
        let rolls_by_source = match self.expr(file, rolls_by) {
            None => false,
            Some(e) if matches!(&e.kind, ExprKind::Var(v) if v == "source") => true,
            Some(e) => {
                self.error(
                    e.span,
                    "`rolls_by` can only be `source`: the one the status came from",
                );
                false
            }
        };
        if rolls.is_none() {
            self.missing(file, block, "rolls", format!("{what} needs `rolls`"));
        }
        let effect = match (flag, add) {
            (Some(f), None) => ModifierEffect::Flag(self.declared(file, f, Kind::RollFlag)?),
            (None, Some(a)) => ModifierEffect::Add(self.expr(file, Some(a))?),
            (None, None) if adjusts => ModifierEffect::Adjust,
            (None, None) if maximises => ModifierEffect::Maximise,
            _ => {
                self.error(
                    span,
                    format!("{what} needs `flag`, `add`, `scale` or `at_least`, or `maximise = true`, and not both `flag` and `add`"),
                );
                return None;
            }
        };
        Some(RollModifierDef {
            name: status.to_string(),
            applies_to: applies_to.to_string(),
            holder,
            rolls: self.roll_tag_list(file, rolls),
            when: self.expr(file, when),
            stacking: match stacking {
                Some(s) => self.declared(file, s, Kind::Stacking),
                None => None,
            },
            rolls_by_source,
            effect,
            tags,
            scale,
            at_least,
            span,
        })
    }

    /// A modifier's `scale`, with its `round`, and `at_least`: each changes
    /// the total after every `add`, so neither goes with a `flag` (see A
    /// roll scaled in docs/dsl/rolls.md). Gives them, and whether it has either.
    fn read_adjust(
        &mut self,
        file: u32,
        (scale, round, at_least): (Option<&Attribute>, Option<&Attribute>, Option<&Attribute>),
        flag: bool,
        span: Option<crate::diag::Span>,
        what: &str,
    ) -> (Option<(Expr, RoundTo)>, Option<Expr>, bool) {
        let words = [
            ("down", RoundTo::Down),
            ("up", RoundTo::Up),
            ("nearest", RoundTo::Nearest),
        ];
        let round = round.map(|a| {
            self.keyword(file, Some(a), "round", &words)
                .unwrap_or(RoundTo::Down)
        });
        let scale = self.expr(file, scale);
        let at_least = self.expr(file, at_least);
        let scale = match (scale, round) {
            (Some(by), Some(round)) => Some((by, round)),
            (Some(by), None) => {
                self.diags.push(
                    Diagnostic::new(by.span, format!("{what} scales the total, and needs `round`, as nothing is rounded by a default"))
                        .with_help("e.g. `round = \"down\"`, `\"up\"` or `\"nearest\"`, halves away from zero"),
                );
                None
            }
            (None, Some(_)) => {
                self.error(
                    span,
                    format!("{what} has `round`, which is only for `scale`"),
                );
                None
            }
            (None, None) => None,
        };
        let adjusts = scale.is_some() || at_least.is_some();
        if adjusts && flag {
            self.error(
                span,
                format!("{what} has a `flag`, and `scale` and `at_least` change the total: write them in a modifier of their own"),
            );
        }
        (scale, at_least, adjusts)
    }

    /// A modifier's `maximise`, which is only ever `true`, and changes the
    /// dice, not the total, so it is a modifier of its own (see A roll's
    /// dice maximised in docs/dsl/rolls.md).
    fn read_maximise(
        &mut self,
        file: u32,
        maximise: Option<&Attribute>,
        (other, span): (bool, Option<crate::diag::Span>),
        what: &str,
    ) -> bool {
        let Some(attr) = maximise else {
            return false;
        };
        let e = self.expr(file, Some(attr));
        match e {
            Some(Expr {
                kind: ExprKind::Bool(true),
                ..
            }) => {
                if other {
                    self.error(
                        span,
                        format!("{what} has `maximise`, which counts each die at its highest face: write it in a modifier of its own, without `flag`, `add`, `scale` or `at_least`"),
                    );
                }
                true
            }
            Some(e) => {
                self.diags.push(
                    Diagnostic::new(e.span, format!("{what} has `maximise` which is not `true`"))
                        .with_help("write `maximise = true`, or leave it out"),
                );
                false
            }
            None => false,
        }
    }

    pub(super) fn read_roll_modifier(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<RollModifierDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("roll modifier `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::ROLL_MODIFIER, None);
        let applies_to = r.attribute("applies_to");
        let holder = r.attribute("holder");
        let rolls = r.attribute("rolls");
        let when = r.attribute("when");
        let stacking = r.attribute("stacking");
        let flag = r.attribute("flag");
        let add = r.attribute("add");
        let tags = r.attribute("tags");
        let scale = r.attribute("scale");
        let round = r.attribute("round");
        let at_least = r.attribute("at_least");
        let maximise = r.attribute("maximise");
        r.finish(&mut self.diags);
        let tags = self.part_tags(file, tags, add.is_some(), &what);
        let span = self.span(file, block);
        let (scale, at_least, adjusts) =
            self.read_adjust(file, (scale, round, at_least), flag.is_some(), span, &what);
        let maximises = self.read_maximise(
            file,
            maximise,
            (flag.is_some() || add.is_some() || adjusts, span),
            &what,
        );

        if applies_to.is_none() {
            self.missing(
                file,
                block,
                "applies_to",
                format!("{what} needs `applies_to`"),
            );
        }
        let applies_to = self.reference(file, applies_to, &[Kind::EntityType]);
        let holder = self.holder(file, holder);
        if rolls.is_none() {
            self.missing(
                file,
                block,
                "rolls",
                format!("{what} needs `rolls`, the tags of the rolls it changes"),
            );
        }
        let rolls = self.roll_tag_list(file, rolls);
        let effect = match (flag, add) {
            (Some(f), None) => ModifierEffect::Flag(self.declared(file, f, Kind::RollFlag)?),
            (None, Some(a)) => {
                let e = self.expr(file, Some(a))?;
                if let ExprKind::String(text) = &e.kind
                    && let Err(message) = crate::dice::Addition::parse(text)
                {
                    self.error(e.span, message);
                }
                ModifierEffect::Add(e)
            }
            (None, None) if adjusts => ModifierEffect::Adjust,
            (None, None) if maximises => ModifierEffect::Maximise,
            _ => {
                self.error(
                    span,
                    format!("{what} needs `flag`, `add`, `scale` or `at_least`, or `maximise = true`, and not both `flag` and `add`"),
                );
                return None;
            }
        };
        Some(RollModifierDef {
            applies_to: applies_to?,
            holder,
            rolls,
            when: self.expr(file, when),
            stacking: match stacking {
                Some(s) => self.declared(file, s, Kind::Stacking),
                None => None,
            },
            rolls_by_source: false,
            effect,
            tags,
            scale,
            at_least,
            span,
            name,
        })
    }

    /// A modifier's `tags`: those of the part its `add` is, named in a list.
    /// A `flag` adds no part, so has none (see A roll's parts in docs/dsl/rolls.md).
    fn part_tags(
        &mut self,
        file: u32,
        tags: Option<&Attribute>,
        adds: bool,
        what: &str,
    ) -> Vec<String> {
        if let Some(attr) = tags
            && !adds
        {
            let span = self.span(file, attr);
            self.error(
                span,
                format!("{what} has `tags` but no `add`; tags say what an added part is"),
            );
            return Vec::new();
        }
        self.roll_tag_list(file, tags)
    }

    /// An `outcome`: grades in order, lowest first, and extras (see
    /// Outcomes in docs/dsl/rolls.md).
    /// A `clock`: its label, its segments, and who sees it (see Clocks in
    /// MVP36.md).
    pub(super) fn read_clock(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<crate::model::ClockDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("clock `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::CLOCK, None);
        let label = r.attribute("label");
        let segments = r.attribute("segments");
        let visible = r.attribute("visible");
        r.finish(&mut self.diags);
        let label = self.required_expr(file, label, block, "label", &what);
        let segments = self.required_expr(file, segments, block, "segments", &what);
        Some(crate::model::ClockDef {
            label: label?,
            segments: segments?,
            visible: self.expr(file, visible),
            span: self.span(file, block),
            name,
        })
    }

    pub(super) fn read_outcome(&mut self, file: u32, block: &Block) -> Option<OutcomeDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("outcome `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::OUTCOME, None);
        let label = r.attribute("label");
        let description = r.attribute("description");
        let default = r.attribute("default");
        let succeeds_from = r.attribute("succeeds_from");
        let grade_blocks = r.blocks("grade");
        let extra_blocks = r.blocks("extra");
        r.finish(&mut self.diags);
        let span = self.span(file, block);

        let mut grades: Vec<GradeDef> = Vec::new();
        for g in grade_blocks {
            let Some(grade) = self.nested_name(file, g) else {
                continue;
            };
            let mut r = Reader::new(file, &g.body, format!("grade `{grade}`"))
                .shaped(&shapes::GRADE, Some("outcome"));
            let label = r.attribute("label");
            let description = r.attribute("description");
            r.finish(&mut self.diags);
            let gspan = self.span(file, &g.labels[0]);
            if grades.iter().any(|x| x.name == grade) {
                self.error(
                    gspan,
                    format!("{what} already has a grade called `{grade}`"),
                );
                continue;
            }
            grades.push(GradeDef {
                label: self.string(file, label),
                description: self.string(file, description),
                span: gspan,
                name: grade,
            });
        }
        let mut extras: Vec<ExtraDef> = Vec::new();
        for x in extra_blocks {
            let Some(extra) = self.nested_name(file, x) else {
                continue;
            };
            let mut r = Reader::new(file, &x.body, format!("extra `{extra}`"))
                .shaped(&shapes::EXTRA, Some("outcome"));
            let ty = r.attribute("type");
            let label = r.attribute("label");
            let description = r.attribute("description");
            r.finish(&mut self.diags);
            let xspan = self.span(file, &x.labels[0]);
            if extras.iter().any(|e| e.name == extra) || grades.iter().any(|g| g.name == extra) {
                self.error(
                    xspan,
                    format!("{what} already has a grade or extra called `{extra}`"),
                );
                continue;
            }
            let number = match self.expr(file, ty) {
                None => false,
                Some(e) => match &e.kind {
                    ExprKind::Var(t) if t == "bool" => false,
                    ExprKind::Var(t) if t == "number" => true,
                    _ => {
                        self.error(e.span, "an extra's `type` is `bool` or `number`");
                        false
                    }
                },
            };
            extras.push(ExtraDef {
                number,
                label: self.string(file, label),
                description: self.string(file, description),
                span: xspan,
                name: extra,
            });
        }
        if grades.len() < 2 {
            self.diags.push(
                Diagnostic::new(span, format!("{what} needs two grades or more"))
                    .with_help("write them lowest first, e.g. `grade \"miss\" {}` then `grade \"hit\" {}`; a roll which only passes or fails can use `succeeds` instead"),
            );
        }
        let grade_named = |this: &mut Self, attr: Option<&Attribute>, key: &str| {
            let Some(attr) = attr else {
                this.missing(
                    file,
                    block,
                    key,
                    format!("{what} needs `{key}`, one of its grades"),
                );
                return None;
            };
            let e = this.expr(file, Some(attr))?;
            let found = match &e.kind {
                ExprKind::Var(g) => grades.iter().find(|x| &x.name == g).map(|x| x.name.clone()),
                _ => None,
            };
            if found.is_none() {
                let names: Vec<&str> = grades.iter().map(|g| g.name.as_str()).collect();
                this.diags.push(
                    Diagnostic::new(
                        e.span,
                        format!("`{key}` must be one of the grades of {what}"),
                    )
                    .with_help(format!("its grades are: {}", names.join(", "))),
                );
            }
            found
        };
        let default = grade_named(self, default, "default");
        let succeeds_from = grade_named(self, succeeds_from, "succeeds_from");
        Some(OutcomeDef {
            label: self.string(file, label),
            description: self.string(file, description),
            grades,
            extras,
            default: default?,
            succeeds_from: succeeds_from?,
            span,
            name,
        })
    }

    /// A `die`: its faces, each a number, a list of symbols, or both (see
    /// Dice in docs/dsl/dice.md).
    pub(super) fn read_die(&mut self, file: u32, block: &Block) -> Option<DieDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("die `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::DIE, None);
        let label = r.attribute("label");
        let description = r.attribute("description");
        let faces = r.attribute("faces");
        let tray = r.attribute("tray");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        let faces = self.required_expr(file, faces, block, "faces", &what)?;
        let ExprKind::Array(items) = &faces.kind else {
            self.error(
                faces.span,
                format!("{what}'s `faces` must be a list, e.g. [-1, 0, 1] or [[], [success]]"),
            );
            return None;
        };
        if items.len() < 2 {
            self.error(faces.span, format!("{what} needs two faces or more"));
        }
        let read: Vec<Option<Face>> = items.iter().map(|f| self.face(f)).collect();
        Some(DieDef {
            label: self.string(file, label),
            description: self.string(file, description),
            faces: read.into_iter().collect::<Option<Vec<Face>>>()?,
            tray: tray.is_none() || self.bool(file, tray),
            span,
            name,
        })
    }

    /// One face of a die: a whole number, a list of symbols, or both, as
    /// `{ value = 1, symbols = [marvel] }`.
    fn face(&mut self, e: &Expr) -> Option<Face> {
        let help = "a face is a whole number, e.g. -1, a list of symbols, e.g. [success, advantage], or both, e.g. { value = 1, symbols = [marvel] }";
        match &e.kind {
            ExprKind::Array(items) => Some(Face {
                value: None,
                symbols: self.symbols(items)?,
            }),
            ExprKind::Object(fields) => {
                let mut face = Face {
                    value: None,
                    symbols: Vec::new(),
                };
                for (key, v) in fields {
                    match (key.as_str(), &v.kind) {
                        ("value", _) => face.value = Some(self.face_number(v)?),
                        ("symbols", ExprKind::Array(items)) => {
                            face.symbols = self.symbols(items)?
                        }
                        _ => {
                            self.diags.push(
                                Diagnostic::new(v.span, format!("a face has no `{key}`"))
                                    .with_help(help),
                            );
                            return None;
                        }
                    }
                }
                Some(face)
            }
            ExprKind::Var(name) => {
                self.error(
                    e.span,
                    format!("a face's symbols are written as a list, even one: `[{name}]`"),
                );
                None
            }
            _ => Some(Face {
                value: Some(self.face_number(e)?),
                symbols: Vec::new(),
            }),
        }
    }

    fn face_number(&mut self, e: &Expr) -> Option<i64> {
        let n = match &e.kind {
            ExprKind::Number(n) => n.to_int(),
            ExprKind::Unary(crate::expr::UnaryOp::Neg, inner) => match &inner.kind {
                ExprKind::Number(n) => n.to_int().map(|n| -n),
                _ => None,
            },
            _ => None,
        };
        match n {
            Some(n) if (-MOST_FACE..=MOST_FACE).contains(&n) => Some(n),
            _ => {
                self.diags.push(
                    Diagnostic::new(e.span, "a face's number must be a whole number from -1000 to 1000")
                        .with_help("a face is a whole number, e.g. -1, a list of symbols, e.g. [success, advantage], or both, e.g. { value = 1, symbols = [marvel] }"),
                );
                None
            }
        }
    }

    /// Symbols named on a face, each declared. One shown twice is written
    /// twice, e.g. [threat, threat].
    fn symbols(&mut self, items: &[Expr]) -> Option<Vec<String>> {
        let named: Vec<Option<String>> = items
            .iter()
            .map(|i| self.declared_expr(i, Kind::Symbol))
            .collect();
        named.into_iter().collect()
    }

    /// A `roll_tag` or `roll_flag`: a name, and what the page calls it.
    pub(super) fn read_name_def(&mut self, file: u32, block: &Block) -> NameDef {
        let name = label_text(&block.labels[0]).to_string();
        let shape = match block.ident.as_str() {
            "roll_flag" => &shapes::ROLL_FLAG,
            "group" => &shapes::GROUP,
            "symbol" => &shapes::SYMBOL,
            _ => &shapes::ROLL_TAG,
        };
        let mut r = Reader::new(
            file,
            &block.body,
            format!("{} `{name}`", block.ident.as_str()),
        )
        .shaped(shape, None);
        let label = r.attribute("label");
        r.finish(&mut self.diags);
        NameDef {
            label: self.string(file, label),
            span: self.span(file, &block.labels[0]),
            name,
        }
    }

    /// A list of roll tags, by name, e.g. a roll modifier's `rolls`.
    pub(super) fn roll_tag_list(&mut self, file: u32, attr: Option<&Attribute>) -> Vec<String> {
        let Some(e) = self.expr(file, attr) else {
            return Vec::new();
        };
        let ExprKind::Array(items) = &e.kind else {
            self.error(e.span, "expected a list of roll tags, e.g. [attack, skill]");
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| self.declared_expr(item, Kind::RollTag))
            .collect()
    }

    /// A roll tag or flag, by its bare name or in full.
    pub(super) fn declared(&mut self, file: u32, attr: &Attribute, kind: Kind) -> Option<String> {
        let e = self.expr(file, Some(attr))?;
        self.declared_expr(&e, kind)
    }

    pub(super) fn declared_expr(&mut self, e: &Expr, kind: Kind) -> Option<String> {
        if let ExprKind::String(text) = &e.kind {
            self.not_text(e, text, kind);
            return None;
        }
        self.resolve_expr(e, &[kind])
    }

    fn not_text(&mut self, e: &Expr, text: &str, kind: Kind) {
        let block = kind.prefix().unwrap_or_default();
        self.diags.push(
            Diagnostic::new(
                e.span,
                format!("a {} is named, not written as text", kind.noun()),
            )
            .with_help(format!(
                "write `{text}` without quotes, and declare it with `{block} \"{text}\" {{}}`"
            )),
        );
    }

    /// In a roll's `tags`, names each tag written bare in a list in full, as
    /// `roll_tag.<name>`, so the rest of the expression can use it, and
    /// refuses tags written as text.
    pub(super) fn name_roll_tags(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Array(items) => {
                for item in items {
                    match &item.kind {
                        ExprKind::Var(name) if !super::is_root_name(name) => {
                            let name = name.clone();
                            if self
                                .resolve_name(&name, item.span, &[Kind::RollTag])
                                .is_some()
                            {
                                item.kind = ExprKind::GetAttr(
                                    Box::new(Expr {
                                        kind: ExprKind::Var("roll_tag".into()),
                                        span: item.span,
                                    }),
                                    name,
                                );
                            }
                        }
                        ExprKind::String(text) => {
                            let text = text.clone();
                            self.not_text(item, &text, Kind::RollTag);
                        }
                        ExprKind::Number(_) | ExprKind::Bool(_) | ExprKind::Null => {
                            self.error(item.span, "expected a roll tag, e.g. [attack]");
                        }
                        _ if roll_tag_of(item).is_some() => {
                            // Written in full, so it is checked here, as the
                            // list is not checked again.
                            self.resolve_expr(item, &[Kind::RollTag]);
                        }
                        _ => self.name_roll_tags(item),
                    }
                }
            }
            ExprKind::Call(_, args) => {
                for a in args {
                    self.name_roll_tags(a);
                }
            }
            ExprKind::Cond(_, a, b) => {
                self.name_roll_tags(a);
                self.name_roll_tags(b);
            }
            _ => {}
        }
    }
}

/// The tag an item of a roll's `tags` names, once named in full.
fn roll_tag_of(e: &Expr) -> Option<String> {
    match e.path() {
        Some(("roll_tag", rest)) if rest.len() == 1 => Some(rest[0].to_string()),
        _ => None,
    }
}
