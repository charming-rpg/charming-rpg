//! Rolls in actions and rules: the `roll` of an effect which changes a roll, dice notation and the `roll` block.

use std::collections::{BTreeMap, BTreeSet};

use super::Checker;
use super::shapes::{
    Kind, Scope, Shape, die_fields, fits, origin_shape, symbols_shape, term_shape,
};
use crate::decimal::Decimal;
use crate::diag::{Diagnostic, closest};
use crate::dice::Addition;
use crate::expr::{Expr, ExprKind};
use crate::model::{AttrType, ORIGIN, OutcomeDef, RollDef};

impl<'g> Checker<'g> {
    /// The `roll` of an effect which changes a roll: only the roll being
    /// made, in a rule or reaction on one of the roll events.
    pub(super) fn roll_argument(&mut self, roll: &Expr, scope: &Scope) {
        let is_trigger_roll = matches!(roll.path(), Some(("trigger", rest)) if rest == ["roll"]);
        let in_roll_event = matches!(
            scope.get("trigger"),
            Some(Shape::Fields(f)) if f.contains_key("roll")
        );
        if !is_trigger_roll {
            self.diags.push(
                Diagnostic::new(roll.span, "`roll` must be `trigger.roll`, the roll being made")
                    .with_help("only the roll being made can be changed, by a rule or reaction on `engine.roll_made` or `engine.roll_resolved`"),
            );
        } else if !in_roll_event {
            self.diags.push(
                Diagnostic::new(roll.span, "a roll can only be changed while it is being made")
                    .with_help("use this in a rule or reaction with `on = engine.roll_made` or `on = engine.roll_resolved`"),
            );
        } else if self.settled {
            self.diags.push(
                Diagnostic::new(roll.span, "a roll cannot be changed once it is settled")
                    .with_help("`engine.roll_settled` hears the final outcome; change the roll at `engine.roll_resolved`, and act on what it came to here"),
            );
        }
    }

    /// Dice notation written as text: the dice it names must be declared,
    /// and those it keeps or explodes must have numbers (see Dice in docs/dsl/dice.md).
    /// Notation worked out in play is checked as it is rolled.
    pub(super) fn notation(&mut self, e: &Expr) {
        if let ExprKind::String(text) = &e.kind
            && let Ok(a) = Addition::parse(text)
            && let Err(message) = a.dice.check(|n| self.game.die_faces(n))
        {
            self.error(e.span, message);
        }
    }

    /// A roll's `flags`: how many active modifiers set each declared flag.
    pub(super) fn flags_shape(&self) -> Shape {
        Shape::Fields(
            self.game
                .roll_flags
                .iter()
                .map(|f| (f.name.clone(), Shape::Value(Kind::Number)))
                .collect(),
        )
    }

    /// Checks a roll block, and gives the shape of `roll.<name>`.
    pub(super) fn roll(&mut self, r: &RollDef, scope: &Scope) -> Shape {
        let mut before = scope.clone();
        before.insert(
            "this".into(),
            Shape::Fields(BTreeMap::from([("flags".to_string(), self.flags_shape())])),
        );
        if let Some(e) = &r.dice {
            let shape = self.expr(e, &before);
            if !fits(self.game, &shape, &AttrType::String) {
                self.error(
                    e.span,
                    format!(
                        "`dice` must be dice notation in quotes, e.g. \"1d100\", but this is {}",
                        shape.describe()
                    ),
                );
            }
            self.notation(e);
        }
        // A term is dice notation, or a number (see A roll's parts in docs/dsl/rolls.md).
        for t in &r.terms {
            let shape = self.expr(&t.dice, &before);
            if !fits(self.game, &shape, &AttrType::String)
                && !fits(self.game, &shape, &AttrType::Number)
            {
                self.error(
                    t.dice.span,
                    format!(
                        "a term's `dice` must be dice notation in quotes, e.g. \"1d8\", or a number, but this is {}",
                        shape.describe()
                    ),
                );
            }
            self.notation(&t.dice);
        }
        for tags in r
            .tags_expr
            .iter()
            .chain(r.terms.iter().filter_map(|t| t.tags_expr.as_ref()))
        {
            let shape = self.expr(tags, scope);
            if !matches!(shape, Shape::Value(Kind::List) | Shape::Unknown) {
                self.error(
                    tags.span,
                    format!(
                        "`tags` must be a list of roll tags, e.g. [attack, melee], but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        if let Some(against) = &r.against {
            let shape = self.expr(against, scope);
            if matches!(
                shape,
                Shape::Value(_) | Shape::Entities(_) | Shape::Fields(_)
            ) {
                self.error(
                    against.span,
                    format!(
                        "`against` must be an entity, but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        if let Some(when) = &r.when {
            self.condition(when, &before, "a roll's `when`");
        }
        // Who rolls against it, an entity, and with what (see Opposed rolls
        // in MVP36.md)
        if let Some(by) = &r.opposed_by {
            let shape = self.expr(by, scope);
            if matches!(
                shape,
                Shape::Value(_) | Shape::Entities(_) | Shape::Fields(_)
            ) {
                self.error(
                    by.span,
                    format!(
                        "`opposed_by` must be an entity, who rolls against it, but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        if let Some(d) = &r.opposed_dice {
            let shape = self.expr(d, &before);
            if !fits(self.game, &shape, &AttrType::String) {
                self.error(
                    d.span,
                    format!("`opposed_dice` must be dice notation in quotes, e.g. \"1d20\", but this is {}", shape.describe()),
                );
            }
            self.notation(d);
        }
        let mut fields = BTreeMap::new();
        fields.insert("total".to_string(), Shape::Value(Kind::Number));
        fields.insert("made".to_string(), Shape::Value(Kind::Bool));
        fields.insert("natural".to_string(), Shape::Value(Kind::Number));
        fields.insert("faces".to_string(), Shape::Value(Kind::List));
        fields.insert("tags".to_string(), Shape::Value(Kind::List));
        fields.insert("dice".to_string(), Shape::Value(Kind::Text));
        fields.insert("flags".to_string(), self.flags_shape());
        fields.insert("rolled".to_string(), Shape::Value(Kind::List));
        fields.insert("rolled_dice".to_string(), Shape::Records(die_fields()));
        fields.insert("symbols".to_string(), symbols_shape(self.game));
        fields.insert("parts".to_string(), Shape::Value(Kind::List));
        fields.insert(ORIGIN.to_string(), origin_shape());
        let terms: BTreeMap<String, Shape> = r
            .terms
            .iter()
            .map(|t| (t.name.clone(), term_shape(self.game)))
            .collect();
        fields.insert("terms".to_string(), Shape::Fields(terms));
        // The row a roll on a random table chose (see Random tables in docs/dsl/tables.md)
        if let Some(t) = r.table.as_deref().and_then(|t| self.game.table(t)) {
            fields.insert("row".to_string(), super::exprs::row_shape(t));
            // What its row rolled on another table, which is not known
            if t.rolls.is_some() {
                fields.insert("then".to_string(), Shape::Unknown);
            }
        }
        // The roll it is against, as a roll
        if r.opposed_by.is_some() {
            let mut opposed = fields.clone();
            opposed.insert("succeeded".to_string(), Shape::Unknown);
            opposed.insert("margin".to_string(), Shape::Unknown);
            opposed.insert("grade".to_string(), Shape::Unknown);
            fields.insert("opposed".to_string(), Shape::Fields(opposed));
        }
        if let Some(margin) = &r.margin {
            let mut after = before.clone();
            after.insert("this".into(), Shape::Fields(fields.clone()));
            self.number(margin, &after, "`margin`");
            fields.insert("margin".to_string(), Shape::Value(Kind::Number));
        } else {
            fields.insert("margin".to_string(), Shape::Unknown);
        }
        let mut after = before.clone();
        after.insert("this".into(), Shape::Fields(fields.clone()));
        if let Some(succeeds) = &r.succeeds {
            self.condition(succeeds, &after, "`succeeds`");
        }
        let outcome = r.outcome.as_deref().and_then(|o| self.game.outcome(o));
        if let Some(o) = outcome {
            self.roll_outcome(r, o, &after);
            fields.insert("grade".to_string(), Shape::Grade(Some(o.name.clone())));
            fields.insert(
                "extra".to_string(),
                Shape::Fields(
                    o.extras
                        .iter()
                        .map(|x| {
                            let kind = if x.number { Kind::Number } else { Kind::Bool };
                            (x.name.clone(), Shape::Value(kind))
                        })
                        .collect(),
                ),
            );
        } else {
            fields.insert("grade".to_string(), Shape::Unknown);
        }
        fields.insert("succeeded".to_string(), Shape::Unknown);
        Shape::Fields(fields)
    }

    /// A roll's `grades` and `extras`: each one of its outcome's, the
    /// default given no condition, and each extra a value of its type (see
    /// Outcomes in docs/dsl/rolls.md).
    fn roll_outcome(&mut self, r: &RollDef, o: &OutcomeDef, scope: &Scope) {
        let mut seen = BTreeSet::new();
        for (grade, condition) in &r.grades {
            if !seen.insert(grade.as_str()) {
                self.error(
                    condition.span,
                    format!("roll `{}` gives grade `{grade}` twice", r.name),
                );
            }
            if grade == &o.default {
                self.diags.push(
                    Diagnostic::new(
                        condition.span,
                        format!("`{grade}` is the default grade of outcome `{}`, so it has no condition", o.name),
                    )
                    .with_help("a roll has its default grade when no other grade's condition holds; remove this line"),
                );
            } else if o.grade(grade).is_none() {
                let names: Vec<&str> = o.grades.iter().map(|g| g.name.as_str()).collect();
                let mut d = Diagnostic::new(
                    condition.span,
                    format!("outcome `{}` has no grade `{grade}`", o.name),
                );
                d = match closest(grade, names.iter().copied()) {
                    Some(c) => d.with_help(format!("did you mean `{c}`?")),
                    None => d.with_help(format!("its grades are: {}", names.join(", "))),
                };
                self.diags.push(d);
            }
            self.condition(condition, scope, &format!("grade `{grade}`"));
        }
        let mut seen = BTreeSet::new();
        for (extra, value) in &r.extras {
            if !seen.insert(extra.as_str()) {
                self.error(
                    value.span,
                    format!("roll `{}` gives extra `{extra}` twice", r.name),
                );
            }
            let shape = self.expr(value, scope);
            match o.extra(extra) {
                Some(x) if x.number => {
                    self.check_number(value, &shape, &format!("extra `{extra}`"));
                }
                Some(_) => self.check_bool(value, &shape, &format!("extra `{extra}`")),
                None => {
                    let names: Vec<&str> = o.extras.iter().map(|x| x.name.as_str()).collect();
                    let mut d = Diagnostic::new(
                        value.span,
                        format!("outcome `{}` has no extra `{extra}`", o.name),
                    );
                    d = match closest(extra, names.iter().copied()) {
                        Some(c) => d.with_help(format!("did you mean `{c}`?")),
                        None if names.is_empty() => d.with_help(format!(
                            "declare it in the outcome, e.g. `extra \"{extra}\" {{}}`"
                        )),
                        None => d.with_help(format!("its extras are: {}", names.join(", "))),
                    };
                    self.diags.push(d);
                }
            }
        }
    }
}

/// The least total dice notation can make, and the most, or none if its
/// dice explode, so have no most (see Random tables in docs/dsl/tables.md). A face of
/// a declared die with no number counts 0.
pub(super) fn dice_bounds(
    dice: &crate::dice::Dice,
    faces_of: impl Fn(&str) -> Option<Vec<i64>>,
) -> Option<(i64, Option<i64>)> {
    use crate::dice::{Keep, Sides};
    let (mut least, mut most) = (0i64, Some(0i64));
    for t in &dice.terms {
        let (low, high) = match &t.sides {
            Sides::Numbered(m) => (1, i64::from(*m)),
            Sides::Named(name) => {
                let values = faces_of(name)?;
                (*values.iter().min()?, *values.iter().max()?)
            }
        };
        let kept = i64::from(match t.keep {
            Keep::All => t.count,
            Keep::Highest(k) | Keep::Lowest(k) => k.min(t.count),
        });
        least = least.checked_add(kept.checked_mul(low)?)?;
        most = match (most, t.explode) {
            (Some(m), None) => Some(m.checked_add(kept.checked_mul(high)?)?),
            _ => None,
        };
    }
    Some((least, most))
}

/// A way from `at` back to the table the path started with, through tables
/// which roll tables, if there is one: the path, ending with that table.
fn loops<'t>(
    then: &BTreeMap<&'t str, Vec<&'t str>>,
    start: &'t str,
    path: &mut Vec<&'t str>,
) -> Option<Vec<&'t str>> {
    let here = *path.last()?;
    for next in then.get(here).into_iter().flatten().copied() {
        if next == start {
            let mut cycle = path.clone();
            cycle.push(start);
            return Some(cycle);
        }
        if path.contains(&next) {
            continue;
        }
        path.push(next);
        if let Some(found) = loops(then, start, path) {
            return Some(found);
        }
        path.pop();
    }
    None
}

/// Every total dice can make, if it can be listed: those without keeping
/// or exploding, whose totals are not too many. Dice such as `1d[d66]`, a
/// declared die with the faces 11 to 66, make some totals and not others
/// between the least and the most (see Random tables in docs/dsl/tables.md).
fn reachable(
    dice: &crate::dice::Dice,
    faces_of: impl Fn(&str) -> Option<Vec<i64>>,
) -> Option<std::collections::BTreeSet<i64>> {
    use crate::dice::{Keep, Sides};
    use std::collections::BTreeSet;
    const MOST: usize = 100_000;
    let mut totals: BTreeSet<i64> = BTreeSet::from([0]);
    for t in &dice.terms {
        if t.keep != Keep::All || t.explode.is_some() {
            return None;
        }
        let faces: BTreeSet<i64> = match &t.sides {
            Sides::Numbered(m) => (1..=i64::from(*m)).collect(),
            Sides::Named(name) => faces_of(name)?.into_iter().collect(),
        };
        for _ in 0..t.count {
            let mut next = BTreeSet::new();
            for a in &totals {
                for f in &faces {
                    next.insert(a.checked_add(*f)?);
                }
            }
            if next.len() > MOST {
                return None;
            }
            totals = next;
        }
    }
    Some(totals)
}

/// The whole numbers a row's range takes: from the first at or above its
/// start, to the last at or below its end, if it has one.
fn whole_range((from, to): (Decimal, Option<Decimal>)) -> (i64, Option<i64>) {
    (
        from.thousandths().saturating_add(999).div_euclid(1000),
        to.map(|t| t.thousandths().div_euclid(1000)),
    )
}

impl<'g> Checker<'g> {
    /// Each table's cells which name an encounter, held to the scenario's
    /// encounters, as nothing else reads them before a rule starts one
    /// (see Random tables in docs/dsl/tables.md).
    pub(super) fn check_table_encounters(&mut self) {
        let game = self.game;
        for t in &game.tables {
            for (i, c) in t.columns.iter().enumerate() {
                let holds = match &c.ty {
                    AttrType::Encounter => true,
                    AttrType::List(inner) | AttrType::Set(inner) => **inner == AttrType::Encounter,
                    _ => false,
                };
                if !holds {
                    continue;
                }
                for row in &t.rows {
                    let Some(cell) = row.cells.get(i) else {
                        continue;
                    };
                    if let Some(problem) = super::values::literal_problem(game, cell, &c.ty) {
                        self.error(
                            cell.span,
                            format!("{problem} (table `{}`, column `{}`)", t.name, c.name),
                        );
                    }
                }
            }
        }
    }

    /// A random table's rows against the totals its dice can make, listed:
    /// each total finds a row, and a row no total reaches is a warning.
    fn check_rows_reach(
        &mut self,
        t: &crate::model::TableDef,
        text: &str,
        reach: &std::collections::BTreeSet<i64>,
        (least, most): (i64, Option<i64>),
    ) {
        let key = t.column(&t.key).unwrap_or(0);
        let rows: Vec<(i64, Option<i64>, Option<crate::diag::Span>)> = t
            .rows
            .iter()
            .filter_map(|r| {
                let (lo, hi) = whole_range(r.range?);
                Some((lo, hi, r.cells.get(key).and_then(|c| c.span)))
            })
            .collect();
        let inside = |lo: i64, hi: Option<i64>, n: i64| lo <= n && hi.is_none_or(|h| n <= h);
        for &(lo, hi, span) in &rows {
            if reach.iter().any(|&n| inside(lo, hi, n)) {
                continue;
            }
            let row = match hi {
                Some(h) if h != lo => format!("{lo} to {h}"),
                Some(_) => lo.to_string(),
                None => format!("{lo}+"),
            };
            self.warnings.push(
                Diagnostic::new(span, format!("no roll of {text} reaches {row}, so this row of table `{}` is never chosen", t.name))
                    .with_help(format!("{text} rolls {least} to {}", most.map_or("no most".to_string(), |m| m.to_string()))),
            );
        }
        // The totals no row takes, together where they follow one another
        let mut gaps: Vec<(i64, i64)> = Vec::new();
        for &n in reach {
            if rows.iter().any(|&(lo, hi, _)| inside(lo, hi, n)) {
                continue;
            }
            match gaps.last_mut() {
                Some((_, hi)) if hi.checked_add(1) == Some(n) => *hi = n,
                _ => gaps.push((n, n)),
            }
        }
        for (lo, hi) in gaps {
            let shown = if lo == hi {
                lo.to_string()
            } else {
                format!("{lo} to {hi}")
            };
            self.diags.push(
                Diagnostic::new(
                    t.dice_span,
                    format!(
                        "no row of table `{}` covers {shown}, which {text} can roll",
                        t.name
                    ),
                )
                .with_help(
                    "add a row for them: every total a random table's dice can make chooses a row",
                ),
            );
        }
    }

    /// Each recipe question answered by a roll: its dice are dice the game
    /// can throw, and what it adds reads the questions before it as numbers
    /// (see Recipes in docs/dsl/recipes.md).
    pub(super) fn check_recipe_rolls(&mut self) {
        let game = self.game;
        for recipe in &game.recipes {
            let mut earlier: BTreeMap<String, Shape> = BTreeMap::new();
            for ask in &recipe.asks {
                if let Some(roll) = &ask.rolled {
                    if let Some(text) = &roll.dice
                        && let Ok(dice) = crate::dice::Dice::parse(text)
                        && let Err(message) = dice.check(|n| game.die_faces(n))
                    {
                        self.error(roll.span, message);
                    }
                    if let Some(add) = &roll.add {
                        let scope =
                            Scope::from([("ask".to_string(), Shape::Fields(earlier.clone()))]);
                        self.number(add, &scope, "`add`");
                    }
                }
                let shape = match &ask.kind {
                    crate::model::AskKind::Value(AttrType::Number) => Shape::Value(Kind::Number),
                    crate::model::AskKind::Value(AttrType::String) => Shape::Value(Kind::Text),
                    crate::model::AskKind::Value(AttrType::Bool) => Shape::Value(Kind::Bool),
                    _ => Shape::Unknown,
                };
                earlier.insert(ask.name.clone(), shape);
            }
        }
    }

    /// A table's `rolled_by` names a command which rolls it, so the GM's Roll
    /// on the table does what the roll is for (see Random tables in docs/dsl/tables.md).
    pub(super) fn check_table_rolled_by(&mut self) {
        let game = self.game;
        for t in &game.tables {
            let (Some(name), span) = (t.rolled_by.as_deref(), t.rolled_by_span) else {
                continue;
            };
            let Some(command) = game.commands.iter().find(|c| c.name == name) else {
                let mut d = Diagnostic::new(
                    span,
                    format!(
                        "table `{}` is rolled by command `{name}`, and there is no such command",
                        t.name
                    ),
                );
                if let Some(c) = closest(name, game.commands.iter().map(|c| c.name.as_str())) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                }
                self.diags.push(d);
                continue;
            };
            if command.party {
                self.diags.push(
                    Diagnostic::new(span, format!("table `{}` is rolled by command `{name}`, which is for the whole party, so it would roll once for each seated character", t.name))
                        .with_help("name a command which runs once: a command for one (`one = true`) which rolls the table"),
                );
            }
            // The roll is in the command, or in a procedure it calls, however far
            let mut seen: Vec<&str> = Vec::new();
            let mut rolls = command
                .rolls
                .iter()
                .any(|r| r.table.as_deref() == Some(&t.name));
            let mut todo: Vec<&str> = Vec::new();
            let called = |effects: &'g [crate::model::EffectDef], todo: &mut Vec<&'g str>| {
                for e in effects {
                    if let crate::model::EffectKind::Call { procedure, .. } = &e.kind {
                        todo.push(procedure.as_str());
                    }
                }
            };
            called(&command.effects, &mut todo);
            while let Some(p) = todo.pop() {
                if seen.contains(&p) {
                    continue;
                }
                seen.push(p);
                if let Some(p) = game.procedure(p) {
                    rolls |= p.rolls.iter().any(|r| r.table.as_deref() == Some(&t.name));
                    called(&p.effects, &mut todo);
                }
            }
            if !rolls {
                self.diags.push(
                    Diagnostic::new(span, format!("table `{}` is rolled by command `{name}`, which does not roll it", t.name))
                        .with_help(format!("give the command `roll \"x\" {{ table = table.{} }}`, or have it call a procedure which does, so what it does follows the roll", t.name)),
                );
            }
        }
    }

    /// Each cell of a table's `rolls` column names a random table, and no
    /// tables roll each other round in a loop (see Random tables in docs/dsl/tables.md).
    pub(super) fn check_table_rolls(&mut self) {
        let game = self.game;
        let mut then: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for t in &game.tables {
            let Some(col) = t.rolls.as_deref().and_then(|c| t.column(c)) else {
                continue;
            };
            for row in &t.rows {
                let Some(cell) = row.cells.get(col) else {
                    continue;
                };
                let ExprKind::String(name) = &cell.kind else {
                    continue;
                };
                if name.is_empty() {
                    continue;
                }
                match game.table(name) {
                    Some(n) if n.dice.is_some() => {
                        let names = then.entry(t.name.as_str()).or_default();
                        if !names.contains(&n.name.as_str()) {
                            names.push(n.name.as_str());
                        }
                    }
                    Some(_) => self.error(
                        cell.span,
                        format!("table `{name}` is not a random table, as it has no `dice`, so a row of `{}` cannot roll on it", t.name),
                    ),
                    None => {
                        let mut d = Diagnostic::new(
                            cell.span,
                            format!("there is no table `{name}` (table `{}`, column `{}`)", t.name, t.rolls.as_deref().unwrap_or_default()),
                        );
                        let names = game.tables.iter().filter(|t| t.dice.is_some()).map(|t| t.name.as_str());
                        if let Some(c) = crate::diag::closest(name, names) {
                            d = d.with_help(format!("did you mean `{c}`?"));
                        }
                        self.diags.push(d);
                    }
                }
            }
        }
        // A table which can roll its way back to itself would never stop
        let mut reported: Vec<Vec<&str>> = Vec::new();
        for start in then.keys().copied() {
            let mut path = vec![start];
            if let Some(cycle) = loops(&then, start, &mut path) {
                let mut key = cycle.clone();
                key.sort_unstable();
                key.dedup();
                if reported.contains(&key) {
                    continue;
                }
                reported.push(key);
                let span = game.table(start).and_then(|t| t.rolls_span);
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!(
                            "tables roll each other round in a loop: {}",
                            cycle.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(" rolls ")
                        ),
                    )
                    .with_help("a row rolls another table once, so a chain of tables must end: take the `rolls` cell out of a row, or point it at another table"),
                );
            }
        }
    }

    /// Each random table: its `said`, with `row` its row, and its rows
    /// against its dice, so every total they can make finds one, and a row
    /// none reaches is a warning (see Random tables in docs/dsl/tables.md).
    pub(super) fn check_random_tables(&mut self) {
        let game = self.game;
        for t in game.tables.iter().filter(|t| t.dice.is_some()) {
            if let Some(said) = &t.said {
                let scope = Scope::from([("row".to_string(), super::exprs::row_shape(t))]);
                let shape = self.expr(said, &scope);
                self.text(said, &shape, "a table's `said`");
            }
            let Some(text) = &t.dice else {
                continue;
            };
            let Ok(dice) = crate::dice::Dice::parse(text) else {
                continue;
            };
            if let Err(message) = dice.check(|n| game.die_faces(n)) {
                self.error(t.dice_span, message);
                continue;
            }
            let Some((least, most)) = dice_bounds(&dice, |n| {
                game.die_faces(n)
                    .map(|faces| faces.iter().map(|f| f.value.unwrap_or(0)).collect())
            }) else {
                continue;
            };
            if !t.ranged {
                continue;
            }
            // Where the totals can be listed, each is found a row, or is
            // a gap, whatever lies between them, as with a d66
            let faces = |n: &str| {
                game.die_faces(n)
                    .map(|faces| faces.iter().map(|f| f.value.unwrap_or(0)).collect())
            };
            if let Some(reach) = reachable(&dice, faces) {
                self.check_rows_reach(t, text, &reach, (least, most));
                continue;
            }
            let key = t.column(&t.key).unwrap_or(0);
            let mut rows: Vec<(i64, Option<i64>, Option<crate::diag::Span>)> = t
                .rows
                .iter()
                .filter_map(|r| {
                    let (lo, hi) = whole_range(r.range?);
                    Some((lo, hi, r.cells.get(key).and_then(|c| c.span)))
                })
                .collect();
            rows.sort_by_key(|(lo, _, _)| *lo);
            let shown = |lo: i64, hi: i64| {
                if lo == hi {
                    lo.to_string()
                } else {
                    format!("{lo} to {hi}")
                }
            };
            let mut gaps = Vec::new();
            // The least total no row before has taken; none once an open
            // row takes all above it
            let mut next = Some(least);
            for &(lo, hi, span) in &rows {
                if most.is_some_and(|m| lo > m) || hi.is_some_and(|h| h < least) {
                    let row = match hi {
                        Some(h) => shown(lo, h),
                        None => format!("{lo}+"),
                    };
                    self.warnings.push(
                        Diagnostic::new(span, format!("no roll of {text} reaches {row}, so this row of table `{}` is never chosen", t.name))
                            .with_help(format!("{text} rolls {least} to {}", most.map_or("no most".to_string(), |m| m.to_string()))),
                    );
                    continue;
                }
                let Some(n) = next else {
                    continue;
                };
                if lo > n {
                    gaps.push((n, lo - 1));
                }
                next = hi.map(|h| n.max(h.saturating_add(1)));
            }
            if let (Some(n), Some(m)) = (next, most)
                && n <= m
            {
                gaps.push((n, m));
            }
            for (lo, hi) in gaps {
                let hi = most.map_or(hi, |m| hi.min(m));
                self.diags.push(
                    Diagnostic::new(
                        t.dice_span,
                        format!(
                            "no row of table `{}` covers {}, which {text} can roll",
                            t.name,
                            shown(lo, hi)
                        ),
                    )
                    .with_help("add a row for them: every total a random table's dice can make chooses a row"),
                );
            }
        }
    }
}
