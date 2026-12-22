//! Reading a game system's `choice_process` block (see Creation in docs/engine/characters.md).

use std::collections::BTreeSet;

use hcl_edit::structure::{Attribute, Block, Structure};

use super::reader::{Reader, label_text};
use super::{Blocks, Kind, Loader};
use crate::decimal::Decimal;
use crate::diag::{Diagnostic, Span};
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AssignOption, AssignStep, BudgetDef, ChoiceProcessDef, ChooseStep, EditPolicy, MAX_MULTILINE,
    OnEdit, PictureStep, Revisit, RollStep, StepDef, StepKind, StepMode, Unspent, is_art_file,
};
use crate::shapes;

const CHOOSE: &[&str] = &["choose", "advance", "forget"];
/// The keys a `choose` or `advance` step is read from.
struct ChooseKeys<'a> {
    to: Option<&'a Attribute>,
    from: Option<&'a Attribute>,
    ready: Option<&'a Attribute>,
    source: Option<&'a Attribute>,
    all: Option<&'a Attribute>,
    min: Option<&'a Attribute>,
    max: Option<&'a Attribute>,
    cost: Option<&'a Attribute>,
    requires: &'a [&'a Block],
    group: Option<&'a Attribute>,
    offered: Option<&'a Attribute>,
    default: Option<&'a Attribute>,
    repeat: Option<&'a Attribute>,
    count: Option<&'a Attribute>,
    companion: Option<&'a Attribute>,
}

const WHICH: &str = "says which options a `choose` step takes";

/// The keys of a step which only some kinds of step have: the key, those
/// kinds, and what it does. Any other key is on every step.
const STEP_KEYS: &[(&str, &[&str], &str)] = &[
    ("attribute", &["text", "roll"], "is what the step writes"),
    (
        "max_length",
        &["text"],
        "is how long a `text` step's answer may be",
    ),
    (
        "required",
        &["text"],
        "says whether a `text` step may be left empty",
    ),
    (
        "multiline",
        &["text"],
        "says whether a `text` step's answer may have several lines",
    ),
    (
        "min",
        &["assign", "choose", "forget"],
        "is the least the step gives or takes",
    ),
    (
        "max",
        &["assign", "choose", "forget"],
        "is the most the step gives or takes",
    ),
    (
        "step_by",
        &["assign"],
        "is how far an `assign` step's `+` and `-` move",
    ),
    (
        "values",
        &["assign"],
        "are the values an `assign` step hands out",
    ),
    ("suggest", &["assign"], "is what an `assign` step suggests"),
    (
        "format",
        &["assign"],
        "is how an `assign` step writes its values",
    ),
    (
        "option",
        &["assign"],
        "is what an `assign` step gives values to",
    ),
    (
        "cost",
        &["assign", "choose", "advance"],
        "is what the step's choices spend",
    ),
    ("from", CHOOSE, "is what a `choose` step offers"),
    ("to", CHOOSE, "is where a `choose` step puts what is chosen"),
    (
        "source",
        CHOOSE,
        "is what a `choose` step's abilities come from",
    ),
    (
        "ready",
        CHOOSE,
        "says whether a `choose` step readies what it chooses",
    ),
    (
        "filter_by",
        CHOOSE,
        "groups the options a `choose` step offers",
    ),
    ("require", CHOOSE, "is what a `choose` step's options need"),
    ("where", CHOOSE, WHICH),
    (
        "default",
        CHOOSE,
        "says which options a `choose` step has chosen until the player chooses",
    ),
    ("all", CHOOSE, WHICH),
    ("count", CHOOSE, WHICH),
    (
        "repeat",
        CHOOSE,
        "lets a `choose` step take one option more than once",
    ),
    (
        "companion",
        CHOOSE,
        "says whether a `choose` step makes companions",
    ),
    (
        "on",
        &["roll"],
        "is the companion step whose companion a `roll` step rolls for",
    ),
    (
        "also",
        &["roll"],
        "are the other attributes a `roll` step sets to its total",
    ),
    ("dice", &["roll"], "are what a `roll` step rolls"),
    ("unit", &["roll"], "is what a `roll` step's total counts"),
    ("because", &["roll"], "is why a `roll` step rolls"),
    (
        "rerolls",
        &["roll"],
        "is how often a `roll` step may roll again",
    ),
    ("times", &["roll"], "is how often a `roll` step rolls"),
    (
        "order",
        &["roll"],
        "is how a `roll` step with `times` orders its totals",
    ),
    (
        "art",
        &["picture"],
        "is the pictures of the game system a `picture` step offers",
    ),
    (
        "of",
        &["picture"],
        "is whose pictures a `picture` step offers",
    ),
];

impl Loader {
    /// A game system has at most one process which creates, and one which
    /// advances (see Advancement in docs/engine/characters.md).
    pub(super) fn read_choice_processes(
        &mut self,
        blocks: &Blocks,
    ) -> (Option<ChoiceProcessDef>, Option<ChoiceProcessDef>) {
        let mut creation = None;
        let mut advancement = None;
        for (file, block) in blocks {
            let Some(p) = self.read_choice_process(*file, block) else {
                continue;
            };
            let (slot, what) = if p.advances {
                (&mut advancement, "an advancement, with `advances`")
            } else {
                (&mut creation, "a `choice_process` which creates")
            };
            if slot.is_some() {
                let span = self.span(*file, *block);
                self.error(span, format!("a game system has at most one {what}"));
                continue;
            }
            *slot = Some(p);
        }
        (creation, advancement)
    }

    fn read_choice_process(&mut self, file: u32, block: &Block) -> Option<ChoiceProcessDef> {
        let name = label_text(block.labels.first()?).to_string();
        let what = format!("choice process `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::CHOICE_PROCESS, None);
        let label = r.attribute("label");
        let creates = r.attribute("creates");
        let advances = r.attribute("advances");
        let approval = r.attribute("approval");
        let available = r.attribute("available");
        let level = r.attribute("level");
        let sheet = r.attribute("sheet");
        let sheet_pages = r.attribute("sheet_pages");
        let budgets = r.blocks("budget");
        let steps = r.blocks("step");
        let finishes = r.blocks("finish");
        let on_edits = r.blocks("on_edit");
        r.finish(&mut self.diags);
        for (key, attr) in [("sheet", sheet), ("label", label)] {
            if attr.is_none() {
                self.missing(file, block, key, format!("{what} needs `{key}`"));
            }
        }
        if creates.is_some() == advances.is_some() {
            self.missing(
                file,
                block,
                "creates",
                format!("{what} needs `creates`, for creation, or `advances`, for an advancement, and not both"),
            );
        }
        let made = creates.or(advances);
        for (key, attr) in [("approval", approval), ("available", available)] {
            if attr.is_some() && advances.is_none() {
                let span = attr.and_then(|a| self.span(file, a));
                self.error(span, format!("{what} has `{key}`, which only an advancement, with `advances`, has: creating a character needs no level"));
            }
        }
        if level.is_some() && advances.is_some() {
            let span = level.and_then(|a| self.span(file, a));
            self.error(span, format!("{what} has `level`, which only a `choice_process` which creates has: a level gained is not asked for"));
        }
        let level = if advances.is_none() {
            level.and_then(|a| self.target(file, Some(a), block, &what))
        } else {
            None
        };
        let gm_approves = self
            .keyword(file, approval, "approval", &[("none", false), ("gm", true)])
            .unwrap_or(false);
        if finishes.len() > 1 {
            let span = self.span(file, finishes[1]);
            self.error(span, "a choice process has at most one `finish` block");
        }
        let finish = finishes.first().map_or_else(Vec::new, |b| {
            let mut r = Reader::new(file, &b.body, "the `finish` block")
                .shaped(&shapes::FINISH, Some("choice_process"));
            let rest = r.remaining_attributes();
            r.finish(&mut self.diags);
            rest.iter()
                .filter_map(|a| Some((a.key.as_str().to_string(), self.expr(file, Some(a))?)))
                .collect()
        });
        if on_edits.len() > 1 {
            let span = self.span(file, on_edits[1]);
            self.error(span, "a choice process has at most one `on_edit` block");
        }
        let on_edit = on_edits
            .first()
            .map_or_else(Vec::new, |b| self.read_on_edit(file, b));
        let budgets = budgets
            .iter()
            .filter_map(|b| self.read_budget(file, b))
            .collect();
        let steps = steps
            .iter()
            .filter_map(|b| self.read_step(file, b))
            .collect();
        Some(ChoiceProcessDef {
            label: self.string(file, label)?,
            creates: self.reference(file, made, &[Kind::EntityType])?,
            advances: advances.is_some(),
            gm_approves,
            available: self.expr(file, available),
            level,
            sheet: self.reference(file, sheet, &[Kind::View, Kind::Sheet])?,
            sheet_pages: match self.expr(file, sheet_pages) {
                None => Vec::new(),
                Some(Expr {
                    kind: ExprKind::Array(items),
                    ..
                }) => items
                    .iter()
                    .filter_map(|i| match i.path() {
                        Some((name, rest)) if rest.is_empty() => Some(name.to_string()),
                        _ => {
                            self.error(
                                i.span,
                                "each of `sheet_pages` is the name of a page, e.g. `character`",
                            );
                            None
                        }
                    })
                    .collect(),
                Some(e) => {
                    self.error(
                        e.span,
                        "`sheet_pages` is a list of the sheet's pages, e.g. `[character, spells]`",
                    );
                    Vec::new()
                }
            },
            budgets,
            steps,
            finish,
            on_edit,
            span: self.span(file, block),
            name,
        })
    }

    /// `on_edit { COIN = "keep" }`: how an edit meets each attribute.
    fn read_on_edit(&mut self, file: u32, block: &Block) -> Vec<OnEdit> {
        let mut r = Reader::new(file, &block.body, "the `on_edit` block")
            .shaped(&shapes::ON_EDIT, Some("choice_process"));
        let rest = r.remaining_attributes();
        r.finish(&mut self.diags);
        let mut out = Vec::new();
        for a in rest {
            let words = [
                ("add", EditPolicy::Add),
                ("replace", EditPolicy::Replace),
                ("keep", EditPolicy::Keep),
                ("raise", EditPolicy::Raise),
            ];
            let Some(policy) = self.keyword(file, Some(a), a.key.as_str(), &words) else {
                continue;
            };
            out.push(OnEdit {
                attribute: a.key.as_str().to_string(),
                policy,
                span: self.span(file, a),
            });
        }
        out
    }

    fn read_budget(&mut self, file: u32, block: &Block) -> Option<BudgetDef> {
        let id = self.nested_name(file, block)?;
        let what = format!("budget `{id}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::BUDGET, Some("choice_process"));
        let label = r.attribute("label");
        let short = r.attribute("short");
        let help = r.attribute("help");
        let unit = r.attribute("unit");
        let units = r.attribute("units");
        let total = r.attribute("total");
        let when = r.attribute("when");
        let show = r.attribute("show");
        let unspent = r.attribute("unspent");
        r.finish(&mut self.diags);
        let words = [
            ("must_spend", Unspent::MustSpend),
            ("lost", Unspent::Lost),
            ("carried", Unspent::Carried),
        ];
        let unspent = self
            .keyword(file, unspent, "unspent", &words)
            .unwrap_or(Unspent::Lost);
        let unit = self.string(file, unit).unwrap_or_else(|| "point".into());
        let units = self
            .string(file, units)
            .unwrap_or_else(|| format!("{unit}s"));
        Some(BudgetDef {
            label: self.string(file, label).unwrap_or_else(|| id.clone()),
            short: self.expr(file, short),
            help: self.expr(file, help),
            unit,
            units,
            total: self.required_expr(file, total, block, "total", &what)?,
            when: self.expr(file, when),
            show: self.expr(file, show),
            unspent,
            span: self.span(file, block),
            id,
        })
    }

    fn read_step(&mut self, file: u32, block: &Block) -> Option<StepDef> {
        let id = self.nested_name(file, block)?;
        let what = format!("step `{id}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::STEP, Some("choice_process"));
        let kind = r.attribute("kind");
        let label = r.attribute("label");
        let short = r.attribute("short");
        let help = r.attribute("help");
        let when = r.attribute("when");
        let attribute = r.attribute("attribute");
        let max_length = r.attribute("max_length");
        let required = r.attribute("required");
        let multiline = r.attribute("multiline");
        let min = r.attribute("min");
        let max = r.attribute("max");
        let step_by = r.attribute("step_by");
        let values = r.attribute("values");
        let suggest = r.attribute("suggest");
        let cost = r.attribute("cost");
        let from = r.attribute("from");
        let to = r.attribute("to");
        let source = r.attribute("source");
        let ready = r.attribute("ready");
        let group = r.attribute("filter_by");
        let offered = r.attribute("where");
        let default = r.attribute("default");
        let all = r.attribute("all");
        let repeat = r.attribute("repeat");
        let count = r.attribute("count");
        let companion = r.attribute("companion");
        let on = r.attribute("on");
        let also = r.attribute("also");
        let dice = r.attribute("dice");
        let unit = r.attribute("unit");
        let because = r.attribute("because");
        let rerolls = r.attribute("rerolls");
        let times = r.attribute("times");
        let order = r.attribute("order");
        let options = r.blocks("option");
        let requires = r.blocks("require");
        let fills = r.attribute("group");
        let format = r.attribute("format");
        let revisit = r.attribute("revisit");
        let art = r.attribute("art");
        let of = r.attribute("of");
        r.finish(&mut self.diags);
        let fills = self.string(file, fills);
        let revisit = self.read_revisit(file, revisit);
        let span = self.span(file, block);
        let kind = match self.string(file, kind).as_deref() {
            Some("text") => {
                let multiline = self.bool(file, multiline);
                StepKind::Text {
                    attribute: self.target(file, attribute, block, &what)?,
                    max_length: match max_length {
                        Some(a) => self.count(file, a, "`max_length` must be 0 or more")?,
                        None if multiline => MAX_MULTILINE,
                        None => 100,
                    },
                    required: required.is_none() || self.bool(file, required),
                    multiline,
                }
            }
            Some("assign") => StepKind::Assign(AssignStep {
                options: options
                    .iter()
                    .filter_map(|b| self.read_assign_option(file, b))
                    .collect(),
                min: self.required_expr(file, min, block, "min", &what)?,
                max: self.required_expr(file, max, block, "max", &what)?,
                step_by: self.expr(file, step_by).unwrap_or(Expr {
                    kind: ExprKind::Number(crate::decimal::Decimal::from_int(1)?),
                    span: None,
                }),
                values: self.expr(file, values),
                cost: self.costs(file, cost),
                suggest: self.expr(file, suggest),
                format: self.format(file, format),
                span,
            }),
            Some(kind @ ("choose" | "advance" | "forget")) => self.read_choose(
                file,
                block,
                &what,
                span,
                kind,
                ChooseKeys {
                    to,
                    from,
                    ready,
                    source,
                    all,
                    min,
                    max,
                    cost,
                    requires: &requires,
                    group,
                    offered,
                    default,
                    repeat,
                    count,
                    companion,
                },
            )?,
            Some("roll") => StepKind::Roll(RollStep {
                dice: self.required_expr(file, dice, block, "dice", &what)?,
                attribute: self.target(file, attribute, block, &what)?,
                unit: self.string(file, unit).unwrap_or_default(),
                because: self.expr(file, because),
                rerolls: match rerolls {
                    Some(a) => self.count(file, a, "`rerolls` must be 0 or more")?,
                    None => 0,
                },
                times: self.roll_times(file, times)?,
                in_order: self.roll_order(file, order, times),
                on: self.string(file, on),
                also: self.roll_also(file, also),
                span,
            }),
            Some("picture") => StepKind::Picture,
            _ => {
                self.error(
                    span,
                    format!("{what} needs `kind`: \"text\", \"assign\", \"choose\", \"advance\", \"forget\", \"roll\" or \"picture\""),
                );
                return None;
            }
        };
        self.check_step_kind(file, block, &what, &kind, span);
        Some(StepDef {
            label: self.string(file, label).unwrap_or_else(|| id.clone()),
            short: self.expr(file, short),
            help: self.expr(file, help),
            when: self.expr(file, when),
            pictures: match kind {
                StepKind::Picture => self.read_picture_offers(file, art, of),
                _ => None,
            },
            kind,
            group: fills,
            revisit,
            span,
            id,
        })
    }

    /// What a `picture` step offers of the game system's own: the files of
    /// its `art` folder it names, which must be there, and the entities whose
    /// pictures it offers (see The game's own pictures in docs/dsl/choice-processes.md).
    fn read_picture_offers(
        &mut self,
        file: u32,
        art: Option<&Attribute>,
        of: Option<&Attribute>,
    ) -> Option<PictureStep> {
        let mut offers = PictureStep::default();
        if let Some(a) = art
            && let Some(e) = self.expr(file, Some(a))
        {
            let span = e.span;
            for name in self.names(&e, "`art`").into_iter().flatten() {
                if !is_art_file(&name) {
                    self.error(
                        span,
                        format!("`art` names files in the `art` folder, e.g. `halfling.webp`, and `{name}` is not one"),
                    );
                } else if let Some(folder) = self.art_folder(file)
                    && !folder.join(&name).is_file()
                {
                    self.error(
                        span,
                        format!("`art` names `{name}`, which the game does not ship: there is no such file in {}", folder.display()),
                    );
                }
                if offers.art.contains(&name) {
                    self.error(span, format!("`art` names `{name}` twice"));
                } else {
                    offers.art.push(name);
                }
            }
        }
        offers.of = self.expr(file, of);
        (!offers.art.is_empty() || offers.of.is_some()).then_some(offers)
    }

    /// When a step may be gone back to.
    fn read_revisit(&mut self, file: u32, revisit: Option<&Attribute>) -> Revisit {
        let words = [
            ("always", Revisit::Always),
            ("gm", Revisit::Gm),
            ("never", Revisit::Never),
        ];
        self.keyword(file, revisit, "revisit", &words)
            .unwrap_or(Revisit::Always)
    }

    /// The other attributes a `roll` step sets: `also = [self.MAX_HP]`.
    fn roll_also(&mut self, file: u32, also: Option<&Attribute>) -> Vec<String> {
        let Some(e) = self.expr(file, also) else {
            return Vec::new();
        };
        let ExprKind::Array(items) = &e.kind else {
            self.error(
                e.span,
                "`also` is a list of attributes of the character, e.g. `[self.MAX_HP]`",
            );
            return Vec::new();
        };
        let mut names = Vec::new();
        for item in items {
            match item.path() {
                Some(("self", rest)) if rest.len() == 1 => names.push(rest[0].to_string()),
                _ => self.error(
                    item.span,
                    "`also` is a list of attributes of the character, e.g. `[self.MAX_HP]`",
                ),
            }
        }
        names
    }

    /// `order = "rolled"` keeps a `roll` step's totals in the order thrown,
    /// and `"highest"`, the default, puts the highest first. It is for a
    /// step with `times`.
    fn roll_order(
        &mut self,
        file: u32,
        order: Option<&Attribute>,
        times: Option<&Attribute>,
    ) -> bool {
        let Some(a) = order else {
            return false;
        };
        let span = self.span(file, a);
        if times.is_none() {
            self.error(span, "`order` is for a step which rolls `times`");
        }
        match self.string(file, Some(a)).as_deref() {
            Some("rolled") => true,
            Some("highest") => false,
            _ => {
                self.error(span, "`order` is \"highest\" (the default) or \"rolled\"");
                false
            }
        }
    }

    /// How many times a `roll` step rolls: `Some(None)` if it says nothing,
    /// and `None` if what it says cannot be read.
    fn roll_times(&mut self, file: u32, times: Option<&Attribute>) -> Option<Option<u64>> {
        let Some(a) = times else {
            return Some(None);
        };
        match self.count(file, a, "`times` must be from 1 to 100")? {
            0 | 101.. => {
                let span = self.span(file, a);
                self.error(span, "`times` must be from 1 to 100");
                Some(None)
            }
            n => Some(Some(n)),
        }
    }

    /// What a step holds besides what its kind takes, and a `choose` which
    /// readies all it offers.
    fn check_step_kind(
        &mut self,
        file: u32,
        block: &Block,
        what: &str,
        kind: &StepKind,
        span: Option<Span>,
    ) {
        let kind_name = match kind {
            StepKind::Text { .. } => "text",
            StepKind::Assign(_) => "assign",
            StepKind::Choose(c) if c.advances() => "advance",
            StepKind::Choose(c) if c.forgets() => "forget",
            StepKind::Choose(_) => "choose",
            StepKind::Roll(_) => "roll",
            StepKind::Picture => "picture",
        };
        self.stray_step_keys(file, block, what, kind_name);
        if let StepKind::Choose(c) = kind
            && c.all
            && c.readies()
        {
            self.error(
                span,
                format!("{what} has `all` and `ready`: readying all there is needs no step"),
            );
        }
    }

    /// Reads a `choose` or `advance` step, from the keys it has.
    fn read_choose(
        &mut self,
        file: u32,
        block: &Block,
        what: &str,
        span: Option<Span>,
        kind: &str,
        keys: ChooseKeys<'_>,
    ) -> Option<StepKind> {
        let ChooseKeys {
            to,
            from,
            ready,
            source,
            all,
            min,
            max,
            cost,
            requires,
            group,
            offered,
            default,
            repeat,
            count,
            companion,
        } = keys;
        let advance = kind == "advance";
        let forget = kind == "forget";
        if advance && to.is_none() {
            self.error(
                span,
                format!(
                    "{what} is an `advance` step, so it needs `to`: where the classes are held"
                ),
            );
        }
        let from_type = self
            .reference(file, from, &[Kind::EntityType])
            .or_else(|| {
                self.error(span, format!("{what} needs `from`, an entity type"));
                None
            })?;
        // Without `to`, what is chosen is learnt, or with `ready`,
        // readied: `from` must be an Ability Kind, which the checker
        // says (see Abilities chosen as a character is made in docs/engine/characters.md). With `ready` and a `source`, it is
        // learnt and readied (see Advancement in docs/engine/characters.md).
        let ready = ready.is_some() && self.bool(file, ready);
        let companion = companion.is_some() && self.bool(file, companion);
        if companion {
            // What is made is not put anywhere, learnt or readied
            for (key, present) in [
                ("to", to.is_some()),
                ("ready", ready),
                ("source", source.is_some()),
            ] {
                if present {
                    self.error(
                        span,
                        format!("{what} makes companions, so it has no `{key}`: what is chosen is made, commanded by the character, and goes where it goes"),
                    );
                }
            }
            if advance || forget {
                self.error(
                    span,
                    format!("{what} makes companions, so it is a `choose` step"),
                );
            }
        }
        let learn = to.is_none() && !companion && (!ready || source.is_some());
        let flags = ChooseStep::flags_of(match (advance, forget, learn, ready) {
            (true, _, _, _) => StepMode::Advance,
            (_, true, _, _) => StepMode::Forget,
            (_, _, true, true) => StepMode::LearnReady,
            (_, _, true, false) => StepMode::Learn,
            (_, _, false, true) if to.is_none() => StepMode::Ready,
            _ => StepMode::Place,
        });
        let places = to.is_some() || companion;
        let takes_all = all.is_some() && self.bool(file, all);
        if forget {
            // What is taken away is what the character has, so nothing is
            // put anywhere, bought, or taken more than once
            for (key, present) in [
                ("to", to.is_some()),
                ("ready", ready),
                ("all", takes_all),
                ("default", default.is_some()),
                ("repeat", repeat.is_some()),
                ("count", count.is_some()),
            ] {
                if present {
                    self.error(
                        span,
                        format!("{what} is a `forget` step, which has no `{key}`: it takes away what the character has learnt, as many as `min` and `max` say"),
                    );
                }
            }
        }
        if ready && to.is_some() {
            self.error(
                span,
                format!("{what} has `ready`, so it has no `to`: it readies abilities, which are learnt, not held"),
            );
        }
        Some(StepKind::Choose(ChooseStep {
            to: if to.is_none() {
                from_type.clone()
            } else {
                self.target(file, to, block, what)?
            },
            from: from_type,
            learn: flags.0,
            ready: flags.1,
            advance: flags.2,
            forget: flags.3,
            companion,
            source: self.expr(file, source),
            // An `advance` step chooses one: the class gaining the level
            min: if advance {
                whole(1)
            } else {
                self.expr(file, min).unwrap_or_else(|| whole(0))
            },
            max: if advance {
                whole(1)
            } else {
                self.expr(file, max).unwrap_or_else(|| whole(1))
            },
            cost: self.costs(file, cost),
            requires: self.read_requires(file, requires),
            group: self.expr(file, group),
            offered: self.expr(file, offered),
            default: {
                // Only a step which puts what it chooses in a slot or
                // container has a choice to start with
                if default.is_some() && (takes_all || advance || ready || to.is_none()) {
                    self.error(span, format!("{what} has `default`, which only a step choosing things to place, with `to` and without `all`, can have"));
                }
                self.expr(file, default).map(Box::new)
            },
            all: takes_all,
            repeat: {
                let repeat = repeat.is_some() && self.bool(file, repeat);
                // Learning, readying or advancing twice means nothing
                if repeat && (advance || ready || !places) {
                    self.error(span, format!("{what} has `repeat`, which only a step choosing things to place, with `to`, or companions can have"));
                }
                repeat
            },
            count: {
                // Taking several of one only means something for a
                // step taking all it offers, into a slot or container
                if count.is_some() && (!takes_all || advance || ready || !places) {
                    self.error(span, format!("{what} has `count`, which only a step with `all` and `to` (or companions) can have: how many of each option it takes"));
                }
                self.expr(file, count)
            },
            rules: Vec::new(),
            span,
        }))
    }

    /// Reports each key of a step which its kind has no use for, once for each
    /// key: every key is read whatever the kind, so it would otherwise be
    /// dropped without a word.
    fn stray_step_keys(&mut self, file: u32, block: &Block, what: &str, kind: &str) {
        let mut reported = BTreeSet::new();
        for s in block.body.iter() {
            let (name, span) = match s {
                Structure::Attribute(a) => (a.key.as_str(), self.span(file, a)),
                Structure::Block(b) => (b.ident.as_str(), self.span(file, b)),
            };
            let Some((_, kinds, does)) = STEP_KEYS.iter().find(|(k, _, _)| *k == name) else {
                continue;
            };
            if kinds.contains(&kind) || !reported.insert(name) {
                continue;
            }
            let kinds = kinds
                .iter()
                .map(|k| format!("`{k}`"))
                .collect::<Vec<_>>()
                .join(" or ");
            let a = if kinds.starts_with("`a") { "an" } else { "a" };
            self.error(
                span,
                format!(
                    "`{name}` {does}, so only {a} {kinds} step has it, not {what}, a `{kind}` step"
                ),
            );
        }
    }

    fn read_assign_option(&mut self, file: u32, block: &Block) -> Option<AssignOption> {
        let attribute = self.nested_name(file, block)?;
        let mut r = Reader::new(file, &block.body, format!("option `{attribute}`"))
            .shaped(&shapes::OPTION, Some("step"));
        let label = r.attribute("label");
        let short = r.attribute("short");
        let when = r.attribute("when");
        let requires = r.blocks("require");
        r.finish(&mut self.diags);
        Some(AssignOption {
            when: self.expr(file, when),
            attribute,
            label: self.expr(file, label),
            short: self.expr(file, short),
            requires: self.read_requires(file, &requires),
            span: self.span(file, block),
        })
    }

    /// `self.BRAWN` or `self.weapon`: what a step writes to, or a process's
    /// `level`.
    fn target(
        &mut self,
        file: u32,
        attr: Option<&Attribute>,
        block: &Block,
        what: &str,
    ) -> Option<String> {
        let key = match attr.map(|a| a.key.as_str()) {
            Some("to") => "to",
            Some("level") => "level",
            _ => "attribute",
        };
        let e = self.required_expr(file, attr, block, key, what)?;
        match e.path() {
            Some(("self", rest)) if rest.len() == 1 => Some(rest[0].to_string()),
            _ => {
                self.error(
                    e.span,
                    format!("`{key}` must be of the character, e.g. `self.NAME`"),
                );
                None
            }
        }
    }

    /// `cost = { skill_points = skill_cost(this.value) }`
    fn costs(&mut self, file: u32, attr: Option<&Attribute>) -> Vec<(String, Expr)> {
        match self.expr(file, attr) {
            None => Vec::new(),
            Some(Expr {
                kind: ExprKind::Object(fields),
                ..
            }) => fields,
            Some(e) => {
                self.error(
                    e.span,
                    "`cost` says what each budget pays, e.g. `{ coin = 3 }`",
                );
                Vec::new()
            }
        }
    }
}

/// A whole number, as an expression, for a value left out.
fn whole(n: i64) -> Expr {
    Expr {
        kind: ExprKind::Number(Decimal::from_int(n).unwrap_or(Decimal::ZERO)),
        span: None,
    }
}

impl Loader {
    /// A scenario's `character_rule`s, put on the steps of the game's
    /// character maker they are about: a `prefer` is kept on the step for
    /// the maker to mark, and a `require` is kept there too and added to the
    /// step's own `require`s, so everything which refuses an option refuses
    /// it, with the scenario's reason (see Characters fitting a scenario in
    /// docs/dsl/scenarios.md).
    pub(super) fn read_character_rules(
        &mut self,
        blocks: &Blocks,
        creation: &mut Option<ChoiceProcessDef>,
        has_scenario: bool,
    ) {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for (file, block) in blocks {
            let (file, block) = (*file, *block);
            let Some(name) = block.labels.first().map(|l| label_text(l).to_string()) else {
                continue;
            };
            let what = format!("character rule `{name}`");
            let mut r =
                Reader::new(file, &block.body, what.clone()).shaped(&shapes::CHARACTER_RULE, None);
            let step = r.attribute("step");
            let require = r.attribute("require");
            let prefer = r.attribute("prefer");
            let reason = r.attribute("reason");
            r.finish(&mut self.diags);
            let span = self.span(file, block);
            if !seen.insert(name.clone()) {
                self.error(
                    span,
                    format!("{what} is there twice: each character rule has a name of its own"),
                );
                continue;
            }
            if !has_scenario {
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("{what} is in a game system: a character rule is a scenario's"),
                    )
                    .with_help("what a scenario asks of its characters is written in the scenario's folder"),
                );
                continue;
            }
            if step.is_none() {
                self.missing(
                    file,
                    block,
                    "step",
                    format!("{what} needs `step`, the step of making a character it is about, e.g. `step = \"species\"`"),
                );
            }
            if reason.is_none() {
                self.missing(
                    file,
                    block,
                    "reason",
                    format!("{what} needs `reason`, what the scenario says of it to the player, e.g. `reason = \"This scenario suits humans and those close to them.\"`"),
                );
            }
            if require.is_some() && prefer.is_some() {
                self.diags.push(
                    Diagnostic::new(span, format!("{what} has both `require` and `prefer`"))
                        .with_help("a rule does one: write two rules for the same step, one to refuse and one to prefer, each with its own reason"),
                );
                continue;
            }
            if require.is_none() && prefer.is_none() {
                self.missing_with_help(
                    file,
                    block,
                    "require",
                    format!("{what} needs `require`, to refuse what does not fit, or `prefer`, to offer what fits first"),
                    "e.g. `prefer = this.option.KIN == \"human\"`",
                );
            }
            let required = require.is_some();
            let condition = self.expr(file, require.or(prefer));
            let step_attr = step;
            let step_span = step_attr.and_then(|a| self.span(file, a));
            let (Some(step), Some(reason), Some(condition)) = (
                self.string(file, step_attr),
                self.string(file, reason),
                condition,
            ) else {
                continue;
            };
            let Some(process) = creation.as_mut() else {
                self.error(
                    step_span,
                    format!("{what} is about making a character, and this game system has no `choice_process` which creates"),
                );
                continue;
            };
            let found = process.steps.iter().position(|s| s.id == step);
            let Some(at) = found else {
                let help = crate::diag::unknown_help(
                    &step,
                    process.steps.iter().map(|s| s.id.as_str()),
                    "steps of making a character",
                );
                self.diags.push(
                    Diagnostic::new(
                        step_span,
                        format!("{what} is about step `{step}`, which the game's character maker does not have"),
                    )
                    .with_help(help),
                );
                continue;
            };
            let StepKind::Choose(c) = &mut process.steps[at].kind else {
                let chooses: Vec<&str> = process
                    .steps
                    .iter()
                    .filter(|s| matches!(s.kind, StepKind::Choose(_)))
                    .map(|s| s.id.as_str())
                    .collect();
                let help =
                    crate::diag::unknown_help(&step, chooses, "steps which choose among options");
                self.diags.push(
                    Diagnostic::new(
                        step_span,
                        format!("{what} is about step `{step}`, which has no options to {}: only a step which chooses has", if required { "require" } else { "prefer" }),
                    )
                    .with_help(help),
                );
                continue;
            };
            if required {
                c.requires.push(crate::model::RequireDef {
                    condition: condition.clone(),
                    reason: Expr {
                        kind: ExprKind::String(reason.clone()),
                        span: condition.span,
                    },
                    span,
                });
            }
            c.rules.push(crate::model::FitRuleDef {
                name,
                required,
                condition,
                reason,
                span,
            });
        }
    }

    /// A scenario's `starting_level`: a whole number, 1 or more (see
    /// Characters fitting a scenario in docs/dsl/scenarios.md).
    pub(super) fn starting_level(&mut self, file: u32, level: Option<&Attribute>) -> Option<u64> {
        let e = self.expr(file, level)?;
        let n = match &e.kind {
            ExprKind::Number(n) => n.to_int().and_then(|n| u64::try_from(n).ok()),
            _ => None,
        };
        match n {
            Some(n) if n >= 1 => Some(n),
            _ => {
                self.diags.push(
                    Diagnostic::new(e.span, "`starting_level` is a whole number, 1 or more")
                        .with_help("the level its characters start at, e.g. `starting_level = 3`"),
                );
                None
            }
        }
    }
}
