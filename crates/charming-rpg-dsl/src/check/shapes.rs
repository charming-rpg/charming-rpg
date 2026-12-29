//! Shapes: what the checker knows of the value of an expression.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::expr::{BinaryOp, Expr, ExprKind};
use crate::model::{AttrType, BlockKind, GameDefinition, ORIGIN};

/// What the checker knows about the value of an expression.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    /// An entity of this type (or one extending it), or null.
    Entity(String),
    /// A list of entities of this type.
    Entities(String),
    /// Named fields, e.g. `input` and `trigger`.
    Fields(BTreeMap<String, Shape>),
    /// A list, each entry with these named fields, e.g. an ask's `answers`
    /// (see Together in docs/engine/gm.md).
    Records(BTreeMap<String, Shape>),
    /// A value which is not an entity.
    Value(Kind),
    /// An entity of one of these types, e.g. whatever holds an entity.
    AnyOf(Vec<String>),
    /// A definition, of an entity of this type if it is known.
    Definition(Option<String>),
    /// A list of definitions of this type, e.g. from `definitions(...)`.
    Definitions(Option<String>),
    /// One of such a list, read for each item as `each`, or a `for`'s
    /// variable: a definition of this type, which gives the attributes
    /// written for it or its type's defaults.
    Listed(String),
    /// What a form drawn in the place `"option"` calls `subject`: a
    /// definition of an entity of this type, read as an entity made from it
    /// would be, with an entity's attributes and no more (see Forms in
    /// DSL.md).
    Specimen(String),
    /// An Effect Instance, of this status if it is known. It is stored as an
    /// entity, but is not a thing: it is in no place, and holds nothing (see
    /// Instances in docs/engine/statuses.md).
    Instance(Option<String>),
    /// A list of Effect Instances, e.g. from `statuses(x)`.
    Instances,
    /// A reference to a block of this kind, e.g. `status.sheep`. A
    /// definition is `Definition`, as it has a type.
    Block(BlockKind),
    /// A grade of an outcome, of this outcome if it is known, e.g.
    /// `outcome.move.partial` or `roll.steady.grade` (see Outcomes in docs/dsl/rolls.md).
    Grade(Option<String>),
    /// Anything else, or not known until the game runs.
    Unknown,
}

/// The kind of a value which is not an entity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Number,
    Text,
    Bool,
    List,
    Point,
    Area,
}

impl Kind {
    pub(super) fn describe(self) -> &'static str {
        match self {
            Kind::Number => "a number",
            Kind::Text => "text",
            Kind::Bool => "true or false",
            Kind::List => "a list",
            Kind::Point => "a point",
            Kind::Area => "an area",
        }
    }
}

impl Shape {
    pub(super) fn describe(&self) -> String {
        match self {
            Shape::Entity(t) => format!("a {t}"),
            Shape::Entities(t) => format!("a list of {t} entities"),
            Shape::Fields(_) => "a group of values".into(),
            Shape::Records(_) => "a list of groups of values".into(),
            Shape::Value(k) => k.describe().into(),
            Shape::AnyOf(_) => "an entity".into(),
            Shape::Definition(Some(t)) => format!("a definition of a {t}"),
            Shape::Definition(None) => "a definition".into(),
            Shape::Listed(t) => format!("a definition of a {t}"),
            Shape::Definitions(Some(t)) => format!("a list of definitions of a {t}"),
            Shape::Definitions(None) => "a list of definitions".into(),
            Shape::Specimen(t) => format!("a definition of a {t}"),
            Shape::Instance(Some(s)) => format!("a `{s}` status"),
            Shape::Instance(None) => "a status".into(),
            Shape::Instances => "a list of statuses".into(),
            Shape::Block(k) => k.describe().into(),
            Shape::Grade(Some(o)) => format!("a grade of outcome `{o}`"),
            Shape::Grade(None) => "a grade".into(),
            Shape::Unknown => "a value".into(),
        }
    }
}

/// Whether a value of `shape` can be stored in an attribute of type `ty`.
pub(super) fn fits(game: &GameDefinition, shape: &Shape, ty: &AttrType) -> bool {
    match (shape, ty) {
        (Shape::Unknown | Shape::AnyOf(_), _) => true,
        (Shape::Value(Kind::Number), AttrType::Number) => true,
        (Shape::Value(Kind::Text), AttrType::String | AttrType::Enum(_)) => true,
        (Shape::Value(Kind::Bool), AttrType::Bool) => true,
        (Shape::Value(Kind::List), AttrType::List(_) | AttrType::Set(_)) => true,
        (Shape::Value(Kind::Point), AttrType::Point) => true,
        (Shape::Block(BlockKind::Region), AttrType::Region) => true,
        (Shape::Block(BlockKind::Status), AttrType::Status) => true,
        (Shape::Block(BlockKind::Encounter), AttrType::Encounter) => true,
        (Shape::Entity(t), AttrType::Entity(x)) => game.related(t, x),
        (Shape::Definition(t), AttrType::Definition(x)) => match (t, x) {
            (Some(t), Some(x)) => game.related(t, x),
            _ => true,
        },
        (Shape::Listed(t), AttrType::Definition(x)) => {
            x.as_ref().is_none_or(|x| game.related(t, x))
        }
        (Shape::Entities(t), AttrType::List(inner) | AttrType::Set(inner)) => {
            matches!(inner.as_ref(), AttrType::Entity(x) if game.related(t, x))
        }
        (Shape::Definitions(t), AttrType::List(inner) | AttrType::Set(inner)) => {
            match (t, inner.as_ref()) {
                (Some(t), AttrType::Definition(Some(x))) => game.related(t, x),
                (_, AttrType::Definition(_)) => true,
                _ => false,
            }
        }
        (Shape::Instance(_), AttrType::Entity(_)) => true,
        (Shape::Instances, AttrType::List(_) | AttrType::Set(_)) => true,
        _ => false,
    }
}

/// Whether a value of `shape` can be given for a parameter of type `ty`: as
/// `fits`, but an entity must be of the type, not only of a type it extends
/// (see Procedures and Functions in docs/dsl/procedures.md). Content which knows more says so with
/// `is_a` in a `when` or a `require`, which narrows it.
pub(super) fn fits_parameter(game: &GameDefinition, shape: &Shape, ty: &AttrType) -> bool {
    match (shape, ty) {
        (Shape::Entity(t), AttrType::Entity(x)) => game.is_a(t, x),
        (Shape::Entities(t), AttrType::List(inner) | AttrType::Set(inner)) => {
            matches!(inner.as_ref(), AttrType::Entity(x) if game.is_a(t, x))
        }
        _ => fits(game, shape, ty),
    }
}

pub(super) type Scope = BTreeMap<String, Shape>;

/// The entity types which can hold an entity of `type_name` in a slot or
/// container, i.e. what its `location` can be other than a place.
pub(super) fn holder_types(game: &GameDefinition, type_name: &str) -> Vec<String> {
    game.entity_types
        .iter()
        .filter(|t| {
            game.type_chain(&t.name)
                .iter()
                .flat_map(|c| c.slots.iter().chain(c.containers.iter()))
                .any(|h| game.is_a(type_name, &h.holds))
        })
        .map(|t| t.name.clone())
        .collect()
}

/// The shape of a value of type `ty`.
pub(super) fn type_shape(ty: &AttrType) -> Shape {
    match ty {
        AttrType::Entity(x) => Shape::Entity(x.clone()),
        AttrType::List(inner) | AttrType::Set(inner) => match inner.as_ref() {
            AttrType::Entity(x) => Shape::Entities(x.clone()),
            _ => Shape::Value(Kind::List),
        },
        AttrType::Number => Shape::Value(Kind::Number),
        AttrType::String | AttrType::Enum(_) => Shape::Value(Kind::Text),
        AttrType::Bool => Shape::Value(Kind::Bool),
        AttrType::Point => Shape::Value(Kind::Point),
        AttrType::Region => Shape::Block(BlockKind::Region),
        AttrType::Status => Shape::Block(BlockKind::Status),
        AttrType::Encounter => Shape::Block(BlockKind::Encounter),
        AttrType::Definition(t) => Shape::Definition(t.clone()),
    }
}

/// The scope with what an effect's `when` proves about entity types: each
/// `is_a(x, entity_type.<type>)` joined by `&&` makes `x` that type for the
/// effect, where `x` is a name or one of its fields, e.g. `param.target`. So
/// an effect which only applies to creatures can use their attributes.
pub(super) fn narrowed<'a>(scope: &'a Scope, when: Option<&Expr>) -> Cow<'a, Scope> {
    // Copied only if something narrows
    let mut out = Cow::Borrowed(scope);
    let mut pending: Vec<&Expr> = when.into_iter().collect();
    while let Some(e) = pending.pop() {
        match &e.kind {
            ExprKind::Binary(BinaryOp::And, a, b) => {
                pending.push(a);
                pending.push(b);
            }
            ExprKind::Call(f, args) if f == "is_a" && args.len() == 2 => {
                let ty = match args[1].path() {
                    Some(("entity_type", rest)) if rest.len() == 1 => rest[0].to_string(),
                    _ => continue,
                };
                let narrow = Shape::Entity(ty);
                match args[0].path() {
                    Some((root, rest)) if rest.is_empty() && out.contains_key(root) => {
                        out.to_mut().insert(root.to_string(), narrow);
                    }
                    Some((root, rest)) if rest.len() == 1 => {
                        if out.contains_key(root)
                            && let Some(Shape::Fields(fields)) = out.to_mut().get_mut(root)
                        {
                            fields.insert(rest[0].to_string(), narrow);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// `trigger.roll` in a rule or reaction on a roll event: the roll's values,
/// as `roll.<name>` (see Rolls in docs/engine/rolls.md).
pub(super) fn roll_shape(game: &GameDefinition) -> Shape {
    let mut fields = BTreeMap::new();
    for n in ["total", "natural"] {
        fields.insert(n.to_string(), Shape::Value(Kind::Number));
    }
    for n in ["faces", "rolled", "tags", "parts"] {
        fields.insert(n.to_string(), Shape::Value(Kind::List));
    }
    fields.insert("dice".to_string(), Shape::Value(Kind::Text));
    fields.insert("rolled_dice".to_string(), Shape::Records(die_fields()));
    fields.insert("name".to_string(), Shape::Value(Kind::Text));
    fields.insert("flags".to_string(), Shape::Unknown);
    fields.insert("succeeded".to_string(), Shape::Unknown);
    fields.insert("grade".to_string(), Shape::Grade(None));
    fields.insert("extra".to_string(), Shape::Unknown);
    fields.insert("margin".to_string(), Shape::Unknown);
    fields.insert("against".to_string(), Shape::Unknown);
    fields.insert("roller".to_string(), Shape::Unknown);
    fields.insert("symbols".to_string(), symbols_shape(game));
    fields.insert("terms".to_string(), Shape::Unknown);
    fields.insert(ORIGIN.to_string(), origin_shape());
    Shape::Fields(fields)
}

/// An origin: the act something came from (see Origins in docs/dsl/rules.md).
pub(super) fn origin_shape() -> Shape {
    Shape::Fields(BTreeMap::from([
        ("kind".to_string(), Shape::Value(Kind::Text)),
        ("actor".to_string(), Shape::Unknown),
        ("action".to_string(), Shape::Block(BlockKind::Action)),
        ("source".to_string(), Shape::Unknown),
        ("id".to_string(), Shape::Value(Kind::Number)),
    ]))
}

/// A roll's `symbols`: how many of each declared symbol its kept dice show
/// (see Dice in docs/dsl/dice.md).
pub(super) fn symbols_shape(game: &GameDefinition) -> Shape {
    Shape::Fields(
        game.symbols
            .iter()
            .map(|s| (s.name.clone(), Shape::Value(Kind::Number)))
            .collect(),
    )
}

/// One of a roll's `terms`, as a record of its own.
pub(super) fn term_shape(game: &GameDefinition) -> Shape {
    let mut fields = BTreeMap::new();
    for n in ["total", "natural"] {
        fields.insert(n.to_string(), Shape::Value(Kind::Number));
    }
    for n in ["faces", "rolled", "tags"] {
        fields.insert(n.to_string(), Shape::Value(Kind::List));
    }
    fields.insert("dice".to_string(), Shape::Value(Kind::Text));
    fields.insert("symbols".to_string(), symbols_shape(game));
    Shape::Fields(fields)
}

/// `each` in a path's `cost`: one step of a route (see Paths in docs/engine/maps.md).
pub(super) fn step_shape() -> Shape {
    let mut fields = BTreeMap::new();
    fields.insert("from".to_string(), Shape::Value(Kind::Point));
    fields.insert("to".to_string(), Shape::Value(Kind::Point));
    fields.insert("distance".to_string(), Shape::Value(Kind::Number));
    fields.insert("terrain".to_string(), Shape::Value(Kind::List));
    Shape::Fields(fields)
}

/// `each` in a `reroll`'s `dice` condition: one of the roll's own dice.
pub(super) fn die_shape() -> Shape {
    Shape::Fields(die_fields())
}

/// What is read of one of a roll's `rolled_dice`.
pub(super) fn die_fields() -> BTreeMap<String, Shape> {
    let mut fields = BTreeMap::new();
    fields.insert("place".to_string(), Shape::Value(Kind::Number));
    fields.insert("face".to_string(), Shape::Value(Kind::Number));
    fields.insert("sides".to_string(), Shape::Value(Kind::Number));
    fields.insert("kept".to_string(), Shape::Value(Kind::Bool));
    fields.insert("rerolls".to_string(), Shape::Value(Kind::List));
    fields.insert("symbols".to_string(), Shape::Value(Kind::List));
    fields.insert("parts".to_string(), Shape::Value(Kind::List));
    fields.insert("die".to_string(), Shape::Unknown);
    fields
}

pub(super) fn scope_with_self(shape: Shape) -> Scope {
    let mut scope = Scope::new();
    scope.insert("self".into(), shape);
    scope
}

/// The type in `type_name`'s chain which declares derived attribute `name`.
pub(super) fn declaring_type(game: &GameDefinition, type_name: &str, name: &str) -> String {
    game.type_chain(type_name)
        .iter()
        .find(|t| t.derived.iter().any(|d| d.name == name))
        .map_or_else(|| type_name.to_string(), |t| t.name.clone())
}
