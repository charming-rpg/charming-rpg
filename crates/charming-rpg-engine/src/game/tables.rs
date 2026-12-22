//! The GM rolls on a random table, in the open or secretly, and reads what
//! it chose (see Random tables in docs/dsl/tables.md).

use crate::actor::Actor;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::model::{BlockKind, RollDef, TableDef};
use serde::Serialize;

use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::entry_text::table_name;
use crate::eval::Scope;
use crate::storage::Storage;
use crate::timeline::{EntryKind, RollRecord, Segment, TableRolled};
use crate::world::{EntityId, Location, TickStart, Value};

/// A prepared encounter a row rolled on a table names, e.g. on a table of
/// wandering creatures, for the GM to start (see Random tables in docs/dsl/tables.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowEncounter {
    pub name: String,
    pub label: String,
}

/// The command which does what a table's roll is for, which the GM's Roll on
/// the table runs, and the entities it may be run on (see `rolled_by` in
/// Random tables in docs/dsl/tables.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableCommand {
    pub name: String,
    pub label: String,
    /// Those of the command's type which are, or hold, a seated character, or
    /// all of its type where none does, in entity order.
    pub on: Vec<EntityId>,
}

/// A random table the GM may roll on: one with a `label`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RandomTable {
    pub name: String,
    pub label: String,
    pub dice: String,
    /// What its roll does, where the table says by `rolled_by`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<TableCommand>,
}

impl<S: Storage> Game<S> {
    /// The random tables the GM may roll on, by label, then name.
    pub fn random_tables(&self) -> Vec<RandomTable> {
        let mut out: Vec<RandomTable> = self
            .game
            .tables
            .iter()
            .filter_map(|t| {
                Some(RandomTable {
                    name: t.name.clone(),
                    label: t.label.clone()?,
                    dice: t.dice.clone()?,
                    command: t.rolled_by.as_deref().and_then(|c| self.table_command(c)),
                })
            })
            .collect();
        out.sort_by(|a, b| (&a.label, &a.name).cmp(&(&b.label, &b.name)));
        out
    }

    /// The command a table is rolled by, with the entities of its type to run
    /// it on: those which are, or hold, a seated character, or else every one
    /// of the type.
    fn table_command(&self, name: &str) -> Option<TableCommand> {
        let def = self.game.command(name)?;
        let of_type: Vec<EntityId> = self
            .world
            .entities
            .iter()
            .filter(|e| !e.is_instance() && self.game.is_a(&e.entity_type, &def.on))
            .map(|e| e.id)
            .collect();
        let played = self.world.played();
        let place_of = |id: EntityId| {
            self.world
                .entity(id)
                .and_then(|e| e.location.as_ref())
                .map(Location::parent)
        };
        let here: Vec<EntityId> = of_type
            .iter()
            .copied()
            .filter(|id| played.iter().any(|p| p == id || place_of(*p) == Some(*id)))
            .collect();
        Some(TableCommand {
            name: def.name.clone(),
            label: def.label.clone(),
            on: if here.is_empty() { of_type } else { here },
        })
    }

    /// The GM rolls on the random table `table`, secretly if `secret`, so
    /// only the GM sees the roll and what it chose.
    pub fn roll_table(&mut self, table: &str, secret: bool) -> Result<Outcome, GameError> {
        if !self.random_tables().iter().any(|t| t.name == table) {
            return Ok(Outcome::Rejected {
                reason: format!("There is no random table `{table}` for the GM to roll on."),
            });
        }
        if let Some(reason) = self.tick_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let start = TickStart::TableRoll {
            table: table.to_string(),
            secret,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The roll on a random table the tick `tick` made, if it made one: the
    /// GM's, as `roll_table` answers.
    /// The prepared encounters a row rolled on a table names, in the order of
    /// its columns, each once.
    pub fn row_encounters(&self, rolled: &TableRolled) -> Vec<RowEncounter> {
        let (Some(table), Value::Object(row)) = (self.game.table(&rolled.table), &rolled.row)
        else {
            return Vec::new();
        };
        let mut out: Vec<RowEncounter> = Vec::new();
        for c in &table.columns {
            let values = match row.get(&c.name) {
                Some(Value::List(items)) => items.iter().collect(),
                Some(v) => vec![v],
                None => Vec::new(),
            };
            for v in values {
                if let Value::Block {
                    kind: BlockKind::Encounter,
                    name,
                } = v
                    && let Some(e) = self.game.encounter(name)
                    && !out.iter().any(|o| &o.name == name)
                {
                    out.push(RowEncounter {
                        name: name.clone(),
                        label: e.label().to_string(),
                    });
                }
            }
        }
        out
    }

    /// The first roll on a random table the tick `tick` made: not those its
    /// row went on to make on other tables, which its record holds as `then`.
    pub fn table_rolled(&self, tick: u64) -> Result<Option<RollRecord>, GameError> {
        Ok(self
            .timeline()?
            .iter()
            .rev()
            .take_while(|e| e.tick >= tick)
            .filter_map(|e| match &e.kind {
                EntryKind::Roll { record, .. } if e.tick == tick && record.table.is_some() => {
                    Some((**record).clone())
                }
                _ => None,
            })
            .last())
    }

    /// A random table as words say it: its label, else its name.
    pub fn table_label(&self, name: &str) -> String {
        table_name(&self.game, name)
    }
}

/// The roll on a random table made as the world's own, with no one's roll
/// modifiers: its dice, and `table` its name.
pub(super) fn table_roll(table: &TableDef) -> RollDef {
    RollDef {
        name: table.name.clone(),
        label: None,
        dice: Some(Expr::new(
            ExprKind::String(table.dice.clone().unwrap_or_default()),
            table.dice_span,
        )),
        terms: Vec::new(),
        table: Some(table.name.clone()),
        tags: Vec::new(),
        tags_expr: None,
        opposed_by: None,
        opposed_dice: None,
        against: None,
        when: None,
        succeeds: None,
        margin: None,
        outcome: None,
        grades: Vec::new(),
        extras: Vec::new(),
        span: table.span,
    }
}

impl TickRun<'_> {
    /// Rolls the table's dice, as the world's roll, with no one's roll
    /// modifiers, and says what it chose.
    pub(super) fn run_table_roll(&mut self, name: &str, cause: u64) -> Result<(), Halt> {
        let game = self.game;
        let Some(table) = game.table(name) else {
            return Err(Halt::from(crate::eval::EvalError::new(
                None,
                format!("there is no table `{name}`"),
            )));
        };
        let r = table_roll(table);
        let record = self.roll(&r, &Scope::new(), &Actor::Gm, cause, None)?;
        let sentence = |said: &str| {
            let stop = if said.ends_with(['.', '!', '?']) {
                ""
            } else {
                "."
            };
            format!("{said}{stop}")
        };
        let mut said = String::new();
        if let Some(first) = &record.table {
            said = sentence(&first.said);
        }
        // What the row rolled on other tables, each as its own sentence
        let mut text = format!(
            "The GM rolls on {}: {}. {said}",
            table_name(game, name),
            record.total
        );
        if let Some(first) = &record.table {
            for t in first.chain().into_iter().skip(1) {
                text.push_str(&format!(
                    " Then on {}: {}. {}",
                    table_name(game, &t.table),
                    t.total.unwrap_or_default(),
                    sentence(&t.said)
                ));
            }
        }
        let message = vec![Segment::Text(text)];
        self.push(
            &Actor::Gm,
            Some(cause),
            None,
            EntryKind::Message { message },
        );
        Ok(())
    }
}
