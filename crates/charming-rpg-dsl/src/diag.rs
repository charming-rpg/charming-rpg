//! Source files, spans and diagnostics, with rendering in the form
//! `file:line:column: error: message`, followed by the source line.

use serde::{Deserialize, Serialize};

/// A byte range in one source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub file: u32,
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(file: u32, range: std::ops::Range<usize>) -> Self {
        Span {
            file,
            start: u32::try_from(range.start).unwrap_or(u32::MAX),
            end: u32::try_from(range.end).unwrap_or(u32::MAX),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    /// The path as it should be shown to authors.
    pub path: String,
    pub text: String,
    /// The text as it was written, for a file a patch changed, whose `text`
    /// is the text as patched (see Content Layers in docs/dsl/content-layers.md). Neither this
    /// nor `pieces` is in the browser's module, which says no file's lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub written: Option<String>,
    /// For a file a patch changed, where each piece of its `text` was
    /// written: in this file, or in the patch, so what is said of it names
    /// the file and line it was written at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub pieces: Vec<Piece>,
}

impl SourceFile {
    /// The text as it was written, which lines and columns count.
    pub fn as_written(&self) -> &str {
        self.written.as_deref().unwrap_or(&self.text)
    }
}

/// A piece of a patched file's text, and where it was written: `len` bytes
/// from `at` in the patched text were written at `from` in file `file`, as
/// that file was written. A piece the patch added of its own, such as a
/// line break, is `said`: all of it is said to be at `from`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub at: u32,
    pub len: u32,
    pub file: u32,
    pub from: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub said: bool,
}

/// All source files of a game system and scenario, so spans can be shown as
/// file, line and column.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceMap {
    pub files: Vec<SourceFile>,
    /// Where each file's lines start, found once, for `location`.
    #[serde(skip)]
    line_starts: LineIndex,
}

/// A cache of `SourceMap::location`'s, which is no part of what a map is:
/// all caches are equal, and a copy starts empty.
#[derive(Default)]
struct LineIndex(std::sync::OnceLock<Vec<Vec<u32>>>);

impl Clone for LineIndex {
    fn clone(&self) -> Self {
        LineIndex::default()
    }
}

impl PartialEq for LineIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for LineIndex {}

impl std::fmt::Debug for LineIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LineIndex")
    }
}

/// The byte offset each line of `text` starts at, the first being 0.
fn line_starts(text: &str) -> Vec<u32> {
    std::iter::once(0)
        .chain(
            text.match_indices('\n')
                .map(|(i, _)| u32::try_from(i + 1).unwrap_or(u32::MAX)),
        )
        .collect()
}

/// A position in a source file, counting lines and columns from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location<'a> {
    pub path: &'a str,
    pub line: usize,
    pub column: usize,
    pub line_text: &'a str,
}

impl SourceMap {
    pub fn add(&mut self, path: String, text: String) -> u32 {
        self.files.push(SourceFile {
            path,
            text,
            written: None,
            pieces: Vec::new(),
        });
        self.line_starts = LineIndex::default();
        u32::try_from(self.files.len() - 1).unwrap_or(u32::MAX)
    }

    pub fn file(&self, id: u32) -> Option<&SourceFile> {
        self.files.get(id as usize)
    }

    /// Where an offset in a file's text was written: there, or for a file
    /// a patch changed, in the file or the patch its piece came from. The
    /// browser's module has no patched file, so it is where it is there.
    #[cfg(target_arch = "wasm32")]
    pub fn written_at(&self, file: u32, offset: usize) -> (u32, usize) {
        (file, offset)
    }

    /// Where an offset in a file's text was written: there, or for a file
    /// a patch changed, in the file or the patch its piece came from.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn written_at(&self, file: u32, offset: usize) -> (u32, usize) {
        let Some(f) = self.file(file) else {
            return (file, offset);
        };
        let Ok(at) = u32::try_from(offset) else {
            return (file, offset);
        };
        // The piece it is in, or for the end of the text, the last
        match f
            .pieces
            .iter()
            .find(|p| p.at <= at && at < p.at + p.len)
            .or_else(|| f.pieces.last().filter(|p| at >= p.at + p.len))
        {
            Some(p) if p.said => (p.file, p.from as usize),
            Some(p) => (p.file, (p.from + (at - p.at).min(p.len)) as usize),
            None => (file, offset),
        }
    }

    pub fn location(&self, span: Span) -> Option<Location<'_>> {
        let (id, offset) = self.written_at(span.file, span.start as usize);
        let file = self.file(id)?;
        let text = file.as_written();
        // A span cut inside a character, as one moved through a patch may be,
        // is placed at the start of the character
        let mut offset = offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        // A binary search of the lines, not a count from the top of the file
        // for each diagnostic. A file changed since is counted afresh.
        let starts = self.line_starts.0.get_or_init(|| {
            self.files
                .iter()
                .map(|f| line_starts(f.as_written()))
                .collect()
        });
        let fresh;
        let starts = match starts.get(id as usize) {
            Some(s) if s.last().is_none_or(|l| *l as usize <= text.len()) => s,
            _ => {
                fresh = line_starts(text);
                &fresh
            }
        };
        let index = starts.partition_point(|s| *s as usize <= offset) - 1;
        let line = index + 1;
        let line_start = starts[index] as usize;
        let line_end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
        let column = text[line_start..offset].chars().count() + 1;
        Some(Location {
            path: &file.path,
            line,
            column,
            line_text: &text[line_start..line_end],
        })
    }

    /// A name given to two blocks: where it is given again, and, if it is
    /// known, where it was first.
    pub fn defined_twice(
        &self,
        noun: &str,
        name: &str,
        again: Option<Span>,
        first: Option<Span>,
    ) -> Diagnostic {
        let help = match first.and_then(|s| self.location(s)) {
            Some(at) => format!(
                "it is first defined at {}:{}; give each {noun} a name of its own, or remove one",
                at.path, at.line
            ),
            None => format!("give each {noun} a name of its own, or remove one"),
        };
        Diagnostic::new(again, format!("{noun} `{name}` is defined more than once")).with_help(help)
    }

    /// Converts a 1-based line and column into a span of one character.
    pub fn span_at(&self, file: u32, line: usize, column: usize) -> Span {
        let text = self.file(file).map_or("", |f| f.text.as_str());
        let mut offset = 0;
        for (index, l) in text.split_inclusive('\n').enumerate() {
            if index + 1 == line {
                let col_offset: usize = l
                    .chars()
                    .take(column.saturating_sub(1))
                    .map(char::len_utf8)
                    .sum();
                offset += col_offset;
                break;
            }
            offset += l.len();
        }
        Span::new(file, offset..offset + 1)
    }

    /// The source text a span covers.
    pub fn text(&self, span: Span) -> Option<&str> {
        let file = self.file(span.file)?;
        file.text.get(span.start as usize..span.end as usize)
    }

    pub fn render(&self, diagnostic: &Diagnostic) -> String {
        self.render_as(diagnostic, "error")
    }

    /// As `render`, for something which may be meant.
    pub fn render_warning(&self, diagnostic: &Diagnostic) -> String {
        self.render_as(diagnostic, "warning")
    }

    fn render_as(&self, diagnostic: &Diagnostic, level: &str) -> String {
        let mut out = String::new();
        match diagnostic
            .span
            .and_then(|s| self.location(s).map(|l| (s, l)))
        {
            Some((span, loc)) => {
                out.push_str(&format!(
                    "{}:{}:{}: {level}: {}\n",
                    loc.path, loc.line, loc.column, diagnostic.message
                ));
                let gutter = loc.line.to_string().len();
                out.push_str(&format!("{:gutter$} |\n", ""));
                out.push_str(&format!("{} | {}\n", loc.line, loc.line_text));
                let width = (span.end.saturating_sub(span.start) as usize)
                    .clamp(1, loc.line_text.len().saturating_sub(loc.column - 1).max(1));
                out.push_str(&format!(
                    "{:gutter$} | {}{}\n",
                    "",
                    " ".repeat(loc.column - 1),
                    "^".repeat(width)
                ));
            }
            None if level == "error" => {
                out.push_str(&format!("Error: {}\n", diagnostic.message));
            }
            None => out.push_str(&format!("{level}: {}\n", diagnostic.message)),
        }
        if let Some(help) = &diagnostic.help {
            out.push_str(&format!("  = help: {help}\n"));
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn new(span: Option<Span>, message: impl Into<String>) -> Self {
        Diagnostic {
            span,
            message: message.into(),
            help: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

/// The closest of `candidates` to `name`, for "did you mean" suggestions.
pub fn closest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let length = name.chars().count();
    let limit = if length <= 3 { 1 } else { (length / 3).max(2) };
    candidates
        .into_iter()
        .map(|c| (edit_distance(&name.to_lowercase(), &c.to_lowercase()), c))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c)
}

/// What helps with a name which is not among `candidates`: the closest, if
/// one is near, else what there is, of the `kind` they are, e.g. "the
/// attributes of a being are: ...". A long list is cut short.
pub fn unknown_help<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
    kind: &str,
) -> String {
    const SHOWN: usize = 12;
    let mut names: Vec<&str> = candidates.into_iter().collect();
    names.sort_unstable();
    names.dedup();
    if let Some(c) = closest(name, names.iter().copied()) {
        return format!("did you mean `{c}`?");
    }
    match names.len() {
        0 => format!("there are no {kind}"),
        n if n > SHOWN => format!(
            "the {kind} are: {}, and {} more",
            names[..SHOWN].join(", "),
            n - SHOWN
        ),
        _ => format!("the {kind} are: {}", names.join(", ")),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            current.push(
                (previous[j] + cost)
                    .min(previous[j + 1] + 1)
                    .min(current[j] + 1),
            );
        }
        previous = current;
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_count_lines_and_columns_from_one() {
        let mut map = SourceMap::default();
        let file = map.add("a.charmrpg".into(), "one\ntwo three\n".into());
        let loc = map.location(Span::new(file, 8..13)).unwrap();
        assert_eq!((loc.line, loc.column, loc.line_text), (2, 5, "two three"));
        assert_eq!(map.span_at(file, 2, 5), Span::new(file, 8..9));
    }

    #[test]
    fn suggests_close_names() {
        assert_eq!(closest("STRR", ["STR", "INT", "BNK"]), Some("STR"));
        assert_eq!(closest("creture", ["creature", "item"]), Some("creature"));
        assert_eq!(closest("xyz", ["creature"]), None);
    }
}
