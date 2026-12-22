//! What a recipe asks a GM, with its options worked out in a world (see
//! Recipes in docs/dsl/recipes.md, and The guide and recipes in docs/API.md): a game system's recipes,
//! each with its questions, as a command's parameters are offered, and for
//! what is chosen from the scenario, its definitions, entities and places.

use charming_rpg_dsl::guide::step_of;
use charming_rpg_dsl::model::{AskKind, AttrType, GameDefinition, RecipeAsk, RecipeValue};
use serde::Serialize;
use serde_json::{Value as Json, json};

use super::Game;
use crate::storage::Storage;

/// What the GM is asked for one value of a recipe. `kind` is `number`,
/// `text`, `bool`, `definition`, `entity`, `place`, `point`, `line` or `area`;
/// the last three are answered on a map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuestionOffer {
    pub name: String,
    pub label: String,
    pub kind: &'static str,
    /// What it is if the GM gives nothing, if it can be left out: a number,
    /// text, or true or false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Json>,
    /// The values to choose from: those the recipe writes, or the keys of
    /// the definitions, entities or places of a type there are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Json>>,
    /// What each option is called, where it is a key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    /// For a definition or an entity, the type it is of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// For an area, whether what it makes is seen by the players.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// For a question answered by a roll if the GM gives no answer, what
    /// rolls, e.g. "a roll of 2d6kl1", or "a roll on Governance".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rolled: Option<String>,
}

/// A recipe, as the GM is offered it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecipeOffer {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Where the guide offers it: `cast` or `challenges`.
    pub step: &'static str,
    /// The kinds of block it makes.
    pub makes: Vec<String>,
    pub asks: Vec<QuestionOffer>,
}

fn json_of(value: &RecipeValue) -> Json {
    match value {
        RecipeValue::Number(n) => n
            .parse::<i64>()
            .map_or_else(|_| json!(n), |whole| json!(whole)),
        RecipeValue::Text(t) => json!(t),
        RecipeValue::Bool(b) => json!(b),
    }
}

fn kind_of(ask: &RecipeAsk) -> &'static str {
    match &ask.kind {
        AskKind::Value(AttrType::Number) => "number",
        AskKind::Value(AttrType::String) => "text",
        AskKind::Value(AttrType::Bool) => "bool",
        AskKind::Value(AttrType::Point) => "point",
        AskKind::Value(AttrType::Definition(_)) => "definition",
        AskKind::Value(_) => "entity",
        AskKind::Place => "place",
        AskKind::Line => "line",
        AskKind::Area => "area",
    }
}

/// A choice of keys, each with its name.
fn keyed(named: Vec<(String, String)>) -> (Option<Vec<Json>>, Option<Vec<String>>) {
    let labels = named.iter().map(|(_, name)| name.clone()).collect();
    let options = named.into_iter().map(|(key, _)| json!(key)).collect();
    (Some(options), Some(labels))
}

/// The game system's recipes, each with its questions, as the GM is offered
/// them; `choices` works out what an ask of a definition, an entity or a
/// place chooses from.
fn offers(
    game: &GameDefinition,
    choices: impl Fn(&AskKind) -> (Option<Vec<Json>>, Option<Vec<String>>),
) -> Vec<RecipeOffer> {
    game.recipes
        .iter()
        .map(|r| RecipeOffer {
            name: r.name.clone(),
            label: r.label.clone(),
            help: r.help.clone(),
            step: step_of(r),
            makes: r.makes.iter().map(|m| m.kind.clone()).collect(),
            asks: r
                .asks
                .iter()
                .map(|a| {
                    let (options, labels) = match &a.kind {
                        AskKind::Value(AttrType::Number | AttrType::String | AttrType::Bool)
                            if !a.options.is_empty() =>
                        {
                            (Some(a.options.iter().map(json_of).collect()), None)
                        }
                        AskKind::Value(AttrType::Definition(_) | AttrType::Entity(_))
                        | AskKind::Place => choices(&a.kind),
                        _ => (None, None),
                    };
                    QuestionOffer {
                        name: a.name.clone(),
                        label: a.label.clone(),
                        kind: kind_of(a),
                        default: a.default.as_ref().map(json_of),
                        options,
                        labels,
                        entity_type: match &a.kind {
                            AskKind::Value(AttrType::Definition(Some(t)) | AttrType::Entity(t)) => {
                                Some(t.clone())
                            }
                            _ => None,
                        },
                        visible: (a.kind == AskKind::Area).then_some(a.visible),
                        rolled: a.rolled.as_ref().map(|r| match (&r.table, &r.dice) {
                            (Some(t), _) => format!(
                                "a roll on {}",
                                game.table(t)
                                    .and_then(|t| t.label.clone())
                                    .unwrap_or_else(|| t.clone())
                            ),
                            (None, d) => format!("a roll of {}", d.clone().unwrap_or_default()),
                        }),
                    }
                })
                .collect(),
        })
        .collect()
}

/// The recipes of a game with no world made from it, as a design with
/// errors is: what is chosen from the scenario has no options, and the
/// game's definitions are called by their names.
pub fn recipe_offers_in(game: &GameDefinition) -> Vec<RecipeOffer> {
    offers(game, |kind| match kind {
        AskKind::Value(AttrType::Definition(of)) => keyed(
            game.definitions
                .iter()
                .filter(|d| of.as_deref().is_none_or(|t| game.is_a(&d.entity_type, t)))
                .map(|d| (d.name.clone(), d.name.clone()))
                .collect(),
        ),
        _ => keyed(Vec::new()),
    })
}

impl<S: Storage> Game<S> {
    /// The game system's recipes, as the GM is offered them, with what an
    /// ask chooses from worked out in this world: the definitions of a type
    /// by their names, the scenario's entities of a type, and its places.
    pub fn recipe_offers(&self) -> Vec<RecipeOffer> {
        offers(&self.game, |kind| match kind {
            AskKind::Value(AttrType::Definition(of)) => keyed(
                self.definitions_of(of.as_deref().unwrap_or(""))
                    .into_iter()
                    .filter_map(|(value, name)| {
                        let key = value
                            .block_name(charming_rpg_dsl::model::BlockKind::Definition)?
                            .to_string();
                        Some((key, name))
                    })
                    .collect(),
            ),
            AskKind::Value(AttrType::Entity(of)) => keyed(
                self.world
                    .entities
                    .iter()
                    .filter(|e| !e.is_instance() && self.game.is_a(&e.entity_type, of))
                    .filter_map(|e| Some((e.key.clone()?, self.name(e.id))))
                    .collect(),
            ),
            AskKind::Place => keyed(
                self.world
                    .entities
                    .iter()
                    .filter(|e| e.key.is_some() && self.world.maps.contains_key(&e.id))
                    .filter_map(|e| Some((e.key.clone()?, self.name(e.id))))
                    .collect(),
            ),
            _ => (None, None),
        })
    }
}
