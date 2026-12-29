//! What changed between two sets of a design's files, by name, for the
//! workshop's Versions (see Versions in docs/API.md): the blocks of its
//! content files and the rows of its CSV files added, changed and removed,
//! read by `structure`, as the workshop's blocks are.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::structure::{self, Element, Grid};

/// What was done to a block, a row or a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Done {
    Added,
    Changed,
    Removed,
}

/// One thing changed: a block or a row, by its name, or, where neither can
/// say it, a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Change {
    pub change: Done,
    pub file: String,
    /// The block's type, e.g. `encounter`, or `row`; none for a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Its `name`, or else `label`, or else its key; none for a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The name of the block which holds it, for a nested block.
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
}

/// A block or a row, to be paired with the same one before or after.
struct Item<'a, T> {
    /// What makes it the same one: a block's type and labels, a row's file
    /// and first cell.
    id: (&'a str, &'a [String]),
    file: &'a str,
    what: T,
}

/// The pairs of `before` and `after` with the same id, those alike first,
/// then in order; what is left of either is removed or added.
fn pair<T>(
    before: &[Item<'_, T>],
    after: &[Item<'_, T>],
    alike: impl Fn(&T, &T) -> bool,
    mut said: impl FnMut(Done, Option<&Item<'_, T>>, &Item<'_, T>),
) {
    let mut was: BTreeMap<(&str, &[String]), Vec<usize>> = BTreeMap::new();
    for (i, item) in before.iter().enumerate() {
        was.entry(item.id).or_default().push(i);
    }
    // Those which are as they were, set aside first, so that one added
    // before its like is not taken for a change to it
    let left: Vec<&Item<'_, T>> = after
        .iter()
        .filter(|item| {
            let Some(same) = was.get_mut(&item.id) else {
                return true;
            };
            match same
                .iter()
                .position(|&i| alike(&before[i].what, &item.what))
            {
                Some(at) => {
                    same.remove(at);
                    false
                }
                None => true,
            }
        })
        .collect();
    for item in left {
        match was.get_mut(&item.id).filter(|same| !same.is_empty()) {
            Some(same) => said(Done::Changed, Some(&before[same.remove(0)]), item),
            None => said(Done::Added, None, item),
        }
    }
    let mut gone: Vec<usize> = was.into_values().flatten().collect();
    gone.sort_unstable();
    for i in gone {
        said(Done::Removed, None, &before[i]);
    }
}

/// A block, with its type, labels and body.
#[derive(Clone, Copy)]
struct Block<'a> {
    ident: &'a str,
    labels: &'a [String],
    comment: Option<&'a str>,
    body: &'a [Element],
}

fn block(e: &Element) -> Option<Block<'_>> {
    match e {
        Element::Block {
            ident,
            labels,
            comment,
            body,
            ..
        } => Some(Block {
            ident,
            labels,
            comment: comment.as_deref(),
            body,
        }),
        Element::Attribute { .. } => None,
    }
}

/// An attribute's value, where it is text written in quotes.
fn text_of(body: &[Element], wanted: &str) -> Option<String> {
    body.iter().find_map(|e| match e {
        Element::Attribute { key, value, .. } if key == wanted => {
            match hcl_edit::parser::parse_expr(value) {
                Ok(hcl_edit::expr::Expression::String(s)) => Some(s.value().clone()),
                _ => None,
            }
        }
        _ => None,
    })
}

/// What a block is called: its `name`, or else its `label`, or else its key.
fn called(b: Block<'_>) -> Option<String> {
    text_of(b.body, "name")
        .or_else(|| text_of(b.body, "label"))
        .or_else(|| b.labels.first().cloned())
}

/// Whether two elements say the same, wherever in their files they are.
fn same(a: &Element, b: &Element) -> bool {
    match (a, b) {
        (
            Element::Attribute {
                key,
                value,
                comment,
                ..
            },
            Element::Attribute {
                key: k,
                value: v,
                comment: c,
                ..
            },
        ) => key == k && value == v && comment == c,
        _ => block(a)
            .zip(block(b))
            .is_some_and(|(a, b)| same_block(a, b)),
    }
}

fn same_block(a: Block<'_>, b: Block<'_>) -> bool {
    a.ident == b.ident
        && a.labels == b.labels
        && a.comment == b.comment
        && a.body.len() == b.body.len()
        && a.body.iter().zip(b.body).all(|(a, b)| same(a, b))
}

/// A block inside another which has a name of its own, e.g. an encounter's
/// `creature`, so is said by it; one with none is part of its holder.
fn nested(e: &Element) -> Option<Block<'_>> {
    block(e).filter(|b| called(*b).is_some())
}

fn nested_items(b: Block<'_>) -> Vec<Item<'_, Block<'_>>> {
    b.body
        .iter()
        .filter_map(nested)
        .map(|n| Item {
            id: (n.ident, n.labels),
            file: "",
            what: n,
        })
        .collect()
}

/// What changed of a block which is in both: each nested block, with it as
/// its holder, and the block itself if anything else of it changed.
fn within(was: Block<'_>, now: Block<'_>, file: &str, out: &mut Vec<Change>) {
    let own = |b: Block<'_>| -> Vec<Element> {
        b.body
            .iter()
            .filter(|e| nested(e).is_none())
            .cloned()
            .collect()
    };
    let (a, b) = (own(was), own(now));
    let itself = was.comment != now.comment
        || a.len() != b.len()
        || !a.iter().zip(&b).all(|(a, b)| same(a, b));
    if itself {
        out.push(Change {
            change: Done::Changed,
            file: file.to_string(),
            kind: Some(now.ident.to_string()),
            name: called(now).or_else(|| Some(now.ident.to_string())),
            holder: None,
        });
    }
    let holder = called(now).unwrap_or_else(|| now.ident.to_string());
    pair(
        &nested_items(was),
        &nested_items(now),
        |a, b| same_block(*a, *b),
        |change, _, item| {
            out.push(Change {
                change,
                file: file.to_string(),
                kind: Some(item.what.ident.to_string()),
                name: called(item.what),
                holder: Some(holder.clone()),
            });
        },
    );
}

/// The blocks of both sets of files compared, wherever they are written, so
/// one moved to another file is not removed and added again.
fn blocks(before: &[(&str, Vec<Element>)], after: &[(&str, Vec<Element>)], out: &mut Vec<Change>) {
    fn items<'a>(files: &'a [(&'a str, Vec<Element>)]) -> Vec<Item<'a, Block<'a>>> {
        files
            .iter()
            .flat_map(|(file, elements)| {
                elements.iter().filter_map(block).map(move |b| Item {
                    id: (b.ident, b.labels),
                    file,
                    what: b,
                })
            })
            .collect()
    }
    pair(
        &items(before),
        &items(after),
        |a, b| same_block(*a, *b),
        |change, was, item| match was {
            Some(was) => within(was.what, item.what, item.file, out),
            None => out.push(Change {
                change,
                file: item.file.to_string(),
                kind: Some(item.what.ident.to_string()),
                name: called(item.what).or_else(|| Some(item.what.ident.to_string())),
                holder: None,
            }),
        },
    );
}

/// A CSV file's rows, each by its first cell, its key, with its cells by
/// column, those empty left out, so a column added says nothing of the rows
/// which leave it empty.
type Cells<'a> = BTreeMap<&'a str, &'a str>;

fn rows(grid: &Grid) -> Vec<Item<'_, (Cells<'_>, String)>> {
    grid.rows
        .iter()
        .filter_map(|row| {
            let key = row.cells.get(..1)?;
            let cells: Cells<'_> = grid
                .columns
                .iter()
                .zip(&row.cells)
                .filter(|(_, cell)| !cell.is_empty())
                .map(|(column, cell)| (column.as_str(), cell.as_str()))
                .collect();
            // A blank line is not a row to name
            let name = cells
                .get("name")
                .or_else(|| cells.get("label"))
                .map(|n| (*n).to_string())
                .or_else(|| key.first().filter(|k| !k.is_empty()).cloned())?;
            Some(Item {
                id: ("row", key),
                file: "",
                what: (cells, name),
            })
        })
        .collect()
}

fn table(file: &str, before: &Grid, after: &Grid, out: &mut Vec<Change>) {
    pair(
        &rows(before),
        &rows(after),
        |a, b| a.0 == b.0,
        |change, _, item| {
            out.push(Change {
                change,
                file: file.to_string(),
                kind: Some("row".to_string()),
                name: Some(item.what.1.clone()),
                holder: None,
            });
        },
    );
}

/// Whether a path's file is read as blocks or rows to say what changed in it.
fn parsed(path: &str) -> bool {
    crate::is_content_file(path) || crate::has_extension(path, "csv")
}

/// How many bytes of files `between` reads as blocks or rows, for a caller
/// to bound its work by.
pub fn bytes_read(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
    paths: &[String],
) -> usize {
    paths
        .iter()
        .filter(|p| parsed(p) && before.get(*p) != after.get(*p))
        .map(|p| before.get(p).map_or(0, String::len) + after.get(p).map_or(0, String::len))
        .sum()
}

/// What changed in `paths`, the files which differ between `before` and
/// `after`, by name. A file which cannot be read as blocks or rows, before
/// or after, or in which neither says what differs (a comment at its end,
/// blocks put in another order, a text), is said as a file. None at all
/// where nothing can be said by name.
pub fn between(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
    paths: &[String],
) -> Vec<Change> {
    let mut out = Vec::new();
    let mut was_blocks = Vec::new();
    let mut now_blocks = Vec::new();
    // The files read, which should each be named by something
    let mut read: Vec<&str> = Vec::new();
    for path in paths {
        let (was, now) = (before.get(path), after.get(path));
        if was == now {
            continue;
        }
        if crate::is_content_file(path) {
            let parse = |text: Option<&String>| text.map_or(Ok(Vec::new()), |t| structure::hcl(t));
            if let (Ok(a), Ok(b)) = (parse(was), parse(now)) {
                was_blocks.push((path.as_str(), a));
                now_blocks.push((path.as_str(), b));
                read.push(path);
                continue;
            }
        } else if crate::has_extension(path, "csv") {
            let parse = |text: Option<&String>| {
                text.map_or_else(
                    || {
                        Ok(Grid {
                            columns: Vec::new(),
                            rows: Vec::new(),
                        })
                    },
                    |t| structure::grid(t),
                )
            };
            if let (Ok(a), Ok(b)) = (parse(was), parse(now)) {
                table(path, &a, &b, &mut out);
                read.push(path);
                continue;
            }
        }
        out.push(whole(path, was.is_some(), now.is_some()));
    }
    blocks(&was_blocks, &now_blocks, &mut out);
    let named: BTreeSet<&str> = out.iter().map(|c| c.file.as_str()).collect();
    let unnamed: Vec<Change> = read
        .iter()
        .filter(|p| !named.contains(**p))
        .map(|p| whole(p, before.contains_key(*p), after.contains_key(*p)))
        .collect();
    out.extend(unnamed);
    if out.iter().all(|c| c.name.is_none()) {
        return Vec::new();
    }
    // Two rows of one name changed are said once
    let mut said = BTreeSet::new();
    out.retain(|c| said.insert(c.clone()));
    out
}

fn whole(path: &str, was: bool, is: bool) -> Change {
    Change {
        change: match (was, is) {
            (false, _) => Done::Added,
            (_, false) => Done::Removed,
            _ => Done::Changed,
        },
        file: path.to_string(),
        kind: None,
        name: None,
        holder: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(of: &[(&str, &str)]) -> BTreeMap<String, String> {
        of.iter()
            .map(|(p, t)| ((*p).to_string(), (*t).to_string()))
            .collect()
    }

    /// Each change as the page words it, a file by its path.
    fn said(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<String> {
        let (before, after) = (files(before), files(after));
        let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        let paths: Vec<String> = paths.into_iter().cloned().collect();
        between(&before, &after, &paths)
            .into_iter()
            .map(|c| {
                let done = format!("{:?}", c.change);
                let name = c.name.unwrap_or(c.file);
                match c.holder {
                    Some(holder) => format!("{done} {name} in {holder}"),
                    None => format!("{done} {name}"),
                }
            })
            .collect()
    }

    const PEOPLE: &str = r#"entity "sesk" {
  name = "Sesk"
  hp   = 4
}

entity "pit" {
  label = "the pit"
}
"#;

    #[test]
    fn blocks_are_said_by_their_name_label_or_key() {
        let after = r#"entity "sesk" {
  name = "Sesk"
  hp   = 5
}

entity "temple_guard" {
}
"#;
        assert_eq!(
            said(&[("a.charmrpg", PEOPLE)], &[("a.charmrpg", after)]),
            ["Changed Sesk", "Added temple_guard", "Removed the pit"]
        );
    }

    #[test]
    fn a_nested_block_is_said_with_its_holder() {
        let before = r#"encounter "sermon" {
  label = "Ovin's sermon"
  creature "ovin" {
    at = point(1, 1)
  }
  creature "rats" {
    count = 2
  }
}
"#;
        let after = r#"encounter "sermon" {
  label = "Ovin's sermon"
  creature "ovin" {
    at = point(1, 2)
  }
  creature "guard" {
    name = "a \"Temple\" guard"
  }
}
"#;
        assert_eq!(
            said(&[("e.charmrpg", before)], &[("e.charmrpg", after)]),
            [
                "Changed ovin in Ovin's sermon",
                "Added a \"Temple\" guard in Ovin's sermon",
                "Removed rats in Ovin's sermon"
            ]
        );
        // A block with no name of its own is its holder's
        let before = "rule \"bite\" {\n  effect {\n    damage = 1\n  }\n}\n";
        let after = before.replace('1', "2");
        assert_eq!(
            said(&[("r.charmrpg", before)], &[("r.charmrpg", &after)]),
            ["Changed bite"]
        );
    }

    #[test]
    fn a_block_moved_to_another_file_is_not_removed_and_added() {
        let pit = "entity \"pit\" {\n  label = \"the pit\"\n}\n";
        assert_eq!(
            said(
                &[("a.charmrpg", &format!("entity \"a\" {{\n}}\n{pit}"))],
                &[
                    ("a.charmrpg", "entity \"a\" {\n  hp = 1\n}\n"),
                    ("b.charmrpg", pit)
                ]
            ),
            ["Changed a", "Added b.charmrpg"]
        );
    }

    #[test]
    fn rows_of_a_table_are_said_by_name() {
        let before = "id,name,hp\nrat,Rat,1\nghoul,Ghoul,9\nimp,,3\n";
        let after = "id,name,hp,note\nrat,Rat,1,\nghoul,Ghoul,11,\nwight,Wight,20,\n";
        assert_eq!(
            said(&[("m.csv", before)], &[("m.csv", after)]),
            ["Changed Ghoul", "Added Wight", "Removed imp"]
        );
        // Made anew, and removed
        assert_eq!(said(&[], &[("m.CSV", "id\nrat\n")]), ["Added rat"]);
        assert_eq!(said(&[("m.csv", "id\nrat\n")], &[]), ["Removed rat"]);
    }

    #[test]
    fn what_cannot_be_named_is_said_as_its_file_or_not_at_all() {
        let broken = "entity \"sesk\" {\n";
        // Nothing to name: no changes, so the files and lines are shown
        assert!(said(&[("a.charmrpg", PEOPLE)], &[("a.charmrpg", broken)]).is_empty());
        assert!(said(&[("a.charmrpg", broken)], &[("a.charmrpg", PEOPLE)]).is_empty());
        assert!(said(&[("m.csv", "id\n")], &[("m.csv", "id\n\"rat\n")]).is_empty());
        let commented = format!("{PEOPLE}\n# the end\n");
        assert!(said(&[("a.charmrpg", PEOPLE)], &[("a.charmrpg", &commented)]).is_empty());
        // Beside what is named, each is said as its file
        assert_eq!(
            said(
                &[("a.charmrpg", PEOPLE), ("m.csv", "id\nrat\n")],
                &[
                    ("a.charmrpg", broken),
                    ("m.csv", "id\nimp\n"),
                    ("n.txt", "x")
                ]
            ),
            [
                "Changed a.charmrpg",
                "Added imp",
                "Removed rat",
                "Added n.txt"
            ]
        );
    }
}
