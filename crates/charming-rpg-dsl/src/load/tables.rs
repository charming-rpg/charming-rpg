//! Tables: rows of data, from CSV files or written in HCL, and `for_each`,
//! which makes a copy of a block for each row (see Tables in docs/dsl/tables.md).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use hcl_edit::expr::Expression;
use hcl_edit::structure::{Attribute, Block, BlockLabel, Body, Structure};
use hcl_edit::visit_mut::{VisitMut, visit_block_mut, visit_expr_mut};
use hcl_edit::{Decorated, Ident};

use super::csv;
use super::reader::{Reader, label_text};
use super::{Kind, Loader, collection_of, definition_of, entity_type_named, type_word};
use crate::decimal::Decimal;
use crate::diag::{Diagnostic, Span, closest};
use crate::expr::{Expr, ExprKind, TemplatePart, convert, template_from_text};
use crate::model::{AttrType, ColumnDef, RowDef, TableDef};
use crate::shapes;

/// What `row` stands for in one copy of a block with `for_each`.
pub(super) struct Binding {
    /// The row's values by column name, with `key` first.
    cells: Vec<(String, Expr)>,
    /// The table it is a row of, if it is one.
    table: Option<usize>,
}

/// What `row` is renamed to in a copy, followed by its binding's number, so
/// each copy reads its own row, and a `for_each` inside it its own.
const ROW: &str = "row__";

/// The blocks inside another which can have `for_each`: a step's
/// `option` too, named by the attribute it gives (see `for_each` on options
/// and on effects in MVP36.md).
const FOR_EACH_INSIDE: &[&str] = &["attribute", "derived", "option"];

/// A column as declared.
struct Column {
    name: String,
    ty: AttrType,
    /// The key, as a range of numbers.
    range: bool,
    template: bool,
    separator: String,
    default: Option<Expr>,
    label: Option<String>,
    help: Option<String>,
    section: Option<String>,
    folded: bool,
    /// Its `default` is `key`: an empty cell is the row's own key.
    own_key: bool,
    /// A copy of a row leaves it empty (`not_copied`).
    not_copied: bool,
    span: Option<Span>,
}

/// Whether `text` can be a name in HCL, e.g. a block's or an attribute's.
pub(super) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The text of a key, as a block's name or in messages.
pub(super) fn key_text(e: &Expr) -> String {
    match &e.kind {
        ExprKind::String(s) => s.clone(),
        ExprKind::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// A range written in a cell: `3`, `1-3`, or `6+` for 6 and above. The
/// numbers may be negative, e.g. `-3--1`.
fn parse_range(text: &str) -> Option<(Decimal, Option<Decimal>)> {
    let t = text.trim();
    let digits = t
        .char_indices()
        .skip(1)
        .find(|(_, c)| !(c.is_ascii_digit() || *c == '.'))
        .map_or(t.len(), |(i, _)| i);
    let from = Decimal::parse(&t[..digits]).ok()?;
    match &t[digits..] {
        "" => Some((from, Some(from))),
        "+" => Some((from, None)),
        rest => {
            let to = Decimal::parse(rest.strip_prefix('-')?).ok()?;
            (to >= from).then_some((from, Some(to)))
        }
    }
}

/// A CSV file read: where it is, where it is read from, its first row, which
/// names the columns, and the rows after it.
type CsvFile = (
    u32,
    String,
    Vec<csv::Cell>,
    std::vec::IntoIter<Vec<csv::Cell>>,
);

/// The attributes of the entity type a table names, as written, which its
/// columns with no `column` block take their types from.
struct From {
    name: String,
    attributes: BTreeMap<String, Result<AttrType, String>>,
}

impl From {
    /// A column with no `column` block: an attribute's type, and empty when
    /// a cell is, so the type's default is kept. `name` and `description`
    /// are text, and so is a key which is no attribute.
    fn column(&self, name: &str, key: &str, span: Option<Span>) -> Result<Column, String> {
        let ty = match self.attributes.get(name) {
            Some(Ok(ty)) => ty.clone(),
            Some(Err(what)) => {
                return Err(format!(
                    "column `{name}` would be attribute `{name}` of `{}`, which is {what}, and a table cannot hold one",
                    self.name
                ));
            }
            None if name == "name" || name == "description" || name == key => AttrType::String,
            None => {
                let mut message = format!(
                    "column `{name}` is not declared, and `{}` has no attribute `{name}`",
                    self.name
                );
                if let Some(c) = closest(name, self.attributes.keys().map(String::as_str)) {
                    message.push_str(&format!(" (did you mean `{c}`?)"));
                }
                return Err(message);
            }
        };
        let key_ok = matches!(ty, AttrType::Number | AttrType::String);
        if name == key && !key_ok {
            return Err(format!(
                "the key `{name}` is {}, and a key is a number or text; declare it with a `column` block",
                ty.describe()
            ));
        }
        Ok(Column {
            name: name.to_string(),
            ty,
            range: false,
            template: false,
            separator: ";".into(),
            default: (name != key).then(|| Expr::new(ExprKind::Null, span)),
            label: None,
            help: None,
            section: None,
            folded: false,
            own_key: false,
            not_copied: false,
            span,
        })
    }
}

/// The names of the entity types written in `bodies`.
fn entity_type_names(bodies: &[(u32, Body)]) -> Vec<&str> {
    bodies
        .iter()
        .flat_map(|(_, body)| body.iter().filter_map(Structure::as_block))
        .filter(|b| b.ident.as_str() == "entity_type" && b.labels.len() == 1)
        .map(|b| label_text(&b.labels[0]))
        .collect()
}

/// The attributes of entity type `name` and the types it extends, as
/// written, each with its type or what it is that a column cannot be. Tables
/// are read before entity types, so this reads their blocks itself; the
/// entity types are checked when they are read. None if there is no such
/// type.
fn attributes_of(
    bodies: &[(u32, Body)],
    name: &str,
) -> Option<BTreeMap<String, Result<AttrType, String>>> {
    let block = |name: &str| {
        bodies
            .iter()
            .flat_map(|(file, body)| {
                body.iter()
                    .filter_map(Structure::as_block)
                    .map(move |b| (*file, b))
            })
            .find(|(_, b)| {
                b.ident.as_str() == "entity_type"
                    && b.labels.len() == 1
                    && label_text(&b.labels[0]) == name
            })
    };
    let mut chain = Vec::new();
    let mut next = Some(name.to_string());
    while let Some(n) = next.take() {
        // A loop of `extends` is reported when the types are read.
        if chain.len() > 32
            || chain
                .iter()
                .any(|(_, b): &(u32, &Block)| label_text(&b.labels[0]) == n)
        {
            break;
        }
        let Some(found) = block(&n) else {
            if chain.is_empty() {
                return None;
            }
            break;
        };
        next = found
            .1
            .body
            .get_attribute("extends")
            .and_then(|a| convert(&a.value, found.0).ok())
            .and_then(|e| {
                e.path().and_then(|(r, x)| match x.as_slice() {
                    [] => Some(r.to_string()),
                    [t] if r == "entity_type" => Some((*t).to_string()),
                    _ => None,
                })
            });
        chain.push(found);
    }
    let mut attributes = BTreeMap::new();
    // The type's own come last, so they win over what it extends.
    for (file, t) in chain.iter().rev() {
        for a in t.body.iter().filter_map(Structure::as_block) {
            if a.ident.as_str() != "attribute" || a.labels.len() != 1 {
                continue;
            }
            let ty = a
                .body
                .get_attribute("type")
                .and_then(|x| convert(&x.value, *file).ok());
            let values: Vec<String> = a
                .body
                .get_attribute("values")
                .and_then(|x| convert(&x.value, *file).ok())
                .map(|e| match e.kind {
                    ExprKind::Array(items) => items.iter().map(key_text).collect(),
                    _ => Vec::new(),
                })
                .unwrap_or_default();
            let ty = match ty {
                Some(e) => attribute_type(&e, &values),
                None => Err("not declared with a type".to_string()),
            };
            // An attribute for each of a list, e.g. six ability scores.
            let names: Vec<String> = match a
                .body
                .get_attribute("for_each")
                .and_then(|x| convert(&x.value, *file).ok())
            {
                Some(Expr {
                    kind: ExprKind::Array(items),
                    ..
                }) => items.iter().map(key_text).collect(),
                _ => vec![label_text(&a.labels[0]).to_string()],
            };
            for n in names {
                attributes.insert(n, ty.clone());
            }
        }
    }
    Some(attributes)
}

/// An attribute's type, as written, if a column can hold it.
fn attribute_type(e: &Expr, values: &[String]) -> Result<AttrType, String> {
    if let Some(arg) = definition_of(e) {
        return match entity_type_named(arg) {
            Some(t) => Ok(AttrType::Definition(Some(t.to_string()))),
            None => Err("not a type a column can have".into()),
        };
    }
    if let Some((arg, collection)) = collection_of(e) {
        let inner = match attribute_type(arg, values)? {
            // Text with `values` is one of them, each item of it
            AttrType::String if !values.is_empty() => AttrType::Enum(values.to_vec()),
            inner => inner,
        };
        return Ok(collection(Box::new(inner)));
    }
    match &e.kind {
        ExprKind::Var(name) => match type_word(name) {
            Some(AttrType::Enum(_)) => Ok(AttrType::Enum(values.to_vec())),
            Some(AttrType::Point) => Err("a point".into()),
            Some(AttrType::Region) => Err("a region".into()),
            Some(ty) => Ok(ty),
            None => Err("an entity".into()),
        },
        ExprKind::GetAttr(..) => Err("an entity".into()),
        _ => Err("not a type a column can have".into()),
    }
}

impl Loader {
    /// Reads every `table` block, before anything else, so `for_each` can
    /// use them.
    pub(super) fn read_tables(&mut self, bodies: &[(u32, Body)]) {
        let tables = || {
            bodies.iter().flat_map(|(file, body)| {
                body.iter()
                    .filter_map(Structure::as_block)
                    .filter(|b| b.ident.as_str() == "table" && b.labels.len() == 1)
                    .map(move |b| (*file, b))
            })
        };
        let adds = |b: &Block| b.body.get_attribute("adds_to").is_some();
        for (file, b) in tables().filter(|(_, b)| !adds(b)) {
            let name = label_text(&b.labels[0]);
            if let Some(first) = self.tables.iter().find(|t| t.name == name) {
                let span = self.span(file, &b.labels[0]);
                let first = first.span;
                self.defined_twice("table", name, span, first);
                continue;
            }
            let table = self.read_table(file, b, bodies, None);
            self.tables.push(table);
        }
        // Then rows added to them, in the order of their files (see Rows a
        // scenario adds to a table in MVP44.md)
        for (file, b) in tables().filter(|(_, b)| adds(b)) {
            self.add_rows(file, b, bodies);
        }
    }

    /// A table with `adds_to`: its rows, read as the other's are, with its
    /// columns, key and type, added after the other's, so every block made
    /// from that table, and every lookup of it, has them.
    fn add_rows(&mut self, file: u32, b: &Block, bodies: &[(u32, Body)]) {
        // What it takes, for the tests which hold the table's shape to the
        // loader (see `crate::shapes::asked`): its own rows, and the other
        #[cfg(debug_assertions)]
        crate::shapes::note(("table", None), &["adds_to", "source", "rows"]);
        let name = label_text(&b.labels[0]).to_string();
        let what = format!("table `{name}`");
        let Some(target) = self.expr(file, b.body.get_attribute("adds_to")) else {
            return;
        };
        let target_name = match target.path().as_ref().map(|(r, x)| (*r, x.as_slice())) {
            Some(("table", [t])) => (*t).to_string(),
            Some((t, [])) => t.to_string(),
            _ => {
                self.error(
                    target.span,
                    "`adds_to` names a table, e.g. `table.monsters`",
                );
                return;
            }
        };
        if let Some(first) = self.tables.iter().find(|t| t.name == name) {
            let span = self.span(file, &b.labels[0]);
            let first = first.span;
            self.defined_twice("table", &name, span, first);
            return;
        }
        let Some(t) = self.tables.iter().position(|t| t.name == target_name) else {
            let names: Vec<&str> = self.tables.iter().map(|t| t.name.as_str()).collect();
            let mut d = Diagnostic::new(target.span, format!("unknown table `{target_name}`"));
            if let Some(c) = closest(&target_name, names) {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
            return;
        };
        if self.tables[t].ranged {
            self.error(
                target.span,
                format!("rows cannot be added to table `{target_name}`, as its key is a range: each row's range would have to fit around the others'"),
            );
            return;
        }
        // The other's block says how its rows are read
        let Some((other_file, other)) = bodies.iter().find_map(|(f, body)| {
            body.iter()
                .filter_map(Structure::as_block)
                .find(|x| {
                    x.ident.as_str() == "table"
                        && x.labels.len() == 1
                        && label_text(&x.labels[0]) == target_name
                        && x.body.get_attribute("adds_to").is_none()
                })
                .map(|x| (*f, x))
        }) else {
            return;
        };
        // What is wrong in the other's own block was reported as it was
        // read, so only what is wrong in the added rows is reported here
        let before = self.diags.len();
        let what = format!("{what}, which adds rows to table `{target_name}`");
        self.adding_to = Some(target_name.clone());
        self.adding_columns = self.tables[t]
            .columns
            .iter()
            .map(|c| c.name.clone())
            .collect();
        let mut added = self.read_table(other_file, other, bodies, Some((file, b, &what)));
        self.adding_to = None;
        self.adding_columns.clear();
        if other_file != file {
            let mut k = before;
            while k < self.diags.len() {
                if self.diags[k].span.is_some_and(|s| s.file == other_file) {
                    self.diags.remove(k);
                } else {
                    k += 1;
                }
            }
        }
        // Each row's cells in the other's column order, whatever order the
        // added rows' columns were read in
        let spot = self.span(file, &b.labels[0]);
        let places: Vec<Option<usize>> = self.tables[t]
            .columns
            .iter()
            .map(|c| added.columns.iter().position(|a| a.name == c.name))
            .collect();
        for (c, place) in self.tables[t].columns.clone().iter().zip(&places) {
            if place.is_some() {
                continue;
            }
            // Only rows written in HCL leave a column out unreported
            if added.rows.is_empty() || c.default.is_some() {
                continue;
            }
            self.diags.push(
                Diagnostic::new(
                    spot,
                    format!(
                        "rows added to table `{target_name}` have all its columns: `{}` is missing",
                        c.name
                    ),
                )
                .with_help(format!("give the rows a `{}`", c.name)),
            );
            added.rows.clear();
        }
        for row in &mut added.rows {
            let mut cells = Vec::new();
            for (c, place) in self.tables[t].columns.iter().zip(&places) {
                let cell = match place {
                    Some(i) => row.cells.get(*i).cloned(),
                    None => c.default.clone(),
                };
                cells.push(cell.unwrap_or_else(|| Expr::new(ExprKind::Null, None)));
            }
            row.cells = cells;
        }
        let key = self.tables[t].column(&self.tables[t].key);
        let key_of = |r: &RowDef| key.and_then(|k| r.cells.get(k)).map(key_text);
        let had: Vec<String> = self.tables[t].rows.iter().filter_map(key_of).collect();
        for row in added.rows {
            let Some(k) = key_of(&row) else { continue };
            if had.contains(&k) {
                let span = key.and_then(|i| row.cells.get(i)).and_then(|c| c.span);
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("`{k}` is already a row of table `{target_name}`"),
                    )
                    .with_help("a table which adds rows to another adds them, and does not change or remove the other's: give it a key of its own"),
                );
                continue;
            }
            self.tables[t].rows.push(row);
        }
    }

    /// A table, with the rows which could be read. What could not is
    /// reported, so the table is kept for what refers to it. With `data`,
    /// the rows are another block's, a table which adds rows to this one,
    /// read with this one's columns, key and type.
    fn read_table(
        &mut self,
        file: u32,
        b: &Block,
        bodies: &[(u32, Body)],
        data: Option<(u32, &Block, &str)>,
    ) -> TableDef {
        let name = label_text(&b.labels[0]).to_string();
        let what = match data {
            Some((_, _, what)) => what.to_string(),
            None => format!("table `{name}`"),
        };
        let mut r = Reader::new(file, &b.body, what.clone()).shaped(&shapes::TABLE, None);
        let mut source = r.attribute("source");
        let mut rows = r.attribute("rows");
        let key = r.attribute("key");
        let allow_gaps = r.attribute("allow_gaps");
        let of_type = r.attribute("type");
        let dice = r.attribute("dice");
        let label = r.attribute("label");
        let said = r.attribute("said");
        let rolls = r.attribute("rolls");
        let rolled_by = r.attribute("rolled_by");
        let column_blocks = r.blocks("column");
        // The other's own errors are its own, reported as it was read
        let quiet = data.is_some();
        let mut ignored = Vec::new();
        r.finish(if quiet { &mut ignored } else { &mut self.diags });
        // Its rows, from the block which adds them
        let data_file = match data {
            Some((data_file, block, what)) => {
                self.check_adding_table(data_file, block, what);
                source = block.body.get_attribute("source");
                rows = block.body.get_attribute("rows");
                if source.is_none() && rows.is_none() {
                    self.missing(
                        data_file,
                        block,
                        "source",
                        format!("{what} needs `source`, a CSV file, or `rows` written here"),
                    );
                }
                data_file
            }
            None => file,
        };
        let from = self.table_type(file, of_type, bodies);
        let mut columns = self.read_columns(file, column_blocks);
        let key_span = key.and_then(|a| self.span(file, a));
        if key.is_none() {
            self.missing(
                file,
                b,
                "key",
                format!("{what} needs `key`, the column which names each row"),
            );
        }
        let key = self.string(file, key).unwrap_or_default();
        self.check_key_column(&columns, &key);
        let ranged = columns.iter().any(|c| c.range && c.name == key);
        let allow_gaps_span = allow_gaps.and_then(|a| self.span(file, a));
        let allow_gaps = self.bool(file, allow_gaps);
        if allow_gaps && !ranged {
            self.error(
                allow_gaps_span,
                "`allow_gaps` is for a table whose key is a `range`",
            );
        }

        let from = from.as_ref();
        let read = match (source, rows) {
            (Some(s), None) => self.csv_rows(data_file, s, &mut columns, from, &key, &what),
            (None, Some(r)) => self.inline_rows(data_file, r, &mut columns, from, &key),
            (Some(_), Some(r)) => {
                let span = self.span(file, r);
                self.error(span, "a table has `source` or `rows`, not both");
                Vec::new()
            }
            (None, None) => {
                if !quiet {
                    self.missing(
                        file,
                        b,
                        "source",
                        format!("{what} needs `source`, a CSV file, or `rows` written here"),
                    );
                }
                Vec::new()
            }
        };

        // A column from the type is known once the rows are read. If they
        // could not be, that is reported already.
        if !key.is_empty()
            && !columns.iter().any(|c| c.name == key)
            && (from.is_none() || !read.is_empty())
        {
            let mut d = Diagnostic::new(key_span, format!("{what} has no column `{key}`"));
            if let Some(c) = closest(&key, columns.iter().map(|c| c.name.as_str())) {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
        }
        let key_index = columns.iter().position(|c| c.name == key);
        let (rows, spans) = self.keyed_rows(read, key_index, ranged, &what);
        // A random table's gaps are those totals its dice can make, which
        // `charming-rpg check` holds it to (see Random tables in docs/dsl/tables.md)
        if ranged {
            self.check_ranges(&rows, &spans, allow_gaps || dice.is_some());
        }
        let dice_span = dice.and_then(|a| self.span(file, a));
        let dice = self.string(file, dice);
        if let Some(text) = &dice {
            if let Err(message) = crate::dice::Dice::parse(text) {
                self.error(dice_span, message);
            }
            if !ranged && !key.is_empty() {
                self.diags.push(
                    Diagnostic::new(
                        dice_span,
                        format!("{what} has `dice`, so its key, `{key}`, is a `range` of the totals each row takes"),
                    )
                    .with_help(format!("declare it with `column \"{key}\" {{ type = range }}`, and write each row's totals, e.g. `1-4`, `5` or `96+`")),
                );
            }
            if allow_gaps {
                self.error(
                    allow_gaps_span,
                    "a random table has no gaps: every total its dice can make finds a row",
                );
            }
        }
        let label = self.string(file, label);
        let said = self.expr(file, said);
        let rolls_span = rolls.and_then(|a| self.span(file, a));
        let rolls = self.string(file, rolls);
        if let Some(column) = &rolls {
            if dice.is_none() {
                self.error(
                    rolls_span,
                    "`rolls` is for a random table, which has `dice`",
                );
            } else {
                match columns.iter().find(|c| &c.name == column) {
                    None => {
                        let mut d = Diagnostic::new(
                            rolls_span,
                            format!("{what} has no column `{column}` for `rolls`"),
                        );
                        if let Some(c) = closest(column, columns.iter().map(|c| c.name.as_str())) {
                            d = d.with_help(format!("did you mean `{c}`?"));
                        }
                        self.diags.push(d);
                    }
                    Some(c) if c.ty != AttrType::String || c.range || c.template => {
                        self.diags.push(
                            Diagnostic::new(
                                rolls_span,
                                format!("`rolls` names a column of text, and `{column}` is not one"),
                            )
                            .with_help("declare it with `column \"THEN\" { type = string, default = \"\" }`: each cell is the name of a random table, or empty for none"),
                        );
                    }
                    Some(_) => {}
                }
            }
        }

        let rolled_by_span = rolled_by.and_then(|a| self.span(file, a));
        let rolled_by = self.string(file, rolled_by);
        if rolled_by.is_some() && (dice.is_none() || label.is_none()) {
            self.error(
                rolled_by_span,
                format!("`rolled_by` is for a random table the GM rolls, which has `dice` and a `label`, and {what} has not both"),
            );
        }

        TableDef {
            span: self.span(file, &b.labels[0]),
            of_type: from.map(|f| f.name.clone()),
            name,
            key,
            ranged,
            columns: columns
                .into_iter()
                .map(|c| ColumnDef {
                    name: c.name,
                    ty: c.ty,
                    template: c.template,
                    default: c.default,
                    label: c.label,
                    help: c.help,
                    section: c.section,
                    folded: c.folded,
                    own_key: c.own_key,
                    not_copied: c.not_copied,
                })
                .collect(),
            rows,
            dice,
            dice_span,
            label,
            said,
            rolls,
            rolls_span,
            rolled_by,
            rolled_by_span,
        }
    }

    /// A table which adds rows to another says only where its rows are: the
    /// rest is the other's.
    fn check_adding_table(&mut self, data_file: u32, block: &Block, what: &str) {
        for structure in block.body.iter() {
            let (word, span) = match structure {
                Structure::Attribute(a) => (a.key.as_str(), self.span(data_file, &a.key)),
                Structure::Block(x) => (x.ident.as_str(), self.span(data_file, &x.ident)),
            };
            if !matches!(word, "adds_to" | "source" | "rows") {
                self.diags.push(
                    Diagnostic::new(span, format!("{what}, takes no `{word}`"))
                        .with_help("a table which adds rows to another has its columns, key and type, so it says only `adds_to`, and `source` or `rows`"),
                );
            }
        }
    }

    /// The attributes columns with no `column` block take their types from.
    fn table_type(
        &mut self,
        file: u32,
        of_type: Option<&Attribute>,
        bodies: &[(u32, Body)],
    ) -> Option<From> {
        let e = self.expr(file, of_type)?;
        match e.path().as_ref().map(|(r, x)| (*r, x.as_slice())) {
            Some((name, [])) | Some(("entity_type", &[name])) => {
                let found = attributes_of(bodies, name);
                if found.is_none() {
                    let mut d = Diagnostic::new(e.span, format!("unknown entity type `{name}`"));
                    if let Some(c) = closest(name, entity_type_names(bodies)) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                }
                found.map(|attributes| From {
                    name: name.to_string(),
                    attributes,
                })
            }
            _ => {
                self.error(
                    e.span,
                    "a table's `type` is the entity type its columns are attributes of, e.g. `weapon`",
                );
                None
            }
        }
    }

    /// A table's `column` blocks, each read, and none declared twice.
    fn read_columns(&mut self, file: u32, column_blocks: Vec<&Block>) -> Vec<Column> {
        let mut columns: Vec<Column> = Vec::new();
        for c in column_blocks {
            if let Some(column) = self.read_column(file, c) {
                if let Some(first) = columns.iter().find(|x| x.name == column.name) {
                    let first = first.span;
                    self.defined_twice("column", &column.name, column.span, first);
                    continue;
                }
                columns.push(column);
            }
        }
        columns
    }

    /// The key column names each row, so what it holds is held to that, and
    /// no other column is a `range` or called `key`.
    fn check_key_column(&mut self, columns: &[Column], key: &str) {
        for c in columns {
            if c.name == key {
                if !(c.range || matches!(c.ty, AttrType::Number | AttrType::String)) || c.template {
                    self.error(
                        c.span,
                        "a key column is a `number`, a `string` or a `range`, as it names each row",
                    );
                }
            } else if c.range {
                self.error(c.span, "only the key column can be a `range`");
            } else if c.name == "key" {
                self.error(
                    c.span,
                    "a column cannot be called `key` unless it is the key, as `row.key` is the row's key",
                );
            }
        }
    }

    /// The rows read, each with its key, which no other row has, and its
    /// range if the key is one. A row which has neither is reported and left
    /// out.
    fn keyed_rows(
        &mut self,
        read: Vec<(Vec<Expr>, Option<Span>)>,
        key_index: Option<usize>,
        ranged: bool,
        what: &str,
    ) -> (Vec<RowDef>, Vec<Option<Span>>) {
        let mut rows: Vec<RowDef> = Vec::new();
        let mut spans: Vec<Option<Span>> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for (cells, span) in read {
            let Some(k) = key_index.and_then(|i| cells.get(i)) else {
                continue;
            };
            let text = key_text(k);
            if !seen.insert(text.clone()) {
                self.error(
                    span,
                    format!("the key `{text}` is in {what} more than once"),
                );
                continue;
            }
            let range = if ranged {
                let range = parse_range(&text);
                if range.is_none() {
                    self.diags.push(
                        Diagnostic::new(span, format!("`{text}` is not a range")).with_help(
                            "write a range as `1-3`, `6+` for 6 and above, or one number, e.g. `4`",
                        ),
                    );
                    continue;
                }
                range
            } else {
                None
            };
            rows.push(RowDef { cells, range });
            spans.push(span);
        }
        (rows, spans)
    }

    /// Ranges must not overlap, and must leave no whole number out unless
    /// gaps are allowed.
    fn check_ranges(&mut self, rows: &[RowDef], spans: &[Option<Span>], allow_gaps: bool) {
        let mut ranges: Vec<(Decimal, Option<Decimal>, Option<Span>)> = rows
            .iter()
            .zip(spans)
            .filter_map(|(r, s)| r.range.map(|(from, to)| (from, to, *s)))
            .collect();
        ranges.sort_by_key(|(from, _, _)| *from);
        let one = Decimal::from_int(1).unwrap_or_default();
        let shown = |from: Decimal, to: Option<Decimal>| match to {
            None => format!("{from}+"),
            Some(to) if to == from => from.to_string(),
            Some(to) => format!("{from}-{to}"),
        };
        // Each row is held against the one before it reaching furthest, so
        // a wide range is checked against every row it takes in.
        let mut reach: Option<(Decimal, Option<Decimal>)> = None;
        for (from_b, to_b, span) in ranges {
            if let Some((from_a, to_a)) = reach {
                match to_a {
                    Some(to) if from_b > to => {
                        if !allow_gaps && to.checked_add(one).is_some_and(|next| from_b > next) {
                            self.diags.push(
                                Diagnostic::new(
                                    span,
                                    format!("no row covers the numbers between {to} and {from_b}"),
                                )
                                .with_help("add a row for them, or set `allow_gaps = true` to look them up with `try(...)`"),
                            );
                        }
                    }
                    _ => self.error(
                        span,
                        format!(
                            "this range overlaps `{}`, so a number could find two rows",
                            shown(from_a, to_a)
                        ),
                    ),
                }
            }
            let further = match (reach, to_b) {
                (None, _) | (Some((_, Some(_))), None) => true,
                (Some((_, None)), _) => false,
                (Some((_, Some(a))), Some(b)) => b > a,
            };
            if further {
                reach = Some((from_b, to_b));
            }
        }
    }

    fn read_column(&mut self, file: u32, b: &Block) -> Option<Column> {
        if b.labels.len() != 1 {
            let span = self.span(file, b);
            self.error(
                span,
                "a `column` needs one name, e.g. `column \"BONK\" { ... }`",
            );
            return None;
        }
        let name = label_text(&b.labels[0]).to_string();
        let span = self.span(file, &b.labels[0]);
        if !is_name(&name) {
            self.diags.push(
                Diagnostic::new(span, format!("`{name}` cannot be a column's name"))
                    .with_help("a column's name is a name, e.g. `BONK` or `damage_dice`, so a row's value is `row.<name>`; rename it in the file too"),
            );
        }
        let what = format!("column `{name}`");
        let mut r = Reader::new(file, &b.body, what.clone()).shaped(&shapes::COLUMN, Some("table"));
        let ty = r.attribute("type");
        let values = r.attribute("values");
        let default = r.attribute("default");
        let separator = r.attribute("separator");
        let template = r.attribute("template");
        let label = r.attribute("label");
        let help = r.attribute("help");
        let section = r.attribute("section");
        let folded = r.attribute("folded");
        let not_copied = r.attribute("not_copied");
        r.finish(&mut self.diags);
        if ty.is_none() {
            self.missing(file, b, "type", format!("{what} needs `type`"));
        }
        let label = self.string(file, label);
        let help = self.string(file, help);
        let section = self.string(file, section);
        let folded = self.bool(file, folded);
        let not_copied = self.bool(file, not_copied);
        let ty = self.expr(file, ty)?;
        let (mut ty, range) = self.column_type(&ty, true)?;
        if let Some(slot) = super::values_slot(&mut ty) {
            let is_enum = matches!(slot, AttrType::Enum(_));
            match (values, is_enum) {
                (Some(v), _) => {
                    if let Some(list) = self.fixed_values(file, Some(v), &what) {
                        *slot = AttrType::Enum(list);
                    }
                }
                (None, true) => self.missing(
                    file,
                    b,
                    "values",
                    format!("{what} is an `enum`, so it needs `values`"),
                ),
                (None, false) => {}
            }
        } else if let Some(v) = values {
            let span = self.span(file, v);
            self.error(
                span,
                "`values` is only for a column whose type is `enum`, `set(string)` or `list(string)`",
            );
        }
        let template_span = template.and_then(|a| self.span(file, a));
        let template = self.bool(file, template);
        if template && (ty != AttrType::String || range) {
            self.error(template_span, "`template` is only for a column of `string`");
        }
        let separator_span = separator.and_then(|a| self.span(file, a));
        let separator = match self.string(file, separator) {
            Some(s) if !matches!(ty, AttrType::List(_) | AttrType::Set(_)) => {
                self.error(
                    separator_span,
                    "`separator` is only for a column of `list(...)` or `set(...)`",
                );
                s
            }
            Some(s) if s.is_empty() => {
                self.error(separator_span, "a `separator` cannot be empty");
                ";".into()
            }
            Some(s) => s,
            None => ";".into(),
        };
        let mut column = Column {
            name,
            ty,
            range,
            template,
            separator,
            default: None,
            label,
            help,
            section,
            folded,
            own_key: false,
            not_copied,
            span,
        };
        if let Some(d) = self.expr(file, default) {
            if matches!(&d.kind, ExprKind::Var(n) if n == "key") {
                // `default = key`: the row's own key, for a column which
                // names the row it is in, so a new row needs none typed
                if range || !matches!(column.ty, AttrType::Definition(_) | AttrType::String) {
                    self.error(
                        d.span,
                        "`default = key` is for a column of `definition` or `string`, which is not the key itself",
                    );
                } else {
                    column.own_key = true;
                }
            } else if range {
                self.error(d.span, "a key has no `default`, as every row needs its own");
            } else {
                column.default = self.cell_from_expr(&column, &column.ty, &d);
            }
        }
        Some(column)
    }

    /// A column's type, and whether it is a range. Definitions of a type
    /// are checked once types are known.
    fn column_type(&mut self, e: &Expr, outer: bool) -> Option<(AttrType, bool)> {
        if let Some(arg) = definition_of(e) {
            let Some(name) = entity_type_named(arg) else {
                return self.not_a_column_type(e);
            };
            self.column_entity_types.push((name.to_string(), arg.span));
            return Some((AttrType::Definition(Some(name.to_string())), false));
        }
        if outer && let Some((arg, collection)) = collection_of(e) {
            let (inner, _) = self.column_type(arg, false)?;
            return Some((collection(Box::new(inner)), false));
        }
        match &e.kind {
            ExprKind::Var(name) if outer && name == "range" => Some((AttrType::String, true)),
            // A column has no point, and holds no entity
            ExprKind::Var(name) => match type_word(name) {
                Some(ty) if ty != AttrType::Point => Some((ty, false)),
                _ => self.not_a_column_type(e),
            },
            _ => self.not_a_column_type(e),
        }
    }

    fn not_a_column_type<T>(&mut self, e: &Expr) -> Option<T> {
        self.error(
            e.span,
            "expected a column's type: number, string, bool, enum, definition, definition(<entity type>), set(...), list(...), or range for a key",
        );
        None
    }

    /// The records of the CSV file a table's `source` names, where it is read
    /// from, and its first row, which names the columns. What is wrong with
    /// the file is reported.
    fn read_csv(&mut self, file: u32, attr: &Attribute) -> Option<CsvFile> {
        let span = self.span(file, attr);
        let path = self.string(file, Some(attr))?;
        let inside = !path.is_empty()
            && !path.contains("://")
            && !path.contains('\\')
            && Path::new(&path)
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
        if !inside {
            self.diags.push(
                Diagnostic::new(span, format!("`{path}` is not a file in this folder"))
                    .with_help("a table's `source` is a CSV file in the folder of the game system or scenario, or one inside it, e.g. \"items.csv\""),
            );
            return None;
        }
        if !crate::has_extension(&path, "csv") {
            self.error(span, "a table's `source` is a CSV file, ending in `.csv`");
            return None;
        }
        let here = self.sources.file(file).map_or("", |f| f.path.as_str());
        let full = Path::new(here)
            .parent()
            .map_or_else(|| Path::new(&path).to_path_buf(), |d| d.join(&path))
            .display()
            .to_string();
        let id = match self.sources.files.iter().position(|f| f.path == full) {
            Some(i) => u32::try_from(i).unwrap_or(u32::MAX),
            None if self.from_disk => match std::fs::read_to_string(&full) {
                Ok(text) => self.sources.add(full.clone(), text),
                Err(e) => {
                    self.error(span, format!("cannot read {full}: {e}"));
                    return None;
                }
            },
            None => {
                self.error(span, format!("cannot find {full}"));
                return None;
            }
        };
        let text = self
            .sources
            .file(id)
            .map(|f| f.text.clone())
            .unwrap_or_default();
        let at = |range: std::ops::Range<usize>| Some(Span::new(id, range));
        let records = match csv::parse(&text) {
            Ok(r) => r,
            Err((offset, message)) => {
                self.error(at(offset..offset + 1), message);
                return None;
            }
        };
        let mut records = records.into_iter();
        let Some(header) = records.next() else {
            self.error(
                span,
                format!("{full} is empty; its first row names its columns"),
            );
            return None;
        };
        Some((id, full, header, records))
    }

    /// Where each column is in the file, from its first row, adding the
    /// columns the table's type gives. `None` when a column is wrong, as what
    /// is reported there leaves no row to read.
    #[allow(clippy::too_many_arguments)]
    fn csv_places(
        &mut self,
        id: u32,
        full: &str,
        header: &[csv::Cell],
        columns: &mut Vec<Column>,
        from: Option<&From>,
        key: &str,
        what: &str,
    ) -> Option<Vec<Option<usize>>> {
        let at = |range: std::ops::Range<usize>| Some(Span::new(id, range));
        // Where each declared column is in the file.
        let mut places: Vec<Option<usize>> = vec![None; columns.len()];
        let mut whole = true;
        let adding = self.adding_to.clone();
        for (i, cell) in header.iter().enumerate() {
            let name = cell.text.trim();
            // Rows added to a table have its columns, and only those
            if let Some(other) = &adding
                && !self.adding_columns.iter().any(|c| c == name)
            {
                let mut d = Diagnostic::new(
                    at(cell.at.clone()),
                    format!("column `{name}` is not a column of table `{other}`"),
                );
                if let Some(c) = closest(name, self.adding_columns.iter().map(String::as_str)) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                } else {
                    d = d.with_help(format!("rows added to table `{other}` have its columns, and only those; add the column to `{other}`, or leave it out here"));
                }
                self.diags.push(d);
                whole = false;
                continue;
            }
            if !columns.iter().any(|c| c.name == name)
                && let Some(from) = from
            {
                match from.column(name, key, at(cell.at.clone())) {
                    Ok(c) => {
                        columns.push(c);
                        places.push(None);
                    }
                    Err(message) => {
                        self.error(at(cell.at.clone()), message);
                        whole = false;
                        continue;
                    }
                }
            }
            match columns.iter().position(|c| c.name == name) {
                Some(c) if places[c].is_some() => {
                    self.error(
                        at(cell.at.clone()),
                        format!("column `{name}` is in the file more than once"),
                    );
                    whole = false;
                }
                Some(c) => places[c] = Some(i),
                None => {
                    let mut d = Diagnostic::new(
                        at(cell.at.clone()),
                        format!("column `{name}` is not declared in {what}"),
                    );
                    d = match (closest(name, columns.iter().map(|c| c.name.as_str())), &self.adding_to) {
                        (Some(c), _) => d.with_help(format!("did you mean `{c}`?")),
                        (None, Some(other)) => d.with_help(format!("rows added to table `{other}` have its columns, and only those; add the column to `{other}`, or leave it out here")),
                        (None, None) => d.with_help("declare it with a `column` block, so its values are checked, or give the table the `type` whose attribute it is; a column only for notes can be a `string` nothing uses"),
                    };
                    self.diags.push(d);
                    whole = false;
                }
            }
        }
        if let Some(other) = &adding {
            let missing: Vec<String> = self
                .adding_columns
                .iter()
                .filter(|n| !header.iter().any(|h| h.text.trim() == n.as_str()))
                .map(|n| format!("`{n}`"))
                .collect();
            if !missing.is_empty() {
                let span = match (header.first(), header.last()) {
                    (Some(a), Some(z)) => at(a.at.start..z.at.end),
                    _ => None,
                };
                self.error(
                    span,
                    format!(
                        "rows added to table `{other}` have all its columns: {} {} missing",
                        missing.join(", "),
                        if missing.len() == 1 { "is" } else { "are" }
                    ),
                );
                whole = false;
            }
        }
        for (c, place) in columns.iter().zip(&places) {
            if place.is_none() && adding.is_none() {
                self.error(
                    c.span,
                    format!(
                        "column `{}` is declared, but {full} has no such column",
                        c.name
                    ),
                );
                whole = false;
            }
        }
        whole.then_some(places)
    }

    /// The rows of a table's CSV file, each with the span of its key.
    fn csv_rows(
        &mut self,
        file: u32,
        attr: &Attribute,
        columns: &mut Vec<Column>,
        from: Option<&From>,
        key: &str,
        what: &str,
    ) -> Vec<(Vec<Expr>, Option<Span>)> {
        let Some((id, full, header, records)) = self.read_csv(file, attr) else {
            return Vec::new();
        };
        let at = |range: std::ops::Range<usize>| Some(Span::new(id, range));
        let Some(places) = self.csv_places(id, &full, &header, columns, from, key, what) else {
            return Vec::new();
        };
        let header_spans: Vec<Option<Span>> = places
            .iter()
            .map(|p| p.and_then(|i| header.get(i)).and_then(|c| at(c.at.clone())))
            .collect();
        let mut rows = Vec::new();
        for record in records {
            let start = record.first().map_or(0, |c| c.at.start);
            if record.len() != header.len() {
                self.error(
                    at(start..start + 1),
                    format!(
                        "this row has {} cells, and the first row names {} columns",
                        record.len(),
                        header.len()
                    ),
                );
                continue;
            }
            let mut cells = Vec::new();
            let mut key_span = at(start..start + 1);
            // Cells of a column whose default is the row's key, left empty
            let mut own = Vec::new();
            let mut key_text_here = String::new();
            for (c, (place, header_span)) in columns.iter().zip(places.iter().zip(&header_spans)) {
                let Some(cell) = place.and_then(|i| record.get(i)) else {
                    continue;
                };
                let cell_span = at(cell.at.clone());
                if c.name == key {
                    key_text_here = cell.text.clone();
                }
                if c.own_key && cell.text.trim().is_empty() {
                    own.push(cells.len());
                    cells.push(Expr::new(ExprKind::Null, cell_span));
                    continue;
                }
                if c.name == key {
                    key_span = cell_span;
                }
                // A key is the cell's own, as each names its row.
                let header_span = if c.name == key {
                    cell_span
                } else {
                    *header_span
                };
                // A cell which cannot be read is reported, and left empty,
                // so what refers to its row is not reported as well.
                let value = self.cell_from_text(c, &cell.text, cell_span, header_span);
                if value.is_none() && c.name == key {
                    cells.clear();
                    break;
                }
                cells.push(value.unwrap_or_else(|| Expr::new(ExprKind::Null, cell_span)));
            }
            if cells.len() == columns.len() {
                for i in own {
                    let c = &columns[i];
                    let span = cells[i].span;
                    if let Some(v) = self.cell_from_text(c, &key_text_here, span, span) {
                        cells[i] = v;
                    }
                }
                rows.push((cells, key_span));
            }
        }
        rows
    }

    /// The rows of a table written in HCL, `rows = [{ ... }, ...]`, each
    /// with the span of its key.
    fn inline_rows(
        &mut self,
        file: u32,
        attr: &Attribute,
        columns: &mut Vec<Column>,
        from: Option<&From>,
        key: &str,
    ) -> Vec<(Vec<Expr>, Option<Span>)> {
        let Some(e) = self.expr(file, Some(attr)) else {
            return Vec::new();
        };
        // Columns from the type, for every name a row uses, first.
        if let (Some(from), ExprKind::Array(items)) = (from, &e.kind) {
            for item in items {
                let ExprKind::Object(fields) = &item.kind else {
                    continue;
                };
                for (name, value) in fields {
                    if columns.iter().any(|c| &c.name == name) {
                        continue;
                    }
                    match from.column(name, key, value.span) {
                        Ok(c) => columns.push(c),
                        Err(message) => self.error(value.span, message),
                    }
                }
            }
        }
        let ExprKind::Array(items) = e.kind else {
            self.error(
                e.span,
                "`rows` is a list of rows, each in `{ ... }`, e.g. `rows = [{ id = \"stone\", BONK = 1 }]`",
            );
            return Vec::new();
        };
        let mut rows = Vec::new();
        for item in items {
            let ExprKind::Object(fields) = &item.kind else {
                self.error(
                    item.span,
                    "a row is written in `{ ... }`, e.g. `{ id = \"stone\", BONK = 1 }`",
                );
                continue;
            };
            let mut whole = true;
            for (name, value) in fields {
                if !columns.iter().any(|c| &c.name == name) {
                    whole = false;
                    // What is wrong with a column from the type is reported
                    // already.
                    if from.is_some() {
                        continue;
                    }
                    let mut d = Diagnostic::new(
                        value.span.or(item.span),
                        format!("there is no column `{name}`"),
                    );
                    if let Some(c) = closest(name, columns.iter().map(|c| c.name.as_str())) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                }
            }
            let mut cells = Vec::new();
            let mut key_span = item.span;
            for c in columns.iter() {
                let cell = match fields.iter().find(|(n, _)| n == &c.name) {
                    Some((_, value)) => {
                        if c.name == key {
                            key_span = value.span;
                        }
                        self.cell_from_expr(c, &c.ty, value)
                    }
                    None => self.empty_cell(c, item.span, false),
                };
                if cell.is_none() && c.name == key {
                    whole = false;
                }
                cells.push(cell.unwrap_or_else(|| Expr::new(ExprKind::Null, item.span)));
            }
            if whole {
                rows.push((cells, key_span));
            }
        }
        rows
    }

    /// The value of a cell with nothing in it: the column's default, or an
    /// empty list.
    fn empty_cell(&mut self, c: &Column, span: Option<Span>, in_file: bool) -> Option<Expr> {
        if let Some(d) = &c.default {
            return Some(d.clone());
        }
        if matches!(c.ty, AttrType::List(_) | AttrType::Set(_)) {
            return Some(Expr::new(ExprKind::Array(Vec::new()), span));
        }
        self.diags.push(
            Diagnostic::new(
                span,
                if in_file {
                    format!(
                        "this cell is empty, and column `{}` has no `default`",
                        c.name
                    )
                } else {
                    format!(
                        "this row has no `{}`, and the column has no `default`",
                        c.name
                    )
                },
            )
            .with_help("fill it in, or give the column a `default`"),
        );
        None
    }

    /// A cell of a CSV file as a value. A value is given the span of its
    /// column's name in the first row, so a mistake in how the column is
    /// used is reported once, not for every row; a template or a definition
    /// is the cell's own, as each can be wrong in its own way.
    fn cell_from_text(
        &mut self,
        c: &Column,
        text: &str,
        cell: Option<Span>,
        header: Option<Span>,
    ) -> Option<Expr> {
        if text.trim().is_empty() {
            return self.empty_cell(c, cell, true);
        }
        self.value_from_text(c, &c.ty, text, cell, header)
    }

    fn value_from_text(
        &mut self,
        c: &Column,
        ty: &AttrType,
        text: &str,
        cell: Option<Span>,
        header: Option<Span>,
    ) -> Option<Expr> {
        let t = text.trim();
        let kind = match ty {
            AttrType::Number => match Decimal::parse(t) {
                Ok(n) => ExprKind::Number(n),
                Err(message) => {
                    self.error(cell, format!("{message} (column `{}`)", c.name));
                    return None;
                }
            },
            AttrType::Bool => match t {
                "true" => ExprKind::Bool(true),
                "false" => ExprKind::Bool(false),
                _ => {
                    self.error(
                        cell,
                        format!("`{t}` is not `true` or `false` (column `{}`)", c.name),
                    );
                    return None;
                }
            },
            AttrType::String if c.range => {
                return Some(Expr::new(ExprKind::String(t.into()), cell));
            }
            AttrType::String if c.template => {
                return match template_from_text(text, cell) {
                    Ok(e) => Some(e),
                    Err(message) => {
                        self.error(
                            cell,
                            format!("this text cannot be read as a template: {message}"),
                        );
                        None
                    }
                };
            }
            AttrType::String => ExprKind::String(text.to_string()),
            AttrType::Enum(values) => {
                if !values.iter().any(|v| v == t) {
                    let mut d = Diagnostic::new(
                        cell,
                        // A long list is no help in the message: the column's own is
                        if values.len() > crate::model::SAID_VALUES {
                            format!("`{t}` is not one of the values of column `{}`", c.name)
                        } else {
                            format!(
                                "`{t}` is not one of {} (column `{}`)",
                                values.join(", "),
                                c.name
                            )
                        },
                    );
                    if let Some(v) = closest(t, values.iter().map(String::as_str)) {
                        d = d.with_help(format!("did you mean `{v}`?"));
                    }
                    self.diags.push(d);
                    return None;
                }
                ExprKind::String(t.to_string())
            }
            AttrType::Definition(_) => {
                if !is_name(t) {
                    self.error(
                        cell,
                        format!(
                            "`{t}` is not the name of a definition (column `{}`)",
                            c.name
                        ),
                    );
                    return None;
                }
                return Some(Expr::qualified("definition", t, cell));
            }
            AttrType::List(inner) | AttrType::Set(inner) => {
                let mut items = Vec::new();
                for item in t.split(c.separator.as_str()) {
                    if item.trim().is_empty() {
                        self.diags.push(
                            Diagnostic::new(cell, format!("this cell has an empty item (column `{}`)", c.name))
                                .with_help(format!("items are separated by `{}`, with nothing between two of them, or at either end", c.separator)),
                        );
                        return None;
                    }
                    // Space around a separator is not part of an item, as "a; b" says it
                    items.push(self.value_from_text(c, inner, item.trim(), cell, header)?);
                }
                let own = matches!(inner.as_ref(), AttrType::Definition(_));
                return Some(Expr::new(
                    ExprKind::Array(items),
                    if own { cell } else { header },
                ));
            }
            // A region by its name, held to the maps as any reference is
            // (see Regions as references in MVP36.md)
            AttrType::Region => {
                if !is_name(t) {
                    self.error(
                        cell,
                        format!("`{t}` is not the name of a region (column `{}`)", c.name),
                    );
                    return None;
                }
                return Some(Expr::qualified("region", t, cell));
            }
            // A status by its name, checked as any reference is
            AttrType::Status => {
                if !is_name(t) {
                    self.error(
                        cell,
                        format!("`{t}` is not the name of a status (column `{}`)", c.name),
                    );
                    return None;
                }
                return Some(Expr::qualified("status", t, cell));
            }
            // A prepared encounter by its name, checked as any reference is
            AttrType::Encounter => {
                if !is_name(t) {
                    self.error(
                        cell,
                        format!(
                            "`{t}` is not the name of an encounter (column `{}`)",
                            c.name
                        ),
                    );
                    return None;
                }
                return Some(Expr::qualified("encounter", t, cell));
            }
            AttrType::Point | AttrType::Entity(_) => return None,
        };
        Some(Expr::new(kind, header))
    }

    /// A value a patch sets in a row's cell, held to its column as a cell
    /// written in HCL is (see Content Layers in docs/dsl/content-layers.md).
    pub(super) fn patched_cell(&mut self, c: &crate::model::ColumnDef, e: &Expr) -> Option<Expr> {
        let column = Column {
            name: c.name.clone(),
            ty: c.ty.clone(),
            range: false,
            template: c.template,
            separator: ";".into(),
            default: c.default.clone(),
            label: c.label.clone(),
            help: c.help.clone(),
            section: c.section.clone(),
            folded: c.folded,
            own_key: c.own_key,
            not_copied: c.not_copied,
            span: None,
        };
        self.cell_from_expr(&column, &column.ty, e)
    }

    /// The name of something a cell holds, alone or after its `kind`, e.g.
    /// `poisoned` or `status.poisoned`.
    fn name_in_cell(&mut self, c: &Column, e: &Expr, kind: &str, wanted: &str) -> Option<Expr> {
        match e.path().as_ref().map(|(r, x)| (*r, x.as_slice())) {
            Some((name, [])) => Some(Expr::qualified(kind, name, e.span)),
            Some((root, &[name])) if root == kind => Some(Expr::qualified(kind, name, e.span)),
            _ => {
                self.error(e.span, format!("expected {wanted} (column `{}`)", c.name));
                None
            }
        }
    }

    /// A value written in HCL, in a row or as a default.
    fn cell_from_expr(&mut self, c: &Column, ty: &AttrType, e: &Expr) -> Option<Expr> {
        let fits = match (ty, &e.kind) {
            (_, ExprKind::Null) => true,
            (AttrType::Number, _) => e.number().is_some(),
            (AttrType::Bool, ExprKind::Bool(_)) => true,
            (AttrType::String, ExprKind::String(_)) => true,
            (AttrType::String, ExprKind::Template(_)) => c.template,
            (AttrType::Enum(values), ExprKind::String(s)) => values.contains(s),
            (AttrType::Definition(_), _) => {
                return self.name_in_cell(c, e, "definition", "the name of a definition");
            }
            (AttrType::Region, _) => {
                return self.name_in_cell(c, e, "region", "a region, e.g. `region.roof_1`");
            }
            (AttrType::Encounter, _) => {
                let wanted = "an encounter, e.g. `encounter.goblin_band`";
                return self.name_in_cell(c, e, "encounter", wanted);
            }
            (AttrType::Status, _) => {
                return self.name_in_cell(c, e, "status", "a status, e.g. `status.poisoned`");
            }
            (AttrType::List(inner) | AttrType::Set(inner), ExprKind::Array(items)) => {
                let items = items
                    .iter()
                    .map(|i| self.cell_from_expr(c, inner, i))
                    .collect::<Vec<_>>();
                return items
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                    .map(|items| Expr::new(ExprKind::Array(items), e.span));
            }
            _ => false,
        };
        if !fits {
            let ty = if c.range {
                "a range in quotes, e.g. \"1-3\"".to_string()
            } else {
                ty.describe()
            };
            self.error(e.span, format!("expected {ty} (column `{}`)", c.name));
            return None;
        }
        let mut value = e.clone();
        if let Some(n) = e.number() {
            value.kind = ExprKind::Number(n);
        }
        Some(value)
    }

    /// Checks the entity types named by `definition(...)` columns, once types
    /// are known.
    pub(super) fn check_column_types(&mut self) {
        for (name, span) in std::mem::take(&mut self.column_entity_types) {
            self.resolve_name(&name, span, &[Kind::EntityType]);
        }
    }

    // ----- for_each

    /// Replaces each block with `for_each` by a copy for each row.
    pub(super) fn expand_for_each(&mut self, bodies: &mut [(u32, Body)]) {
        for (file, body) in bodies.iter_mut() {
            self.expand(*file, body, true);
        }
    }

    /// `for_each` is on blocks whose name names them: those at the top
    /// level, and attributes inside an entity type. Elsewhere a block's
    /// label may say what it is, e.g. `effect "change"`.
    fn expand(&mut self, file: u32, body: &mut Body, top: bool) {
        let mut i = 0;
        while i < body.len() {
            let Some(b) = body.get_mut(i).and_then(Structure::as_block_mut) else {
                i += 1;
                continue;
            };
            // A sheet's `repeat` has its own `for_each`, over what it shows
            // (see Sheets in docs/dsl/sheets.md), and an effect its own, over a list worked out
            // in play (see MVP36.md).
            if matches!(b.ident.as_str(), "table" | "sheet" | "effect") {
                i += 1;
                continue;
            }
            let allowed = top || FOR_EACH_INSIDE.contains(&b.ident.as_str());
            if b.body.has_attribute("for_each") && !allowed {
                let span = b
                    .body
                    .get_attribute("for_each")
                    .and_then(|a| self.span(file, a));
                let ident = b.ident.as_str().to_string();
                b.body.remove_attribute("for_each");
                self.diags.push(
                    Diagnostic::new(span, format!("`{ident}` blocks cannot have `for_each`"))
                        .with_help("`for_each` is on blocks at the top level, and on `attribute`, `derived` and `option` blocks"),
                );
            }
            if !b.body.has_attribute("for_each") {
                self.expand(file, &mut b.body, false);
                i += 1;
                continue;
            }
            let Structure::Block(b) = body.remove(i) else {
                continue;
            };
            let copies = self.copies(file, &b);
            let n = copies.len();
            for (k, copy) in copies.into_iter().enumerate() {
                body.insert(i + k, copy);
            }
            i += n;
        }
    }

    /// A copy of `b` for each row of its `for_each`.
    fn copies(&mut self, file: u32, b: &Block) -> Vec<Block> {
        let ident = b.ident.as_str().to_string();
        let Some(each) = self.expr(file, b.body.get_attribute("for_each")) else {
            return Vec::new();
        };
        // Every row, or those a condition keeps, `filter(table.x, ...)`
        let (list, kept) = match &each.kind {
            ExprKind::Call(f, args) if f == "filter" && args.len() == 2 => {
                (&args[0], Some(&args[1]))
            }
            _ => (&each, None),
        };
        let path = list.path();
        let rows: Vec<(String, Option<Span>, Binding)> = match (
            &list.kind,
            path.as_ref().map(|(r, x)| (*r, x.as_slice())),
        ) {
            (_, Some(("table", [name]))) => {
                let Some(t) = self.tables.iter().position(|t| t.name == *name) else {
                    let names: Vec<&str> = self.tables.iter().map(|t| t.name.as_str()).collect();
                    let mut d = Diagnostic::new(list.span, format!("unknown table `{name}`"));
                    if let Some(c) = closest(name, names) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                    return Vec::new();
                };
                let table = &self.tables[t];
                let key = table.column(&table.key);
                let mut rows: Vec<(String, Option<Span>, Binding)> = table
                    .rows
                    .iter()
                    .map(|r| {
                        let k = key
                            .and_then(|k| r.cells.get(k))
                            .cloned()
                            .unwrap_or_else(|| Expr::new(ExprKind::Null, None));
                        let mut cells = vec![("key".to_string(), k.clone())];
                        cells.extend(
                            table
                                .columns
                                .iter()
                                .map(|c| c.name.clone())
                                .zip(r.cells.iter().cloned()),
                        );
                        (
                            key_text(&k),
                            k.span,
                            Binding {
                                cells,
                                table: Some(t),
                            },
                        )
                    })
                    .collect();
                if let Some(cond) = kept {
                    let columns: Vec<&str> =
                        table.columns.iter().map(|c| c.name.as_str()).collect();
                    let had = !rows.is_empty();
                    match super::rows::kept(cond, rows, |r| &r.2.cells, name, &columns) {
                        Ok(fit) => rows = fit,
                        Err(d) => {
                            self.diags.push(d);
                            return Vec::new();
                        }
                    }
                    if had && rows.is_empty() {
                        self.diags.push(
                            Diagnostic::new(cond.span, format!("no row of table `{name}` fits this, so it makes nothing"))
                                .with_help("check what it compares the row's cells with; to make nothing on purpose, take the block out"),
                        );
                    }
                }
                rows
            }
            (ExprKind::Array(items), _) if kept.is_none() => {
                let mut rows = Vec::new();
                for item in items {
                    let ExprKind::String(text) = &item.kind else {
                        self.error(item.span, "the items of a `for_each` list are names in quotes, e.g. `[\"STR\", \"DEX\"]`");
                        continue;
                    };
                    if rows.iter().any(|(k, _, _)| k == text) {
                        self.error(
                            item.span,
                            format!("`{text}` is in this list more than once"),
                        );
                        continue;
                    }
                    let cells = vec![("key".to_string(), item.clone())];
                    rows.push((text.clone(), item.span, Binding { cells, table: None }));
                }
                rows
            }
            _ => {
                self.error(
                    each.span,
                    "`for_each` takes a table, e.g. `table.items`, some of its rows, e.g. `filter(table.items, each.KIND == \"rope\")`, or a list of names, e.g. `[\"STR\", \"DEX\"]`",
                );
                return Vec::new();
            }
        };
        let mut copies = Vec::new();
        for (key, span, binding) in rows {
            let mut copy = b.clone();
            copy.body.remove_attribute("for_each");
            if copy.labels.len() == 1 {
                if !is_name(&key) {
                    self.diags.push(
                        Diagnostic::new(span, format!("`{key}` cannot name a {ident}"))
                            .with_help("a key which names a block is a name, e.g. `tree_branch`: letters, digits and `_`, starting with a letter"),
                    );
                    continue;
                }
                copy.labels[0] = BlockLabel::String(Decorated::new(key.clone()));
                let table = binding.table.map(|t| self.tables[t].name.clone());
                self.generated.insert((ident.clone(), key), (span, table));
            }
            let id = self.bindings.len();
            self.spread_row(file, &mut copy, &binding);
            self.bindings.push(binding);
            Rename(format!("{ROW}{id}")).visit_body_mut(&mut copy.body);
            self.expand(file, &mut copy.body, false);
            copies.push(copy);
        }
        copies
    }

    /// `attributes = row`: an attribute for each column of the row, but the
    /// key, those in `ignore`, and those the block sets itself.
    fn spread_row(&mut self, file: u32, copy: &mut Block, binding: &Binding) {
        let spread = copy
            .body
            .get_attribute("attributes")
            .is_some_and(|a| matches!(&a.value, Expression::Variable(v) if v.as_str() == "row"));
        if !spread {
            return;
        }
        let span = copy
            .body
            .get_attribute("attributes")
            .and_then(|a| self.span(file, a));
        copy.body.remove_attribute("attributes");
        let ignore = copy.body.remove_attribute("ignore");
        let Some(t) = binding.table else {
            self.error(span, "`attributes = row` needs `for_each` over a table");
            return;
        };
        let mut ignored = Vec::new();
        if let Some(e) = self.expr(file, ignore.as_ref()) {
            match &e.kind {
                ExprKind::Array(items)
                    if items.iter().all(|i| matches!(i.kind, ExprKind::String(_))) =>
                {
                    for item in items {
                        let name = key_text(item);
                        if self.tables[t].column(&name).is_none() {
                            let mut d = Diagnostic::new(
                                item.span,
                                format!("table `{}` has no column `{name}`", self.tables[t].name),
                            );
                            if let Some(c) = closest(
                                &name,
                                self.tables[t].columns.iter().map(|c| c.name.as_str()),
                            ) {
                                d = d.with_help(format!("did you mean `{c}`?"));
                            }
                            self.diags.push(d);
                        }
                        ignored.push(name);
                    }
                }
                _ => self.error(e.span, "`ignore` is a list of columns, e.g. `[\"notes\"]`"),
            }
        }
        let table = &self.tables[t];
        for c in &table.columns {
            // A cell with nothing in it leaves the attribute to its type's
            // default.
            let empty = binding
                .cells
                .iter()
                .any(|(n, v)| n == &c.name && v.kind == ExprKind::Null);
            if c.name == table.key
                || empty
                || ignored.contains(&c.name)
                || copy.body.has_attribute(&c.name)
                || !is_name(&c.name)
            {
                continue;
            }
            let Ok(value) = hcl_edit::parser::parse_expr(&format!("row.{}", c.name)) else {
                continue;
            };
            copy.body.push(Attribute::new(
                Decorated::new(Ident::new(c.name.clone())),
                value,
            ));
        }
    }

    /// Puts each row's values where a copy reads `row.<column>`.
    pub(super) fn fill_rows(&mut self, e: &mut Expr) {
        let bindings = &self.bindings;
        let tables = &self.tables;
        let mut problems = Vec::new();
        e.walk_mut(&mut |x| {
            let (root, column) = match &x.kind {
                ExprKind::GetAttr(inner, column) => match &inner.kind {
                    ExprKind::Var(root) => (root, Some(column)),
                    _ => return true,
                },
                ExprKind::Var(root) => (root, None),
                _ => return true,
            };
            let Some(b) = root
                .strip_prefix(ROW)
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| bindings.get(n))
            else {
                return true;
            };
            let what = match b.table.and_then(|t| tables.get(t)) {
                Some(t) => format!("table `{}`", t.name),
                None => "this list".to_string(),
            };
            match column {
                Some(column) => match b.cells.iter().find(|(n, _)| n == column) {
                    Some((_, value)) => {
                        let span = x.span;
                        *x = value.clone();
                        x.span = x.span.or(span);
                    }
                    None => {
                        let mut d =
                            Diagnostic::new(x.span, format!("{what} has no column `{column}`"));
                        match closest(column, b.cells.iter().map(|(n, _)| n.as_str())) {
                            Some(c) => d = d.with_help(format!("did you mean `{c}`?")),
                            None if b.table.is_none() => {
                                d = d.with_help(
                                    "a row of a list has only `row.key`, the item itself",
                                )
                            }
                            None => {}
                        }
                        problems.push(d);
                        x.kind = ExprKind::Null;
                    }
                },
                None => {
                    problems.push(
                        Diagnostic::new(x.span, format!("`row` is a whole row of {what}"))
                            .with_help("use one of its values, e.g. `row.key`"),
                    );
                    x.kind = ExprKind::Null;
                }
            }
            false
        });
        self.diags.extend(problems);
        // A row's values in text are text, so `"${row.key}.webp"` is
        // "stone.webp", and what is left a template only if it must be.
        e.walk_mut(&mut |x| {
            if let ExprKind::Template(parts) = &mut x.kind {
                fold_text(parts);
                if let [TemplatePart::Literal(text)] = parts.as_slice() {
                    x.kind = ExprKind::String(text.clone());
                }
            }
            true
        });
    }
}

/// Puts text and numbers written in a template into the text around them.
fn fold_text(parts: &mut Vec<TemplatePart>) {
    let mut folded: Vec<TemplatePart> = Vec::new();
    for part in std::mem::take(parts) {
        let text = match &part {
            TemplatePart::Literal(s) => Some(s.clone()),
            TemplatePart::Interp(e) => match &e.kind {
                ExprKind::String(s) => Some(s.clone()),
                ExprKind::Number(n) => Some(n.to_string()),
                _ => None,
            },
            _ => None,
        };
        match (text, folded.last_mut()) {
            (Some(t), Some(TemplatePart::Literal(before))) => before.push_str(&t),
            (Some(t), _) => folded.push(TemplatePart::Literal(t)),
            (None, _) => folded.push(part),
        }
    }
    *parts = folded;
}

/// Renames `row` in a copy of a block, but not in a block inside it with a
/// `for_each` of its own, other than in that `for_each`.
struct Rename(String);

impl VisitMut for Rename {
    fn visit_expr_mut(&mut self, node: &mut Expression) {
        if let Expression::Variable(v) = node
            && v.as_str() == "row"
        {
            // In place, so the name keeps where it was written, and a
            // problem with it is told there
            *v.value_mut() = Ident::new(self.0.clone());
            return;
        }
        visit_expr_mut(self, node);
    }

    fn visit_block_mut(&mut self, node: &mut Block) {
        if node.body.has_attribute("for_each") {
            if let Some(mut a) = node.body.get_attribute_mut("for_each") {
                self.visit_expr_mut(a.value_mut());
            }
            return;
        }
        visit_block_mut(self, node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ranges() {
        let n = |i| Decimal::from_int(i).unwrap();
        assert_eq!(parse_range("1-3"), Some((n(1), Some(n(3)))));
        assert_eq!(parse_range("6+"), Some((n(6), None)));
        assert_eq!(parse_range(" 4 "), Some((n(4), Some(n(4)))));
        assert_eq!(parse_range("-3--1"), Some((n(-3), Some(n(-1)))));
        assert_eq!(parse_range("3-1"), None);
        assert_eq!(parse_range("two"), None);
        assert_eq!(parse_range("1-"), None);
    }

    #[test]
    fn knows_names() {
        assert!(is_name("tree_branch"));
        assert!(!is_name("3"));
        assert!(!is_name("tree branch"));
    }
}
