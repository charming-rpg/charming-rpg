//! Prose: text which is read, with a few marks (see A few marks in prose in
//! DSL.md). One reader of them, whatever the game system, which gives blocks
//! of spans; `plain` is the same text with the marks taken out; `escape`
//! writes a worked-out value into prose as text; `warnings` says what is
//! left open. The page's `prose.js` reads the same cases
//! (`tests/prose_cases.json`).

use serde::{Deserialize, Serialize};

/// A paragraph, a list or a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    P(Vec<Span>),
    Ul(Vec<Vec<Span>>),
    Table(Table),
}

/// A run of text with the same marks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strong: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub em: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    pub align: Vec<Align>,
    pub head: Vec<Vec<Span>>,
    pub rows: Vec<Vec<Vec<Span>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    Center,
    Right,
}

/// The blocks `text` reads as.
pub fn read(text: &str) -> Vec<Block> {
    Reader::default().blocks(text)
}

/// The text with the marks taken out: paragraphs a blank line apart, a list's
/// items each on a line with `- `, a table's rows each on a line, its cells
/// apart by ` | `.
pub fn plain(text: &str) -> String {
    read(text)
        .iter()
        .map(|b| match b {
            Block::P(spans) => plain_spans(spans),
            Block::Ul(items) => items
                .iter()
                .map(|i| format!("- {}", plain_spans(i)))
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Table(t) => std::iter::once(&t.head)
                .chain(t.rows.iter())
                .map(|row| {
                    row.iter()
                        .map(|c| plain_spans(c))
                        .collect::<Vec<_>>()
                        .join(" | ")
                })
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn plain_spans(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

/// A worked-out value as text in prose: its marks are not marks. A `-` is
/// escaped only where it would start a list item.
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut line_start = true;
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '|' | '\\' => {
                out.push('\\');
                out.push(c);
                line_start = false;
            }
            '-' if line_start && matches!(chars.peek(), Some(' ') | None) => {
                out.push_str("\\-");
                line_start = false;
            }
            '\n' => {
                out.push(c);
                line_start = true;
            }
            c if c.is_whitespace() => out.push(c),
            c => {
                out.push(c);
                line_start = false;
            }
        }
    }
    out
}

/// What is left open in `text`, each said once, in the order found.
pub fn warnings(text: &str) -> Vec<String> {
    let mut r = Reader::default();
    r.blocks(text);
    r.warnings
}

/// Whether a name or a label has what would be a mark in prose, though it is
/// shown as written: a `**`, or a line starting `- ` or `|`.
pub fn has_marks(text: &str) -> bool {
    text.contains("**")
        || text
            .lines()
            .any(|l| l.trim().starts_with("- ") || l.trim().starts_with('|'))
}

#[derive(Default)]
struct Reader {
    warnings: Vec<String>,
}

impl Reader {
    fn warn(&mut self, message: String) {
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn blocks(&mut self, text: &str) -> Vec<Block> {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut blocks = Vec::new();
        let mut para: Vec<&str> = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            if line.is_empty() {
                self.flush(&mut para, &mut blocks);
                i += 1;
            } else if line.starts_with("- ") {
                self.flush(&mut para, &mut blocks);
                let mut items = Vec::new();
                while i < lines.len() && lines[i].starts_with("- ") {
                    items.push(self.inline(lines[i][2..].trim()));
                    i += 1;
                }
                blocks.push(Block::Ul(items));
            } else if line.starts_with('|') && lines.get(i + 1).is_some_and(|l| is_divider(l)) {
                self.flush(&mut para, &mut blocks);
                let head: Vec<&str> = cells(line);
                let align = cells(lines[i + 1])
                    .iter()
                    .map(|c| {
                        let c = c.trim();
                        match (c.starts_with(':'), c.ends_with(':')) {
                            (true, true) => Align::Center,
                            (false, true) => Align::Right,
                            _ => Align::Left,
                        }
                    })
                    .chain(std::iter::repeat(Align::Left))
                    .take(head.len())
                    .collect();
                let head: Vec<Vec<Span>> = head.iter().map(|c| self.inline(c.trim())).collect();
                i += 2;
                let mut rows = Vec::new();
                while i < lines.len() && lines[i].starts_with('|') {
                    let mut row: Vec<Vec<Span>> = cells(lines[i])
                        .iter()
                        .map(|c| self.inline(c.trim()))
                        .collect();
                    if row.len() > head.len() {
                        self.warn(format!(
                            "a table's row has {} cells, its header {}",
                            row.len(),
                            head.len()
                        ));
                    }
                    row.resize(head.len(), Vec::new());
                    rows.push(row);
                    i += 1;
                }
                blocks.push(Block::Table(Table { align, head, rows }));
            } else {
                if line.starts_with('|') {
                    self.warn("a table needs a row of `---` under its header".into());
                }
                para.push(line);
                i += 1;
            }
        }
        self.flush(&mut para, &mut blocks);
        blocks
    }

    fn flush(&mut self, para: &mut Vec<&str>, blocks: &mut Vec<Block>) {
        if !para.is_empty() {
            let spans = self.inline(&para.join(" "));
            blocks.push(Block::P(spans));
            para.clear();
        }
    }

    fn inline(&mut self, text: &str) -> Vec<Span> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        self.spans(&chars, false, false, &mut out);
        // Next to each other with the same marks, they are one
        let mut merged: Vec<Span> = Vec::new();
        for s in out {
            match merged.last_mut() {
                Some(last) if last.strong == s.strong && last.em == s.em => {
                    last.text.push_str(&s.text);
                }
                _ => merged.push(s),
            }
        }
        merged
    }

    fn spans(&mut self, chars: &[char], strong: bool, em: bool, out: &mut Vec<Span>) {
        let push = |c: &str, out: &mut Vec<Span>| {
            out.push(Span {
                text: c.into(),
                strong,
                em,
            })
        };
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\\' && chars.get(i + 1).is_some_and(|n| "*|-\\".contains(*n)) {
                push(&chars[i + 1].to_string(), out);
                i += 2;
            } else if c == '*' && chars.get(i + 1) == Some(&'*') {
                match closer(chars, i + 2, true) {
                    Some(j) if !strong => {
                        self.spans(&chars[i + 2..j], true, em, out);
                        i = j + 2;
                    }
                    found => {
                        if found.is_none() {
                            self.warn("a `**` is left open".into());
                        }
                        push("**", out);
                        i += 2;
                    }
                }
            } else if c == '*' {
                match closer(chars, i + 1, false) {
                    Some(j) if !em => {
                        self.spans(&chars[i + 1..j], strong, true, out);
                        i = j + 1;
                    }
                    _ => {
                        push("*", out);
                        i += 1;
                    }
                }
            } else {
                push(&c.to_string(), out);
                i += 1;
            }
        }
    }
}

/// Where the mark opened just before `from` is closed: a `**` (or a `*`) not
/// escaped, with something other than a space before it, and the opener
/// followed by something other than a space. A `**` is no closer of a `*`.
fn closer(chars: &[char], from: usize, double: bool) -> Option<usize> {
    if chars.get(from).is_none_or(|c| c.is_whitespace()) {
        return None;
    }
    let mut j = from;
    while j < chars.len() {
        match chars[j] {
            '\\' if chars.get(j + 1).is_some_and(|n| "*|-\\".contains(*n)) => j += 2,
            '*' if chars.get(j + 1) == Some(&'*') => {
                if double && j > from && !chars[j - 1].is_whitespace() {
                    // In a run of three, the last two close the `**`, the
                    // first an emphasis inside it: `***x***`
                    return Some(if chars.get(j + 2) == Some(&'*') {
                        j + 1
                    } else {
                        j
                    });
                }
                j += 2;
            }
            '*' => {
                if !double && j > from && !chars[j - 1].is_whitespace() {
                    return Some(j);
                }
                j += 1;
            }
            _ => j += 1,
        }
    }
    None
}

/// A row of `---` cells, which makes the line above a table's header.
fn is_divider(line: &str) -> bool {
    line.starts_with('|')
        && !cells(line).is_empty()
        && cells(line).iter().all(|c| {
            let c = c.trim();
            let c = c.strip_prefix(':').unwrap_or(c);
            let c = c.strip_suffix(':').unwrap_or(c);
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
}

/// The cells of a table's line, split at each `|` not escaped, with no bar
/// needed at its end.
fn cells(line: &str) -> Vec<&str> {
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut out = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '|' {
            out.push(&line[start..at]);
            start = at + 1;
        }
    }
    let last = &line[start..];
    if !last.trim().is_empty() {
        out.push(last);
    }
    out
}
