//! Evaluating expressions against the world (see Expressions and Language
//! Rules in docs/dsl/language-rules.md). Evaluation never changes the world.

use crate::words::possessive;
use std::cell::{Cell, OnceCell, RefCell};
mod attributes;
mod functions;
mod provenance;
mod select;
mod sizes;
mod statuses;
mod text;

pub use provenance::{Named, Start, Term, Worked};
use select::AreaClause;
pub(crate) use select::OrderKey;

/// Why an entity cannot have a status (see `Eval::immunity`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Immunity {
    /// Its type's `immune_to` gives `to`, which the status is or counts as.
    Immune { to: String },
    /// Its status `by` refuses `refused`, which the status is or counts as.
    KeptOff { by: String, refused: String },
}

use std::collections::BTreeMap;
use std::rc::Rc;

use charming_rpg_dsl::builtins::Builtin;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::expr::{BinaryOp, Expr, ExprKind, UnaryOp};
use charming_rpg_dsl::geometry::{Grid, Point, Token};
use charming_rpg_dsl::model::{
    BlockKind, EntitySource, GameDefinition, RowDef, StatusDef, TableDef,
};

use crate::maps;
use crate::timeline::{Message, Segment};
use crate::world::{EntityId, Instance, Value, World, is_origin};

/// How deeply Derived Attributes and templates may refer to each other. The
/// load-time cycle check makes this a safety net only.
const MAX_DEPTH: u32 = 64;

/// One status's part in a number it changes: a bonus, which may not have
/// counted because of its `stacking`, or a `final`.
#[derive(Debug, Clone, PartialEq)]
pub struct BonusPart {
    pub instance: EntityId,
    pub by: Decimal,
    pub counted: bool,
    pub fin: bool,
    /// The `stacking` it is under, if any.
    pub stacking: Option<String>,
}

/// What a value read while it was being worked out, when something is
/// watching (see Reads in docs/engine/explain.md).
#[derive(Debug, Clone, PartialEq)]
pub struct WatchedRead {
    pub entity: EntityId,
    pub attribute: String,
    /// What it gave, or nothing if reading it failed.
    pub value: Option<Value>,
}

/// The reads of the value being watched: only those it makes itself, so a
/// derived value it reads is one read, and its own reads are not noted.
#[derive(Default)]
struct Watch {
    /// How many reads deep the evaluator is, below the value watched.
    nested: u32,
    reads: Vec<WatchedRead>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvalError {
    pub message: String,
    pub span: Option<Span>,
}

impl EvalError {
    pub(crate) fn new(span: Option<Span>, message: impl Into<String>) -> Self {
        EvalError {
            message: message.into(),
            span,
        }
    }

    /// Where it went wrong, if it does not say already: an effect's place in
    /// the content, for a mistake found while applying it, while one found
    /// working out an expression keeps that expression's own.
    pub(crate) fn or_at(mut self, span: Option<Span>) -> Self {
        if self.span.is_none() {
            self.span = span;
        }
        self
    }
}

/// A mistake found with no place in the content, such as a number too large
/// or dice which cannot be read: whoever knows the place adds it (see
/// `or_at`).
impl From<String> for EvalError {
    fn from(message: String) -> Self {
        EvalError::new(None, message)
    }
}

impl From<&str> for EvalError {
    fn from(message: &str) -> Self {
        EvalError::new(None, message)
    }
}

/// Its message alone: where it went wrong needs the definitions to say (see
/// `error_text`).
impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub type Result<T> = std::result::Result<T, EvalError>;

/// Whether this build holds statuses. The module for the browser does not: it
/// only ever has a world made for a draft or a preview, and the server reads
/// values through the instances before sending them. Leaving them out keeps it
/// within its size (see What the module leaves out in docs/page/module.md).
pub(crate) const STATUSES_RUN: bool = !cfg!(target_arch = "wasm32");

/// Whether this build shuffles, draws and creates entities. The module for
/// the browser does not, for the same reason, and holds no deck's order (see
/// What the module leaves out in docs/page/module.md).
pub(crate) const DECKS: bool = !cfg!(target_arch = "wasm32");

/// Whether this build knows abilities. The module for the browser makes
/// drafts and previews, which have none, so it leaves them out (see What the module carries in docs/page/module.md).
pub(crate) const ABILITIES: bool = !cfg!(target_arch = "wasm32");

/// Whether this build starts prepared encounters. The module for the browser
/// reads none, as its game has no scenario, so it leaves them out (see What
/// the module leaves out in docs/page/module.md).
pub(crate) const PREPARED: bool = !cfg!(target_arch = "wasm32");

/// Names available to an expression, e.g. `self`, `input`, `each`. A scope
/// made from another shares it rather than copying it: cloning one copies
/// nothing, and `with` and `set` add to its own names, over those it was made
/// from. So the scope of each item of a `for`, or of each `let`, costs only
/// what it adds, however much is in scope.
#[derive(Debug, Clone, Default)]
pub struct Scope(Rc<Frame>);

/// The names one scope adds, over those of the scope it was made from.
#[derive(Debug, Clone, Default)]
struct Frame {
    vars: BTreeMap<String, Value>,
    /// Parameters which are attributes, e.g. `skill` for `param.skill`, so
    /// effects can change the attribute itself (see Parameters which are attributes in docs/dsl/procedures.md). They are never values in the world.
    refs: BTreeMap<String, Ref>,
    under: Option<Scope>,
}

impl Scope {
    pub fn new() -> Self {
        Scope::default()
    }

    pub fn with(mut self, name: &str, value: Value) -> Self {
        self.set(name, value);
        self
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.frames().find_map(|f| f.vars.get(name))
    }

    /// Whether the name is in scope, e.g. `self` in a rule but not in a
    /// function.
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn set(&mut self, name: &str, value: Value) {
        self.own().vars.insert(name.to_string(), value);
    }

    /// Makes `param.<name>` name an attribute, for effects.
    pub fn set_ref(&mut self, name: &str, r: Ref) {
        self.own().refs.insert(name.to_string(), r);
    }

    /// The attribute `param.<name>` names, if it names one.
    pub(crate) fn get_ref(&self, name: &str) -> Option<&Ref> {
        self.frames().find_map(|f| f.refs.get(name))
    }

    pub fn of_self(id: Option<EntityId>) -> Self {
        Scope::new().with("self", id.map_or(Value::Null, Value::Entity))
    }

    /// Its own frame, to add to: one shared with another scope gets a new
    /// frame over it, so nothing beneath is copied.
    fn own(&mut self) -> &mut Frame {
        if Rc::get_mut(&mut self.0).is_none() {
            let under = std::mem::take(self);
            *self = Scope(Rc::new(Frame {
                under: Some(under),
                ..Frame::default()
            }));
        }
        Rc::make_mut(&mut self.0)
    }

    /// Its frames, nearest first.
    fn frames(&self) -> impl Iterator<Item = &Frame> {
        std::iter::successors(Some(&*self.0), |f| f.under.as_ref().map(|s| &*s.0))
    }
}

/// Holds the caller's map inside a function. It cannot be written in the DSL.
const MAP_IN_SCOPE: &str = "%map";

/// Somewhere on a map: an entity, or a bare point, which has no map or size
/// of its own.
struct Place {
    map: Option<EntityId>,
    at: Point,
    size: Option<Decimal>,
    /// How far above the ground; a point has none.
    height: Decimal,
}

impl Place {
    /// A point takes up one cell on a grid, and nothing on a measured map.
    fn token(&self, grid: &Grid) -> Token {
        let cell = match grid {
            Grid::Measured { .. } => Decimal::ZERO,
            _ => Decimal::from_int(1).unwrap_or(Decimal::ZERO),
        };
        Token {
            height: self.height,
            ..Token::grounded(self.at, self.size.unwrap_or(cell))
        }
    }
}

/// What a reference argument (`attribute`, `to`) names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ref {
    Attribute(EntityId, String),
    /// A slot or container of an entity.
    Holder(EntityId, String),
    Entity(EntityId),
    /// `off_map`, which is no entity (see Maps in docs/engine/maps.md).
    OffMap,
    /// A clock, set and changed as an attribute is (see Clocks in MVP36.md).
    Clock(String),
}

/// An entity's instances, each with its status (see `Eval::instances`).
type Instances<'a> = Rc<[(&'a Instance, &'a StatusDef)]>;

pub struct Eval<'a> {
    pub game: &'a GameDefinition,
    pub world: &'a World,
    /// What the map is taken to be, for working out what a viewer may be
    /// told, in place of all there is of it.
    known: Option<&'a maps::Known>,
    /// Whether something the viewer cannot know of was asked about.
    asked_unseen: Cell<bool>,
    depth: Cell<u32>,
    /// How many of an entity's instances count, while what is under them is
    /// being read, latest first (see Reading a value in docs/engine/statuses.md).
    ceilings: RefCell<Vec<(EntityId, usize)>>,
    /// The errors in messages, each shown as `ERROR` in its place, for the
    /// Timeline (see Null in docs/dsl/language-rules.md).
    message_errors: RefCell<Vec<EvalError>>,
    /// A template is being worked out into prose, so what it works out is
    /// written as text, its marks escaped (see `Eval::prose`).
    escaping: std::cell::Cell<bool>,
    /// What a value being explained reads, while it is worked out.
    watch: RefCell<Option<Watch>>,
    /// The attributes whose `max` and `min` are being worked out, so one
    /// which reads its own, through another, is read without them.
    limiting: RefCell<Vec<(EntityId, String)>>,
    /// Each entity's instances, in the order they started, with their
    /// statuses, worked out once: every attribute read asks for its instances.
    by_entity: OnceCell<BTreeMap<EntityId, Instances<'a>>>,
    /// For a form drawn of a definition, the entity made from each, which
    /// its attributes are read of (see Forms in docs/dsl/sheets.md).
    specimens: BTreeMap<String, EntityId>,
}

impl<'a> Eval<'a> {
    pub fn new(game: &'a GameDefinition, world: &'a World) -> Self {
        crate::budget::refill_shown();
        Eval {
            game,
            world,
            known: None,
            asked_unseen: Cell::new(false),
            depth: Cell::new(0),
            ceilings: RefCell::new(Vec::new()),
            message_errors: RefCell::new(Vec::new()),
            escaping: std::cell::Cell::new(false),
            watch: RefCell::new(None),
            limiting: RefCell::new(Vec::new()),
            by_entity: OnceCell::new(),
            specimens: BTreeMap::new(),
        }
    }

    /// With each of these definitions read as the entity made from it, so a
    /// form drawn of a definition reads its attributes.
    pub fn with_specimens(mut self, specimens: BTreeMap<String, EntityId>) -> Self {
        self.specimens = specimens;
        self
    }

    /// The least and most an attribute of an entity may be, from its
    /// `min` and `max`, read on the entity (see An attribute's `max` and
    /// `min` in MVP36.md). A limit which reads, through another value, the
    /// attribute it limits is read as there being none.
    pub(crate) fn limits(
        &self,
        id: EntityId,
        attr: &str,
    ) -> Result<(Option<Decimal>, Option<Decimal>)> {
        if !self.game.has_limits() {
            return Ok((None, None));
        }
        let Some(def) = self
            .world
            .entity(id)
            .and_then(|e| self.game.attribute(&e.entity_type, attr))
        else {
            return Ok((None, None));
        };
        if def.max.is_none() && def.min.is_none() {
            return Ok((None, None));
        }
        let key = (id, attr.to_string());
        if self.limiting.borrow().contains(&key) {
            return Ok((None, None));
        }
        self.limiting.borrow_mut().push(key);
        let scope = Scope::of_self(Some(id));
        let read = |limit: &Option<Expr>| -> Result<Option<Decimal>> {
            match limit {
                None => Ok(None),
                Some(e) => match self.eval(e, &scope)? {
                    Value::Number(n) => Ok(Some(n)),
                    Value::Null => Ok(None),
                    other => Err(EvalError::new(
                        e.span,
                        format!(
                            "the limit of `{attr}` must be a number, not {}",
                            other.type_name()
                        ),
                    )),
                },
            }
        };
        let out = read(&def.min).and_then(|min| Ok((min, read(&def.max)?)));
        self.limiting.borrow_mut().pop();
        out
    }

    /// A number held to an attribute's limits, and the limit it was held
    /// to, if it was.
    pub(crate) fn held(
        &self,
        id: EntityId,
        attr: &str,
        n: Decimal,
    ) -> Result<(Decimal, Option<Decimal>)> {
        let (min, max) = self.limits(id, attr)?;
        Ok(match (min, max) {
            (_, Some(max)) if n > max => (max, Some(max)),
            (Some(min), _) if n < min => (min, Some(min)),
            _ => (n, None),
        })
    }

    /// Reads walls, terrain and regions from what `known` holds of its map,
    /// and takes anything it says is unseen to be nothing, so that nothing
    /// worked out from this says more than that (see Moving into what cannot be seen in docs/engine/maps.md).
    pub fn knowing(mut self, known: &'a maps::Known) -> Self {
        self.known = Some(known);
        self
    }

    /// Whether what is taken as known leaves this out.
    fn unseen(&self, id: EntityId) -> bool {
        self.known.is_some_and(|k| k.unseen.contains(&id))
    }

    /// `unseen`, for something being read, which is noted.
    fn asking_after(&self, id: EntityId) -> bool {
        let unseen = self.unseen(id);
        if unseen {
            self.asked_unseen.set(true);
        }
        unseen
    }

    /// Where something stands, as far as is known.
    pub(crate) fn known_position(&self, id: EntityId) -> Option<charming_rpg_dsl::geometry::Point> {
        if self.asking_after(id) {
            return None;
        }
        self.world.position(id)
    }

    /// Works something out, or if it fails after asking after what is not
    /// known, gives `instead`: rules written for the real world may not
    /// expect nothing there, and a viewer must not be told why it failed.
    pub(crate) fn or_if_unseen<T>(&self, instead: T, f: impl FnOnce() -> Result<T>) -> Result<T> {
        self.asked_unseen.set(false);
        match f() {
            Err(_) if self.asked_unseen.get() => Ok(instead),
            other => other,
        }
    }

    /// Whether the last `or_if_unseen` asked after what is not known.
    pub(crate) fn did_ask_unseen(&self) -> bool {
        self.asked_unseen.get()
    }

    /// What a function can read of a map, if it is the one taken as known.
    fn known_of(&self, map: EntityId) -> Option<&'a maps::Known> {
        self.known.filter(|k| k.map == map)
    }

    pub(crate) fn walls_of(
        &self,
        map: EntityId,
        what: &str,
    ) -> Result<Vec<charming_rpg_dsl::geometry::Segment>> {
        match self.known_of(map) {
            Some(known) => Ok(known.walls_stopping(what)),
            // A barrier's `stops` is an expression, which could read this.
            None => self.deeper(None, || maps::all_lines_stopping(self, map, what)),
        }
    }

    pub(crate) fn deeper<T>(&self, span: Option<Span>, f: impl FnOnce() -> Result<T>) -> Result<T> {
        let depth = self.depth.get();
        if depth >= MAX_DEPTH {
            return Err(EvalError::new(
                span,
                "derived attributes and names refer to each other too deeply",
            ));
        }
        self.depth.set(depth + 1);
        let result = f();
        self.depth.set(depth);
        result
    }

    /// Works out an expression. In a tick, each costs a step, and what
    /// makes a list or text costs its size as well (see The budget of steps in docs/engine/ticks.md).
    pub fn eval(&self, e: &Expr, scope: &Scope) -> Result<Value> {
        let spent = |m| EvalError::new(e.span, m);
        crate::budget::charge(1).map_err(spent)?;
        let value = self.work_out(e, scope)?;
        if matches!(
            e.kind,
            ExprKind::Call(..) | ExprKind::Array(_) | ExprKind::For { .. } | ExprKind::Binary(..)
        ) {
            crate::budget::charge_size(&value).map_err(spent)?;
        }
        Ok(value)
    }

    fn work_out(&self, e: &Expr, scope: &Scope) -> Result<Value> {
        match &e.kind {
            ExprKind::Null => Ok(Value::Null),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Number(n) => Ok(Value::Number(*n)),
            ExprKind::String(s) => Ok(Value::String(s.clone())),
            ExprKind::Template(parts) => Ok(Value::String(self.template_text(parts, scope)?)),
            ExprKind::Array(items) => Ok(Value::List(
                items
                    .iter()
                    .map(|i| self.eval(i, scope))
                    .collect::<Result<_>>()?,
            )),
            ExprKind::Object(fields) => Ok(Value::Object(
                fields
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), self.eval(v, scope)?)))
                    .collect::<Result<_>>()?,
            )),
            ExprKind::Var(name) => scope
                .get(name)
                .cloned()
                .ok_or_else(|| EvalError::new(e.span, format!("`{name}` is not available here"))),
            ExprKind::GetAttr(inner, attr) => {
                // Every row of a table, in order (see Tables in docs/dsl/tables.md).
                if let Some(name) = table_named(e, scope) {
                    let table = self.table(e.span, name)?;
                    return Ok(Value::List(
                        table
                            .rows
                            .iter()
                            .map(|r| self.row_value(table, r, scope))
                            .collect::<Result<_>>()?,
                    ));
                }
                if let ExprKind::Var(root) = &inner.kind
                    && !scope.has(root)
                {
                    return self.block_reference(e.span, root, attr);
                }
                // `underlying(x).y` reads `y` with no instances counting.
                if STATUSES_RUN
                    && let ExprKind::Call(name, args) = &inner.kind
                    && Builtin::named(name) == Some(Builtin::Underlying)
                    && let [entity] = args.as_slice()
                {
                    let owner = self.eval(entity, scope)?;
                    return self.get_beneath(e.span, &owner, attr);
                }
                let owner = self.eval(inner, scope)?;
                self.get(e.span, &owner, attr)
            }
            ExprKind::Index(inner, index) if table_named(inner, scope).is_some() => {
                let name = table_named(inner, scope).unwrap_or_default();
                let key = self.eval(index, scope)?;
                let table = self.table(e.span, name)?;
                let column = table.column(&table.key).unwrap_or(0);
                let row = table.rows.iter().find(|r| {
                    r.cells.get(column).is_some_and(|c| match (&c.kind, &key) {
                        (ExprKind::String(a), Value::String(b)) => a == b,
                        (ExprKind::Number(a), Value::Number(b)) => a == b,
                        _ => false,
                    })
                });
                match row {
                    Some(row) => self.row_value(table, row, scope),
                    None => Err(EvalError::new(
                        e.span,
                        format!(
                            "table `{name}` has no row `{}`; use `try(...)` for a key which may not be there",
                            match &key {
                                Value::String(s) => s.clone(),
                                Value::Number(n) => n.to_string(),
                                other => other.type_name().to_string(),
                            }
                        ),
                    )),
                }
            }
            ExprKind::Index(inner, index) => {
                let owner = self.eval(inner, scope)?;
                let index = self.eval(index, scope)?;
                match (&owner, &index) {
                    (Value::Null, _) => Ok(Value::Null),
                    (Value::List(items), Value::Number(i)) => i
                        .to_int()
                        .and_then(|i| usize::try_from(i).ok())
                        .and_then(|i| items.get(i).cloned())
                        .ok_or_else(|| {
                            EvalError::new(
                                e.span,
                                format!(
                                    "there is no item {i} in this list of {}; count from 0, and use `try(...)` for a list which may be shorter",
                                    items.len()
                                ),
                            )
                        }),
                    (Value::Object(fields), Value::String(k)) => fields
                        .get(k)
                        .cloned()
                        .ok_or_else(|| EvalError::new(e.span, format!("there is no `{k}` here"))),
                    _ => Err(EvalError::new(
                        e.span,
                        format!(
                            "cannot look up {} in {}",
                            index.type_name(),
                            owner.type_name()
                        ),
                    )),
                }
            }
            ExprKind::Unary(op, inner) => {
                let v = self.eval(inner, scope)?;
                match (op, v) {
                    (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    (UnaryOp::Neg, Value::Number(n)) => n
                        .checked_neg()
                        .map(Value::Number)
                        .ok_or_else(|| EvalError::new(e.span, TOO_LARGE)),
                    (UnaryOp::Not, v) => {
                        Err(self.wrong_kind(inner, scope, &v, "true or false", "with `!`"))
                    }
                    (UnaryOp::Neg, v) => {
                        Err(self.wrong_kind(inner, scope, &v, "a number", "with `-`"))
                    }
                }
            }
            ExprKind::Binary(op, a, b) => self.binary(e.span, *op, a, b, scope),
            ExprKind::Cond(c, a, b) => {
                if self.condition(c, scope)? {
                    self.eval(a, scope)
                } else {
                    self.eval(b, scope)
                }
            }
            ExprKind::Call(name, args) => self.call(e.span, name, args, scope),
            ExprKind::For {
                var,
                collection,
                value,
                cond,
                index,
            } => {
                let items = match self.eval(collection, scope)? {
                    Value::List(items) => items,
                    Value::Null => Vec::new(),
                    other => {
                        return Err(EvalError::new(
                            collection.span,
                            format!("`for` needs a list, not {}", other.type_name()),
                        ));
                    }
                };
                let mut out = Vec::new();
                for (i, item) in items.into_iter().enumerate() {
                    let mut inner = scope.clone().with(var, item);
                    if let Some(index) = index {
                        inner.set(index, count(i));
                    }
                    if let Some(c) = cond
                        && !self.condition(c, &inner)?
                    {
                        continue;
                    }
                    out.push(self.eval(value, &inner)?);
                }
                Ok(Value::List(out))
            }
        }
    }

    /// Evaluates a condition, which must be true or false.
    pub fn condition(&self, e: &Expr, scope: &Scope) -> Result<bool> {
        match self.eval(e, scope)? {
            Value::Bool(b) => Ok(b),
            v => Err(self.wrong_kind(e, scope, &v, "true or false", "as a condition")),
        }
    }

    /// A number, e.g. a roll's `margin`.
    pub fn number(&self, e: &Expr, scope: &Scope) -> Result<Decimal> {
        match self.eval(e, scope)? {
            Value::Number(n) => Ok(n),
            v => Err(self.wrong_kind(e, scope, &v, "a number", "here")),
        }
    }

    /// An error for a value of the wrong kind. For nothing, it explains in
    /// game terms where the nothing came from, e.g. an empty hand (see
    /// Errors in game terms in docs/dsl/errors.md).
    fn wrong_kind(
        &self,
        e: &Expr,
        scope: &Scope,
        v: &Value,
        needed: &str,
        context: &str,
    ) -> EvalError {
        let text = self.source_text(e);
        let quoted = text
            .as_deref()
            .map_or_else(|| "this".to_string(), |t| format!("`{t}`"));
        if *v != Value::Null {
            return EvalError::new(
                e.span,
                format!("{quoted} needs to be {needed}, but is {}", v.type_name()),
            );
        }
        // A distance is nothing off one map, where no number is right: 0
        // would put what is not there in reach
        if let ExprKind::Call(f, args) = &e.kind
            && f == "distance"
            && let [a, b] = args.as_slice()
        {
            let side = |x: &Expr| self.source_text(x).unwrap_or_else(|| "...".to_string());
            return EvalError::new(
                e.span,
                format!(
                    "{quoted} is nothing, because the two are not on one map, so it cannot be used {context}; use `in_range({}, {}, ...)`, which is false then",
                    side(a),
                    side(b)
                ),
            );
        }
        let why = self
            .why_nothing(e, scope)
            .map(|w| format!(", because {w}"))
            .unwrap_or_default();
        let fallback = text.map_or_else(
            || "default(..., value)".to_string(),
            |t| format!("default({t}, ...)"),
        );
        EvalError::new(
            e.span,
            format!(
                "{quoted} is nothing{why}, so it cannot be used {context}; use `{fallback}` to say what to use instead"
            ),
        )
    }

    /// What an expression read, in words, e.g. `THROW of Uugh = 40`,
    /// `skill = 40`, `roll throw = 23`, for recording on the Timeline.
    pub fn reads(&self, e: &Expr, scope: &Scope) -> Vec<String> {
        let paths = e.longest_paths();
        let mut out: Vec<String> = Vec::new();
        for path in paths {
            let Some((root, steps)) = path.path() else {
                continue;
            };
            let text = match (root, steps.as_slice()) {
                ("let", [name, ..]) => match self.eval(path, scope) {
                    Ok(v) => format!("{name} = {}", self.read_text(&v)),
                    Err(_) => continue,
                },
                ("roll", [name, field @ ..]) => {
                    let field = field.first().copied().unwrap_or("total");
                    let shown = if field == "total" {
                        String::new()
                    } else {
                        format!(" {field}")
                    };
                    match self.eval(path, scope) {
                        Ok(v) => format!("roll {name}{shown} = {}", self.read_text(&v)),
                        Err(_) => continue,
                    }
                }
                (_, []) => continue,
                (_, [.., last]) => {
                    let ExprKind::GetAttr(owner, _) = &path.kind else {
                        continue;
                    };
                    let (Ok(owner), Ok(value)) = (self.eval(owner, scope), self.eval(path, scope))
                    else {
                        continue;
                    };
                    match owner {
                        Value::Entity(id) => {
                            let bonuses = self
                                .bonus_text(id, last)
                                .map_or(String::new(), |b| format!(" ({b})"));
                            format!(
                                "{last} of {} = {}{bonuses}",
                                self.name_or_error(id),
                                self.read_text(&value)
                            )
                        }
                        _ => format!(
                            "{} = {}",
                            steps
                                .iter()
                                .fold(root.to_string(), |a, s| format!("{a}.{s}")),
                            self.read_text(&value)
                        ),
                    }
                }
            };
            if !out.contains(&text) {
                out.push(text);
            }
        }
        self.function_reads(e, scope, &mut out);
        out
    }

    /// A value as written in a Timeline read: text in quotes, so it is
    /// told apart from names.
    pub fn read_text(&self, v: &Value) -> String {
        match v {
            Value::String(s) => format!("\"{s}\""),
            Value::Block { kind, name } => format!("{}.{name}", kind.root()),
            Value::List(items) => {
                let items: Vec<String> = items.iter().map(|i| self.read_text(i)).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Object(fields) if is_origin(fields) => self.origin_text(fields),
            Value::Object(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| format!("{k} = {}", self.read_text(v)))
                    .collect();
                format!("{{{}}}", fields.join(", "))
            }
            other => self.value_text(other),
        }
    }

    /// An origin as a read shows it: who did what, and its act's entry,
    /// e.g. `Hero's strike (#12)`, or `command (#9)` (see Origins in docs/dsl/rules.md).
    fn origin_text(&self, fields: &BTreeMap<String, Value>) -> String {
        let what = match fields.get("action") {
            Some(Value::Block { name, .. }) => name.clone(),
            _ => match fields.get("kind") {
                Some(Value::String(kind)) => kind.clone(),
                _ => String::new(),
            },
        };
        let done = match fields.get("actor") {
            Some(Value::Entity(id)) => format!("{} {what}", possessive(&self.name_or_error(*id))),
            _ => what,
        };
        match fields.get("id") {
            Some(id) => format!("{done} (#{})", self.value_text(id)),
            None => done,
        }
    }

    /// The DSL text of an expression, if it is on one line.
    fn source_text(&self, e: &Expr) -> Option<String> {
        let span = e.span?;
        let text = self
            .game
            .sources
            .file(span.file)?
            .text
            .get(span.start as usize..span.end as usize)?;
        (!text.contains('\n')).then(|| text.to_string())
    }

    /// For a path such as `self.hand.WEAPON_BONK`, which step first gave
    /// nothing, in game terms, e.g. "Uugh's hand is empty".
    fn why_nothing(&self, e: &Expr, scope: &Scope) -> Option<String> {
        let (root, steps) = e.path()?;
        let mut value = scope.get(root)?.clone();
        if value == Value::Null {
            return Some(format!("`{root}` is nothing here"));
        }
        for step in steps {
            let next = self.get(None, &value, step).ok()?;
            if next == Value::Null {
                let Value::Entity(id) = value else {
                    return None;
                };
                let name = self.name_or_error(id);
                let entity_type = self
                    .world
                    .entity(id)
                    .map(|x| x.entity_type.clone())
                    .unwrap_or_default();
                let is_holder = self.game.slot_of(&entity_type, step).is_some()
                    || self.game.container_of(&entity_type, step).is_some();
                return Some(if is_holder {
                    // A slot as words, `origin_casting` as "origin casting"
                    format!(
                        "{} {} is empty",
                        possessive(&name),
                        self.game.holder_phrase(&entity_type, step)
                    )
                } else {
                    format!("{name} has no {step}")
                });
            }
            value = next;
        }
        None
    }

    fn block_reference(&self, span: Option<Span>, kind: &str, name: &str) -> Result<Value> {
        match kind {
            // The segments it has filled (see Clocks in MVP36.md)
            "clock" if self.game.clock(name).is_some() => Ok(Value::Number(
                self.world
                    .clocks
                    .get(name)
                    .copied()
                    .unwrap_or(Decimal::ZERO),
            )),
            "entity" => self
                .world
                .by_key(name)
                .map(|e| Value::Entity(e.id))
                .ok_or_else(|| EvalError::new(span, format!("there is no entity `{name}`"))),
            // `outcome.move` names its grades, e.g. `outcome.move.partial`
            // (see Outcomes in docs/dsl/rolls.md).
            "outcome" => {
                let o = self
                    .game
                    .outcome(name)
                    .ok_or_else(|| EvalError::new(span, format!("there is no outcome `{name}`")))?;
                Ok(Value::Object(
                    o.grades
                        .iter()
                        .map(|g| {
                            let grade = format!("{name}.{}", g.name);
                            (g.name.clone(), Value::block(BlockKind::Grade, &grade))
                        })
                        .collect(),
                ))
            }
            _ if let Some(kind) = BlockKind::named(kind) => Ok(Value::block(kind, name)),
            "time" if name == "now" => {
                crate::budget::note_time_read();
                Ok(Value::Number(
                    i64::try_from(*self.world.time.now)
                        .ok()
                        .and_then(Decimal::from_int)
                        .ok_or_else(|| EvalError::new(span, "Game Time is too large"))?,
                ))
            }
            _ => Err(EvalError::new(
                span,
                format!("`{kind}` is not available here"),
            )),
        }
    }

    fn table(&self, span: Option<Span>, name: &str) -> Result<&'a TableDef> {
        self.game
            .table(name)
            .ok_or_else(|| EvalError::new(span, format!("there is no table `{name}`")))
    }

    /// A row of a table: its key, and each column's value but templates,
    /// which only a block made from the row works out.
    pub(crate) fn row_value(&self, table: &TableDef, row: &RowDef, scope: &Scope) -> Result<Value> {
        let mut fields = BTreeMap::new();
        for (column, cell) in table.columns.iter().zip(&row.cells) {
            if column.template {
                continue;
            }
            let value = self.eval(cell, scope)?;
            if column.name == table.key {
                fields.insert("key".to_string(), value.clone());
            }
            fields.insert(column.name.clone(), value);
        }
        Ok(Value::Object(fields))
    }

    pub(crate) fn get(&self, span: Option<Span>, owner: &Value, attr: &str) -> Result<Value> {
        match owner {
            // Reading an attribute of an empty slot gives null (see Null in docs/dsl/language-rules.md).
            Value::Null => Ok(Value::Null),
            Value::Entity(id) => self.attribute(span, *id, attr),
            Value::Object(fields) => fields
                .get(attr)
                .cloned()
                .ok_or_else(|| EvalError::new(span, format!("`{attr}` is not available here"))),
            Value::Point(p) if attr == "x" => Ok(Value::Number(p.x)),
            Value::Point(p) if attr == "y" => Ok(Value::Number(p.y)),
            // A status's label, as the page calls it, e.g. "Poisoned"; its
            // key if it has gone.
            Value::Block {
                kind: BlockKind::Status,
                name,
            } if attr == "label" => match self.game.status(name) {
                Some(def) => Ok(Value::String(self.text(&def.label, &Scope::of_self(None))?)),
                None => Ok(Value::String(name.clone())),
            },
            // A definition's name, as what is made from it is called, e.g. an
            // option's label "Owl"; its key if it gives none.
            Value::Block {
                kind: BlockKind::Definition,
                name,
            } if attr == "name" => {
                let shown = self
                    .game
                    .definition(name)
                    .and_then(|d| d.display_name.as_ref());
                match shown {
                    Some(e) => Ok(Value::String(self.text(e, &Scope::of_self(None))?)),
                    None => Ok(Value::String(name.clone())),
                }
            }
            // What a form drawn of a definition reads: the entity made from
            // it. Anywhere else a definition gives what it was written
            // with, or its type's default, as no entity has been made from
            // it; and nothing, null, for what it has no value for (see
            // References to blocks in docs/dsl/language-rules.md).
            Value::Block {
                kind: BlockKind::Definition,
                name,
            } => match self.specimens.get(name) {
                Some(id) => self.attribute(span, *id, attr),
                None => self.definition_attribute(name, attr),
            },
            other => Err(EvalError::new(
                span,
                format!("{} has no `{attr}`", other.type_name()),
            )),
        }
    }

    /// What definition `name` gives attribute `attr`: the value written
    /// for it, else the default of its type, worked out with no entity, so
    /// one which reads `self` is an error; null if there is none.
    fn definition_attribute(&self, name: &str, attr: &str) -> Result<Value> {
        let Some(def) = self.game.definition(name) else {
            return Ok(Value::Null);
        };
        let written = def.values.iter().find(|(n, _)| n == attr).map(|(_, e)| e);
        match written.or_else(|| self.game.default_of(&def.entity_type, attr)) {
            Some(e) => self.eval(e, &Scope::new()),
            None => Ok(Value::Null),
        }
    }

    fn binary(
        &self,
        span: Option<Span>,
        op: BinaryOp,
        a: &Expr,
        b: &Expr,
        scope: &Scope,
    ) -> Result<Value> {
        match op {
            BinaryOp::And => {
                return Ok(Value::Bool(
                    self.condition(a, scope)? && self.condition(b, scope)?,
                ));
            }
            BinaryOp::Or => {
                return Ok(Value::Bool(
                    self.condition(a, scope)? || self.condition(b, scope)?,
                ));
            }
            _ => {}
        }
        let x = self.eval(a, scope)?;
        let y = self.eval(b, scope)?;
        match op {
            BinaryOp::Eq => return Ok(Value::Bool(x == y)),
            BinaryOp::NotEq => return Ok(Value::Bool(x != y)),
            _ => {}
        }
        if let Some(order) = self.grade_order(span, &x, &y)? {
            return Ok(Value::Bool(match op {
                BinaryOp::Less => order.is_lt(),
                BinaryOp::LessEq => order.is_le(),
                BinaryOp::Greater => order.is_gt(),
                BinaryOp::GreaterEq => order.is_ge(),
                _ => return Err(EvalError::new(span, "grades cannot be added up")),
            }));
        }
        let (Value::Number(x), Value::Number(y)) = (&x, &y) else {
            let culprit = if matches!(x, Value::Number(_)) {
                &y
            } else {
                &x
            };
            let culprit_expr = if matches!(x, Value::Number(_)) { b } else { a };
            let context = match op {
                BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq => {
                    "in a comparison"
                }
                _ => "in arithmetic",
            };
            return Err(self.wrong_kind(culprit_expr, scope, culprit, "a number", context));
        };
        let (x, y) = (*x, *y);
        let overflow = || EvalError::new(span, TOO_LARGE);
        Ok(match op {
            BinaryOp::Add => Value::Number(x.checked_add(y).ok_or_else(overflow)?),
            BinaryOp::Sub => Value::Number(x.checked_sub(y).ok_or_else(overflow)?),
            BinaryOp::Mul => Value::Number(x.checked_mul(y).ok_or_else(overflow)?),
            BinaryOp::Div => {
                if y == Decimal::ZERO {
                    return Err(divide_by_zero(b.span));
                }
                Value::Number(x.checked_div(y).ok_or_else(overflow)?)
            }
            BinaryOp::Mod => {
                if y == Decimal::ZERO {
                    return Err(EvalError::new(
                        b.span,
                        "this takes the remainder of a division by 0, which has no answer; check the number after `%` cannot be 0, e.g. with `max(1, ...)`",
                    ));
                }
                Value::Number(x.checked_rem(y).ok_or_else(overflow)?)
            }
            BinaryOp::Less => Value::Bool(x < y),
            BinaryOp::LessEq => Value::Bool(x <= y),
            BinaryOp::Greater => Value::Bool(x > y),
            BinaryOp::GreaterEq => Value::Bool(x >= y),
            BinaryOp::Eq | BinaryOp::NotEq | BinaryOp::And | BinaryOp::Or => Value::Null,
        })
    }

    /// The order of two grades of one outcome, lowest first, or `None` if
    /// neither is a grade (see Outcomes in docs/dsl/rolls.md).
    fn grade_order(
        &self,
        span: Option<Span>,
        x: &Value,
        y: &Value,
    ) -> Result<Option<std::cmp::Ordering>> {
        fn grade(v: &Value) -> Option<(&str, &str)> {
            match v {
                Value::Block {
                    kind: BlockKind::Grade,
                    name,
                } => name.split_once('.'),
                _ => None,
            }
        }
        let (a, b) = match (grade(x), grade(y)) {
            (None, None) => return Ok(None),
            (Some(a), Some(b)) if a.0 == b.0 => (a, b),
            _ => {
                return Err(EvalError::new(
                    span,
                    format!(
                        "{} and {} have no order between them; grades compare only with grades of the same outcome",
                        self.read_text(x),
                        self.read_text(y)
                    ),
                ));
            }
        };
        let rank = |(outcome, grade): (&str, &str)| {
            self.game
                .outcome(outcome)
                .and_then(|o| o.rank(grade))
                .ok_or_else(|| {
                    EvalError::new(span, format!("there is no grade `{outcome}.{grade}`"))
                })
        };
        Ok(Some(rank(a)?.cmp(&rank(b)?)))
    }

    /// Resolves a reference argument, e.g. `input.target.LIF` or `self.hand`.
    pub fn reference(&self, e: &Expr, scope: &Scope) -> Result<Ref> {
        if let Some(("param", [name])) = e.path().as_ref().map(|(r, x)| (*r, x.as_slice()))
            && let Some(r) = scope.get_ref(name)
        {
            return Ok(r.clone());
        }
        if matches!(&e.kind, ExprKind::Var(v) if v == "off_map" && !scope.has(v)) {
            return Ok(Ref::OffMap);
        }
        if let Some(("clock", [name])) = e.path().as_ref().map(|(r, x)| (*r, x.as_slice()))
            && !scope.has("clock")
        {
            return Ok(Ref::Clock((*name).to_string()));
        }
        match &e.kind {
            ExprKind::GetAttr(inner, attr) => self.attribute_reference(e, inner, attr, scope),
            _ => match self.eval(e, scope)? {
                Value::Entity(id) => Ok(Ref::Entity(id)),
                other => Err(EvalError::new(
                    e.span,
                    format!("this names {}, not an entity", other.type_name()),
                )),
            },
        }
    }

    /// The entities chosen by an input or panel list.
    pub fn source(&self, source: &EntitySource, scope: &Scope) -> Result<Vec<EntityId>> {
        match source {
            EntitySource::Items(e) => self.entities(e, scope),
            EntitySource::Select(s) => self.select(s, scope),
        }
    }

    /// The reference `owner.attr` names: a held thing, an attribute or an entity.
    fn attribute_reference(
        &self,
        e: &Expr,
        inner: &Expr,
        attr: &String,
        scope: &Scope,
    ) -> Result<Ref> {
        let owner = match &inner.kind {
            ExprKind::Var(root) if !scope.has(root) => {
                self.block_reference(inner.span, root, attr)?
            }
            _ => self.eval(inner, scope)?,
        };
        // `entity.cave` names the entity itself.
        if let ExprKind::Var(root) = &inner.kind
            && root == "entity"
            && !scope.has(root)
        {
            return match owner {
                Value::Entity(id) => Ok(Ref::Entity(id)),
                _ => Err(EvalError::new(e.span, "this does not name an entity")),
            };
        }
        let id = match owner {
            Value::Entity(id) => id,
            Value::Null => {
                return Err(EvalError::new(
                    inner.span,
                    format!("this is nothing, so it has no `{attr}`"),
                ));
            }
            Value::Object(_) => {
                return match self.eval(e, scope)? {
                    Value::Entity(id) => Ok(Ref::Entity(id)),
                    other => Err(EvalError::new(
                        e.span,
                        format!("this names {}, not an entity", other.type_name()),
                    )),
                };
            }
            other => {
                return Err(EvalError::new(
                    inner.span,
                    format!("{} has no `{attr}`", other.type_name()),
                ));
            }
        };
        let entity = self
            .world
            .entity(id)
            .ok_or_else(|| EvalError::new(e.span, "this entity no longer exists"))?;
        if self.game.slot_of(&entity.entity_type, attr).is_some()
            || self.game.container_of(&entity.entity_type, attr).is_some()
        {
            Ok(Ref::Holder(id, attr.clone()))
        } else if self.game.attribute(&entity.entity_type, attr).is_some() {
            Ok(Ref::Attribute(id, attr.clone()))
        } else {
            match self.attribute(e.span, id, attr)? {
                Value::Entity(target) => Ok(Ref::Entity(target)),
                other => Err(EvalError::new(
                    e.span,
                    format!(
                        "`{attr}` is {}, which cannot be changed here",
                        other.type_name()
                    ),
                )),
            }
        }
    }
}

/// An error for a value of the wrong kind, explaining `null` in game terms
/// (see Errors in game terms in docs/dsl/errors.md).
fn divide_by_zero(span: Option<Span>) -> EvalError {
    EvalError::new(
        span,
        "this divides by 0, which has no answer; check the number after `/` cannot be 0, e.g. with `max(1, ...)`",
    )
}

fn null_aware(span: Option<Span>, v: &Value, message: &str) -> EvalError {
    if *v == Value::Null {
        EvalError::new(
            span,
            "this is nothing (for example an empty hand), so it cannot be used here; use `default(..., value)` to say what nothing means",
        )
    } else {
        EvalError::new(span, message)
    }
}

/// A count, as a number.
fn count(n: usize) -> Value {
    Value::Number(
        i64::try_from(n)
            .ok()
            .and_then(Decimal::from_int)
            .unwrap_or(Decimal::ZERO),
    )
}

/// Joins neighbouring text segments.
fn merge_text(segments: Message) -> Message {
    let mut out: Message = Vec::new();
    for s in segments {
        match (out.last_mut(), s) {
            (Some(Segment::Text(prev)), Segment::Text(t)) => prev.push_str(&t),
            (_, s) => out.push(s),
        }
    }
    out
}

/// Numbers added up exactly.
fn sum(span: Option<Span>, numbers: impl Iterator<Item = Decimal>) -> Result<Decimal> {
    let mut total = Decimal::ZERO;
    for n in numbers {
        total = total.checked_add(n).ok_or_else(|| too_large(span))?;
    }
    Ok(total)
}

fn too_large(span: Option<Span>) -> EvalError {
    EvalError::new(span, "a number with its bonuses is too large")
}

/// What an author is told when arithmetic goes past what a number holds (see
/// Numbers in docs/dsl/language-rules.md). The largest is `i64::MAX` thousandths.
pub(crate) const TOO_LARGE: &str = "number too large; numbers hold up to about 9,223,372,036,854, with 3 decimal places (see Numbers in docs/dsl/language-rules.md)";

/// The table `e` names, if it is `table.<name>`.
pub(crate) fn table_named<'e>(e: &'e Expr, scope: &Scope) -> Option<&'e str> {
    match &e.kind {
        ExprKind::GetAttr(inner, name) => match &inner.kind {
            ExprKind::Var(root) if root == "table" && !scope.has(root) => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// What a message or a name shows where its value could not be worked out.
pub const ERROR_TEXT: &str = "ERROR";

/// An entity which was there and is not: something removed it, earlier in
/// this tick or before, while what reads it still holds it.
fn gone(id: EntityId, what: &str) -> String {
    format!(
        "entity #{} no longer exists, so it has no {what}; something removed it while it was still held or named, e.g. in a list or an attribute",
        id.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_made_from_another_adds_to_it_and_leaves_it_alone() {
        let outer = Scope::of_self(Some(EntityId(1))).with("each", Value::whole(1));
        let mut inner = outer.clone().with("each", Value::whole(2));
        inner.set("let", Value::whole(3));
        assert_eq!(inner.get("each"), Some(&Value::whole(2)));
        assert_eq!(inner.get("self"), Some(&Value::Entity(EntityId(1))));
        assert!(inner.has("let"));
        assert_eq!(outer.get("each"), Some(&Value::whole(1)));
        assert!(!outer.has("let"));
        // Adding to one no other scope shares changes it in place
        let mut alone = Scope::new();
        alone.set("a", Value::whole(1));
        alone.set("a", Value::whole(2));
        assert_eq!(alone.get("a"), Some(&Value::whole(2)));
        assert_eq!(alone.frames().count(), 1);
    }

    #[test]
    fn an_attribute_parameter_is_found_beneath() {
        let mut outer = Scope::new();
        outer.set_ref("skill", Ref::Attribute(EntityId(1), "SKILL".into()));
        let inner = outer.clone().with("each", Value::Null);
        assert_eq!(
            inner.get_ref("skill"),
            Some(&Ref::Attribute(EntityId(1), "SKILL".into()))
        );
        assert_eq!(inner.get_ref("other"), None);
    }
}
