//! Answering a recipe: the blocks it makes, written with the answers (see
//! Recipes in docs/dsl/recipes.md).
//!
//! A recipe's `make` blocks are kept as the text they were written in, with
//! `ask.<name>` where an answer goes. Answering replaces each `ask.<name>`
//! with the answer as the language writes it, an expression, never pasted
//! text, so what is made is an ordinary block, which reads as if typed, and
//! the loader holds it to its kind's shape and its expressions to their
//! types, as it does any block.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use hcl_edit::Span as _;
use hcl_edit::expr::Expression;
use hcl_edit::structure::{Body, Structure};
use hcl_edit::visit::{Visit, visit_expr};
use serde::{Deserialize, Serialize};

use crate::decimal::Decimal;
use crate::geometry::api::{Cell, SentEdge};
use crate::model::{
    AskKind, AttrType, Coverage, GameDefinition, RecipeAsk, RecipeDef, RecipeValue,
};
use crate::structure::quoted;

/// What the GM answered one ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A number, as written: `15`, or `2.5`.
    Number(String),
    Text(String),
    Bool(bool),
    /// A definition, by its key.
    Definition(String),
    /// One of the scenario's entities, by its key.
    Entity(String),
    /// One of the scenario's places, by its key.
    Place(String),
    /// A cell of a map, by the map's key.
    Point {
        map: String,
        x: i64,
        y: i64,
    },
    /// Cells along a wall: the corners of a line, or on a hex map the
    /// edges `[q, r, side]`.
    Line {
        map: String,
        points: Vec<[i64; 2]>,
        edges: Vec<[i64; 3]>,
    },
    /// Cells painted, `[x, y]` each.
    Area {
        map: String,
        cells: Vec<[i64; 2]>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AtPoint {
    map: String,
    x: Decimal,
    y: Decimal,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AlongLine {
    map: String,
    #[serde(default)]
    points: Vec<Cell>,
    #[serde(default)]
    edges: Vec<SentEdge>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverArea {
    map: String,
    cells: Vec<Cell>,
}

impl Answer {
    /// An answer as JSON gives it, read as the ask's kind says: a number
    /// (or a number in quotes), text, true or false, a key for a
    /// definition, an entity or a place, `{"map", "x": "3", "y": "4"}` for
    /// a point, `{"map", "points": [{"x", "y"}...]}` or `{"map", "edges":
    /// [{"cell": {"x", "y"}, "side"}...]}` for a line, and `{"map",
    /// "cells": [{"x", "y"}...]}` for an area, each on whole numbers (see
    /// Numbers in docs/API.md).
    pub fn read(kind: &AskKind, value: &serde_json::Value) -> Result<Answer, String> {
        use serde_json::Value as J;
        let word = |what: &str| -> Result<String, String> {
            match value {
                J::String(s) => Ok(s.clone()),
                _ => Err(format!("{what} is text, e.g. `\"fire\"`")),
            }
        };
        let shape = |e: serde_json::Error| format!("it is not what is asked: {e}");
        Ok(match kind {
            AskKind::Value(AttrType::Number) => match value {
                J::String(s) => Answer::Number(s.clone()),
                J::Number(n) => Answer::Number(n.to_string()),
                _ => return Err("a number is a number, or a number in quotes".into()),
            },
            AskKind::Value(AttrType::String) => Answer::Text(word("text")?),
            AskKind::Value(AttrType::Bool) => match value {
                J::Bool(b) => Answer::Bool(*b),
                _ => return Err("true or false is `true` or `false`".into()),
            },
            AskKind::Value(AttrType::Definition(_)) => {
                Answer::Definition(word("a definition's key")?)
            }
            AskKind::Value(AttrType::Entity(_)) => Answer::Entity(word("an entity's key")?),
            AskKind::Place => Answer::Place(word("a place's key")?),
            AskKind::Value(AttrType::Point) => {
                let p: AtPoint = serde_json::from_value(value.clone()).map_err(shape)?;
                let (Some(x), Some(y)) = (p.x.to_int(), p.y.to_int()) else {
                    return Err("a point is on a cell, on whole numbers, e.g. `{\"map\": \"hall\", \"x\": \"3\", \"y\": \"4\"}`".into());
                };
                Answer::Point { map: p.map, x, y }
            }
            AskKind::Line => {
                let l: AlongLine = serde_json::from_value(value.clone()).map_err(shape)?;
                Answer::Line {
                    map: l.map,
                    points: l.points.iter().map(|c| [c.0, c.1]).collect(),
                    edges: l
                        .edges
                        .iter()
                        .map(|e| [e.0.q, e.0.r, i64::from(e.0.side)])
                        .collect(),
                }
            }
            AskKind::Area => {
                let a: OverArea = serde_json::from_value(value.clone()).map_err(shape)?;
                Answer::Area {
                    map: a.map,
                    cells: a.cells.iter().map(|c| [c.0, c.1]).collect(),
                }
            }
            AskKind::Value(_) => return Err("it cannot be answered".into()),
        })
    }
}

/// What an answer is, for what is wrong with it.
fn kind_words(kind: &AskKind) -> String {
    match kind {
        AskKind::Value(AttrType::Number) => "a number".into(),
        AskKind::Value(AttrType::String) => "text".into(),
        AskKind::Value(AttrType::Bool) => "true or false".into(),
        AskKind::Value(AttrType::Point) => "a cell of a map".into(),
        AskKind::Value(AttrType::Definition(Some(t))) => format!("a definition of type `{t}`"),
        AskKind::Value(AttrType::Entity(t)) => format!("an entity of type `{t}`"),
        AskKind::Value(_) => "a value".into(),
        AskKind::Place => "a place".into(),
        AskKind::Line => "cells along a wall".into(),
        AskKind::Area => "cells painted".into(),
    }
}

/// What is wrong with an answer, or with the recipe asked, and which ask
/// it is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MakeError {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    pub message: String,
}

impl MakeError {
    fn of(ask: &str, message: impl Into<String>) -> Self {
        MakeError {
            ask: Some(ask.to_string()),
            message: message.into(),
        }
    }
}

/// The keys in use, by the kind of block, so what is made is named by a key
/// of its own: entities and maps share `entity`.
#[derive(Debug, Clone, Default)]
pub struct Taken(BTreeMap<String, BTreeSet<String>>);

impl Taken {
    /// The keys a game has: its entities and maps, the regions and
    /// triggers of its maps, and its encounters and endings.
    pub fn of(game: &GameDefinition) -> Self {
        let mut taken = Taken::default();
        for e in &game.entities {
            taken.add("entity", &e.key);
            if let Some(map) = &e.map {
                for r in &map.regions {
                    taken.add("region", &r.name);
                }
                for t in &map.triggers {
                    taken.add("trigger", &t.name);
                }
            }
        }
        for e in &game.encounters {
            taken.add("encounter", &e.name);
        }
        for e in &game.endings {
            taken.add("ending", &e.name);
        }
        taken
    }

    fn shared(kind: &str) -> &str {
        if kind == "map" { "entity" } else { kind }
    }

    pub fn add(&mut self, kind: &str, key: &str) {
        self.0
            .entry(Self::shared(kind).to_string())
            .or_default()
            .insert(key.to_string());
    }

    fn has(&self, kind: &str, key: &str) -> bool {
        self.0
            .get(Self::shared(kind))
            .is_some_and(|keys| keys.contains(key))
    }

    /// `key`, or the first of `key_2`, `key_3`... which is free, and taken.
    fn unique(&mut self, kind: &str, key: &str) -> String {
        let mut found = key.to_string();
        let mut n = 2;
        while self.has(kind, &found) {
            found = format!("{key}_{n}");
            n += 1;
        }
        self.add(kind, &found);
        found
    }
}

/// A key made from words: lower case, with `_` between the words, and
/// starting with a letter, e.g. "The Spiked Pit" is `the_spiked_pit`.
pub fn key_from(words: &str) -> String {
    let mut key = String::new();
    for c in words.chars() {
        if c.is_ascii_alphanumeric() {
            key.push(c.to_ascii_lowercase());
        } else if !key.ends_with('_') && !key.is_empty() {
            key.push('_');
        }
    }
    let key = key.trim_end_matches('_').to_string();
    match key.chars().next() {
        None => String::new(),
        Some(c) if c.is_ascii_digit() => format!("a_{key}"),
        Some(_) => key,
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A use of an answer in a `make`: `ask.<name>`, `ask.<name>.map`, or
/// `ask.<name>.at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AskUse {
    pub name: String,
    pub part: AskPart,
    /// Why it is not one of those, if it is not.
    pub bad: Option<String>,
    pub range: Range<usize>,
}

/// Which part of an answer a use takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AskPart {
    /// `ask.<name>`: the answer itself.
    Whole,
    /// `ask.<name>.map`: the map a cell, line or area is on.
    Map,
    /// `ask.<name>.at`: an area's first cell, for something standing there.
    At,
}

struct Uses {
    /// `ask`, or `make`.
    root: &'static str,
    found: Vec<AskUse>,
}

impl Visit for Uses {
    fn visit_expr(&mut self, expr: &Expression) {
        if let Expression::Traversal(t) = expr
            && matches!(&t.expr, Expression::Variable(v) if v.as_str() == self.root)
            && let Some(range) = t.span()
        {
            use hcl_edit::expr::TraversalOperator::GetAttr;
            let names: Vec<Option<&str>> = t
                .operators
                .iter()
                .map(|op| match op.value() {
                    GetAttr(name) => Some(name.as_str()),
                    _ => None,
                })
                .collect();
            let (name, part, bad) = match (self.root, names.as_slice()) {
                (_, [Some(name)]) => (name.to_string(), AskPart::Whole, None),
                ("ask", [Some(name), Some("map")]) => (name.to_string(), AskPart::Map, None),
                ("ask", [Some(name), Some("at")]) => (name.to_string(), AskPart::At, None),
                ("ask", [Some(name), ..]) => (
                    name.to_string(),
                    AskPart::Whole,
                    Some(format!(
                        "write `ask.{name}`, `ask.{name}.map` for the map of a cell, line or area, or `ask.{name}.at` for an area's first cell, not more"
                    )),
                ),
                ("ask", _) => (
                    String::new(),
                    AskPart::Whole,
                    Some("write `ask.<name>`, naming a question of the recipe".to_string()),
                ),
                (_, [Some(name), ..]) => (
                    name.to_string(),
                    AskPart::Whole,
                    Some(format!(
                        "write `make.{name}`, naming what that `make` makes, not more"
                    )),
                ),
                _ => (
                    String::new(),
                    AskPart::Whole,
                    Some("write `make.<name>`, naming another `make` of the recipe".to_string()),
                ),
            };
            self.found.push(AskUse {
                name,
                part,
                bad,
                range,
            });
            return;
        }
        visit_expr(self, expr);
    }
}

/// Each use of an answer in the body of a block, in order.
pub(crate) fn ask_uses(body: &Body) -> Vec<AskUse> {
    let mut uses = Uses {
        root: "ask",
        found: Vec::new(),
    };
    uses.visit_body(body);
    uses.found
}

/// Each use of another block the recipe makes, `make.<name>`, in the body
/// of a block, in order.
pub(crate) fn make_uses(body: &Body) -> Vec<AskUse> {
    let mut uses = Uses {
        root: "make",
        found: Vec::new(),
    };
    uses.visit_body(body);
    uses.found
}

/// How a block a recipe makes is named in another: an entity or a map as
/// `entity.<key>`, a region as `region.<key>`. Nothing else can be named.
pub(crate) fn named_as(kind: &str) -> Option<&'static str> {
    match kind {
        "entity" | "map" => Some("entity"),
        "region" => Some("region"),
        _ => None,
    }
}

/// A block a recipe made: its kind, its key, the map it is written inside
/// if it is a map's, and its text, as `charming-rpg fmt` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MadeBlock {
    pub kind: String,
    pub key: String,
    /// The key of the map whose block it is written inside, e.g. a
    /// `trigger` or a `region`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
    pub text: String,
}

/// What an ask is answered with: the answer given, or else its default.
fn value_of<'a>(
    ask: &'a RecipeAsk,
    answers: &'a BTreeMap<String, Answer>,
) -> Result<Answer, MakeError> {
    if let Some(a) = answers.get(&ask.name) {
        return Ok(a.clone());
    }
    match &ask.default {
        Some(RecipeValue::Number(n)) => Ok(Answer::Number(n.clone())),
        Some(RecipeValue::Text(t)) => Ok(Answer::Text(t.clone())),
        Some(RecipeValue::Bool(b)) => Ok(Answer::Bool(*b)),
        None => Err(MakeError::of(
            &ask.name,
            format!("{} needs an answer", ask.label),
        )),
    }
}

fn same_number(a: &str, b: &str) -> bool {
    match (Decimal::parse(a), Decimal::parse(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Whether the answer is of the kind the ask takes, and a choice it offers.
fn judge(ask: &RecipeAsk, answer: &Answer, game: Option<&GameDefinition>) -> Result<(), MakeError> {
    let wrong = || {
        MakeError::of(
            &ask.name,
            format!(
                "{} is {}, which is not what was given",
                ask.label,
                kind_words(&ask.kind)
            ),
        )
    };
    let key_ok = |what: &str, key: &str| {
        if is_identifier(key) {
            Ok(())
        } else {
            Err(MakeError::of(
                &ask.name,
                format!("`{key}` cannot be the key of {what}: a key is letters, digits and `_`"),
            ))
        }
    };
    let map_ok = |map: &str| {
        key_ok("a map", map)?;
        let Some(game) = game else { return Ok(()) };
        let is_map = game
            .entities
            .iter()
            .any(|e| e.key == map && (e.map_block || game.is_map(&e.entity_type)));
        if is_map {
            Ok(())
        } else {
            Err(MakeError::of(
                &ask.name,
                format!("`{map}` is not a place of the scenario with a map"),
            ))
        }
    };
    match (&ask.kind, answer) {
        (AskKind::Value(AttrType::Number), Answer::Number(n)) => {
            if Decimal::parse(n).is_err() {
                return Err(MakeError::of(
                    &ask.name,
                    format!("{} is a number, but `{n}` is not one", ask.label),
                ));
            }
            if !ask.options.is_empty()
                && !ask
                    .options
                    .iter()
                    .any(|o| matches!(o, RecipeValue::Number(m) if same_number(m, n)))
            {
                return Err(MakeError::of(
                    &ask.name,
                    format!(
                        "{} must be one of {}",
                        ask.label,
                        options_words(&ask.options)
                    ),
                ));
            }
            Ok(())
        }
        (AskKind::Value(AttrType::String), Answer::Text(t)) => {
            if !ask.options.is_empty()
                && !ask
                    .options
                    .iter()
                    .any(|o| matches!(o, RecipeValue::Text(m) if m == t))
            {
                return Err(MakeError::of(
                    &ask.name,
                    format!(
                        "{} must be one of {}",
                        ask.label,
                        options_words(&ask.options)
                    ),
                ));
            }
            Ok(())
        }
        (AskKind::Value(AttrType::Bool), Answer::Bool(_)) => Ok(()),
        (AskKind::Value(AttrType::Definition(of)), Answer::Definition(key)) => {
            key_ok("a definition", key)?;
            if let Some(game) = game {
                let found = game
                    .definition(key)
                    .filter(|d| of.as_deref().is_none_or(|t| game.is_a(&d.entity_type, t)));
                if found.is_none() {
                    return Err(MakeError::of(
                        &ask.name,
                        format!("`{key}` is not {}", kind_words(&ask.kind)),
                    ));
                }
            }
            Ok(())
        }
        (AskKind::Value(AttrType::Entity(of)), Answer::Entity(key)) => {
            key_ok("an entity", key)?;
            if let Some(game) = game
                && !game
                    .entities
                    .iter()
                    .any(|e| e.key == *key && game.is_a(&e.entity_type, of))
            {
                return Err(MakeError::of(
                    &ask.name,
                    format!("`{key}` is not {}", kind_words(&ask.kind)),
                ));
            }
            Ok(())
        }
        (AskKind::Place, Answer::Place(key)) => map_ok(key),
        (AskKind::Value(AttrType::Point), Answer::Point { map, .. }) => map_ok(map),
        (AskKind::Line, Answer::Line { map, points, edges }) => {
            map_ok(map)?;
            if points.len() + edges.len() < 2 || (!points.is_empty() && !edges.is_empty()) {
                return Err(MakeError::of(
                    &ask.name,
                    format!(
                        "{} needs at least two corners, or the edges of hex cells, not both",
                        ask.label
                    ),
                ));
            }
            Ok(())
        }
        (AskKind::Area, Answer::Area { map, cells }) => {
            map_ok(map)?;
            if cells.is_empty() {
                return Err(MakeError::of(
                    &ask.name,
                    format!("{} needs at least one cell", ask.label),
                ));
            }
            Ok(())
        }
        _ => Err(wrong()),
    }
}

fn options_words(options: &[RecipeValue]) -> String {
    options
        .iter()
        .map(|o| match o {
            RecipeValue::Number(n) => n.clone(),
            RecipeValue::Text(t) => t.clone(),
            RecipeValue::Bool(b) => b.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn point_text(x: i64, y: i64) -> String {
    format!("point({x}, {y})")
}

/// An area's first cell, for `ask.<name>.at`: the upper left, by row and
/// then by column, so the same cells give the same one whatever order they
/// were painted in.
fn first_cell(answer: &Answer) -> Option<[i64; 2]> {
    match answer {
        Answer::Area { cells, .. } => cells.iter().min_by_key(|[x, y]| (*y, *x)).copied(),
        _ => None,
    }
}

/// The map an answer is on, for `ask.<name>.map`.
fn map_of(answer: &Answer) -> Option<&str> {
    match answer {
        Answer::Point { map, .. } | Answer::Line { map, .. } | Answer::Area { map, .. } => {
            Some(map)
        }
        _ => None,
    }
}

/// The blocks a recipe makes with these answers, in the order it writes them,
/// after any regions its `area` asks made: each in the text `charming-rpg fmt`
/// writes, with each `ask.<name>` replaced by the answer as an expression.
/// `taken` is the keys in use, which what is made is named apart from. With
/// the `game`, the answers are held to what it has: a definition, an entity,
/// a place; the loader holds what is written to the rest, when it is loaded.
pub fn make(
    recipe: &RecipeDef,
    answers: &BTreeMap<String, Answer>,
    taken: &Taken,
    game: Option<&GameDefinition>,
) -> Result<Vec<MadeBlock>, MakeError> {
    if let Some(name) = answers.keys().find(|k| recipe.ask(k).is_none()) {
        return Err(MakeError {
            ask: Some(name.clone()),
            message: format!("{} has no question `{name}`", recipe.label),
        });
    }
    let mut taken = taken.clone();
    let mut values: BTreeMap<&str, Answer> = BTreeMap::new();
    for ask in &recipe.asks {
        let answer = value_of(ask, answers)?;
        judge(ask, &answer, game)?;
        values.insert(&ask.name, answer);
    }
    // What the blocks are named from: what the GM called it, or the recipe
    let words = recipe
        .asks
        .iter()
        .find(|a| a.name == "name" && a.kind == AskKind::Value(AttrType::String))
        .and_then(|a| match values.get(a.name.as_str()) {
            Some(Answer::Text(t)) if !key_from(t).is_empty() => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| recipe.label.clone());
    let base = {
        let key = key_from(&words);
        if key.is_empty() {
            "made".to_string()
        } else {
            key
        }
    };

    // Each area painted is a region of its map
    let mut out = Vec::new();
    let mut regions: BTreeMap<&str, String> = BTreeMap::new();
    for ask in &recipe.asks {
        let Some(Answer::Area { map, cells }) = values.get(ask.name.as_str()) else {
            continue;
        };
        // An area of the map with just these cells is the one asked for,
        // so it is used and no second is made over it
        let same = game.and_then(|g| {
            let map = g.entities.iter().find(|e| e.key == *map)?.map.as_ref()?;
            let mut asked: Vec<(Decimal, Decimal)> = cells
                .iter()
                .map(|[x, y]| Some((Decimal::from_int(*x)?, Decimal::from_int(*y)?)))
                .collect::<Option<_>>()?;
            asked.sort();
            asked.dedup();
            map.regions.iter().find(|r| {
                let Coverage::Cells(have) = &r.covers else {
                    return false;
                };
                let mut have: Vec<(Decimal, Decimal)> = have.iter().map(|p| (p.x, p.y)).collect();
                have.sort();
                have.dedup();
                have == asked
            })
        });
        if let Some(found) = same {
            regions.insert(&ask.name, found.name.clone());
            continue;
        }
        let wanted = if regions.is_empty() {
            base.clone()
        } else {
            format!("{base}_{}", ask.name)
        };
        let key = taken.unique("region", &wanted);
        let mut text = format!("region {} {{\n  label = {}\n", quoted(&key), quoted(&words));
        let cells: Vec<String> = cells.iter().map(|[x, y]| point_text(*x, *y)).collect();
        text.push_str(&format!("  cells = [{}]\n", cells.join(", ")));
        if !ask.visible {
            text.push_str("  visible = false\n");
        }
        text.push_str("}\n");
        out.push(MadeBlock {
            kind: "region".into(),
            key: key.clone(),
            into: Some(map.clone()),
            text: crate::fmt::format(&text),
        });
        regions.insert(&ask.name, key);
    }

    // Each is named first, so one can name another, whichever comes first:
    // a named one as `<base>_<name>`, e.g. `cell_door_key`
    let keys: Vec<String> = recipe
        .makes
        .iter()
        .map(|make| match &make.name {
            Some(name) => taken.unique(&make.kind, &format!("{base}_{name}")),
            None => taken.unique(&make.kind, &base),
        })
        .collect();
    let named: BTreeMap<&str, String> = recipe
        .makes
        .iter()
        .zip(&keys)
        .filter_map(|(make, key)| {
            let name = make.name.as_deref()?;
            Some((name, format!("{}.{key}", named_as(&make.kind)?)))
        })
        .collect();
    for (make, key) in recipe.makes.iter().zip(keys) {
        let into = match &make.into {
            Some(ask) => values
                .get(ask.as_str())
                .and_then(map_of)
                .map(str::to_string),
            None => None,
        };
        let text = write_make(recipe, make, &key, &values, &regions, &named)?;
        out.push(MadeBlock {
            kind: make.kind.clone(),
            key,
            into,
            text,
        });
    }
    Ok(out)
}

/// One `make`, written with the answers.
fn write_make(
    recipe: &RecipeDef,
    make: &crate::model::RecipeMake,
    key: &str,
    values: &BTreeMap<&str, Answer>,
    regions: &BTreeMap<&str, String>,
    named: &BTreeMap<&str, String>,
) -> Result<String, MakeError> {
    let broken = |why: String| MakeError {
        ask: None,
        message: format!("what {} makes could not be written: {why}", recipe.label),
    };
    let body = hcl_edit::parser::parse_body(&make.text).map_err(|e| broken(e.message().into()))?;
    let Some(Structure::Block(block)) = body.iter().next() else {
        return Err(broken("it has no block".into()));
    };
    let text = &make.text;
    let in_range = block.body.get_attribute("in").and_then(|a| a.span());
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for u in ask_uses(&block.body) {
        if in_range
            .as_ref()
            .is_some_and(|r| r.contains(&u.range.start))
        {
            continue;
        }
        let Some(answer) = values.get(u.name.as_str()) else {
            return Err(broken(format!(
                "it uses `ask.{}`, which it does not ask",
                u.name
            )));
        };
        let written = if u.part == AskPart::Map {
            let map = map_of(answer)
                .ok_or_else(|| broken(format!("`ask.{}.map` is not on a map", u.name)))?;
            format!("entity.{map}")
        } else if u.part == AskPart::At {
            let [x, y] = first_cell(answer)
                .ok_or_else(|| broken(format!("`ask.{}.at` is not an area", u.name)))?;
            point_text(x, y)
        } else {
            match answer {
                Answer::Number(n) => n.clone(),
                Answer::Text(t) => quoted(t),
                Answer::Bool(b) => b.to_string(),
                Answer::Definition(k) => format!("definition.{k}"),
                Answer::Entity(k) | Answer::Place(k) => format!("entity.{k}"),
                Answer::Point { x, y, .. } => point_text(*x, *y),
                Answer::Line { points, edges, .. } => {
                    if edges.is_empty() {
                        let points: Vec<String> =
                            points.iter().map(|[x, y]| point_text(*x, *y)).collect();
                        format!("[{}]", points.join(", "))
                    } else {
                        let edges: Vec<String> = edges
                            .iter()
                            .map(|[q, r, s]| format!("[{q}, {r}, {s}]"))
                            .collect();
                        format!("[{}]", edges.join(", "))
                    }
                }
                Answer::Area { .. } => match regions.get(u.name.as_str()) {
                    Some(region) => format!("region.{region}"),
                    None => return Err(broken(format!("`ask.{}` made no region", u.name))),
                },
            }
        };
        edits.push((u.range, written));
    }
    // Each other block it names, by the key it was given
    for u in make_uses(&block.body) {
        let Some(written) = named.get(u.name.as_str()) else {
            return Err(broken(format!(
                "it uses `make.{}`, which it does not make",
                u.name
            )));
        };
        edits.push((u.range, written.clone()));
    }
    // The `in` goes: it says where the block is written, not what it holds
    if let Some(range) = in_range {
        let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
        let end = text[range.end..]
            .find('\n')
            .map_or(text.len(), |i| range.end + i + 1);
        edits.push((start..end, String::new()));
    }
    edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
    let mut out = text.clone();
    for (range, with) in edits {
        out.replace_range(range, &with);
    }
    // `make "kind"` becomes `kind "key"`
    let open = out
        .find('{')
        .ok_or_else(|| broken("it has no `{`".into()))?;
    let out = format!("{} {} {}", make.kind, quoted(key), &out[open..]);
    Ok(crate::fmt::format(&out))
}

/// Answers for a recipe's asks to check it with: a stand-in of each ask's
/// type, as an answer is. `find` gives the one a type needs the game's own
/// for: a definition of a type, an entity of a type, a place, and a cell, a
/// line or an area of a map, by the kind of the ask and its number among the
/// asks of that kind.
pub(crate) fn stand_ins(
    recipe: &RecipeDef,
    mut find: impl FnMut(&RecipeAsk, usize) -> Result<Answer, String>,
) -> Result<BTreeMap<String, Answer>, (String, String)> {
    let mut answers = BTreeMap::new();
    let mut n = 0;
    for ask in &recipe.asks {
        let answer = match (&ask.kind, &ask.default, ask.options.first()) {
            (AskKind::Value(AttrType::Number), Some(RecipeValue::Number(d)), _)
            | (AskKind::Value(AttrType::Number), None, Some(RecipeValue::Number(d))) => {
                Answer::Number(d.clone())
            }
            (AskKind::Value(AttrType::Number), _, _) => Answer::Number("1".into()),
            (AskKind::Value(AttrType::String), Some(RecipeValue::Text(d)), _)
            | (AskKind::Value(AttrType::String), None, Some(RecipeValue::Text(d))) => {
                Answer::Text(d.clone())
            }
            (AskKind::Value(AttrType::String), _, _) => {
                Answer::Text(format!("Check {}", recipe.name))
            }
            (AskKind::Value(AttrType::Bool), Some(RecipeValue::Bool(d)), _) => Answer::Bool(*d),
            (AskKind::Value(AttrType::Bool), _, _) => Answer::Bool(false),
            _ => {
                n += 1;
                find(ask, n).map_err(|why| (ask.name.clone(), why))?
            }
        };
        answers.insert(ask.name.clone(), answer);
    }
    Ok(answers)
}
