//! Forms derived from the game system (see Forms derived from the game
//! system in MVP44.md): what a scenario may add, and how the editor's form
//! for each is laid out, worked out from what the game already declares,
//! so it cannot drift from it, and every game system has an editor without
//! writing one.
//!
//! * **Kinds**: each table whose rows a `definition` block makes, and each
//!   entity type with definitions written as blocks of their own
//! * **Fields**: a table's columns, or a type's stored attributes, with
//!   the labels and help their attributes or `column` blocks give
//! * **Sections**: the key, name and description first; then the section a
//!   field's column or attribute says; then from the sheets of the kind's
//!   type, a field in the first group which shows it, directly or through
//!   a derived value; and the rest under More
//! * **Parts**: the tables whose blocks the kind's definitions offer
//! * **Filters**: enum, set and true-or-false fields
//! * **The preview**: the first of those sheets with a `card`

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::expr::{Expr, ExprKind};
use crate::graph::{Graph, WireKind};
use crate::model::{AttrType, DefinitionDef, FormKind, GameDefinition};

/// What a scenario may add, and its form.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Kind {
    /// Its table, e.g. `monsters`, or its entity type if it has none.
    pub id: String,
    /// What the editor calls it, e.g. "Monster".
    pub label: String,
    pub entity_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// The column which names each row, for a table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// How many the game has.
    pub count: usize,
    pub fields: Vec<Field>,
    /// The fields in sections, in order, the last `More` for the rest.
    pub sections: Vec<Section>,
    /// The fields the catalogue can be narrowed by.
    pub filters: Vec<String>,
    /// Rows of other tables which go with one of these, e.g. how a spell
    /// is cast.
    pub parts: Vec<Part>,
    /// Where the form and the type's sheets disagree, each said plainly: a
    /// section of the form which no group of a sheet shows, and a group
    /// which shows fields of three sections or more.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<String>,
    /// The sheet whose `card` the preview shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Whether one of these can give what it gives to whoever holds it:
    /// something can hold it in a slot, or a container which grants, so
    /// the form has What it gives (see What it gives and Statuses in the
    /// Editor in PAGE.md).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gives: bool,
    /// Who could bear what one gives, by type, for What it gives to offer
    /// only what they can have.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bearers: Vec<String>,
    /// A sentence on what one is, from the game's `workshop` block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Whether a GM makes these often, so the Editor offers them first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub often: bool,
    /// The `workshop` group it is in, by name; none, for the rest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// For a kind within a kind, e.g. Dragon within Monster, its parent's
    /// id; its own is the parent's and its name, `monsters.dragons`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The values its entries have, by field, from its `where` and its
    /// parents', which a new one is given; a set or list field holds it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub narrows: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Its type, as written, e.g. `number`, `set(string)` or
    /// `definition(weapon)`.
    #[serde(rename = "type")]
    pub ty: String,
    /// An enum's choices, or the only items a set or list of text may hold.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// What an empty one is, as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Whether it names each row.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub key: bool,
    /// Whether it is text with `${...}` worked out in it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub template: bool,
    /// The section its column or attribute says it is in, if one does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Whether its attribute or column says it is rare, `folded`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
    /// Whether the game's own rows seldom fill it, fewer than one in ten of
    /// at least twenty, so the form folds it with the others (see The
    /// Editor's rare fields in docs/page/gm-screen.md).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub seldom: bool,
    /// Whether it is the row's own key by default (`default = key`), so no
    /// form asks it, and a copy leaves it for the key to fill.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own_key: bool,
    /// Whether a copy of its row leaves it empty (`not_copied`), as it is
    /// written from the row's other columns when empty.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_copied: bool,
    /// How the game uses it, for the form's Why?: the blocks which read the
    /// attribute it sets, and those which change it in play, by their
    /// nodes in the graph, e.g. `action:throw`, at most `USES_AT_MOST` each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read_by: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed_by: Vec<String>,
    /// Where each block of `read_by` and `changed_by` is written, as
    /// `file:line`, for the Why? to say.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub uses_at: BTreeMap<String, String>,
    /// The attribute's own node in the graph, e.g. `attribute:being.LIF`,
    /// for the Why? to open the graph at, left out for a field no
    /// attribute declares.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The attribute's `max` and `min`, as written, e.g. `self.HP_MAX` or
    /// `0`, so a form can say where a value is beyond them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    /// For a field which names definitions, one or a list of them, the
    /// entity types of those it may name: its type's, e.g. `weapon` for
    /// `definition(weapon)`, or, if its type says none, those the game's
    /// own rows name, so a form can offer them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub refers_to: Vec<String>,
}

/// The most blocks a field's Why? names of each.
pub const USES_AT_MOST: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub label: String,
    pub fields: Vec<String>,
    /// Whether the form folds it until opened: every field in it says
    /// `folded`, so it is for what a few of them need, and it is last.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
}

/// A table whose rows go with a kind's, each naming one of its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub table: String,
    /// The column which names the kind's row, e.g. `SPELL`.
    pub column: String,
    pub count: usize,
}

/// Words as a list, in order and each once: "A", "A and B", "A, B and C".
fn listed<T: AsRef<str>>(items: &[T]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for i in items {
        if !seen.contains(&i.as_ref()) {
            seen.push(i.as_ref());
        }
    }
    match seen.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Where a kind's form and its type's sheets disagree: a group of a sheet
/// which shows fields of three sections or more, itself, not through a
/// derived value, which reads what it likes; and a section of the form,
/// other than Basics and More, of whose attributes no group shows any,
/// itself or through a derived value. `reached` is what a set of names read
/// comes to, through derived values.
fn disagreements(
    game: &GameDefinition,
    kind: &Kind,
    sheets: &[&crate::model::SheetDef],
    fields: &[String],
    reached: &dyn Fn(BTreeSet<String>) -> BTreeSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    if sheets.is_empty() {
        return out;
    }
    let section_of: BTreeMap<&str, &str> = kind
        .sections
        .iter()
        .flat_map(|s| s.fields.iter().map(move |f| (f.as_str(), s.label.as_str())))
        .collect();
    let mut shown_anywhere: BTreeSet<String> = BTreeSet::new();
    for sheet in sheets {
        for page in &sheet.pages {
            for column in &page.columns {
                for group in &column.groups {
                    let mut read = BTreeSet::new();
                    names_read(
                        &serde_json::to_value(group).unwrap_or(Value::Null),
                        &mut read,
                    );
                    let sections: Vec<&str> = fields
                        .iter()
                        .filter(|f| read.contains(*f))
                        .filter_map(|f| section_of.get(f.as_str()).copied())
                        .filter(|s| *s != "Basics")
                        .collect();
                    let distinct: BTreeSet<&str> = sections.iter().copied().collect();
                    if distinct.len() >= 3 {
                        out.push(format!(
                            "group `{}` of sheet `{}` shows fields of {} sections of the form, {}: a group reads best as one section",
                            group.name,
                            sheet.name,
                            distinct.len(),
                            listed(&sections)
                        ));
                    }
                    shown_anywhere.extend(reached(read));
                }
            }
        }
    }
    let names: Vec<String> = sheets.iter().map(|s| format!("`{}`", s.name)).collect();
    let sheets_named = if names.len() == 1 { "sheet" } else { "sheets" };
    for section in &kind.sections {
        if section.label == "Basics" || section.label == "More" {
            continue;
        }
        // Only the type's attributes can be shown by a sheet
        let attributes: Vec<String> = section
            .fields
            .iter()
            .filter(|f| attribute(game, &kind.entity_type, f).is_some())
            .map(|f| format!("`{f}`"))
            .collect();
        let unseen = section
            .fields
            .iter()
            .filter(|f| attribute(game, &kind.entity_type, f).is_some())
            .all(|f| !shown_anywhere.contains(f));
        if !attributes.is_empty() && unseen {
            out.push(format!(
                "section `{}` of the form is shown by no group of {sheets_named} {}: {} none of {}",
                section.label,
                listed(&names),
                if names.len() == 1 {
                    "it shows"
                } else {
                    "they show"
                },
                listed(&attributes)
            ));
        }
    }
    out
}

/// What the editor calls a kind of an entity type, e.g. "Magic item" for
/// `magic_item`, before a kind says which table it is when two kinds are
/// of one type, as "Armour (magic armour)".
pub fn type_label(entity_type: &str) -> String {
    words(entity_type)
}

/// A name, e.g. `magic_item`, as words: "Magic item".
fn words(name: &str) -> String {
    let text = name.replace('_', " ").to_lowercase();
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The entity types of the definitions a field of type `ty` may name: its
/// type's, or, for `definition` alone, those the rows of its column in a
/// table name, sorted. None for a field which names no definition.
fn refers_to(
    game: &GameDefinition,
    ty: &AttrType,
    column: Option<(&crate::model::TableDef, usize)>,
) -> Vec<String> {
    let inner = match ty {
        AttrType::List(t) | AttrType::Set(t) => t.as_ref(),
        t => t,
    };
    match inner {
        AttrType::Definition(Some(t)) => vec![t.clone()],
        AttrType::Definition(None) => {
            let Some((table, at)) = column else {
                return Vec::new();
            };
            let mut types = BTreeSet::new();
            let mut named = |e: &Expr| {
                if let Some(("definition", [name])) =
                    e.path().as_ref().map(|(r, x)| (*r, x.as_slice()))
                    && let Some(d) = game.definition(name)
                {
                    types.insert(d.entity_type.clone());
                }
            };
            for row in &table.rows {
                match row.cells.get(at) {
                    Some(Expr {
                        kind: ExprKind::Array(items),
                        ..
                    }) => items.iter().for_each(&mut named),
                    Some(cell) => named(cell),
                    None => {}
                }
            }
            types.into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// A field's label from its name, where nothing gives one: its words, the
/// first capitalised, as `words`, but a name written in capitals keeps
/// its short words so, as they are most often letters said one by one,
/// e.g. `XP_VALUE` is "XP value" and `NATURAL_AC` "Natural AC".
pub fn field_words(name: &str) -> String {
    const SHORT_WORDS: [&str; 20] = [
        "AN", "AS", "AT", "BE", "BY", "DO", "GO", "IF", "IN", "IS", "IT", "ME", "MY", "NO", "OF",
        "ON", "OR", "SO", "TO", "UP",
    ];
    let shouted = name.chars().any(|c| c.is_ascii_uppercase())
        && !name.chars().any(|c| c.is_ascii_lowercase());
    if !shouted {
        return words(name);
    }
    let said: Vec<String> = name
        .split('_')
        .filter(|w| !w.is_empty())
        .enumerate()
        .map(|(i, w)| {
            if w.len() <= 2 && !SHORT_WORDS.contains(&w) {
                w.to_string()
            } else if i == 0 {
                let lower = w.to_lowercase();
                let mut chars = lower.chars();
                chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            } else {
                w.to_lowercase()
            }
        })
        .collect();
    said.join(" ")
}

/// What a set or list holds, as written: text, if it is one of fixed values.
fn item_word(ty: &AttrType) -> String {
    match ty {
        AttrType::Enum(_) => "string".into(),
        t => type_word(t),
    }
}

/// The values a field is held to: an enum's, or those of the text a set or
/// list holds (see Fixed values in docs/dsl/entity-types.md).
fn field_values(ty: &AttrType) -> Vec<String> {
    match ty {
        AttrType::Enum(v) => v.clone(),
        AttrType::Set(t) | AttrType::List(t) => match t.as_ref() {
            AttrType::Enum(v) => v.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A type as it is written in the language.
fn type_word(ty: &AttrType) -> String {
    match ty {
        AttrType::Number => "number".into(),
        AttrType::String => "string".into(),
        AttrType::Bool => "bool".into(),
        AttrType::Point => "point".into(),
        AttrType::Enum(_) => "enum".into(),
        // Text with `values` holds each item of them, and is still text
        AttrType::Set(t) => format!("set({})", item_word(t)),
        AttrType::List(t) => format!("list({})", item_word(t)),
        AttrType::Entity(t) => t.clone(),
        AttrType::Definition(Some(t)) => format!("definition({t})"),
        AttrType::Definition(None) => "definition".into(),
        AttrType::Region => "region".into(),
        AttrType::Status => "status".into(),
        AttrType::Encounter => "encounter".into(),
    }
}

/// An expression as written: text as itself, a number or true or false as
/// its value, a list of them as its items between `;`, as a table's cell
/// writes them, and anything else as its source.
/// An attribute's `help` as the Editor says it, e.g. for a field's tooltip
/// in the workshop's blocks.
pub fn help_of(game: &GameDefinition, a: &crate::model::AttributeDef) -> Option<String> {
    a.help.as_ref().and_then(|h| written(game, h))
}

fn written(game: &GameDefinition, e: &Expr) -> Option<String> {
    let literal = |e: &Expr| match &e.kind {
        ExprKind::String(s) => Some(s.clone()),
        ExprKind::Number(n) => Some(n.to_string()),
        ExprKind::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    if let Some(text) = literal(e) {
        return Some(text);
    }
    match &e.kind {
        ExprKind::Null => None,
        ExprKind::Array(items) if items.iter().all(|i| literal(i).is_some()) => Some(
            items
                .iter()
                .filter_map(literal)
                .collect::<Vec<_>>()
                .join(";"),
        ),
        _ => e
            .span
            .and_then(|s| game.sources.text(s))
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")),
    }
}

/// Every attribute name read in a part of a sheet, as `x.<name>`.
fn names_read(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Array(items) => items.iter().for_each(|i| names_read(i, out)),
        Value::Object(map) => {
            for (key, inner) in map {
                if let ("GetAttr", Value::Array(pair)) = (key.as_str(), inner)
                    && let [inside, Value::String(name)] = pair.as_slice()
                {
                    out.insert(name.clone());
                    names_read(inside, out);
                } else {
                    names_read(inner, out);
                }
            }
        }
        _ => {}
    }
}

/// Where a kind's definitions come from: a table's rows, or blocks of an
/// entity type.
enum Source<'g> {
    Table(&'g crate::model::TableDef, String, Vec<&'g str>),
    Type(&'g str, Vec<&'g str>),
}

impl Source<'_> {
    fn id(&self) -> &str {
        match self {
            Source::Table(t, _, _) => &t.name,
            Source::Type(ty, _) => ty,
        }
    }
}

/// Each kind's source: each table whose rows make definitions, and each
/// type with definitions of its own which no table makes.
fn sources(game: &GameDefinition) -> Vec<Source<'_>> {
    // Definitions made from rows, by table; the rest, by type
    let mut by_table: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, at) in &game.rows.0 {
        if let Some(name) = id.strip_prefix("definition:") {
            by_table.entry(at.table.as_str()).or_default().push(name);
        }
    }
    let tabled: BTreeSet<&str> = by_table.values().flatten().copied().collect();
    let mut out = Vec::new();
    let mut table_types = BTreeSet::new();
    for (table, names) in by_table {
        let Some(t) = game.table(table) else { continue };
        let Some(ty) = t.of_type.clone().or_else(|| {
            names
                .first()
                .and_then(|n| game.definition(n))
                .map(|d| d.entity_type.clone())
        }) else {
            continue;
        };
        table_types.insert(ty.clone());
        out.push(Source::Table(t, ty, names));
    }
    let mut by_type: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for d in &game.definitions {
        if !tabled.contains(d.name.as_str()) {
            by_type.entry(&d.entity_type).or_default().push(&d.name);
        }
    }
    for (ty, names) in by_type {
        // A type a table makes is that table's kind
        if !table_types.contains(ty) {
            out.push(Source::Type(ty, names));
        }
    }
    out
}

/// The id of every kind a game offers, as `kinds` names them, for
/// `charming-rpg check` to hold a `workshop` block to.
pub fn kind_ids(game: &GameDefinition) -> BTreeSet<String> {
    sources(game).iter().map(|s| s.id().to_string()).collect()
}

/// Every kind a game system and scenario offer, in order of their ids,
/// each with what the game's `workshop` blocks say of it (see The workshop
/// block in docs/dsl/workshop.md).
pub fn kinds(game: &GameDefinition, graph: &Graph) -> Vec<Kind> {
    let mut kinds: Vec<Kind> = sources(game)
        .into_iter()
        .map(|s| match s {
            Source::Table(t, ty, names) => table_kind(game, graph, t, &ty, &names),
            Source::Type(ty, names) => type_kind(game, graph, ty, &names),
        })
        .collect();
    // Two kinds of one type say which table each is
    let mut labels: BTreeMap<String, usize> = BTreeMap::new();
    for k in &kinds {
        *labels.entry(k.label.clone()).or_default() += 1;
    }
    for k in &mut kinds {
        if labels.get(&k.label).is_some_and(|n| *n > 1)
            && let Some(t) = &k.table
        {
            k.label = format!("{} ({})", k.label, words(t).to_lowercase());
        }
    }
    // What the workshop says of each, its label before all
    for w in &game.workshops {
        for g in &w.groups {
            for said in &g.kinds {
                if let Some(k) = kinds.iter_mut().find(|k| k.id == said.name) {
                    if let Some(label) = &said.label {
                        k.label.clone_from(label);
                    }
                    k.help.clone_from(&said.help);
                    k.often = said.often;
                    k.group = Some(g.name.clone());
                }
            }
        }
    }
    // Kinds within kinds, each its parent's entries with the values it
    // narrows by
    let mut within = Vec::new();
    for g in game.workshops.iter().flat_map(|w| &w.groups) {
        for said in &g.kinds {
            if let Some(k) = kinds.iter().find(|k| k.id == said.name) {
                for sub in &said.kinds {
                    kinds_within(game, k, sub, &mut within);
                }
            }
        }
    }
    kinds.extend(within);
    kinds.sort_by(|a, b| a.id.cmp(&b.id));
    kinds
}

/// A kind within `parent`, as its `kind` block says, and those within it.
fn kinds_within(
    game: &GameDefinition,
    parent: &Kind,
    said: &crate::model::WorkshopKindDef,
    out: &mut Vec<Kind>,
) {
    let mut k = parent.clone();
    k.id = format!("{}.{}", parent.id, said.name);
    k.label = said.label.clone().unwrap_or_else(|| words(&said.name));
    k.help.clone_from(&said.help);
    k.often = said.often;
    k.parent = Some(parent.id.clone());
    k.findings.clear();
    k.narrows
        .extend(said.narrows.iter().map(|(f, v)| (f.clone(), v.clone())));
    k.count = game
        .definitions
        .iter()
        .filter(|d| of_kind(game, &k, d))
        .count();
    for sub in &said.kinds {
        kinds_within(game, &k, sub, out);
    }
    out.push(k);
}

/// Whether a definition is one of a kind: a row of its table, or a block
/// of its type, with the values the kind narrows by, if it is within
/// another.
fn of_kind(game: &GameDefinition, kind: &Kind, d: &DefinitionDef) -> bool {
    let row = game.rows.0.get(&format!("definition:{}", d.name));
    let made = match &kind.table {
        Some(t) => row.is_some_and(|r| r.table == *t),
        None => row.is_none() && d.entity_type == kind.entity_type,
    };
    made && kind.narrows.iter().all(|(field, value)| {
        d.values
            .iter()
            .find(|(n, _)| n == field)
            .and_then(|(_, e)| written(game, e))
            .is_some_and(|w| w.split(';').any(|x| x.trim() == value))
    })
}

/// The fields of a kind, by name, with their types, for `charming-rpg check`
/// to hold a kind within it to: its table's columns, or its type's stored
/// attributes.
pub fn kind_fields(game: &GameDefinition, id: &str) -> BTreeMap<String, crate::model::AttrType> {
    match sources(game).into_iter().find(|s| s.id() == id) {
        Some(Source::Table(t, _, _)) => t
            .columns
            .iter()
            .map(|c| (c.name.clone(), c.ty.clone()))
            .collect(),
        Some(Source::Type(ty, _)) => game
            .type_chain(ty)
            .into_iter()
            .flat_map(|t| t.attributes.iter())
            .map(|a| (a.name.clone(), a.ty.clone()))
            .collect(),
        None => BTreeMap::new(),
    }
}

/// The Editor's groups of kinds, in the order the game's `workshop` blocks
/// write them, each with its heading and the ids of its kinds in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub name: String,
    pub label: String,
    pub kinds: Vec<String>,
}

/// The groups of the game's `workshop` blocks, in the order written, each
/// with only the kinds the game has (see The workshop block in docs/dsl/workshop.md).
pub fn groups(game: &GameDefinition) -> Vec<Group> {
    let ids = kind_ids(game);
    game.workshops
        .iter()
        .flat_map(|w| &w.groups)
        .map(|g| Group {
            name: g.name.clone(),
            label: g.label.clone(),
            kinds: g
                .kinds
                .iter()
                .filter(|k| ids.contains(&k.name))
                .map(|k| k.name.clone())
                .collect(),
        })
        .collect()
}

/// A stored attribute of a type or one it extends, nearest first.
fn attribute<'g>(
    game: &'g GameDefinition,
    ty: &str,
    name: &str,
) -> Option<&'g crate::model::AttributeDef> {
    game.type_chain(ty)
        .into_iter()
        .flat_map(|t| t.attributes.iter())
        .find(|a| a.name == name)
}

/// The fewest rows a table has for how many fill a column to say anything.
const SELDOM_MIN_ROWS: usize = 20;

/// Marks each field of a table which fewer than one row in ten fills, a
/// cell which is empty, or the field's default, filling nothing: the
/// rare traits of a big table, which a form folds. The key, the name and
/// the description are never seldom.
fn mark_seldom(game: &GameDefinition, t: &crate::model::TableDef, fields: &mut [Field]) {
    if t.rows.len() < SELDOM_MIN_ROWS {
        return;
    }
    for f in fields {
        if f.key || f.own_key || f.template || f.name == "name" || f.name == "description" {
            continue;
        }
        let Some(at) = t.column(&f.name) else {
            continue;
        };
        let kept = f.default.as_deref().unwrap_or("");
        let filled = t
            .rows
            .iter()
            .filter(|row| {
                row.cells
                    .get(at)
                    .and_then(|cell| written(game, cell))
                    .is_some_and(|text| !text.is_empty() && text != kept)
            })
            .count();
        f.seldom = filled * 10 < t.rows.len();
    }
}

fn table_kind(
    game: &GameDefinition,
    graph: &Graph,
    t: &crate::model::TableDef,
    ty: &str,
    names: &[&str],
) -> Kind {
    let fields: Vec<Field> = t
        .columns
        .iter()
        .map(|c| {
            let attr = attribute(game, ty, &c.name);
            let label = c
                .label
                .clone()
                .or_else(|| attr.and_then(|a| a.label.clone()))
                .unwrap_or_else(|| {
                    if c.name == t.key {
                        "Key".into()
                    } else {
                        field_words(&c.name)
                    }
                });
            let help = c.help.clone().or_else(|| {
                attr.and_then(|a| a.help.as_ref())
                    .and_then(|h| written(game, h))
            });
            let default = c
                .default
                .as_ref()
                .and_then(|d| written(game, d))
                .or_else(|| {
                    attr.and_then(|a| game.default_of(ty, &a.name))
                        .and_then(|d| written(game, d))
                });
            Field {
                name: c.name.clone(),
                label,
                help,
                ty: type_word(&c.ty),
                values: field_values(&c.ty),
                default,
                key: c.name == t.key,
                template: c.template,
                section: c
                    .section
                    .clone()
                    .or_else(|| attr.and_then(|a| a.section.clone())),
                folded: c.folded || attr.is_some_and(|a| a.folded),
                seldom: false,
                own_key: c.own_key,
                not_copied: c.not_copied,
                read_by: Vec::new(),
                changed_by: Vec::new(),
                node: None,
                uses_at: BTreeMap::new(),
                max: attr
                    .and_then(|a| a.max.as_ref())
                    .and_then(|e| written(game, e)),
                min: attr
                    .and_then(|a| a.min.as_ref())
                    .and_then(|e| written(game, e)),
                refers_to: refers_to(game, &c.ty, t.column(&c.name).map(|at| (t, at))),
            }
        })
        .collect();
    // A column labelled as the key is, e.g. a `KEY` beside the key `id`,
    // says which it is by its name, so a form has one obvious Key
    let mut fields = fields;
    mark_seldom(game, t, &mut fields);
    let key_label = fields.iter().find(|f| f.key).map(|f| f.label.clone());
    for f in fields.iter_mut().filter(|f| !f.key) {
        if key_label.as_deref() == Some(f.label.as_str()) {
            f.label = format!("{} (column {})", f.label, f.name);
        }
    }
    // In the order of the file's columns, as its author knows them: where
    // each cell of the first row is, for a table read from a file
    // The file's first row, from the file of a cell of its first row: one
    // read from the file, not a default written in the block
    let header: Vec<String> = t
        .rows
        .first()
        .and_then(|r| {
            r.cells
                .iter()
                .filter_map(|c| c.span)
                .filter_map(|span| game.sources.file(span.file))
                .find(|file| crate::has_extension(&file.path, "csv"))
        })
        .and_then(|file| {
            let text = file.text.strip_prefix('\u{feff}').unwrap_or(&file.text);
            let first = text.lines().next()?;
            crate::load::csv::parse(first).ok()?.into_iter().next()
        })
        .map(|cells| cells.into_iter().map(|c| c.text).collect())
        .unwrap_or_default();
    if !header.is_empty() {
        let place = |name: &str| {
            if name == t.key {
                return 0;
            }
            header
                .iter()
                .position(|h| h == name)
                .map_or(usize::MAX, |i| i + 1)
        };
        fields.sort_by_key(|f| place(&f.name));
    }
    finished(
        game,
        graph,
        Kind {
            id: t.name.clone(),
            label: words(ty),
            entity_type: ty.to_string(),
            table: Some(t.name.clone()),
            key: Some(t.key.clone()),
            count: names.len(),
            fields,
            ..Kind::default()
        },
        names,
    )
}

/// A kind made from a type's definitions, by the type's name in words, but
/// where the type has one definition and its name is that name's start, as
/// `wall_of_stone_wall` has `Wall of Stone`, by the definition's: not "Wall
/// of stone wall", the name said twice.
fn kind_label(game: &GameDefinition, ty: &str, names: &[&str]) -> String {
    let said = words(ty);
    let [only] = names else {
        return said;
    };
    let named = game
        .definition(only)
        .and_then(|d| d.display_name.as_ref())
        .and_then(|e| written(game, e))
        .unwrap_or_default();
    let (said_lower, named_lower) = (said.to_lowercase(), named.trim().to_lowercase());
    if !named_lower.is_empty()
        && said_lower.len() > named_lower.len()
        && said_lower.starts_with(&named_lower)
    {
        named.trim().to_string()
    } else {
        said
    }
}

fn type_kind(game: &GameDefinition, graph: &Graph, ty: &str, names: &[&str]) -> Kind {
    // Each stored attribute, those of the types it extends first
    let mut chain = game.type_chain(ty);
    chain.reverse();
    let fields = chain
        .iter()
        .flat_map(|t| t.attributes.iter())
        .map(|a| Field {
            name: a.name.clone(),
            label: a.label.clone().unwrap_or_else(|| field_words(&a.name)),
            help: a.help.as_ref().and_then(|h| written(game, h)),
            ty: type_word(&a.ty),
            values: field_values(&a.ty),
            default: game.default_of(ty, &a.name).and_then(|d| written(game, d)),
            key: false,
            template: false,
            section: a.section.clone(),
            folded: a.folded,
            seldom: false,
            own_key: false,
            not_copied: false,
            read_by: Vec::new(),
            changed_by: Vec::new(),
            node: None,
            uses_at: BTreeMap::new(),
            max: a.max.as_ref().and_then(|e| written(game, e)),
            min: a.min.as_ref().and_then(|e| written(game, e)),
            refers_to: refers_to(game, &a.ty, None),
        })
        .collect();
    finished(
        game,
        graph,
        Kind {
            id: ty.to_string(),
            label: kind_label(game, ty, names),
            entity_type: ty.to_string(),
            count: names.len(),
            fields,
            ..Kind::default()
        },
        names,
    )
}

/// A kind with its sections, filters, parts and sheet worked out.
fn finished(game: &GameDefinition, graph: &Graph, mut kind: Kind, names: &[&str]) -> Kind {
    kind.bearers = game.bearer_types(&kind.entity_type);
    kind.gives = !kind.bearers.is_empty();
    // How the game uses each field: through the attribute of that name on
    // the type, or the one it extends which declares it
    for f in &mut kind.fields {
        let Some(declared) = game
            .type_chain(&kind.entity_type)
            .into_iter()
            .find(|t| t.attributes.iter().any(|a| a.name == f.name))
        else {
            continue;
        };
        let node = format!("attribute:{}.{}", declared.name, f.name);
        let mut read: Vec<String> = graph
            .wires
            .iter()
            .filter(|w| w.kind == WireKind::Reads && w.from == node)
            .map(|w| w.to.clone())
            .collect();
        let mut changed: Vec<String> = graph
            .wires
            .iter()
            .filter(|w| w.kind == WireKind::Changes && w.to == node)
            .map(|w| w.from.clone())
            .collect();
        for list in [&mut read, &mut changed] {
            list.sort();
            list.dedup();
            list.truncate(USES_AT_MOST);
        }
        f.uses_at = read
            .iter()
            .chain(&changed)
            .filter_map(|id| {
                let node = graph.nodes.iter().find(|n| n.id == *id)?;
                Some((id.clone(), node.at.clone()?))
            })
            .collect();
        f.read_by = read;
        f.changed_by = changed;
        f.node = Some(node);
    }
    let chain: Vec<String> = game
        .type_chain(&kind.entity_type)
        .iter()
        .map(|t| t.name.clone())
        .collect();
    // The sheets of the type, then of those it extends
    let sheets: Vec<&crate::model::SheetDef> = chain
        .iter()
        .flat_map(|ty| game.sheets.iter().filter(move |s| s.subject_type == *ty))
        .collect();
    kind.sheet = sheets
        .iter()
        .find(|s| s.form(FormKind::Card).is_some())
        .map(|s| s.name.clone());
    // What each derived value reads, to follow one to what it is made of
    let mut derived: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for t in game.type_chain(&kind.entity_type) {
        for d in &t.derived {
            let mut read = BTreeSet::new();
            names_read(
                &serde_json::to_value(&d.value).unwrap_or(Value::Null),
                &mut read,
            );
            derived.insert(d.name.clone(), read);
        }
    }
    let reached = |shown: BTreeSet<String>| {
        let mut all = shown.clone();
        let mut todo: Vec<String> = shown.into_iter().collect();
        while let Some(name) = todo.pop() {
            for next in derived.get(&name).into_iter().flatten() {
                if all.insert(next.clone()) {
                    todo.push(next.clone());
                }
            }
        }
        all
    };
    let fields: Vec<String> = kind.fields.iter().map(|f| f.name.clone()).collect();
    // What names and says what it is comes first, whatever shows it
    let rank = |f: &Field| {
        if f.key {
            Some(0)
        } else if f.name == "name" {
            Some(1)
        } else if f.name == "description" {
            Some(2)
        } else {
            None
        }
    };
    let mut basics: Vec<(usize, String)> = kind
        .fields
        .iter()
        .filter_map(|f| rank(f).map(|r| (r, f.name.clone())))
        .collect();
    basics.sort();
    let basics: Vec<String> = basics.into_iter().map(|(_, name)| name).collect();
    let mut placed: BTreeSet<String> = basics.iter().cloned().collect();
    // What is the row's own key is asked of no section
    placed.extend(
        kind.fields
            .iter()
            .filter(|f| f.own_key)
            .map(|f| f.name.clone()),
    );
    if !basics.is_empty() {
        kind.sections.push(Section {
            label: "Basics".into(),
            fields: basics,
            folded: false,
        });
    }
    // Then the sections fields say they are in, in the order each is
    // first said
    for f in &kind.fields {
        let Some(label) = &f.section else { continue };
        if placed.contains(&f.name) {
            continue;
        }
        placed.insert(f.name.clone());
        match kind.sections.iter_mut().find(|s| s.label == *label) {
            Some(section) => section.fields.push(f.name.clone()),
            None => kind.sections.push(Section {
                label: label.clone(),
                fields: vec![f.name.clone()],
                folded: false,
            }),
        }
    }
    for sheet in &sheets {
        for page in &sheet.pages {
            for column in &page.columns {
                for group in &column.groups {
                    let mut shown = BTreeSet::new();
                    names_read(
                        &serde_json::to_value(group).unwrap_or(Value::Null),
                        &mut shown,
                    );
                    let shown = reached(shown);
                    let here: Vec<String> = fields
                        .iter()
                        .filter(|f| !placed.contains(*f) && shown.contains(*f))
                        .cloned()
                        .collect();
                    if here.is_empty() {
                        continue;
                    }
                    placed.extend(here.iter().cloned());
                    let label = match group.label.as_ref().map(|l| &l.kind) {
                        Some(ExprKind::String(text)) => text.clone(),
                        _ => words(&group.name),
                    };
                    // A section a field said is joined, not made twice
                    match kind.sections.iter_mut().find(|s| s.label == label) {
                        Some(section) => section.fields.extend(here),
                        None => kind.sections.push(Section {
                            label,
                            fields: here,
                            folded: false,
                        }),
                    }
                }
            }
        }
    }
    let rest: Vec<String> = fields
        .iter()
        .filter(|f| !placed.contains(*f))
        .cloned()
        .collect();
    if !rest.is_empty() {
        kind.sections.push(Section {
            label: "More".into(),
            fields: rest,
            folded: false,
        });
    }
    // A section of fields which are all rare is folded, and last
    let rare: BTreeSet<&str> = kind
        .fields
        .iter()
        .filter(|f| f.folded)
        .map(|f| f.name.as_str())
        .collect();
    for section in &mut kind.sections {
        section.folded =
            !section.fields.is_empty() && section.fields.iter().all(|n| rare.contains(n.as_str()));
    }
    kind.sections.sort_by_key(|s| s.folded);
    kind.findings = disagreements(game, &kind, &sheets, &fields, &reached);
    // What the game's own rows seldom fill is folded together, last, as
    // the entry's own values open it
    let seldom: BTreeSet<String> = kind
        .fields
        .iter()
        .filter(|f| f.seldom && !f.folded)
        .map(|f| f.name.clone())
        .collect();
    if !seldom.is_empty() {
        for section in &mut kind.sections {
            section.fields.retain(|n| !seldom.contains(n));
        }
        kind.sections.retain(|s| !s.fields.is_empty());
        kind.sections.push(Section {
            label: "Seldom filled".into(),
            fields: kind
                .fields
                .iter()
                .filter(|f| seldom.contains(&f.name))
                .map(|f| f.name.clone())
                .collect(),
            folded: true,
        });
    }
    kind.filters = kind
        .fields
        .iter()
        .filter(|f| {
            !f.key && !f.template && (f.ty == "enum" || f.ty == "bool" || f.ty.starts_with("set("))
        })
        .map(|f| f.name.clone())
        .collect();
    kind.parts = parts(game, graph, names);
    kind
}

/// The tables whose blocks a kind's definitions offer, each with the
/// column which names the definition, e.g. a spell's `spell_attacks`.
fn parts(game: &GameDefinition, graph: &Graph, names: &[&str]) -> Vec<Part> {
    let ours: BTreeSet<String> = names.iter().map(|n| format!("definition:{n}")).collect();
    let mut tables: BTreeSet<&str> = BTreeSet::new();
    for w in &graph.wires {
        if w.kind == WireKind::Offers
            && ours.contains(&w.from)
            && let Some(at) = game.rows.0.get(&w.to)
        {
            tables.insert(&at.table);
        }
    }
    let named: BTreeSet<&str> = names.iter().copied().collect();
    tables
        .into_iter()
        .filter_map(|table| {
            let t = game.table(table)?;
            // The column whose cells name the kind's definitions, in some
            // row: a table's rows may be of several kinds, e.g. cantrips
            // and spells
            let column = t.columns.iter().enumerate().find(|(i, _)| {
                t.rows.iter().filter_map(|r| r.cells.get(*i)).any(|cell| {
                    let name = match (&cell.kind, cell.path()) {
                        (ExprKind::String(s), _) => Some(s.as_str()),
                        (_, Some(("definition", path))) => path.first().copied(),
                        (_, Some((root, path))) if path.is_empty() => Some(root),
                        _ => None,
                    };
                    name.is_some_and(|n| named.contains(n))
                })
            })?;
            Some(Part {
                table: table.to_string(),
                column: column.1.name.clone(),
                count: t.rows.len(),
            })
        })
        .collect()
}

/// One of a kind: a definition, the game system's own or the scenario's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its key, the definition's name, e.g. `ghoul`.
    pub key: String,
    /// Its name, as written, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Where it is written.
    pub file: String,
    pub line: usize,
    /// Written by the scenario, not the game system: it can be changed.
    pub own: bool,
    /// Its value for each of the kind's filters, as written.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub filters: BTreeMap<String, String>,
    /// What it is worth, and its rating, as the game system's `worth` says,
    /// as written or its attribute's default (see What a creature is worth
    /// in MVP44.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worth: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<String>,
    /// The kind within its kind which holds it, e.g. `monsters.dragon` for
    /// a dragon among the monsters, the first by id if more than one does;
    /// none if none does (see `within`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    /// Whose it is, by name, where the kind has another of the same name
    /// and one row of another table lists it among its definitions: a
    /// monster's attack is "Bite" for the Allosaurus, so it is told from the
    /// Ankheg's. Left out where its name is its own, or no one row lists it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
}

/// The definitions a cell names: one, or each of a list's.
fn names_in(cell: &Expr) -> Vec<String> {
    let one = |e: &Expr| match (&e.kind, e.path()) {
        (ExprKind::String(s), _) => Some(s.clone()),
        (_, Some(("definition", path))) => path.first().map(|p| p.to_string()),
        (_, Some((root, path))) if path.is_empty() => Some(root.to_string()),
        _ => None,
    };
    match &cell.kind {
        ExprKind::Array(items) => items.iter().filter_map(one).collect(),
        _ => one(cell).into_iter().collect(),
    }
}

/// For each definition which a row of a table lists in a column of
/// definitions, the names of the rows which list it, e.g. an attack and the
/// monsters whose `ABILITIES` have it.
fn listed_by(game: &GameDefinition) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for t in &game.tables {
        let Some(key) = t.column(&t.key) else {
            continue;
        };
        let lists: Vec<usize> = t
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(&c.ty, AttrType::List(inner) | AttrType::Set(inner) if matches!(**inner, AttrType::Definition(_))))
            .map(|(i, _)| i)
            .collect();
        if lists.is_empty() || t.of_type.is_none() {
            continue;
        }
        let name = t.column("name");
        for row in &t.rows {
            let Some(id) = row.cells.get(key).map(|k| match &k.kind {
                ExprKind::String(s) => s.clone(),
                _ => String::new(),
            }) else {
                continue;
            };
            let said = name
                .and_then(|n| row.cells.get(n))
                .and_then(|n| match &n.kind {
                    ExprKind::String(s) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| id.clone());
            for i in &lists {
                for listed in row.cells.get(*i).map(names_in).unwrap_or_default() {
                    out.entry(listed).or_default().insert(said.clone());
                }
            }
        }
    }
    out
}

/// A definition's value of an attribute, as written, or else its
/// attribute's default.
fn value_written(game: &GameDefinition, d: &DefinitionDef, name: &str) -> Option<String> {
    match d.values.iter().find(|(n, _)| n == name) {
        Some((_, e)) => written(game, e),
        None => written(game, game.default_of(&d.entity_type, name)?),
    }
}

/// Each of a kind, in order of their keys. A row is where its key is, a
/// block where it starts. `scenarios` says whether a file, by its path, is
/// the scenario's own.
pub fn entries(
    game: &GameDefinition,
    graph: &Graph,
    kind: &Kind,
    scenarios: &dyn Fn(&str) -> bool,
) -> Vec<Entry> {
    let mut out: Vec<Entry> = game
        .definitions
        .iter()
        .filter(|d| of_kind(game, kind, d))
        .filter_map(|d| {
            let id = format!("definition:{}", d.name);
            let span = game
                .rows
                .0
                .get(&id)
                .map(|r| r.span)
                .or_else(|| graph.span_of(&id))?;
            let at = game.sources.location(span)?;
            let filters = kind
                .filters
                .iter()
                .filter_map(|f| {
                    let (_, e) = d.values.iter().find(|(n, _)| n == f)?;
                    Some((f.clone(), written(game, e)?))
                })
                .collect();
            let worth = game.system.turns.as_ref().and_then(|t| {
                let w = t.worth.as_ref()?;
                game.is_a(&d.entity_type, &t.from).then_some(w)
            });
            Some(Entry {
                key: d.name.clone(),
                name: d.display_name.as_ref().and_then(|e| written(game, e)),
                own: scenarios(at.path),
                file: at.path.to_string(),
                line: at.line,
                filters,
                worth: worth.and_then(|w| value_written(game, d, &w.value)),
                rating: worth.and_then(|w| value_written(game, d, w.rating.as_deref()?)),
                within: None,
                of: None,
            })
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key));
    // Those which share a name are told apart by whose they are
    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    for e in &out {
        *named
            .entry(e.name.clone().unwrap_or_else(|| e.key.clone()))
            .or_default() += 1;
    }
    if named.values().any(|n| *n > 1) {
        let owners = listed_by(game);
        for e in &mut out {
            let said = e.name.clone().unwrap_or_else(|| e.key.clone());
            if named.get(&said).is_some_and(|n| *n > 1)
                && let Some(by) = owners.get(&e.key)
                && by.len() == 1
            {
                e.of = by.iter().next().cloned();
            }
        }
    }
    out
}

/// Says of each of a kind's entries which kind within it holds it, of
/// `kinds`, those whose parent is `kind`: the Editor's tree lists each
/// under it, and those none holds under the kind itself.
pub fn within(game: &GameDefinition, kinds: &[Kind], kind: &Kind, entries: &mut [Entry]) {
    let inner: Vec<&Kind> = kinds
        .iter()
        .filter(|k| k.parent.as_deref() == Some(kind.id.as_str()))
        .collect();
    if inner.is_empty() {
        return;
    }
    for e in entries.iter_mut() {
        let Some(d) = game.definitions.iter().find(|d| d.name == e.key) else {
            continue;
        };
        e.within = inner
            .iter()
            .find(|k| of_kind(game, k, d))
            .map(|k| k.id.clone());
    }
}

/// Why part of a design's own files could not be listed as written: where,
/// and what is wrong, plainly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unread {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// A design's own rows of a kind, read as written, for a design which does
/// not load, and what could not be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    pub entries: Vec<Entry>,
    pub unread: Vec<Unread>,
}

/// A name in HCL's quotes, without them, or none if it is not in quotes.
fn unquote(value: &str) -> Option<&str> {
    value.trim().strip_prefix('"')?.strip_suffix('"')
}

/// A path as a file says it, beside that file.
fn beside(file: &str, source: &str) -> String {
    match file.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{source}"),
        None => source.to_string(),
    }
}

/// The design's own rows of a table kind, read as they are written, without
/// loading the design: the kind is known from the game system, which does
/// load, and the rows from each `table` block of the design which says
/// `adds_to = table.<the kind's table>` and its `source`, a CSV file. A
/// row's key and name, and the values the kind's filters and narrows read,
/// are its cells. `ours` says whether a file, by its path, is the design's
/// own. What cannot be read, a file which is not HCL or CSV as written, a
/// table block with no source, a source which is not there or has no key
/// column, is said in `unread` rather than left out unseen. A kind made of
/// blocks has none.
pub fn written_entries(
    files: &BTreeMap<String, String>,
    kinds: &[Kind],
    kind: &Kind,
    ours: &dyn Fn(&str) -> bool,
) -> Written {
    let mut out = Written::default();
    let (Some(table), Some(key)) = (&kind.table, &kind.key) else {
        return out;
    };
    let wanted = format!("table.{table}");
    for (path, text) in files
        .iter()
        .filter(|(p, _)| crate::is_content_file(p) && ours(p))
    {
        let elements = match crate::structure::hcl(text) {
            Ok(elements) => elements,
            Err(e) => {
                out.unread.push(Unread {
                    file: path.clone(),
                    line: e.line,
                    column: e.column,
                    message: format!(
                        "the file cannot be read, so its tables' rows are not listed: {}",
                        e.message
                    ),
                });
                continue;
            }
        };
        for element in &elements {
            let crate::structure::Element::Block {
                ident, body, line, ..
            } = element
            else {
                continue;
            };
            let attribute = |name: &str| {
                body.iter().find_map(|a| match a {
                    crate::structure::Element::Attribute { key, value, .. } if key == name => {
                        Some(value.as_str())
                    }
                    _ => None,
                })
            };
            if ident != "table" || attribute("adds_to").map(str::trim) != Some(wanted.as_str()) {
                continue;
            }
            let Some(source) = attribute("source").and_then(unquote) else {
                // `rows = [...]` written in the block are not read here
                if attribute("rows").is_none() {
                    out.unread.push(Unread {
                        file: path.clone(),
                        line: *line,
                        column: 1,
                        message: format!(
                            "this table adds to {wanted} but has no `source`, a CSV file, so its rows are not listed"
                        ),
                    });
                }
                continue;
            };
            let csv = beside(path, source);
            let Some(text) = files.get(&csv) else {
                out.unread.push(Unread {
                    file: path.clone(),
                    line: *line,
                    column: 1,
                    message: format!("`{source}` is not in the design, so its rows are not listed"),
                });
                continue;
            };
            let grid = match crate::structure::grid(text) {
                Ok(grid) => grid,
                Err(e) => {
                    out.unread.push(Unread {
                        file: csv.clone(),
                        line: e.line,
                        column: e.column,
                        message: format!(
                            "the file cannot be read as CSV, so its rows are not listed: {}",
                            e.message
                        ),
                    });
                    continue;
                }
            };
            let Some(key_at) = grid.columns.iter().position(|c| c == key) else {
                out.unread.push(Unread {
                    file: csv.clone(),
                    line: 1,
                    column: 1,
                    message: format!(
                        "the first row has no column `{key}`, which names each row, so its rows are not listed"
                    ),
                });
                continue;
            };
            fn cell<'r>(
                columns: &[String],
                row: &'r crate::structure::Row,
                name: &str,
            ) -> Option<&'r str> {
                let at = columns.iter().position(|c| c == name)?;
                row.cells
                    .get(at)
                    .map(|c| c.trim())
                    .filter(|c| !c.is_empty())
            }
            let holds = |row: &crate::structure::Row, narrows: &BTreeMap<String, String>| {
                narrows.iter().all(|(field, value)| {
                    cell(&grid.columns, row, field)
                        .is_some_and(|c| c.split(';').any(|x| x.trim() == value))
                })
            };
            for row in &grid.rows {
                let Some(id) = row
                    .cells
                    .get(key_at)
                    .map(|k| k.trim())
                    .filter(|k| !k.is_empty())
                else {
                    continue;
                };
                if !holds(row, &kind.narrows) {
                    continue;
                }
                out.entries.push(Entry {
                    key: id.to_string(),
                    name: cell(&grid.columns, row, "name").map(str::to_string),
                    file: csv.clone(),
                    line: row.line,
                    own: true,
                    filters: kind
                        .filters
                        .iter()
                        .filter_map(|f| Some((f.clone(), cell(&grid.columns, row, f)?.to_string())))
                        .collect(),
                    worth: None,
                    rating: None,
                    within: kinds
                        .iter()
                        .filter(|k| k.parent.as_deref() == Some(kind.id.as_str()))
                        .find(|k| holds(row, &k.narrows))
                        .map(|k| k.id.clone()),
                    of: None,
                });
            }
        }
    }
    out.entries.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

/// One of the design's own, with the kind which holds it most narrowly,
/// for the Editor's Yours (see The editor in PAGE.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Own {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The kind, a kind within a kind before its parent, e.g.
    /// `monsters.humanoid` for a humanoid among the monsters, the first of
    /// `kinds` if two as narrow hold it.
    pub kind: String,
    /// Where it is written, for the Editor to mark it where the check
    /// found a mistake in it.
    pub file: String,
    pub line: usize,
}

/// The design's own of `kinds`, each once, by key, from each kind's
/// entries, `entries[i]` those of `kinds[i]`.
pub fn own(kinds: &[Kind], entries: &[Vec<Entry>]) -> Vec<Own> {
    // How many kinds a kind is within
    let depth = |k: &Kind| {
        let mut depth = 0;
        let mut parent = k.parent.as_deref();
        while let Some(id) = parent {
            depth += 1;
            parent = kinds
                .iter()
                .find(|x| x.id == id)
                .and_then(|x| x.parent.as_deref());
        }
        depth
    };
    let mut held: BTreeMap<&str, (usize, Own)> = BTreeMap::new();
    for (k, of) in kinds.iter().zip(entries) {
        let d = depth(k);
        for e in of.iter().filter(|e| e.own) {
            if held.get(e.key.as_str()).is_some_and(|(had, _)| *had >= d) {
                continue;
            }
            let own = Own {
                key: e.key.clone(),
                name: e.name.clone(),
                kind: k.id.clone(),
                file: e.file.clone(),
                line: e.line,
            };
            held.insert(&e.key, (d, own));
        }
    }
    held.into_values().map(|(_, own)| own).collect()
}

/// A name for a block made from words: `Kind and challenge` is
/// `kind_and_challenge`.
fn block_name(label: &str) -> String {
    let mut name = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_lowercase());
        } else if !name.is_empty() && !name.ends_with('_') {
            name.push('_');
        }
    }
    let name = name.trim_end_matches('_').to_string();
    if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        name
    } else {
        format!("part_{name}")
    }
}

/// Text in HCL's quotes, read as it is.
fn hcl_text(text: &str) -> String {
    crate::structure::quoted(text)
}

/// A sheet for a kind, made from its sections, for a type with none of its
/// own (see The editor in MVP44.md): a page with a group for each section,
/// a row for each of its attributes, or chips for a set or a list, and a
/// card of the first section after Basics. It is HCL, laid out as `charming
/// fmt` lays it out, to be read as the game's own, or written into it and
/// made better by hand. `name` is the sheet's.
pub fn draft_sheet(game: &GameDefinition, kind: &Kind, name: &str) -> String {
    let ty = &kind.entity_type;
    let shown = |field: &str| attribute(game, ty, field).is_some();
    let component = |field: &str, depth: usize| -> String {
        let pad = "  ".repeat(depth);
        let many = kind
            .fields
            .iter()
            .find(|f| f.name == field)
            .is_some_and(|f| f.ty.starts_with("set(") || f.ty.starts_with("list("));
        if many {
            format!("{pad}chips {{\n{pad}  items = subject.{field}\n{pad}}}\n")
        } else {
            format!("{pad}row {{\n{pad}  value = subject.{field}\n{pad}}}\n")
        }
    };
    let groups: Vec<(&Section, Vec<&String>)> = kind
        .sections
        .iter()
        .map(|s| (s, s.fields.iter().filter(|f| shown(f)).collect::<Vec<_>>()))
        .filter(|(_, fields)| !fields.is_empty())
        .collect();
    let mut out = format!(
        "# A sheet for {}, made from its sections: a page with a group of each, and a\n# card of the first. Written by `charming-rpg sheet --draft`, to make better by hand\nsheet {} {{\n  subject_type = {ty}\n\n  page \"main\" {{\n    label = {}\n",
        kind.label.to_lowercase(),
        hcl_text(name),
        hcl_text(&kind.label),
    );
    for (section, fields) in &groups {
        out.push_str(&format!(
            "\n    group {} {{\n      label = {}\n",
            hcl_text(&block_name(&section.label)),
            hcl_text(&section.label)
        ));
        for f in fields {
            out.push_str(&component(f, 3));
        }
        out.push_str("    }\n");
    }
    out.push_str("  }\n");
    if let Some((_, fields)) = groups
        .iter()
        .find(|(s, _)| s.label != "Basics")
        .or_else(|| groups.first())
    {
        out.push_str("\n  card {\n");
        for f in fields.iter().take(6) {
            out.push_str(&component(f, 2));
        }
        out.push_str("  }\n");
    }
    out.push_str("}\n");
    crate::fmt::format(&out)
}

/// What the workshop's What it gives and Statuses forms offer, from the
/// game as loaded (see What it gives and Statuses in the Editor in PAGE.md).
#[derive(Debug, Clone, Serialize)]
pub struct Offers {
    /// The conditions a game offers: each function with a `label` whose
    /// first parameter is `item`, and whose second, if it has one, is
    /// `bearer` (see Conditions a game offers in docs/dsl/abilities.md).
    pub conditions: Vec<Condition>,
    /// Every status, the game's and the design's, in name order.
    pub statuses: Vec<Named>,
    /// Every definition of an ability, in name order, its `of` the type
    /// which can have it.
    pub abilities: Vec<Named>,
    /// Each entity type's numbers, stored and derived, its ancestors' too,
    /// for a status's bonuses and final values.
    pub types: Vec<TypeNumbers>,
    pub roll_tags: Vec<Named>,
    pub roll_flags: Vec<Named>,
    /// Every grant, by the definition it is of, with where it is written.
    pub grants: BTreeMap<String, Vec<GrantWritten>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Condition {
    pub name: String,
    pub label: String,
    /// Whether it reads `bearer`, its second parameter.
    pub bearer: bool,
    /// The parameters it asks for, after `item` and `bearer`.
    pub params: Vec<Asked>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Asked {
    pub name: String,
    pub label: String,
    /// `number`, `string`, `bool`, or what else its type is, if it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    /// What may be chosen, as written, each a value as text.
    pub options: Vec<String>,
}

/// A block or definition by its name and label, and what it is: for a
/// status, the type it applies to; for an ability, its kind.
#[derive(Debug, Clone, Serialize)]
pub struct Named {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Where it is written, by path and line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TypeNumbers {
    pub name: String,
    /// It and the types it extends, nearest first.
    pub chain: Vec<String>,
    pub numbers: Vec<Named>,
}

/// One grant as written: what it gives, its label, its `when` as written,
/// and where.
#[derive(Debug, Clone, Serialize)]
pub struct GrantWritten {
    pub name: String,
    /// `status` or `ability`.
    pub kind: String,
    pub gives: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    pub hidden: bool,
    pub file: String,
    pub line: usize,
    /// Written apart, with `of`, rather than inside its definition.
    pub apart: bool,
}

/// What the workshop's forms of what a definition gives, and of a status,
/// offer (see What it gives and Statuses in the Editor in PAGE.md).
pub fn offers(game: &GameDefinition) -> Offers {
    let source = |e: &Expr| {
        let span = e.span?;
        let file = game.sources.file(span.file)?;
        file.text
            .get(span.start as usize..span.end as usize)
            .map(str::to_string)
    };
    let text = |e: &Expr| match &e.kind {
        ExprKind::String(s) => Some(s.clone()),
        _ => source(e),
    };
    let at = |span: Option<crate::diag::Span>| {
        span.and_then(|s| game.sources.location(s))
            .map(|l| (l.path.to_string(), l.line))
    };
    let conditions = game
        .functions
        .iter()
        .filter_map(|f| {
            let label = f.label.clone()?;
            let first = f.params.first()?;
            if first.name != "item" {
                return None;
            }
            let bearer = f.params.get(1).is_some_and(|p| p.name == "bearer");
            let skip = if bearer { 2 } else { 1 };
            let params = f.params[skip..]
                .iter()
                .map(|p| Asked {
                    name: p.name.clone(),
                    label: p.label.clone().unwrap_or_else(|| field_words(&p.name)),
                    ty: p.ty.as_ref().map(|t| match t {
                        crate::model::ParamType::Value(t) => type_word(t),
                        crate::model::ParamType::Attribute(t) => type_word(t),
                    }),
                    options: match p.options.as_ref().map(|o| &o.kind) {
                        Some(ExprKind::Array(items)) => items.iter().filter_map(text).collect(),
                        _ => Vec::new(),
                    },
                })
                .collect();
            Some(Condition {
                name: f.name.clone(),
                label,
                bearer,
                params,
            })
        })
        .collect();
    let mut statuses: Vec<Named> = game
        .statuses
        .iter()
        .map(|s| {
            let (file, line) = at(s.span).unzip();
            Named {
                name: s.name.clone(),
                label: text(&s.label).unwrap_or_else(|| s.name.clone()),
                of: Some(s.applies_to.clone()),
                file,
                line,
            }
        })
        .collect();
    statuses.sort_by(|a, b| a.name.cmp(&b.name));
    let mut abilities: Vec<Named> = game
        .definitions
        .iter()
        .filter(|d| game.ability_of(&d.entity_type).is_some())
        .map(|d| Named {
            name: d.name.clone(),
            label: d
                .display_name
                .as_ref()
                .and_then(text)
                .unwrap_or_else(|| d.name.clone()),
            of: game.ability_of(&d.entity_type).map(|a| a.holder.clone()),
            file: None,
            line: None,
        })
        .collect();
    abilities.sort_by(|a, b| a.name.cmp(&b.name));
    let types = game
        .entity_types
        .iter()
        .map(|t| {
            let mut numbers: Vec<Named> = Vec::new();
            for c in game.type_chain(&t.name) {
                let stored = c
                    .attributes
                    .iter()
                    .filter(|a| a.ty == AttrType::Number)
                    .map(|a| (&a.name, a.label.as_ref()));
                let derived = c.derived.iter().map(|d| (&d.name, d.label.as_ref()));
                for (name, label) in stored.chain(derived) {
                    if numbers.iter().any(|n| &n.name == name) {
                        continue;
                    }
                    numbers.push(Named {
                        name: name.clone(),
                        label: label.cloned().unwrap_or_else(|| field_words(name)),
                        of: None,
                        file: None,
                        line: None,
                    });
                }
            }
            TypeNumbers {
                name: t.name.clone(),
                chain: game
                    .type_chain(&t.name)
                    .iter()
                    .map(|c| c.name.clone())
                    .collect(),
                numbers,
            }
        })
        .collect();
    let named = |list: &[crate::model::NameDef]| {
        list.iter()
            .map(|n| Named {
                name: n.name.clone(),
                label: n.label.clone().unwrap_or_else(|| field_words(&n.name)),
                of: None,
                file: None,
                line: None,
            })
            .collect()
    };
    let mut grants: BTreeMap<String, Vec<GrantWritten>> = BTreeMap::new();
    for d in game.definitions.iter().filter(|d| !d.gives.is_empty()) {
        let inside = d.span;
        for g in &d.gives {
            let Some((file, line)) = at(g.span) else {
                continue;
            };
            let apart = match (inside, g.span) {
                (Some(d), Some(g)) => d.file != g.file || g.start < d.start || g.end > d.end,
                _ => true,
            };
            grants
                .entry(d.name.clone())
                .or_default()
                .push(GrantWritten {
                    name: g.name.clone(),
                    kind: match g.gives {
                        crate::model::Given::Status(_) => "status".into(),
                        crate::model::Given::Ability(_) => "ability".into(),
                    },
                    gives: g.gives.name().to_string(),
                    label: g.label.as_ref().and_then(text),
                    when: g.when.as_ref().and_then(source),
                    hidden: g.hidden,
                    file,
                    line,
                    apart,
                });
        }
    }
    Offers {
        conditions,
        statuses,
        abilities,
        types,
        roll_tags: named(&game.roll_tags),
        roll_flags: named(&game.roll_flags),
        grants,
    }
}
