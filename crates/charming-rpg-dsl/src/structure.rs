//! A file's structure, for the workshop's Structure view (see The text and
//! the structure in MVP44.md): an HCL file as its blocks and attributes, a
//! CSV file as its rows, and edits to either which change only the text of
//! what they are for.
//!
//! The text is the source. The structure is read from it, and an edit is
//! made to the text, keeping the rest as written, comments and all. A file
//! which was formatted as `charming-rpg fmt` formats it is formatted again after
//! an edit, so the change is laid out as the rest is; one which was not is
//! left as it is, but for the change.

use std::collections::BTreeMap;
use std::ops::Range;

use hcl_edit::Span as _;
use hcl_edit::structure::{Block, BlockLabel, Body, Structure};
use serde::{Deserialize, Serialize};

use crate::load::csv;

/// Where a file cannot be read, from 1, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unreadable {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// One element of an HCL file: a block, with what it holds, or an
/// attribute, with its value as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Element {
    Block {
        ident: String,
        labels: Vec<String>,
        /// The comment just above it, without its `#`s.
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
        /// The lines it starts and ends on, from 1.
        line: usize,
        end_line: usize,
        body: Vec<Element>,
    },
    Attribute {
        key: String,
        /// As written, e.g. `trigger.target == entity.rabbit`.
        value: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
        line: usize,
        end_line: usize,
    },
}

/// A CSV file as a grid: its columns, from its first row, and its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Grid {
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// The line it starts on, from 1.
    pub line: usize,
    pub cells: Vec<String>,
}

/// A file's structure: what kind of file it is, and its elements or rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileStructure {
    Hcl {
        elements: Vec<Element>,
    },
    Csv(Grid),
    /// A file the Structure view does not show, such as text.
    Text,
}

/// The structure of a file, by its path's ending.
pub fn of_file(path: &str, text: &str) -> Result<FileStructure, Unreadable> {
    if crate::is_content_file(path) {
        hcl(text).map(|elements| FileStructure::Hcl { elements })
    } else if crate::has_extension(path, "csv") {
        grid(text).map(FileStructure::Csv)
    } else {
        Ok(FileStructure::Text)
    }
}

/// An HCL file's elements.
pub fn hcl(text: &str) -> Result<Vec<Element>, Unreadable> {
    let body = parse(text)?;
    Ok(elements(text, &Lines::of(text), &body))
}

fn parse(text: &str) -> Result<Body, Unreadable> {
    let unclosed = |(line, column)| Unreadable {
        line,
        column,
        message: "this text has no closing `\"`; text in quotes must be closed on the same line"
            .into(),
    };
    let body = hcl_edit::parser::parse_body(text).map_err(|e| {
        let at = e.location();
        // HCL gives up on an unclosed string where it ends, often lines
        // later, so the string is said to be the trouble
        if let Some(open) = crate::load::unclosed_string(text)
            && open.0 <= at.line()
        {
            return unclosed(open);
        }
        Unreadable {
            line: at.line(),
            column: at.column(),
            message: e.message().to_string(),
        }
    })?;
    // HCL's parser takes text in quotes which runs on to the next line, as
    // the loader does not (see `parse_content` in load/syntax.rs)
    match crate::load::unclosed_string(text) {
        Some(open) => Err(unclosed(open)),
        None => Ok(body),
    }
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count() + 1
}

/// Where each line of a text ends, to say the line of many places in it
/// without counting from the start each time.
struct Lines(Vec<usize>);

impl Lines {
    fn of(text: &str) -> Self {
        Lines(text.match_indices('\n').map(|(i, _)| i).collect())
    }

    /// The line, from 1, that byte `at` is on: as `line_of` says.
    fn line(&self, at: usize) -> usize {
        self.0.partition_point(|&end| end < at) + 1
    }
}

fn label(l: &BlockLabel) -> String {
    match l {
        BlockLabel::Ident(i) => i.as_str().to_string(),
        BlockLabel::String(s) => s.value().clone(),
    }
}

fn elements(text: &str, lines: &Lines, body: &Body) -> Vec<Element> {
    body.iter()
        .filter_map(|s| {
            let span = s.span()?;
            let comment = comment_above(text, span.start);
            let (line, end_line) = (lines.line(span.start), lines.line(span.end));
            Some(match s {
                Structure::Attribute(a) => Element::Attribute {
                    key: a.key.as_str().to_string(),
                    value: a
                        .value
                        .span()
                        .and_then(|v| text.get(v))
                        .unwrap_or_default()
                        .to_string(),
                    comment,
                    line,
                    end_line,
                },
                Structure::Block(b) => Element::Block {
                    ident: b.ident.as_str().to_string(),
                    labels: b.labels.iter().map(label).collect(),
                    comment,
                    line,
                    end_line,
                    body: elements(text, lines, &b.body),
                },
            })
        })
        .collect()
}

/// Where the whole lines of comment just above `at` start, if there are
/// any, with no blank line between.
fn comment_start(text: &str, at: usize) -> usize {
    let mut from = text[..at].rfind('\n').map_or(0, |i| i + 1);
    while from > 0 {
        let before = text[..from - 1].rfind('\n').map_or(0, |i| i + 1);
        let line = text[before..from - 1].trim_start();
        if line.starts_with('#') || line.starts_with("//") {
            from = before;
        } else {
            break;
        }
    }
    from
}

fn comment_above(text: &str, at: usize) -> Option<String> {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let from = comment_start(text, at);
    (from < line_start).then(|| {
        text[from..line_start]
            .lines()
            .map(|l| {
                let l = l.trim_start();
                l.strip_prefix("//")
                    .unwrap_or_else(|| l.trim_start_matches('#'))
                    .trim()
            })
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// A change to an HCL file, at an element found by its place in each body
/// in turn, e.g. `[2, 0]` for the first element of the third.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "edit", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// An attribute's value, as it would be written.
    SetValue { at: Vec<usize>, value: String },
    /// A new attribute in a block.
    AddAttribute {
        at: Vec<usize>,
        key: String,
        value: String,
    },
    /// A new block, empty, in a block, or in the file with `at` empty.
    AddBlock {
        at: Vec<usize>,
        ident: String,
        labels: Vec<String>,
    },
    /// An attribute or block taken out, with its comment.
    Remove { at: Vec<usize> },
    /// A block written out whole, as the page writes one it chose the parts
    /// of (see `chosen::ending_hcl`): put in place of the block at `at`,
    /// keeping the comment above it, or after the others in the file with
    /// `at` empty.
    SetBlock { at: Vec<usize>, text: String },
    /// A block copied, just after it, with its first label changed.
    Copy { at: Vec<usize>, label: String },
    /// An element moved past the one before it (`-1`) or after it (`1`).
    Move { at: Vec<usize>, by: i8 },
}

/// The element at `at`, and the body it is in.
fn find<'b>(body: &'b Body, at: &[usize]) -> Result<(&'b Body, &'b Structure), String> {
    let (&last, path) = at
        .split_last()
        .ok_or_else(|| "no element was chosen".to_string())?;
    let mut body = body;
    for &i in path {
        match body.iter().nth(i) {
            Some(Structure::Block(b)) => body = &b.body,
            _ => return Err(gone()),
        }
    }
    let element = body.iter().nth(last).ok_or_else(gone)?;
    Ok((body, element))
}

fn gone() -> String {
    "that element is no longer in the file: it was changed in the text".into()
}

/// A value written as given, or why it cannot be. Plain words are most
/// often text left out of its quotes, e.g. `A pit opens`, so the author is
/// told how to write them; they are not quoted for them, as the same words
/// may be meant as names.
fn value_of(value: &str) -> Result<&str, String> {
    let value = value.trim();
    hcl_edit::parser::parse_expr(value).map_err(|e| {
        let mut why = format!("`{value}` cannot be a value: {}", e.message());
        let words = value.chars().any(char::is_alphabetic)
            && value
                .chars()
                .all(|c| c.is_alphanumeric() || c.is_whitespace() || "'.,!?;:-()".contains(c));
        if words {
            why.push_str(&format!(
                "; if it is text, it goes in quotes, e.g. `\"{value}\"`"
            ));
        }
        why
    })?;
    Ok(value)
}

fn block_at<'b>(body: &'b Body, at: &[usize]) -> Result<&'b Block, String> {
    match find(body, at)?.1 {
        Structure::Block(b) => Ok(b),
        Structure::Attribute(a) => {
            Err(format!("`{}` is an attribute, not a block", a.key.as_str()))
        }
    }
}

fn span(s: &Structure) -> Result<Range<usize>, String> {
    s.span().ok_or_else(gone)
}

/// A name HCL takes as a key or a block's type.
fn identifier(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let first = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if first && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Ok(())
    } else {
        Err(format!(
            "`{name}` cannot be a name: a name is letters, digits and `_`, starting with a letter, e.g. `HP_MAX`"
        ))
    }
}

/// Text in HCL's quotes, read as it is: no `\`, `"`, `${` or `%{` taken as
/// the language's own.
pub fn quoted(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace("${", "$${")
        .replace("%{", "%%{");
    format!("\"{escaped}\"")
}

/// The indentation of the line `at` is on.
fn indent_at(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start().len()]
}

/// Whether `range` has its lines to itself: nothing but space before it on
/// its first line, and nothing but space or a comment after it on its last.
fn own_lines(text: &str, range: &Range<usize>) -> bool {
    let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[range.end..]
        .find('\n')
        .map_or(text.len(), |i| range.end + i);
    let after = text[range.end..end].trim();
    text[start..range.start].trim().is_empty()
        && (after.is_empty() || after.starts_with('#') || after.starts_with("//"))
}

/// The whole lines of an element, from its comment to its line's end, with
/// the line's end.
fn whole_lines(text: &str, range: &Range<usize>) -> Range<usize> {
    let start = comment_start(text, range.start);
    let end = text[range.end..]
        .find('\n')
        .map_or(text.len(), |i| range.end + i + 1);
    start..end
}

/// The file with `edit` made, or why it cannot be.
pub fn edit_hcl(text: &str, edit: &Edit) -> Result<String, String> {
    let body = parse(text).map_err(|e| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    })?;
    let formatted = crate::fmt::format(text) == text;
    let changed = match edit {
        Edit::SetValue { at, value } => {
            let Structure::Attribute(a) = find(&body, at)?.1 else {
                return Err("only an attribute has a value".into());
            };
            let value = value_of(value)?;
            let v = a.value.span().ok_or_else(gone)?;
            splice(text, v, value)
        }
        Edit::AddAttribute { at, key, value } => {
            identifier(key)?;
            let value = value_of(value)?;
            let block = block_at(&body, at)?;
            if block.body.get_attribute(key).is_some() {
                return Err(format!("this block has `{key}` already"));
            }
            let span = block.span().ok_or_else(gone)?;
            let inner = format!("{}  {key} = {value}", indent_at(text, span.start));
            // After the last attribute, as attributes come before blocks
            let last = block
                .body
                .iter()
                .filter(|s| matches!(s, Structure::Attribute(_)))
                .filter_map(|s| s.span())
                .last();
            match last {
                Some(last) if own_lines(text, &last) => {
                    let end = whole_lines(text, &last).end;
                    let newline = if text[..end].ends_with('\n') {
                        ""
                    } else {
                        "\n"
                    };
                    splice(text, end..end, &format!("{newline}{inner}\n"))
                }
                _ => into_block(text, &block_text_end(text, &span), &inner, true),
            }
        }
        Edit::AddBlock { at, ident, labels } => {
            identifier(ident)?;
            let labels: String = labels.iter().map(|l| format!(" {}", quoted(l))).collect();
            if at.is_empty() {
                let trimmed = text.trim_end();
                let gap = if trimmed.is_empty() { "" } else { "\n\n" };
                format!("{trimmed}{gap}{ident}{labels} {{}}\n")
            } else {
                let block = block_at(&body, at)?;
                let span = block.span().ok_or_else(gone)?;
                let inner = format!("{}  {ident}{labels} {{}}", indent_at(text, span.start));
                into_block(
                    text,
                    &block_text_end(text, &span),
                    &inner,
                    !block.body.is_empty(),
                )
            }
        }
        Edit::SetBlock { at, text: block } => {
            identifier(
                block
                    .trim_start()
                    .split([' ', '\t', '{'])
                    .next()
                    .unwrap_or(""),
            )?;
            if let Err(e) = parse(block) {
                return Err(format!("the block cannot be read: {}", e.message));
            }
            let mut block = block.trim_end().to_string();
            block.push('\n');
            if at.is_empty() {
                let trimmed = text.trim_end();
                let gap = if trimmed.is_empty() { "" } else { "\n\n" };
                format!("{trimmed}{gap}{block}")
            } else {
                let range = span(find(&body, at)?.1)?;
                if !own_lines(text, &range) {
                    return Err(
                        "a block which shares its lines with another is changed in the text".into(),
                    );
                }
                let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
                let end = text[range.end..]
                    .find('\n')
                    .map_or(text.len(), |i| range.end + i + 1);
                splice(text, start..end, &block)
            }
        }
        Edit::Remove { at } => {
            let range = span(find(&body, at)?.1)?;
            if own_lines(text, &range) {
                let lines = whole_lines(text, &range);
                // No run of blank lines left where it was
                let mut out = text[..lines.start].to_string();
                push_joined(&mut out, &text[lines.end..], false);
                out
            } else {
                // The spaces either side go with it, but one between two
                // elements: `a { x = 1 }` is `a {}`, and `{ x = 1, y = 2 }`
                // keeps a space
                let start = text[..range.start].trim_end_matches(' ').len();
                let end = range.end
                    + (text[range.end..].len() - text[range.end..].trim_start_matches(' ').len());
                let closes = text[..start].ends_with('{') && text[end..].starts_with('}');
                splice(text, start..end, if closes { "" } else { " " })
            }
        }
        Edit::Copy { at, label } => {
            let Structure::Block(b) = find(&body, at)?.1 else {
                return Err("only a block is copied".into());
            };
            let range = b.span().ok_or_else(gone)?;
            if !own_lines(text, &range) {
                return Err(
                    "a block which shares its lines with another is copied in the text".into(),
                );
            }
            let lines = whole_lines(text, &range);
            let mut copy = text[lines.clone()].to_string();
            if let Some(first) = b.labels.first().and_then(|l| l.span()) {
                let from = first.start - lines.start;
                let to = first.end - lines.start;
                copy.replace_range(from..to, &quoted(label));
            }
            if !copy.ends_with('\n') {
                copy.insert(0, '\n');
            }
            let blank = if text[..lines.end].ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            splice(text, lines.end..lines.end, &format!("{blank}{copy}"))
        }
        Edit::Move { at, by } => {
            let (in_body, element) = find(&body, at)?;
            let last = *at.last().unwrap_or(&0);
            let other = match by {
                -1 if last > 0 => last - 1,
                1 => last + 1,
                _ => return Err("it is first already".into()),
            };
            let other = in_body
                .iter()
                .nth(other)
                .ok_or_else(|| "it is last already".to_string())?;
            let (a, b) = (span(element)?, span(other)?);
            if !own_lines(text, &a) || !own_lines(text, &b) {
                return Err(
                    "an element which shares its lines with another is moved in the text".into(),
                );
            }
            let (first, second) = if a.start < b.start { (a, b) } else { (b, a) };
            let (first, second) = (whole_lines(text, &first), whole_lines(text, &second));
            let mut first_text = text[first.clone()].to_string();
            let mut second_text = text[second.clone()].to_string();
            for t in [&mut first_text, &mut second_text] {
                if !t.ends_with('\n') {
                    t.push('\n');
                }
            }
            // A string with a line in it, read as a comment, can run one into the other
            let Some(between) = text.get(first.end..second.start) else {
                return Err(
                    "an element which shares its lines with another is moved in the text".into(),
                );
            };
            let mut out = format!(
                "{}{second_text}{between}{first_text}{}",
                &text[..first.start],
                &text[second.end..]
            );
            if !text.ends_with('\n') && out.ends_with('\n') {
                out.pop();
            }
            out
        }
    };
    if let Err(e) = parse(&changed) {
        return Err(format!(
            "the change would leave the file unreadable: {}",
            e.message
        ));
    }
    Ok(if formatted {
        crate::fmt::format(&changed)
    } else {
        changed
    })
}

/// Where a block's closing `}` is.
fn block_text_end(text: &str, span: &Range<usize>) -> usize {
    text[..span.end].rfind('}').unwrap_or(span.end)
}

/// `inner`, a line, put into a block just before its `}`, on a line of its
/// own, after a blank line if `apart`.
fn into_block(text: &str, close: &usize, inner: &str, apart: bool) -> String {
    let close = *close;
    let line_start = text[..close].rfind('\n').map_or(0, |i| i + 1);
    let indent = indent_at(text, close);
    if text[line_start..close].trim().is_empty() {
        // `}` on a line of its own: the new line goes above it
        let gap = if apart && !text[..line_start].ends_with("{\n") {
            "\n"
        } else {
            ""
        };
        splice(text, line_start..line_start, &format!("{gap}{inner}\n"))
    } else {
        // `{}` or `{ a = 1 }` on one line: opened out
        let before = text[..close].trim_end();
        let gap = if apart && !before.ends_with('{') {
            "\n"
        } else {
            ""
        };
        let opened = format!("\n{gap}{inner}\n{indent}");
        let start = before.len();
        splice(text, start..close, &opened)
    }
}

/// `next` put after `out`, with no more than one blank line where they
/// meet, and none just after an opening brace, nor, with `tidy_brace`, just
/// before a closing one. Only where text was cut or put, so the rest of the
/// file, a heredoc's blank lines and all, is as it was.
fn push_joined(out: &mut String, next: &str, tidy_brace: bool) {
    if next.is_empty() {
        return;
    }
    let kept = out.trim_end_matches('\n').len();
    let rest = next.trim_start_matches('\n');
    let mut newlines = (out.len() - kept + next.len() - rest.len()).min(2);
    if out[..kept].ends_with('{') || (tidy_brace && rest.starts_with('}')) {
        newlines = newlines.min(1);
    }
    out.truncate(kept);
    out.extend(std::iter::repeat_n('\n', newlines));
    out.push_str(rest);
}

fn splice(text: &str, range: Range<usize>, with: &str) -> String {
    let mut out = String::with_capacity(text.len() + with.len());
    out.push_str(&text[..range.start]);
    out.push_str(with);
    out.push_str(&text[range.end..]);
    out
}

/// A CSV file's grid.
pub fn grid(text: &str) -> Result<Grid, Unreadable> {
    let records = csv::parse(text).map_err(|(at, message)| {
        let line = line_of(text, at);
        let start = text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1);
        Unreadable {
            line,
            column: text[start..at.min(text.len())].chars().count() + 1,
            message,
        }
    })?;
    let lines = Lines::of(text);
    let mut records = records.into_iter();
    let columns = records
        .next()
        .map(|r| r.into_iter().map(|c| c.text).collect())
        .unwrap_or_default();
    let rows = records
        .map(|r| Row {
            line: r.first().map_or(1, |c| lines.line(c.at.start)),
            cells: r.into_iter().map(|c| c.text).collect(),
        })
        .collect();
    Ok(Grid { columns, rows })
}

/// A change to a CSV file, by a row's place among its rows, after the first.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "edit", rename_all = "snake_case", deny_unknown_fields)]
pub enum CsvEdit {
    SetCell {
        row: usize,
        column: usize,
        value: String,
    },
    /// A row added after `after`, or at the end.
    AddRow {
        #[serde(default)]
        after: Option<usize>,
        cells: Vec<String>,
    },
    RemoveRow {
        row: usize,
    },
    /// A row copied, just after it, with its first cell, its key, changed.
    CopyRow {
        row: usize,
        key: String,
    },
}

/// A cell as CSV writes it: in quotes if it must be.
fn cell_text(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// The file with `edit` made, or why it cannot be. Only the row changed is
/// written anew, and in it only the cell changed: the rest is as read,
/// quoting and all.
pub fn edit_csv(text: &str, edit: &CsvEdit) -> Result<String, String> {
    let records = csv::parse(text).map_err(|(at, message)| {
        format!(
            "the file cannot be read at line {}: {message}, so it is changed in the text until it can",
            line_of(text, at)
        )
    })?;
    let width = records.first().map_or(0, Vec::len);
    let rows = records.get(1..).unwrap_or_default();
    let row_at = |row: usize| rows.get(row).ok_or_else(gone);
    // A row's text, from its first cell to its line's end
    let line_of_row = |row: &[csv::Cell]| -> Range<usize> {
        let start = row.first().map_or(0, |c| c.at.start);
        let end = row.last().map_or(start, |c| c.at.end);
        let end = text[end..].find('\n').map_or(text.len(), |i| end + i + 1);
        start..end
    };
    let new_row = |cells: &[String]| -> String {
        let mut cells: Vec<String> = cells.iter().map(|c| cell_text(c)).collect();
        cells.resize(width.max(cells.len()), String::new());
        cells.join(",")
    };
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // After `at`, a new line, the file's last line ended first
    let insert = |at: usize, line: &str| -> String {
        let needs = if at == text.len() && !text.is_empty() && !text.ends_with('\n') {
            ending
        } else {
            ""
        };
        splice(text, at..at, &format!("{needs}{line}{ending}"))
    };
    Ok(match edit {
        CsvEdit::SetCell { row, column, value } => {
            let cells = row_at(*row)?;
            if *column >= width.max(cells.len()) {
                return Err(format!("the file has {width} columns"));
            }
            match cells.get(*column) {
                Some(cell) => splice(text, cell.at.clone(), &cell_text(value)),
                // A row shorter than the header: cells added to reach it
                None => {
                    let end = cells.last().map_or(0, |c| c.at.end);
                    let missing = column - cells.len();
                    splice(
                        text,
                        end..end,
                        &format!("{},{}", ",".repeat(missing), cell_text(value)),
                    )
                }
            }
        }
        CsvEdit::AddRow { after, cells } => {
            let at = match after {
                Some(r) => line_of_row(row_at(*r)?).end,
                None => text.len(),
            };
            insert(at, &new_row(cells))
        }
        CsvEdit::RemoveRow { row } => splice(text, line_of_row(row_at(*row)?), ""),
        CsvEdit::CopyRow { row, key } => {
            let cells = row_at(*row)?;
            let range = line_of_row(cells);
            let first = cells.first().ok_or_else(gone)?;
            let line = text[range.clone()].trim_end_matches(['\n', '\r']);
            let copy = format!("{}{}", cell_text(key), &line[first.at.end - range.start..]);
            insert(range.end, &copy)
        }
    })
}

/// What of a `map` block is its geometry, which a map written back from a
/// world replaces: these attributes, and these blocks.
const MAP_ATTRIBUTES: [&str; 13] = [
    "grid",
    "columns",
    "rows",
    "scale",
    "width",
    "height",
    "step",
    "orientation",
    "ambient",
    "fog",
    "tilesets",
    "base",
    "wall_look",
];
const MAP_BLOCKS: [&str; 6] = ["entry", "wall", "terrain", "ground", "region", "site"];

fn geometry(s: &Structure) -> Option<bool> {
    match s {
        Structure::Attribute(a) => MAP_ATTRIBUTES.contains(&a.key.as_str()).then_some(false),
        Structure::Block(b) => MAP_BLOCKS.contains(&b.ident.as_str()).then_some(true),
    }
}

/// A `trigger` block's name.
fn trigger_name(s: &Structure) -> Option<&str> {
    match s {
        Structure::Block(b) if b.ident.as_str() == "trigger" => b.labels.first().map(label_text),
        _ => None,
    }
}

/// A `layer` block's name.
fn layer_name(s: &Structure) -> Option<&str> {
    match s {
        Structure::Block(b) if b.ident.as_str() == "layer" => b.labels.first().map(label_text),
        _ => None,
    }
}

/// What tells a geometry block from another, to keep its comment when it
/// is written back: a terrain's or region's name, or where a wall or entry
/// is, as written, without spaces.
fn geometry_key(s: &Structure) -> Option<String> {
    let b = match s {
        Structure::Block(b) => b,
        // An attribute is told by its name
        Structure::Attribute(a) => return Some(format!("value {}", a.key.as_str())),
    };
    if let Some(label) = b.labels.first() {
        return Some(format!("{} {}", b.ident.as_str(), label_text(label)));
    }
    let at = b
        .body
        .get_attribute("points")
        .or_else(|| b.body.get_attribute("at"))?;
    let written: String = at
        .value
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    Some(format!("{} {written}", b.ident.as_str()))
}

/// A map's block, as it will be with `children` written inside it, after
/// what it holds, and where it is in the file: for `Edit::SetBlock`, so a
/// trigger or a region a recipe made goes inside its map (see Recipes in
/// DSL.md). The index is the block's place among the elements
/// of the file, as an `Edit`'s `at` counts them. The block is formatted as
/// `charming-rpg fmt` formats it if the file was. `None` if the file has no
/// such `map` block.
pub fn map_with(
    text: &str,
    key: &str,
    children: &[String],
) -> Result<Option<(usize, String)>, String> {
    let body = parse(text).map_err(|e| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    })?;
    let Some((index, block)) = body.iter().enumerate().find_map(|(i, s)| match s {
        Structure::Block(b)
            if b.ident.as_str() == "map"
                && b.labels.first().is_some_and(|l| label_text(l) == key) =>
        {
            Some((i, b))
        }
        _ => None,
    }) else {
        return Ok(None);
    };
    let range = block.span().ok_or_else(gone)?;
    let whole = &text[range];
    let close = whole
        .rfind('}')
        .ok_or_else(|| "the map block has no `}`".to_string())?;
    let mut out = whole[..close].trim_end().to_string();
    for child in children {
        out.push_str("\n\n");
        let lines: Vec<String> = child
            .trim_end()
            .lines()
            .map(|l| {
                if l.is_empty() {
                    String::new()
                } else {
                    format!("  {l}")
                }
            })
            .collect();
        out.push_str(&lines.join("\n"));
    }
    out.push_str("\n}");
    if let Err(e) = parse(&out) {
        return Err(format!("the map could not be written: {}", e.message));
    }
    if crate::fmt::format(text) == text {
        out = crate::fmt::format(&out).trim_end().to_string();
    }
    Ok(Some((index, out)))
}

fn map_block<'b>(body: &'b Body, key: &str) -> Option<&'b Block> {
    body.iter().find_map(|s| match s {
        Structure::Block(b)
            if b.ident.as_str() == "map"
                && b.labels.first().is_some_and(|l| label_text(l) == key) =>
        {
            Some(b)
        }
        _ => None,
    })
}

fn label_text(label: &BlockLabel) -> &str {
    match label {
        BlockLabel::String(s) => s.as_str(),
        BlockLabel::Ident(i) => i.as_str(),
    }
}

/// The file with the geometry of its `map "key"` block, its grid, light,
/// fog, entries, walls, terrain, regions and sites, replaced by those of `written`,
/// a `map` block as `map_hcl` writes one (see Exporting a map in
/// docs/engine/maps.md). The rest of the block, its name, description, layers and
/// triggers, and their comments, are kept as written; a wall's comment goes
/// with it. A trigger `written` has, one made on the page, is added, or
/// replaces the block's of that name. `None` if the file has no such block.
pub fn take_map(text: &str, key: &str, written: &str) -> Result<Option<String>, String> {
    take_map_without(text, key, written, &[])
}

/// `take_map`, and the `trigger` blocks named in `removed`, which were
/// taken out in the world, taken out of the block (see Exporting a map in
/// docs/engine/maps.md).
pub fn take_map_without(
    text: &str,
    key: &str,
    written: &str,
    removed: &[String],
) -> Result<Option<String>, String> {
    take_map_removing(text, key, written, removed, &[])
}

/// `take_map_without`, and the `layer` blocks named in `layers_removed`,
/// which were taken out in the world, taken out of the block too.
pub fn take_map_removing(
    text: &str,
    key: &str,
    written: &str,
    removed: &[String],
    layers_removed: &[String],
) -> Result<Option<String>, String> {
    let unreadable = |e: Unreadable| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    };
    let body = parse(text).map_err(unreadable)?;
    let Some(block) = map_block(&body, key) else {
        return Ok(None);
    };
    let new_body = parse(written).map_err(unreadable)?;
    let new_block = map_block(&new_body, key)
        .or_else(|| {
            new_body.iter().find_map(|s| match s {
                Structure::Block(b) if b.ident.as_str() == "map" => Some(b),
                _ => None,
            })
        })
        .ok_or_else(|| "what was written is not a `map` block".to_string())?;
    // The triggers written, which replace those of the same name
    let triggers: Vec<&str> = new_block.body.iter().filter_map(trigger_name).collect();
    let replaced = |s: &Structure| {
        geometry(s)
            .or_else(|| {
                trigger_name(s)
                    .filter(|name| triggers.contains(name) || removed.iter().any(|r| r == name))
                    .map(|_| true)
            })
            .or_else(|| {
                layer_name(s)
                    .filter(|name| layers_removed.iter().any(|r| r == name))
                    .map(|_| true)
            })
    };
    // The comments of what was there, to keep with what is written back
    let mut comments = BTreeMap::new();
    for s in block.body.iter() {
        if let (Some(k), Ok(range)) = (geometry_key(s), span(s)) {
            let start = comment_start(text, range.start);
            let line = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
            if start < line {
                comments.insert(k, text[start..line].to_string());
            }
        }
    }
    // What is written back, as whole lines, attributes and blocks apart
    let (mut attributes, mut blocks) = (String::new(), String::new());
    for s in new_block.body.iter() {
        let Some(is_block) = geometry(s).or_else(|| trigger_name(s).map(|_| true)) else {
            continue;
        };
        // A value which is what it is where nothing is written, and was not
        // written, is left out, as it is not the author's
        if let Structure::Attribute(a) = s {
            let value = squeezed(&a.value.to_string());
            let default = match a.key.as_str() {
                "ambient" => value == "2",
                "fog" => value == "\"off\"",
                _ => false,
            };
            if default && block.body.get_attribute(a.key.as_str()).is_none() {
                continue;
            }
        }
        let range = span(s)?;
        let lines = whole_lines(written, &range);
        let kept = geometry_key(s)
            .and_then(|k| comments.get(&k))
            .cloned()
            .unwrap_or_default();
        let mut shown = written[lines.clone()].to_string();
        // A wall's `stops` is left out where it is the usual, and the wall
        // as it was had none
        if let Structure::Block(b) = s
            && b.ident.as_str() == "wall"
            && let Some(stops) = b.body.get_attribute("stops")
        {
            let was_written = block
                .body
                .iter()
                .filter(|o| geometry_key(o) == geometry_key(s))
                .any(
                    |o| matches!(o, Structure::Block(o) if o.body.get_attribute("stops").is_some()),
                );
            if squeezed(&stops.value.to_string()) == "[\"move\",\"senses\"]" && !was_written {
                let at = stops.span().ok_or_else(gone_text)?;
                let line = whole_lines(written, &at);
                shown = format!(
                    "{}{}",
                    &written[lines.start..line.start.max(lines.start)],
                    &written[line.end.min(lines.end)..lines.end]
                );
            }
        }
        let mut part = format!("{kept}{shown}");
        if !part.ends_with('\n') {
            part.push('\n');
        }
        if is_block {
            blocks.push('\n');
            blocks.push_str(&part);
        } else {
            attributes.push_str(&part);
        }
    }
    // What goes, and where the new goes in: the attributes where the first
    // attribute went, the blocks where the first block went, or after them
    let mut gone = Vec::new();
    let (mut attributes_at, mut blocks_at) = (None, None);
    for s in block.body.iter() {
        let Some(is_block) = replaced(s) else {
            continue;
        };
        let range = span(s)?;
        if !own_lines(text, &range) {
            return Err(format!(
                "the map `{key}` has a {} which shares its lines with another, so it is changed in the text",
                if is_block { "block" } else { "value" }
            ));
        }
        let lines = whole_lines(text, &range);
        let first = if is_block {
            &mut blocks_at
        } else {
            &mut attributes_at
        };
        first.get_or_insert(lines.start);
        gone.push(lines);
    }
    let whole = block.span().ok_or_else(gone_text)?;
    let opened = text[whole.clone()]
        .find('{')
        .map(|i| whole.start + i + 1)
        .ok_or_else(gone_text)?;
    let after_open = text[opened..].find('\n').map_or(opened, |i| opened + i + 1);
    let attributes_at = attributes_at.unwrap_or(after_open);
    let blocks_at = blocks_at.unwrap_or(attributes_at);
    let mut out = String::new();
    let mut at = 0;
    // What went from the end of the block leaves no blank line before its
    // brace, where the file had none
    let tidy_brace = !text.contains("\n\n}");
    let mut inserts = vec![(attributes_at, attributes), (blocks_at, blocks)];
    inserts.sort_by_key(|(i, _)| *i);
    let mut cuts: Vec<(usize, usize, Option<String>)> =
        gone.into_iter().map(|r| (r.start, r.end, None)).collect();
    for (i, t) in inserts {
        cuts.push((i, i, Some(t)));
    }
    // An insert comes before a cut which starts where it goes
    cuts.sort_by_key(|(s, e, t)| (*s, t.is_none(), *e));
    for (start, end, insert) in cuts {
        if start > at {
            push_joined(&mut out, &text[at..start], tidy_brace);
        }
        if let Some(t) = insert {
            push_joined(&mut out, &t, tidy_brace);
        }
        at = at.max(end);
    }
    push_joined(&mut out, &text[at..], tidy_brace);
    if let Err(e) = parse(&out) {
        return Err(format!("the map could not be written back: {}", e.message));
    }
    Ok(Some(if crate::fmt::format(text) == text {
        crate::fmt::format(&out)
    } else {
        out
    }))
}

/// A value as written, without its spaces, to compare.
fn squeezed(value: &str) -> String {
    value.chars().filter(|c| !c.is_whitespace()).collect()
}

fn gone_text() -> String {
    gone()
}

/// The file with the `at` of its `entity "key"` block, or `map`'s, set to
/// `value`, as a door moved in a world is written back (see Exporting a map
/// in docs/engine/maps.md). `None` if the file has no such block with an `at`.
pub fn set_entity_at(text: &str, key: &str, value: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| cannot_change(&e))?;
    let found = body.iter().enumerate().find_map(|(i, s)| match s {
        Structure::Block(b)
            if b.ident.as_str() == "entity"
                && b.labels.first().is_some_and(|l| label_text(l) == key) =>
        {
            b.body
                .iter()
                .position(|s| matches!(s, Structure::Attribute(a) if a.key.as_str() == "at"))
                .map(|j| vec![i, j])
        }
        _ => None,
    });
    let Some(at) = found else {
        return Ok(None);
    };
    edit_hcl(
        text,
        &Edit::SetValue {
            at,
            value: value.to_string(),
        },
    )
    .map(Some)
}

/// The top-level block of this type and first label, and where it is.
fn top_block<'b>(body: &'b Body, ident: &str, key: Option<&str>) -> Option<(usize, &'b Block)> {
    body.iter().enumerate().find_map(|(i, s)| match s {
        Structure::Block(b)
            if b.ident.as_str() == ident
                && key.is_none_or(|k| b.labels.first().is_some_and(|l| label_text(l) == k)) =>
        {
            Some((i, b))
        }
        _ => None,
    })
}

/// The file with the `choices` block of its `entity "key"` replaced by
/// `written`, a `choices` block as the character maker writes one, indented
/// to go in it, or added at the end of the entity if it has none (see
/// For a design in docs/page/making-a-character.md). The rest of the entity, and its
/// comments, are kept as written. `None` if the file has no such entity.
pub fn set_entity_choices(text: &str, key: &str, written: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    })?;
    let Some((_, block)) = top_block(&body, "entity", Some(key)) else {
        return Ok(None);
    };
    let mut written = written.to_string();
    if !written.ends_with('\n') {
        written.push('\n');
    }
    let old = block
        .body
        .iter()
        .find(|s| matches!(s, Structure::Block(b) if b.ident.as_str() == "choices"));
    let out = match old {
        Some(old) => {
            let range = span(old)?;
            if !own_lines(text, &range) {
                return Err(format!(
                    "the choices of `{key}` share their lines with something else, so they are changed in the text"
                ));
            }
            // Its comment stays, as the character maker writes none of its own
            let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
            let lines = whole_lines(text, &range);
            let kept = keep_step_comments(&text[start..lines.end], &written);
            format!("{}{kept}{}", &text[..start], &text[lines.end..])
        }
        None => {
            let whole = block.span().ok_or_else(gone)?;
            let close = text[..whole.end].rfind('}').ok_or_else(gone)?;
            let line = text[..close].rfind('\n').map_or(0, |i| i + 1);
            if !text[line..close].trim().is_empty() {
                return Err(format!(
                    "the entity `{key}` ends on a line with something else, so its choices are added in the text"
                ));
            }
            let blank = if block.body.is_empty() { "" } else { "\n" };
            format!("{}{blank}{written}{}", &text[..line], &text[line..])
        }
    };
    if let Err(e) = parse(&out) {
        return Err(format!("the choices could not be written: {}", e.message));
    }
    Ok(Some(if crate::fmt::format(text) == text {
        crate::fmt::format(&out)
    } else {
        out
    }))
}

/// The file with `name = value` written in its `entity "key"` block, in place
/// of the one written there, or after its other attributes; with no `value`,
/// the one written taken out, as the Party gives a character a value beside its
/// choices (see Given by the GM, in For a design in docs/page/making-a-character.md). `None` if the
/// file has no such entity.
pub fn set_entity_value(
    text: &str,
    key: &str,
    name: &str,
    value: Option<&str>,
) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| cannot_change(&e))?;
    let Some((i, block)) = top_block(&body, "entity", Some(key)) else {
        return Ok(None);
    };
    let at = block
        .body
        .iter()
        .position(|s| matches!(s, Structure::Attribute(a) if a.key.as_str() == name));
    let edit = match (at, value) {
        (Some(j), Some(v)) => Edit::SetValue {
            at: vec![i, j],
            value: v.to_string(),
        },
        (None, Some(v)) => Edit::AddAttribute {
            at: vec![i],
            key: name.to_string(),
            value: v.to_string(),
        },
        (Some(j), None) => Edit::Remove { at: vec![i, j] },
        (None, None) => return Ok(Some(text.to_string())),
    };
    edit_hcl(text, &edit).map(Some)
}

/// The file with `written`, a whole block, put after its `entity "key"`
/// block with a line between, as an item the Party gives a character is
/// written after it. `None` if the file has no such entity.
pub fn add_after_entity(text: &str, key: &str, written: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| cannot_change(&e))?;
    let Some((_, block)) = top_block(&body, "entity", Some(key)) else {
        return Ok(None);
    };
    let whole = block.span().ok_or_else(gone)?;
    let end = whole_lines(text, &whole).end;
    let mut written = written.trim_end().to_string();
    written.push('\n');
    let out = format!("{}\n{written}{}", &text[..end], &text[end..]);
    if let Err(e) = parse(&out) {
        return Err(format!("the block could not be written: {}", e.message));
    }
    Ok(Some(if crate::fmt::format(text) == text {
        crate::fmt::format(&out)
    } else {
        out
    }))
}

/// The file with its `entity "key"` block taken out, with its comment, as
/// the Party takes back an item it gave. `None` if the file has no such
/// entity.
pub fn remove_entity(text: &str, key: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| cannot_change(&e))?;
    let Some((i, _)) = top_block(&body, "entity", Some(key)) else {
        return Ok(None);
    };
    edit_hcl(text, &Edit::Remove { at: vec![i] }).map(Some)
}

/// Why a file which cannot be read is not changed by a form.
fn cannot_change(e: &Unreadable) -> String {
    format!(
        "the file cannot be read at line {}: {}, so it is changed in the text until it can",
        e.line, e.message
    )
}

/// One of the game's own blocks at the top of a file, as written, for a
/// Content Layer to change (see Content Layers in docs/dsl/content-layers.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TopBlock {
    pub name: String,
    pub file: String,
    /// The line it starts on, from 1.
    pub line: usize,
    pub text: String,
}

/// The blocks of `kind` at the top of these files, by name, in path order,
/// e.g. each `entity_type`; an entity's `map` blocks are entities too.
pub fn top_blocks(files: &[(&str, &str)], kind: &str) -> Vec<TopBlock> {
    let mut sorted: Vec<&(&str, &str)> = files
        .iter()
        .filter(|(p, _)| crate::is_content_file(p))
        .collect();
    sorted.sort_by_key(|(p, _)| *p);
    let mut out = Vec::new();
    for (path, text) in sorted {
        let Ok(body) = hcl_edit::parser::parse_body(text) else {
            continue;
        };
        for b in body.blocks() {
            let ident = b.ident.as_str();
            if ident != kind && !(kind == "entity" && ident == "map") {
                continue;
            }
            let (Some(label), Some(span)) = (b.labels.first(), b.span()) else {
                continue;
            };
            let name = match label {
                BlockLabel::Ident(i) => i.as_str().to_string(),
                BlockLabel::String(s) => s.value().to_string(),
            };
            out.push(TopBlock {
                name,
                file: (*path).to_string(),
                line: text[..span.start].matches('\n').count() + 1,
                text: text.get(span).unwrap_or_default().to_string(),
            });
        }
    }
    out
}

/// The file with its scenario's `name` set to `name`, as a design made from
/// a scenario takes the design's own (see Designs in docs/API.md); `None`
/// if the file has no `scenario` block.
pub fn set_scenario_name(text: &str, name: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    })?;
    let Some((i, block)) = top_block(&body, "scenario", None) else {
        return Ok(None);
    };
    let at = block
        .body
        .iter()
        .position(|s| matches!(s, Structure::Attribute(a) if a.key.as_str() == "name"));
    let edit = match at {
        Some(j) => Edit::SetValue {
            at: vec![i, j],
            value: quoted(name),
        },
        None => Edit::AddAttribute {
            at: vec![i],
            key: "name".into(),
            value: quoted(name),
        },
    };
    edit_hcl(text, &edit).map(Some)
}

/// The file with its scenario's id, the `scenario` block's label, set to
/// `id`, as a design copied from a scenario takes an id of its own, so it
/// can be published beside the original (see Published scenarios in docs/server/api-server.md); `None` if the file has no `scenario` block with a label.
pub fn set_scenario_id(text: &str, id: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    })?;
    let Some((_, block)) = top_block(&body, "scenario", None) else {
        return Ok(None);
    };
    let Some(span) = block.labels.first().and_then(|l| l.span()) else {
        return Ok(None);
    };
    let mut out = text.to_string();
    out.replace_range(span, &format!("{id:?}"));
    Ok(Some(out))
}

/// The file with `key` added to its scenario's `players`, after the others,
/// or `player = x` made `players = [x, key]`, or `players = [key]` added
/// if it has neither. Unchanged if it plays `key` already; `None` if the
/// file has no `scenario` block.
pub fn add_player(text: &str, key: &str) -> Result<Option<String>, String> {
    let body = parse(text).map_err(|e| {
        format!(
            "the file cannot be read at line {}: {}, so it is changed in the text until it can",
            e.line, e.message
        )
    })?;
    let Some((i, block)) = top_block(&body, "scenario", None) else {
        return Ok(None);
    };
    let found = block.body.iter().enumerate().find_map(|(j, s)| match s {
        Structure::Attribute(a) if matches!(a.key.as_str(), "player" | "players") => {
            Some((j, a.key.as_str().to_string(), a.value.to_string()))
        }
        _ => None,
    });
    let edit = match found {
        None => Edit::AddAttribute {
            at: vec![i],
            key: "players".into(),
            value: format!("[{key}]"),
        },
        Some((j, which, value)) => match add_to_players(text, key, block, i, j, &which, &value)? {
            Players::Edit(edit) => edit,
            Players::Text(out) => return Ok(Some(out)),
        },
    };
    edit_hcl(text, &edit).map(Some)
}

/// What adding a player to a scenario which has some comes to: an edit of
/// its `players`, or the file as it is to be.
enum Players {
    Edit(Edit),
    Text(String),
}

/// What adding `key` to a scenario which has `player` or `players`, as `value`, comes to, with the `player` or `players` at `j` of its `block`, which is at `i`.
fn add_to_players(
    text: &str,
    key: &str,
    block: &Block,
    i: usize,
    j: usize,
    which: &str,
    value: &str,
) -> Result<Players, String> {
    let value = value.trim();
    let mut names: Vec<String> = if which == "player" {
        vec![value.to_string()]
    } else {
        let inner = value
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .ok_or_else(|| {
                "the scenario's `players` is not a list as written, so it is changed in the text"
                    .to_string()
            })?;
        inner
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .collect()
    };
    let bare = |n: &str| n.strip_prefix("entity.").unwrap_or(n).to_string();
    if names.iter().any(|n| bare(n) == key) {
        return Ok(Players::Text(text.to_string()));
    }
    names.push(key.to_string());
    let list = format!("[{}]", names.join(", "));
    if which == "player" {
        // `player` becomes `players`, in the same place
        let s = block.body.iter().nth(j).ok_or_else(gone)?;
        let range = span(s)?;
        let out = format!(
            "{}players = {list}{}",
            &text[..range.start],
            &text[range.end..]
        );
        return Ok(Players::Text(if crate::fmt::format(text) == text {
            crate::fmt::format(&out)
        } else {
            out
        }));
    }
    Ok(Players::Edit(Edit::SetValue {
        at: vec![i, j],
        value: list,
    }))
}

/// Each step of `written` given the comment above the same step in `old`,
/// by its level and its id, where `written` has none of its own: what the
/// dice showed, or a designer's note, is kept when the choices are written
/// again from a draft which does not know them.
fn keep_step_comments(old: &str, written: &str) -> String {
    let step_of = |line: &str, level: usize| -> Option<(usize, String)> {
        let rest = line.trim_start().strip_prefix("step \"")?;
        Some((level, rest.split('"').next()?.to_string()))
    };
    let is_comment = |line: &str| {
        let t = line.trim_start();
        t.starts_with('#') || t.starts_with("//")
    };
    let mut comments: BTreeMap<(usize, String), Vec<String>> = BTreeMap::new();
    let mut level = 0;
    let mut above: Vec<String> = Vec::new();
    for line in old.lines() {
        if line.trim_start().starts_with("level {") {
            level += 1;
        }
        if is_comment(line) {
            above.push(line.trim_start().to_string());
            continue;
        }
        if let Some(k) = step_of(line, level)
            && !above.is_empty()
        {
            comments.insert(k, std::mem::take(&mut above));
        }
        above.clear();
    }
    let mut out = String::new();
    let mut level = 0;
    let mut last_comment = false;
    for line in written.lines() {
        if line.trim_start().starts_with("level {") {
            level += 1;
        }
        if !last_comment
            && let Some(k) = step_of(line, level)
            && let Some(kept) = comments.get(&k)
        {
            let indent = &line[..line.len() - line.trim_start().len()];
            for c in kept {
                out.push_str(indent);
                out.push_str(c);
                out.push('\n');
            }
        }
        last_comment = is_comment(line);
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The index of lines says the line of every place as counting does.
    #[test]
    fn lines_are_found_as_they_are_counted() {
        for text in ["", "a", "\n", "a\nbb\n\nccc", "a\r\nb\n"] {
            let lines = Lines::of(text);
            for at in 0..=text.len() + 2 {
                assert_eq!(lines.line(at), line_of(text, at), "at {at} of {text:?}");
            }
        }
    }
}
