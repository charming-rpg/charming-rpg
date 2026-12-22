//! What an action is given: its inputs.

use std::collections::BTreeMap;

use charming_rpg_dsl::geometry::{Area, Point};
use serde::{Deserialize, Serialize};

use super::{EntityId, Value};

/// What a client chooses for an action, and what the Timeline records of it,
/// in full (see Inputs from a client in docs/dsl/actions.md). It is stored untagged, an
/// entity as a bare id, as it has always been, so what is already stored
/// reads as it is; the API's form is tagged by `kind`, e.g. `{"kind":
/// "entity", "value": 3}` (see `charming_rpg_dsl::wire`). A client gives the
/// rest with no `version`, and the engine fills it in.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Entity(EntityId),
    /// A route: on a grid each point is the next cell, and on a measured map
    /// each is a corner.
    Path {
        path: Vec<Point>,
        /// The map's version as this was chosen.
        version: Option<u64>,
    },
    Point {
        point: Point,
        version: Option<u64>,
    },
    /// The point an area was chosen at, and the area it makes.
    Area {
        area: Point,
        shape: Option<Area>,
        version: Option<u64>,
    },
    /// An option which is not an entity, e.g. a slot level, kept apart
    /// from a bare id (see Several inputs in docs/dsl/actions.md).
    Value {
        value: Value,
    },
    /// Several options of one input, in the order of its options.
    List(Vec<Input>),
}

/// The form an input is stored in, untagged.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Serialize, Deserialize)]
#[serde(remote = "Input", untagged)]
enum StoredInput {
    Entity(EntityId),
    Path {
        #[serde(with = "pairs")]
        path: Vec<Point>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<u64>,
    },
    Point {
        #[serde(with = "pair")]
        point: Point,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<u64>,
    },
    Area {
        #[serde(with = "pair")]
        area: Point,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shape: Option<Area>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<u64>,
    },
    Value {
        value: Value,
    },
    List(Vec<Input>),
}

/// The API's form of an input, to write, tagged by `kind`.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum WireInput<'a> {
    Entity {
        value: EntityId,
    },
    Path {
        points: &'a [Point],
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<u64>,
    },
    Point {
        at: &'a Point,
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<u64>,
    },
    Area {
        at: &'a Point,
        #[serde(skip_serializing_if = "Option::is_none")]
        shape: Option<&'a Area>,
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<u64>,
    },
    Value {
        value: &'a Value,
    },
    List {
        value: &'a [Input],
    },
}

/// The API's form of an input, as it is read.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SentInput {
    Entity {
        value: EntityId,
    },
    Path {
        #[serde(with = "charming_rpg_dsl::geometry::api::sent_points")]
        points: Vec<Point>,
        #[serde(default)]
        version: Option<u64>,
    },
    Point {
        #[serde(with = "charming_rpg_dsl::geometry::api::sent_point")]
        at: Point,
        #[serde(default)]
        version: Option<u64>,
    },
    Area {
        #[serde(with = "charming_rpg_dsl::geometry::api::sent_point")]
        at: Point,
        #[serde(default)]
        shape: Option<Area>,
        #[serde(default)]
        version: Option<u64>,
    },
    Value {
        value: Value,
    },
    List {
        value: Vec<Input>,
    },
}

impl Serialize for Input {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The module speaks only the API's form (see Module budget in
        // docs/page/module.md).
        #[cfg(not(target_arch = "wasm32"))]
        if !charming_rpg_dsl::wire::on() {
            return StoredInput::serialize(self, serializer);
        }
        match self {
            Input::Entity(id) => WireInput::Entity { value: *id },
            Input::Path { path, version } => WireInput::Path {
                points: path,
                version: *version,
            },
            Input::Point { point, version } => WireInput::Point {
                at: point,
                version: *version,
            },
            Input::Area {
                area,
                shape,
                version,
            } => WireInput::Area {
                at: area,
                shape: shape.as_ref(),
                version: *version,
            },
            Input::Value { value } => WireInput::Value { value },
            Input::List(value) => WireInput::List { value },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Input {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The module speaks only the API's form (see Module budget in
        // docs/page/module.md).
        #[cfg(not(target_arch = "wasm32"))]
        if !charming_rpg_dsl::wire::on() {
            return StoredInput::deserialize(deserializer);
        }
        Ok(match SentInput::deserialize(deserializer)? {
            SentInput::Entity { value } => Input::Entity(value),
            SentInput::Path { points, version } => Input::Path {
                path: points,
                version,
            },
            SentInput::Point { at, version } => Input::Point { point: at, version },
            SentInput::Area { at, shape, version } => Input::Area {
                area: at,
                shape,
                version,
            },
            SentInput::Value { value } => Input::Value { value },
            SentInput::List { value } => Input::List(value),
        })
    }
}

impl Input {
    /// What it is as a value, if it is one: an entity, a value, or a list of
    /// them. A path, point or area is worked out by `Game::resolve_input`.
    pub fn value(&self) -> Option<Value> {
        match self {
            Input::Entity(id) => Some(Value::Entity(*id)),
            Input::Value { value } => Some(value.clone()),
            Input::List(items) => items
                .iter()
                .map(Input::value)
                .collect::<Option<_>>()
                .map(Value::List),
            _ => None,
        }
    }

    /// An option as it is given and recorded.
    pub fn of(value: &Value) -> Input {
        match value {
            Value::Entity(id) => Input::Entity(*id),
            Value::List(items) => Input::List(items.iter().map(Input::of).collect()),
            other => Input::Value {
                value: other.clone(),
            },
        }
    }
}

impl From<EntityId> for Input {
    fn from(id: EntityId) -> Self {
        Input::Entity(id)
    }
}

/// An action's inputs, by name.
pub type Inputs = BTreeMap<String, Input>;

/// A point as a client sends and reads it, `{"x": "3", "y": "4"}`, which
/// also reads one kept as a pair, `["3", "4"]` (see Numbers in docs/API.md).
pub(crate) use charming_rpg_dsl::geometry::api::point as pair;
#[cfg(not(target_arch = "wasm32"))]
use charming_rpg_dsl::geometry::api::points as pairs;

/// An action's inputs as values, as a tick holds them. An input the client
/// has given is worked out by `Game::resolve_input`, which replaces these.
pub fn input_values(inputs: &Inputs) -> BTreeMap<String, Value> {
    inputs
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.value()?)))
        .collect()
}
