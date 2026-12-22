//! A recipe's questions answered by dice, if the GM gives no answer (see
//! Recipes in docs/dsl/recipes.md). The browser's module makes no recipes, so has none.

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::dice::Dice;
use charming_rpg_dsl::model::{AskKind, AttrType, RecipeDef};
use charming_rpg_dsl::recipe::Answer;
use serde::Serialize;

use super::tick::Halt;
use super::{Game, roll::rolled_on};
use crate::eval::{Eval, Scope};
use crate::storage::Storage;
use crate::throw;
use crate::timeline::DieRecord;
use crate::world::Value;

/// A roll which answered a question of a recipe, for the GM to see, and to
/// change by answering it (see Recipes in docs/dsl/recipes.md).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AskRolled {
    /// The question it answered.
    pub ask: String,
    pub label: String,
    /// The dice thrown, as written: those of the table if it rolled on one.
    pub dice: String,
    /// What the dice showed, a die not kept in brackets, e.g. "(5), 2".
    pub faces: String,
    /// What was added to their total.
    pub added: Decimal,
    pub total: Decimal,
    /// For a roll on a table, its label, the key of the row chosen and how
    /// it is said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// What the question was answered with.
    pub answer: String,
}

impl<S: Storage> Game<S> {
    /// Answers each question of `recipe` which is answered by a roll and
    /// which `answers` does not answer, in order, with the world's generator
    /// from `seed`, so the same seed gives the same rolls: a question's
    /// `add` reads the answers before it. Gives each roll, for the GM to
    /// see. The GM changes one by answering it, or rolls again with another
    /// seed (see Recipes in docs/dsl/recipes.md).
    pub fn roll_recipe_asks(
        &self,
        recipe: &RecipeDef,
        answers: &mut BTreeMap<String, Answer>,
        mut seed: u64,
    ) -> Result<Vec<AskRolled>, String> {
        let game = &self.game;
        let eval = Eval::new(game, &self.world);
        let mut out = Vec::new();
        for ask in &recipe.asks {
            let Some(roll) = &ask.rolled else { continue };
            if answers.contains_key(&ask.name) {
                continue;
            }
            let table = roll.table.as_deref().and_then(|t| game.table(t));
            let notation = match (&roll.dice, table) {
                (Some(d), _) => d.clone(),
                (None, Some(t)) => t.dice.clone().unwrap_or_default(),
                (None, None) => return Err(format!("{} has nothing to roll", ask.label)),
            };
            let parsed = Dice::parse(&notation)
                .and_then(|d| d.check(|n| game.die_faces(n)).map(|()| d))
                .map_err(|e| format!("{}: {e}", ask.label))?;
            let mut thrown: Vec<DieRecord> = Vec::new();
            throw::surely(throw::throw(
                &mut throw::Generator(&mut seed),
                game,
                &parsed,
                throw::For::default(),
                &mut thrown,
            ));
            let natural = thrown
                .iter()
                .filter(|d| d.kept)
                .try_fold(0i64, |sum, d| sum.checked_add(d.face))
                .and_then(Decimal::from_int)
                .ok_or_else(|| format!("{}: the roll is too large", ask.label))?;
            let faces = thrown
                .iter()
                .map(|d| {
                    if d.kept {
                        d.text()
                    } else {
                        format!("({})", d.text())
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            // What is added reads the answers so far
            let before: BTreeMap<String, Value> = answers
                .iter()
                .filter_map(|(k, a)| {
                    Some((
                        k.clone(),
                        match a {
                            Answer::Number(n) => Value::Number(Decimal::parse(n).ok()?),
                            Answer::Text(t) => Value::String(t.clone()),
                            Answer::Bool(b) => Value::Bool(*b),
                            _ => return None,
                        },
                    ))
                })
                .collect();
            let added = match &roll.add {
                Some(e) => eval
                    .number(e, &Scope::new().with("ask", Value::Object(before)))
                    .map_err(|e| format!("{}: {e}", ask.label))?,
                None => Decimal::ZERO,
            };
            let total = natural
                .checked_add(added)
                .ok_or_else(|| format!("{}: the roll is too large", ask.label))?;
            let (mut said, mut key, mut cell) = (None, None, None);
            if let Some(t) = table {
                let chosen = match rolled_on(game, &self.world, &t.name, total, &Scope::new()) {
                    Ok(chosen) => chosen,
                    Err(Halt::Error(e)) => return Err(format!("{}: {e}", ask.label)),
                    Err(_) => return Err(format!("{}: the table could not be rolled", ask.label)),
                };
                if let (Some(c), Value::Object(row)) = (&roll.column, &chosen.row) {
                    cell = row.get(c).cloned();
                }
                said = Some(chosen.said);
                key = Some(chosen.key);
            }
            let given = match (&cell, &ask.kind) {
                (Some(Value::Number(n)), AskKind::Value(AttrType::Number)) => {
                    Answer::Number(n.to_string())
                }
                (Some(Value::Number(n)), _) => Answer::Text(n.to_string()),
                (Some(Value::String(s)), _) => Answer::Text(s.clone()),
                (Some(other), _) => {
                    return Err(format!(
                        "{}: its column holds {}, which cannot answer",
                        ask.label,
                        other.type_name()
                    ));
                }
                (None, AskKind::Value(AttrType::Number)) if table.is_none() => {
                    Answer::Number(total.to_string())
                }
                (None, _) => Answer::Text(said.clone().unwrap_or_else(|| total.to_string())),
            };
            out.push(AskRolled {
                ask: ask.name.clone(),
                label: ask.label.clone(),
                dice: notation,
                faces,
                added,
                total,
                table: table.map(|t| t.label.clone().unwrap_or_else(|| t.name.clone())),
                key,
                said,
                answer: match &given {
                    Answer::Number(n) => n.clone(),
                    Answer::Text(t) => t.clone(),
                    _ => String::new(),
                },
            });
            answers.insert(ask.name.clone(), given);
        }
        Ok(out)
    }
}
