//! Rolls: their terms, outcomes, dice, grades and extras, and the bonuses and
//! modifiers which change them (see Rolls in DSL.md).

use super::*;

/// A `roll` block (see Rolls as records in docs/dsl/rolls.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RollDef {
    pub name: String,
    /// What a player reads it as, e.g. in "Roll 1d20 for your attack", in
    /// place of its name (see A roll's label in DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Dice notation, e.g. `"1d100"`; usually text in quotes. A roll with
    /// `terms` has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dice: Option<Expr>,
    /// Named terms, each dice notation or a number, with its tags, in the
    /// order thrown, in place of `dice` (see Dice in docs/dsl/dice.md, and
    /// A roll's parts in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<TermDef>,
    /// The random table it rolls on, whose dice are its `dice`, and whose
    /// row its total chooses (see Random tables in docs/dsl/tables.md). The module makes
    /// no rolls, so reads none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub table: Option<String>,
    pub tags: Vec<String>,
    /// Tags worked out when the roll is made, e.g. from a procedure's
    /// parameters, instead of `tags`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags_expr: Option<Expr>,
    /// Who rolls against it, an opposed roll: their roll is made first, by
    /// them, against the roller, and read as `this.opposed` (see Opposed
    /// rolls in MVP36.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opposed_by: Option<Expr>,
    /// The dice they roll, if not the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opposed_dice: Option<Expr>,
    /// The roll's target, for roll modifiers with `on = "target"`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub against: Option<Expr>,
    /// Whether the roll is made: one whose `when` is false throws nothing,
    /// and reads as a total of 0 (see Dice in docs/dsl/dice.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// What success means; `this` is the roll.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub succeeds: Option<Expr>,
    /// How far the roll went over or under what it needed, worked out
    /// before `succeeds`, grades and extras (see Outcomes in docs/dsl/rolls.md). The module for
    /// the browser reads none of these, as it makes no rolls.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub margin: Option<Expr>,
    /// The outcome whose grades the roll has, in place of `succeeds`.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub outcome: Option<String>,
    /// A condition for each grade but the default, as written.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub grades: Vec<(String, Expr)>,
    /// A value for each extra the roll gives, as written.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub extras: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl RollDef {
    /// Its expressions, for what they read.
    pub fn exprs(&self) -> Vec<&Expr> {
        let mut out: Vec<&Expr> = [
            &self.dice,
            &self.tags_expr,
            &self.against,
            &self.opposed_by,
            &self.opposed_dice,
            &self.succeeds,
            &self.margin,
        ]
        .into_iter()
        .flatten()
        .collect();
        for t in &self.terms {
            out.push(&t.dice);
            out.extend(&t.tags_expr);
        }
        out
    }

    /// The roll's notation, each with its term's name: its `dice`, unnamed,
    /// or its `terms`, in the order thrown.
    pub fn notations(&self) -> Vec<(Option<&str>, &Expr)> {
        match &self.dice {
            Some(d) => vec![(None, d)],
            None => self
                .terms
                .iter()
                .map(|t| (Some(t.name.as_str()), &t.dice))
                .collect(),
        }
    }

    /// Where the roll's dice are written, for errors.
    pub fn dice_span(&self) -> Option<Span> {
        self.notations()
            .first()
            .and_then(|(_, e)| e.span)
            .or(self.span)
    }
}

/// A `term` of a roll: dice notation, or a number, and the tags of the part
/// it is (see A roll's parts in docs/dsl/rolls.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TermDef {
    pub name: String,
    pub dice: Expr,
    /// Tags named in a list, known at load time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Tags worked out when the roll is made, instead of `tags`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags_expr: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// How a kind of roll can come out: grades in order, lowest first, and
/// extras beside them (see Outcomes in docs/dsl/rolls.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutcomeDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub grades: Vec<GradeDef>,
    pub extras: Vec<ExtraDef>,
    /// The grade when no other grade's condition holds.
    pub default: String,
    /// This grade and those above it count as success.
    pub succeeds_from: String,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl OutcomeDef {
    /// Where a grade is in the order, lowest first.
    pub fn rank(&self, grade: &str) -> Option<usize> {
        self.grades.iter().position(|g| g.name == grade)
    }

    pub fn grade(&self, name: &str) -> Option<&GradeDef> {
        self.grades.iter().find(|g| g.name == name)
    }

    pub fn extra(&self, name: &str) -> Option<&ExtraDef> {
        self.extras.iter().find(|x| x.name == name)
    }

    /// Whether a roll of this grade counts as a success.
    pub fn succeeds(&self, grade: &str) -> bool {
        match (self.rank(grade), self.rank(&self.succeeds_from)) {
            (Some(g), Some(from)) => g >= from,
            _ => false,
        }
    }
}

/// A kind of die a game declares, with its faces, each a number, symbols,
/// or both (see Dice in docs/dsl/dice.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DieDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub faces: Vec<crate::dice::Face>,
    /// Whether the GM's dice tray and the pool builder offer it: false for
    /// a die only the rules throw (see Dice in docs/dsl/dice.md).
    pub tray: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// One of an outcome's grades, e.g. "partial".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradeDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl GradeDef {
    /// What the page calls it: its label, or else its name.
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// Something else a roll can show beside its grade: true or false, or a
/// number (see Outcomes in docs/dsl/rolls.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtraDef {
    pub name: String,
    /// A number, not true or false.
    pub number: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl ExtraDef {
    /// What the page calls it: its label, or else its name.
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// What the same status does when it lands again on the same target (see
/// Several at once in docs/dsl/statuses.md).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    /// The first ends, and it starts afresh.
    #[default]
    Restart,
    /// Nothing happens, and the first goes on.
    Keep,
    /// One instance, with the later end.
    Longest,
    /// One instance, with one more of `stacks`, up to `max`.
    Stack,
    /// A new instance each time, up to `max`.
    Separate,
}

/// How numbers from different sources combine (see Stacking in docs/dsl/statuses.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Combine {
    /// The highest bonus and the worst penalty, each once.
    Highest,
    /// All of them, within plus or minus `cap`, if there is one.
    Sum,
    /// The first which counts, in a defined order.
    First,
}

/// What a status adds to numbers of its target while it lasts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BonusDef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stacking: Option<String>,
    /// Worked out when read, rather than once as the instance starts.
    pub live: bool,
    /// Each attribute, and what it adds.
    pub values: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A name a game declares, with what the page calls it, e.g. a roll tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl NameDef {
    /// What the page calls it: its label, or else its name.
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// Whose rolls a roll modifier changes: those of whoever holds it, or those
/// made against them (see Before the roll: roll modifiers in docs/dsl/rolls.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Holder {
    Rolling,
    RolledAgainst,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModifierEffect {
    /// A flag the roll block interprets, e.g. `advantage`.
    Flag(String),
    /// Dice (as text, e.g. `"-1d10"`) or a number added to the total.
    Add(Expr),
    /// Nothing added: it only scales the total, or holds it to a floor (see
    /// A roll scaled in docs/dsl/rolls.md).
    Adjust,
    /// Nothing added: each die of the roll counts at its highest face (see
    /// A roll's dice maximised in docs/dsl/rolls.md).
    Maximise,
}

/// How a scaled total is rounded to a whole number: `"down"`, towards
/// minus infinity, `"up"`, or `"nearest"`, halves away from zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundTo {
    Down,
    Up,
    Nearest,
}

impl RoundTo {
    /// As it is written, e.g. `"down"`.
    pub fn word(self) -> &'static str {
        match self {
            RoundTo::Down => "down",
            RoundTo::Up => "up",
            RoundTo::Nearest => "nearest",
        }
    }

    /// The rounding of `Decimal` it is.
    pub fn rounding(self) -> crate::decimal::Rounding {
        match self {
            RoundTo::Down => crate::decimal::Rounding::Floor,
            RoundTo::Up => crate::decimal::Rounding::Ceil,
            RoundTo::Nearest => crate::decimal::Rounding::HalfAwayFromZero,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollModifierDef {
    pub name: String,
    pub applies_to: String,
    pub holder: Holder,
    pub rolls: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// How it combines with others of the same `stacking` (see Stacking in
    /// DSL.md). Without one, it always counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stacking: Option<String>,
    /// A status's own, which counts only for rolls its source makes, with
    /// `rolls_by = source` (see A status's own roll modifiers and charges in docs/dsl/statuses.md).
    #[serde(default)]
    pub rolls_by_source: bool,
    pub effect: ModifierEffect,
    /// The tags of the part an `add` is, if it gives its own (see
    /// A roll's parts in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// What the total is multiplied by, after every `add`, and how it is
    /// rounded (see A roll scaled in docs/dsl/rolls.md). The module for the browser
    /// previews no scale, so has neither (see Module budget in docs/page/module.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub scale: Option<(Expr, RoundTo)>,
    /// A floor for the total, after every scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub at_least: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
