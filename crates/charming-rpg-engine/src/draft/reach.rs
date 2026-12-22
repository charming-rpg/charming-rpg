//! What a draft can reach of a game system: the tables, definitions and
//! functions the browser's module is sent, and no others (see What the
//! module is sent in docs/page/module.md).
//!
//! Nothing here runs in the browser: the server cuts a game once, and sends
//! the rest.
//!
//! A draft names a table, a definition or a function in four ways, and no
//! other (a block's value is never worked out from text, see `block_reference`
//! in the evaluator):
//!
//! * an expression writes it: `table.druid`, `definition.wild_shape`, or a
//!   call, `proficiency(self)`;
//! * data names a definition: a definition's `grants`, a step's `default`
//!   listing a kit, a table's row (text an expression holds can name one
//!   too), and a definition's `progression` names a table: no other data
//!   names a table, and none a function;
//! * a `choose` step lists the definitions of an entity type, `from`;
//! * `definitions(entity_type.spell)` lists them too. No other function takes
//!   an entity type to list definitions: `is_a` and `abilities` only compare
//!   and filter what is held. `definitions` of a type not written out there,
//!   but passed to it, lists every definition.
//!
//! The roots are everything the module keeps but definitions, tables and
//! functions: the choice process and advancement, sheets, entity types and
//! the rest. Whatever a root, or a thing it reaches, names in any of those
//! ways is reached, until nothing more is. Where a name could be any of a
//! kind (`definitions` of a type worked out at run time), every one of the
//! kind is reached: a definition missing in the browser would make a
//! preview disagree with the server's.

use std::collections::BTreeMap;

use charming_rpg_dsl::model::{GameDefinition, StepKind};
use serde_json::Value;

/// What was reached, and why, by kind: for a test which says what a fifth edition game's
/// monsters are reached by.
#[derive(Debug, Default, Clone)]
pub struct Reached {
    /// Entity types whose definitions are all reached, each with the first
    /// thing which reached them.
    pub listed: BTreeMap<String, String>,
    /// Every definition is reached, by the first thing which said so.
    pub all_definitions: Option<String>,
    /// What first reached each table, definition and function, by kind and
    /// name, e.g. `table:monsters`.
    pub by: BTreeMap<String, String>,
}

struct Walk<'g> {
    game: &'g GameDefinition,
    definitions: BTreeMap<&'g str, usize>,
    tables: BTreeMap<&'g str, usize>,
    functions: BTreeMap<&'g str, usize>,
    /// Reached, by place in the game's lists.
    reached_definitions: Vec<bool>,
    reached_tables: Vec<bool>,
    reached_functions: Vec<bool>,
    /// To be read: the kind (0 definition, 1 table, 2 function) and place.
    todo: Vec<(u8, usize)>,
    /// Entity types whose definitions are listed.
    listed: BTreeMap<String, String>,
    all_definitions: Option<String>,
    /// What is being read, for `Reached`.
    reading: String,
    by: BTreeMap<String, String>,
}

const DEFINITION: u8 = 0;
const TABLE: u8 = 1;
const FUNCTION: u8 = 2;

impl<'g> Walk<'g> {
    fn definition(&mut self, name: &str) {
        if let Some(&i) = self.definitions.get(name)
            && !self.reached_definitions[i]
        {
            self.reached_definitions[i] = true;
            self.by
                .insert(format!("definition:{name}"), self.reading.clone());
            self.todo.push((DEFINITION, i));
        }
    }

    fn table(&mut self, name: &str) {
        if let Some(&i) = self.tables.get(name)
            && !self.reached_tables[i]
        {
            self.reached_tables[i] = true;
            self.by
                .insert(format!("table:{name}"), self.reading.clone());
            self.todo.push((TABLE, i));
        }
    }

    fn function(&mut self, name: &str) {
        if let Some(&i) = self.functions.get(name)
            && !self.reached_functions[i]
        {
            self.reached_functions[i] = true;
            self.by
                .insert(format!("function:{name}"), self.reading.clone());
            self.todo.push((FUNCTION, i));
        }
    }

    /// Every definition of an entity type, or of one extending it.
    fn list(&mut self, entity_type: &str) {
        if self.all_definitions.is_some() || self.listed.contains_key(entity_type) {
            return;
        }
        self.listed
            .insert(entity_type.to_string(), self.reading.clone());
        let names: Vec<&'g str> = self
            .game
            .definitions
            .iter()
            .filter(|d| self.game.is_a(&d.entity_type, entity_type))
            .map(|d| d.name.as_str())
            .collect();
        for name in names {
            self.definition(name);
        }
    }

    fn list_all(&mut self) {
        if self.all_definitions.is_none() {
            self.all_definitions = Some(self.reading.clone());
        }
        let names: Vec<&'g str> = self
            .game
            .definitions
            .iter()
            .map(|d| d.name.as_str())
            .collect();
        for name in names {
            self.definition(name);
        }
    }

    /// An entity type written as `entity_type.NAME`.
    fn entity_type_ref(e: &Value) -> Option<&str> {
        let [inner, name] = single(e, "GetAttr")?.as_array()?.as_slice() else {
            return None;
        };
        (var(inner) == Some("entity_type")).then(|| name.as_str())?
    }

    fn walk(&mut self, v: &Value) {
        match v {
            // Data which names a definition, such as `grants`
            Value::String(s) => self.definition(s),
            Value::Array(items) => items.iter().for_each(|i| self.walk(i)),
            Value::Object(fields) => {
                // The one thing data names a table by: a definition's
                // `progression` (`ProgressionDef::table`)
                if let Some(Value::Object(progression)) = fields.get("progression")
                    && let Some(Value::String(table)) = progression.get("table")
                {
                    self.table(table);
                }
                // Text an expression holds can name a definition, as a
                // step's `default` lists a kit, but never a table or a
                // function: those are `table.name` and a call
                if let Some(Value::String(s)) = fields.get("String")
                    && fields.len() == 1
                {
                    self.definition(s);
                    return;
                }
                // `a.b`: `b` is an attribute, unless `a` says what it is of
                if let Some(Value::Array(a)) = fields.get("GetAttr")
                    && let [inner, Value::String(name)] = a.as_slice()
                {
                    match var(inner) {
                        Some("definition") => self.definition(name),
                        Some("table") => self.table(name),
                        _ => self.walk(inner),
                    }
                    return;
                }
                // `f(a)`: `f` is a function, not text
                if let Some(Value::Array(a)) = fields.get("Call")
                    && let [Value::String(name), Value::Array(args)] = a.as_slice()
                {
                    self.function(name);
                    if name == "definitions" {
                        match args.first().and_then(Self::entity_type_ref) {
                            Some(of) => self.list(of),
                            None => self.list_all(),
                        }
                    }
                    args.iter().for_each(|a| self.walk(a));
                    return;
                }
                // What a thing is called, and what type it is, names nothing
                // it reads: an entity type `mimic` is not the definition
                // `mimic`
                for (key, field) in fields {
                    if !matches!(key.as_str(), "name" | "extends" | "entity_type" | "of_type") {
                        self.walk(field);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The variable an expression is, `{"kind": {"Var": "table"}}`.
fn var(e: &Value) -> Option<&str> {
    single(e, "Var")?.as_str()
}

/// What an expression's `kind` holds, if it is this variant.
fn single<'v>(e: &'v Value, variant: &str) -> Option<&'v Value> {
    e.get("kind")?.get(variant)
}

/// Cuts `game` to the definitions, tables and functions a draft can reach:
/// the lists which remain are in the order they were.
pub(super) fn cut(game: &mut GameDefinition) -> Reached {
    let definitions = std::mem::take(&mut game.definitions);
    let tables = std::mem::take(&mut game.tables);
    let functions = std::mem::take(&mut game.functions);
    // Held back, so `is_a` and the roots see the rest of the game
    let mut kept = GameDefinition {
        definitions,
        ..game.clone()
    };
    kept.forget_names();
    let (reached_definitions, reached_tables, reached_functions, reached) =
        reach(&kept, &tables, &functions, &*game);
    let mut at = 0;
    kept.definitions.retain(|_| {
        at += 1;
        reached_definitions[at - 1]
    });
    game.definitions = kept.definitions;
    let mut at = 0;
    game.tables = tables;
    game.tables.retain(|_| {
        at += 1;
        reached_tables[at - 1]
    });
    let mut at = 0;
    game.functions = functions;
    game.functions.retain(|_| {
        at += 1;
        reached_functions[at - 1]
    });
    game.forget_names();
    reached
}

/// Which of each list is reached, by place.
fn reach(
    with_definitions: &GameDefinition,
    tables: &[charming_rpg_dsl::model::TableDef],
    functions: &[charming_rpg_dsl::model::FunctionDef],
    roots: &GameDefinition,
) -> (Vec<bool>, Vec<bool>, Vec<bool>, Reached) {
    let definitions = &with_definitions.definitions;
    let mut walk = Walk {
        game: with_definitions,
        definitions: definitions
            .iter()
            .enumerate()
            .map(|(i, d)| (d.name.as_str(), i))
            .collect(),
        tables: tables
            .iter()
            .enumerate()
            .map(|(i, t)| (t.name.as_str(), i))
            .collect(),
        functions: functions
            .iter()
            .enumerate()
            .map(|(i, f)| (f.name.as_str(), i))
            .collect(),
        reached_definitions: vec![false; definitions.len()],
        reached_tables: vec![false; tables.len()],
        reached_functions: vec![false; functions.len()],
        todo: Vec::new(),
        listed: BTreeMap::new(),
        all_definitions: None,
        reading: String::new(),
        by: BTreeMap::new(),
    };
    // What a step lists, as its entity type says
    let processes = roots.choice_process.iter().chain(&roots.advancement);
    for step in processes.flat_map(|p| &p.steps) {
        if let StepKind::Choose(c) = &step.kind {
            walk.reading = format!("step `{}` chooses from `{}`", step.id, c.from);
            walk.list(&c.from);
        }
    }
    // The roots: the game with none of the three lists. Written as it is
    // stored, as `GetAttr` and `Call` are found by it.
    walk.reading = "the game's own parts".into();
    let rest =
        charming_rpg_dsl::wire::stored(|| serde_json::to_value(roots)).unwrap_or(Value::Null);
    walk.walk(&rest);
    while let Some((kind, at)) = walk.todo.pop() {
        let written = match kind {
            DEFINITION => {
                walk.reading = format!("definition `{}`", definitions[at].name);
                charming_rpg_dsl::wire::stored(|| serde_json::to_value(&definitions[at]))
            }
            TABLE => {
                walk.reading = format!("table `{}`", tables[at].name);
                charming_rpg_dsl::wire::stored(|| serde_json::to_value(&tables[at]))
            }
            _ => {
                walk.reading = format!("function `{}`", functions[at].name);
                charming_rpg_dsl::wire::stored(|| serde_json::to_value(&functions[at]))
            }
        };
        if let Ok(v) = written {
            walk.walk(&v);
        }
    }
    let reached = Reached {
        listed: walk.listed,
        all_definitions: walk.all_definitions,
        by: walk.by,
    };
    (
        walk.reached_definitions,
        walk.reached_tables,
        walk.reached_functions,
        reached,
    )
}
