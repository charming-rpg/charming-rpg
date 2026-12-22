//! The things in a world: entities, their values and where they are.

use std::collections::BTreeMap;
use std::sync::Arc;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::geometry::{Area, Point};
use charming_rpg_dsl::model::BlockKind;
use serde::{Deserialize, Serialize};

use crate::reads::part;

/// Entities are numbered in creation order, which is also their order
/// everywhere entities are listed (see Ordering in docs/dsl/language-rules.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

/// A value in the game world. It is stored as `{"Number": "40.1"}`, and the
/// API's form is `{"kind": "number", "value": "40.1"}` (see
/// `charming_rpg_dsl::wire`, and Values in docs/API.md).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Decimal),
    String(String),
    List(Vec<Value>),
    Entity(EntityId),
    /// Named fields, e.g. `input` and `trigger`.
    Object(BTreeMap<String, Value>),
    /// A position on a map.
    Point(Point),
    /// A shape on a map.
    Area(Area),
    /// A block of the game, e.g. `status.sheep` (see References to blocks
    /// in docs/dsl/language-rules.md).
    Block {
        kind: BlockKind,
        name: String,
    },
}

/// The form a value is stored in.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Serialize, Deserialize)]
#[serde(remote = "Value", rename = "Value")]
enum StoredValue {
    Null,
    Bool(bool),
    Number(Decimal),
    String(String),
    List(Vec<Value>),
    Entity(EntityId),
    Object(BTreeMap<String, Value>),
    Point(Point),
    Area(Area),
    Block { kind: BlockKind, name: String },
}

/// The API's form of a value, to write: tagged by `kind`, with one value as
/// `value`, and nothing as `{"kind": "none"}`.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum WireValue<'a> {
    None,
    Bool { value: bool },
    Number { value: Decimal },
    String { value: &'a str },
    List { value: &'a [Value] },
    Entity { value: EntityId },
    Object { value: &'a BTreeMap<String, Value> },
    Point { at: &'a Point },
    Area { area: &'a Area },
    Block { block: BlockKind, name: &'a str },
}

/// The API's form of a value, as it is read.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SentValue {
    None,
    Bool {
        value: bool,
    },
    Number {
        value: Decimal,
    },
    String {
        value: String,
    },
    List {
        value: Vec<Value>,
    },
    Entity {
        value: EntityId,
    },
    Object {
        value: BTreeMap<String, Value>,
    },
    Point {
        #[serde(with = "charming_rpg_dsl::geometry::api::sent_point")]
        at: Point,
    },
    Area {
        area: Area,
    },
    Block {
        block: BlockKind,
        name: String,
    },
}

impl Serialize for Value {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The module speaks only the API's form (see Module budget in
        // docs/page/module.md).
        #[cfg(not(target_arch = "wasm32"))]
        if !charming_rpg_dsl::wire::on() {
            return StoredValue::serialize(self, serializer);
        }
        match self {
            Value::Null => WireValue::None,
            Value::Bool(value) => WireValue::Bool { value: *value },
            Value::Number(value) => WireValue::Number { value: *value },
            Value::String(value) => WireValue::String { value },
            Value::List(value) => WireValue::List { value },
            Value::Entity(value) => WireValue::Entity { value: *value },
            Value::Object(value) => WireValue::Object { value },
            Value::Point(at) => WireValue::Point { at },
            Value::Area(area) => WireValue::Area { area },
            Value::Block { kind, name } => WireValue::Block { block: *kind, name },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The module speaks only the API's form (see Module budget in
        // docs/page/module.md).
        #[cfg(not(target_arch = "wasm32"))]
        if !charming_rpg_dsl::wire::on() {
            return StoredValue::deserialize(deserializer);
        }
        Ok(match SentValue::deserialize(deserializer)? {
            SentValue::None => Value::Null,
            SentValue::Bool { value } => Value::Bool(value),
            SentValue::Number { value } => Value::Number(value),
            SentValue::String { value } => Value::String(value),
            SentValue::List { value } => Value::List(value),
            SentValue::Entity { value } => Value::Entity(value),
            SentValue::Object { value } => Value::Object(value),
            SentValue::Point { at } => Value::Point(at),
            SentValue::Area { area } => Value::Area(area),
            SentValue::Block { block, name } => Value::Block { kind: block, name },
        })
    }
}

impl Value {
    /// A whole number, e.g. `Value::whole(3)`. One past what a number holds
    /// would be 0, so it is only for what is known to be far inside that: a
    /// die's face, a count of dice or steps, a slot, or a facing in degrees.
    /// A number from content or a player goes through `Decimal::from_int`.
    pub fn whole(n: i64) -> Value {
        Value::Number(Decimal::from_int(n).unwrap_or(Decimal::ZERO))
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "nothing",
            Value::Bool(_) => "true or false",
            Value::Number(_) => "a number",
            Value::String(_) => "text",
            Value::List(_) => "a list",
            Value::Entity(_) => "an entity",
            Value::Object(_) => "a group of values",
            Value::Point(_) => "a point",
            Value::Area(_) => "an area",
            Value::Block { kind, .. } => kind.describe(),
        }
    }

    /// A reference to a block, e.g. `Value::block(BlockKind::Status, "sheep")`.
    pub fn block(kind: BlockKind, name: &str) -> Value {
        Value::Block {
            kind,
            name: name.to_string(),
        }
    }

    /// The name of the block, if this is a reference to one of that kind.
    pub fn block_name(&self, wanted: BlockKind) -> Option<&str> {
        match self {
            Value::Block { kind, name } if *kind == wanted => Some(name),
            _ => None,
        }
    }
}

/// Where on a map an entity stands, and which way it faces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub at: Point,
    /// Whole degrees clockwise from north.
    #[serde(default)]
    pub facing: i64,
}

/// Where an entity is: on a map, or held by another entity. An entity with no
/// location is a map itself, or on the Off Map (see Maps in docs/engine/maps.md).
///
/// It is stored without a tag. Reading a world file gives `Held`, and
/// `World::settle_locations` puts it right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Location {
    /// Directly on a map, with a position if it has one.
    Map {
        map: EntityId,
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        at: Option<Placement>,
    },
    /// In an entity, or in one of its slots or containers.
    Held {
        parent: EntityId,
        /// The slot or container, e.g. `hand`, or `None` when directly in the
        /// parent.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
    },
    /// A status's instance, on what it affects. It goes wherever that goes,
    /// and is in no place anything is in, so nothing which walks places
    /// meets it (see Instances in docs/engine/statuses.md).
    On { target: EntityId },
}

impl Location {
    /// The map or entity it is in.
    pub fn parent(&self) -> EntityId {
        match self {
            Location::Map { map, .. } => *map,
            Location::Held { parent, .. } => *parent,
            Location::On { target } => *target,
        }
    }

    /// The slot or container it is in, if any.
    pub fn holder(&self) -> Option<&str> {
        match self {
            Location::Map { .. } | Location::On { .. } => None,
            Location::Held { holder, .. } => holder.as_deref(),
        }
    }

    /// Where it stands, if directly on a map and placed there.
    pub fn placement(&self) -> Option<&Placement> {
        match self {
            Location::Map { at, .. } => at.as_ref(),
            Location::Held { .. } | Location::On { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    /// The entity's name in the scenario's DSL, e.g. `rabbit`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub entity_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Stored attribute values. Every attribute of the entity's type has one.
    /// These are what is underneath any status: to read what a value is now,
    /// ask `Eval::attribute`.
    #[serde(rename = "attributes")]
    pub stored: BTreeMap<String, Value>,
    /// `name` and `description`, which are templates evaluated when read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Expr>,
    /// Its number after its name, given as it was made, when something of
    /// that name had been made before, e.g. "Goblin warrior 2" (see Names
    /// told apart in docs/engine/worlds.md). Renaming it drops the number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// The sessions the GM has counted it as having played, read by
    /// `sessions_played` (see Sessions in docs/engine/seats.md).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sessions: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Entity {
    /// Whether it is a status's instance, which is no thing in the world.
    pub fn is_instance(&self) -> bool {
        matches!(self.location, Some(Location::On { .. }))
    }
}

/// The entities of a world, kept in order of id, so `World::entity` can find
/// one by halves. Nothing can push one out of order: `insert` puts each in
/// its place, and a list made from a `Vec` or read back is sorted.
///
/// Each is shared, so a copy of the world, as each tick makes and undo
/// keeps, shares every entity it does not change, and an entity is copied
/// only as it is first changed (`World::entity_mut`; see The tick in
/// docs/engine/ticks.md).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "Vec<Entity>")]
pub struct Entities(pub(super) Vec<Arc<Entity>>);

impl Entities {
    /// Puts an entity in its place by id, replacing one with the same id.
    pub fn insert(&mut self, entity: Entity) {
        let entity = Arc::new(entity);
        match self.0.binary_search_by_key(&entity.id, |e| e.id) {
            Ok(i) => self.0[i] = entity,
            Err(i) => self.0.insert(i, entity),
        }
    }

    /// Takes an entity out, if it is there.
    pub fn remove(&mut self, id: EntityId) -> Option<Entity> {
        let i = self.position(id)?;
        Some(Arc::unwrap_or_clone(self.0.remove(i)))
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&Entity) -> bool) {
        self.0.retain(|e| keep(e));
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Each entity, in order of id, so whatever reads them all is built
    /// again when any changes (see `reads`).
    pub fn iter(&self) -> EntityIter<'_> {
        crate::reads::read_part(part::ENTITIES);
        EntityIter(self.0.iter())
    }

    /// Each entity, to change, each copied first if it is shared. An id
    /// must not change, as the order rests on it.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Entity> {
        crate::reads::read_part(part::ENTITIES);
        self.0.iter_mut().map(Arc::make_mut)
    }

    pub fn len(&self) -> usize {
        crate::reads::read_part(part::ENTITIES);
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        crate::reads::read_part(part::ENTITIES);
        self.0.is_empty()
    }

    /// The entity at `i`, in order of id.
    pub fn get(&self, i: usize) -> Option<&Entity> {
        crate::reads::read_part(part::ENTITIES);
        self.0.get(i).map(|e| &**e)
    }

    pub fn first(&self) -> Option<&Entity> {
        self.get(0)
    }

    pub fn last(&self) -> Option<&Entity> {
        crate::reads::read_part(part::ENTITIES);
        self.0.last().map(|e| &**e)
    }

    /// A copy of each entity, in order of id.
    pub fn to_vec(&self) -> Vec<Entity> {
        self.iter().cloned().collect()
    }

    pub(super) fn position(&self, id: EntityId) -> Option<usize> {
        self.0.binary_search_by_key(&id, |e| e.id).ok()
    }
}

impl std::ops::Index<usize> for Entities {
    type Output = Entity;

    fn index(&self, i: usize) -> &Entity {
        &self.0[i]
    }
}

/// Two lists of entities are the same if each entity is, which is known at
/// once for one which is shared.
impl PartialEq for Entities {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .zip(&other.0)
                .all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

/// The entities of a world, in order of id.
#[derive(Clone)]
pub struct EntityIter<'a>(std::slice::Iter<'a, Arc<Entity>>);

impl<'a> Iterator for EntityIter<'a> {
    type Item = &'a Entity;

    fn next(&mut self) -> Option<&'a Entity> {
        self.0.next().map(|e| &**e)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl DoubleEndedIterator for EntityIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(|e| &**e)
    }
}

impl ExactSizeIterator for EntityIter<'_> {}

impl From<Vec<Entity>> for Entities {
    fn from(mut entities: Vec<Entity>) -> Self {
        entities.sort_by_key(|e| e.id);
        Entities(entities.into_iter().map(Arc::new).collect())
    }
}

impl<'a> IntoIterator for &'a Entities {
    type Item = &'a Entity;
    type IntoIter = EntityIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Serialize for Entities {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}
