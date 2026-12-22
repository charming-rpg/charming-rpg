//! `charming-rpg fmt`: lays out DSL files in a standard way (see Errors in game terms
//! in docs/dsl/errors.md). Indentation is two spaces per level of `{` and `[`, the `=` of
//! consecutive arguments in a block are lined up, spacing within lines is
//! tidied (see `tidy`), trailing spaces are removed and runs of blank lines
//! become one. Text in quotes, comments and heredoc text are kept as they are.

use crate::scan::Scanner;

/// What a line of source contains, as far as layout is concerned.
struct Line {
    /// The line without its indentation.
    text: String,
    /// Nesting depth at the start of the line.
    depth: usize,
    /// Whether the line is inside a heredoc, and must be left exactly as is.
    verbatim: bool,
    /// For `key = value` lines, the length of the key.
    key_len: Option<usize>,
}

/// Formats DSL source text.
pub fn format(source: &str) -> String {
    let lines = analyse(source);
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        // A run of `key = value` lines at the same depth is aligned together.
        if lines[i].key_len.is_some() {
            let depth = lines[i].depth;
            let mut j = i;
            while j < lines.len() && lines[j].key_len.is_some() && lines[j].depth == depth {
                j += 1;
            }
            let width = lines[i..j]
                .iter()
                .filter_map(|l| l.key_len)
                .max()
                .unwrap_or(0);
            for line in &lines[i..j] {
                let key_len = line.key_len.unwrap_or(0);
                let (key, rest) = line.text.split_at(key_len);
                let value = rest.trim_start().trim_start_matches('=').trim_start();
                out.push(format!("{}{key:width$} = {value}", "  ".repeat(depth)));
            }
            i = j;
            continue;
        }
        let line = &lines[i];
        if line.verbatim {
            out.push(line.text.clone());
        } else if line.text.is_empty() {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
        } else {
            out.push(format!("{}{}", "  ".repeat(line.depth), line.text));
        }
        i += 1;
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    while out.first().is_some_and(String::is_empty) {
        out.remove(0);
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// A comment not written as the conventions say (see Write comments as
/// terraform-docs reads them in docs/SCENARIO_DESIGN.md): its line, from 1,
/// and what to do. These are warnings, which `charming-rpg fmt --check` gives
/// beside what is not formatted, and which change nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentWarning {
    pub line: usize,
    pub message: String,
}

/// What a line is, for the comment conventions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blank,
    /// A comment starting `#`, or `##` for a section's heading.
    Comment {
        heading: bool,
    },
    /// A line which opens a block, e.g. `rule "bonk" {`.
    Opens,
    Other,
}

/// Where comments are not written as the conventions say: a file with no
/// comment first, saying what it holds; a comment written with `//` or
/// `/* */`; and a `#` comment set apart by a blank line from the block below
/// it, which goes with no block. A comment set apart is meant when it heads
/// a section of blocks, written `##`, or is the file's first.
pub fn comment_warnings(source: &str) -> Vec<CommentWarning> {
    let mut scanner = Scanner::new();
    let mut kinds = Vec::new();
    let mut out = Vec::new();
    for (n, raw) in source.lines().enumerate() {
        if scanner.heredoc_line(raw).is_some() {
            kinds.push(Kind::Other);
            continue;
        }
        let text = raw.trim();
        let in_code = scanner.in_code();
        scanner.scan(text);
        let kind = if !in_code {
            Kind::Other
        } else if text.is_empty() {
            Kind::Blank
        } else if text.starts_with("//") || text.starts_with("/*") {
            out.push(CommentWarning {
                line: n + 1,
                message: "write comments with `#`, so every file reads alike".into(),
            });
            Kind::Comment { heading: false }
        } else if let Some(rest) = text.strip_prefix('#') {
            Kind::Comment {
                heading: rest.starts_with('#'),
            }
        } else if opens_block(text) {
            Kind::Opens
        } else {
            Kind::Other
        };
        kinds.push(kind);
    }
    match kinds.iter().position(|k| *k != Kind::Blank) {
        Some(first) if matches!(kinds[first], Kind::Comment { .. }) => {}
        Some(_) => out.push(CommentWarning {
            line: 1,
            message: "this file starts with no comment saying what it holds: begin it with one, e.g. `# Actions: ...`".into(),
        }),
        None => {}
    }
    // Each run of comments after the first, set apart by blank lines from a
    // block below it
    let mut first = true;
    let mut i = 0;
    while i < kinds.len() {
        let Kind::Comment { heading } = kinds[i] else {
            if kinds[i] != Kind::Blank {
                first = false;
            }
            i += 1;
            continue;
        };
        let start = i;
        while i < kinds.len() && matches!(kinds[i], Kind::Comment { .. }) {
            i += 1;
        }
        let mut next = i;
        while next < kinds.len() && kinds[next] == Kind::Blank {
            next += 1;
        }
        if !first && !heading && next > i && kinds.get(next) == Some(&Kind::Opens) {
            out.push(CommentWarning {
                line: start + 1,
                message: "this comment is set apart from the block below it by a blank line, so it goes with no block: put it directly above the block, or start it `##` if it heads a section".into(),
            });
        }
        first = false;
    }
    out.sort_by_key(|w| w.line);
    out
}

/// Whether a line of code opens a block: a name, its labels, and `{`, with
/// no `=` before it, e.g. `effect "change" {`.
fn opens_block(text: &str) -> bool {
    let Some(head) = text.strip_suffix('{') else {
        return false;
    };
    let mut words = head.split_whitespace();
    words.next().is_some_and(|w| {
        w.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }) && words.all(|w| {
        (w.starts_with('"') && w.ends_with('"'))
            || w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn analyse(source: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut scanner = Scanner::new();

    for raw in source.lines() {
        if let Some(done) = scanner.heredoc_line(raw) {
            lines.push(Line {
                text: if done {
                    raw.trim().to_string()
                } else {
                    raw.trim_end().to_string()
                },
                depth: scanner.depth(),
                // The closing marker is indented like the code around it.
                verbatim: !done,
                key_len: None,
            });
            continue;
        }
        // A line which starts in quotes is text, kept as written, spaces and
        // all, as is the end of one which leaves them open
        let starts_in_string = scanner.in_string();
        let text = if starts_in_string {
            raw
        } else {
            raw.trim_start()
        };
        let starts_in_code = scanner.in_code();
        // A line starting with a closer is indented at the outer depth.
        let leading_closers = if starts_in_code {
            text.chars().take_while(|c| *c == '}' || *c == ']').count()
        } else {
            0
        };
        let line_depth = scanner.depth().saturating_sub(leading_closers);
        scanner.scan(text);
        let text = if scanner.in_string() {
            text
        } else {
            text.trim_end()
        };
        let text = if starts_in_code {
            tidy(text)
        } else {
            text.to_string()
        };
        let key_len = if starts_in_code {
            attribute_key(&text)
        } else {
            None
        };
        lines.push(Line {
            text,
            depth: line_depth,
            verbatim: starts_in_string || (!starts_in_code && scanner.in_string()),
            key_len,
        });
    }
    lines
}

/// Tidies spacing within a line of code which starts outside quotes: runs of
/// spaces become one, there are no spaces just inside `[ ]` and `( )`, a
/// space follows each comma and comes before `{`, and comparison and logical
/// operators have a space on each side. Text in quotes (including any
/// `${...}` inside it) and comments are left alone.
fn tidy(line: &str) -> String {
    const OPERATORS: &[&str] = &["==", "!=", "<=", ">=", "&&", "||"];
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    let trim_end = |out: &mut String| {
        while out.ends_with(' ') {
            out.pop();
        }
    };
    let space = |out: &mut String| {
        if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('[') && !out.ends_with('(') {
            out.push(' ');
        }
    };
    while k < chars.len() {
        let c = chars[k];
        let next = chars.get(k + 1).copied();
        // Quoted text, to its closing quote, including interpolations.
        if c == '"' {
            let end = closing_quote(&chars, k);
            out.extend(&chars[k..end]);
            k = end;
            continue;
        }
        // Comments and heredocs run to the end of the line.
        if c == '#' || (c == '/' && next == Some('/')) || (c == '<' && next == Some('<')) {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.extend(&chars[k..]);
            break;
        }
        let pair: String = chars[k..chars.len().min(k + 2)].iter().collect();
        if OPERATORS.contains(&pair.as_str()) {
            trim_end(&mut out);
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&pair);
            out.push(' ');
            k += 2;
            while chars.get(k).is_some_and(|c| c.is_whitespace()) {
                k += 1;
            }
            continue;
        }
        match c {
            ' ' | '\t' => {
                if !out.ends_with(' ') && !out.ends_with('[') && !out.ends_with('(') {
                    out.push(' ');
                }
            }
            ']' | ')' => {
                trim_end(&mut out);
                out.push(c);
            }
            ',' => {
                trim_end(&mut out);
                out.push(',');
                if chars
                    .get(k + 1)
                    .is_some_and(|n| !n.is_whitespace() && *n != ']' && *n != ')')
                {
                    out.push(' ');
                }
            }
            '{' => {
                space(&mut out);
                out.push('{');
            }
            '<' | '>' if next != Some('=') => {
                trim_end(&mut out);
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push(c);
                out.push(' ');
                while chars.get(k + 1).is_some_and(|c| c.is_whitespace()) {
                    k += 1;
                }
            }
            _ => out.push(c),
        }
        k += 1;
    }
    trim_end(&mut out);
    out
}

/// The index just after the quote which closes the text starting at `start`,
/// allowing for `${...}` with quotes of its own inside.
fn closing_quote(chars: &[char], start: usize) -> usize {
    let mut k = start + 1;
    let mut interpolations: Vec<usize> = Vec::new();
    let mut in_text = true;
    while k < chars.len() {
        let c = chars[k];
        let next = chars.get(k + 1).copied();
        if in_text {
            match c {
                '\\' => k += 1,
                '"' if interpolations.is_empty() => return k + 1,
                '"' => in_text = false,
                '$' | '%' if next == Some('{') => {
                    interpolations.push(0);
                    in_text = false;
                    k += 1;
                }
                _ => {}
            }
        } else {
            match c {
                '"' => in_text = true,
                '{' => {
                    if let Some(n) = interpolations.last_mut() {
                        *n += 1;
                    }
                }
                '}' => match interpolations.last_mut() {
                    Some(0) => {
                        interpolations.pop();
                        in_text = true;
                    }
                    Some(n) => *n -= 1,
                    None => {}
                },
                _ => {}
            }
        }
        k += 1;
    }
    chars.len()
}

/// For a `key = value` line, the length of the key.
fn attribute_key(text: &str) -> Option<usize> {
    let key_len = text
        .char_indices()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == '-')
        .last()
        .map(|(i, c)| i + c.len_utf8())?;
    let rest = text[key_len..].trim_start();
    if rest.starts_with('=') && !rest.starts_with("==") {
        Some(key_len)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{comment_warnings, format};

    #[test]
    fn indents_and_aligns() {
        let input = "entity \"uugh\" {\ntype = character\n    description    = \"Big.\"\n  STR=3\n\n\n  label = \"x\"\n}\n";
        let expected = "entity \"uugh\" {\n  type        = character\n  description = \"Big.\"\n  STR         = 3\n\n  label = \"x\"\n}\n";
        assert_eq!(format(input), expected);
    }

    #[test]
    fn braces_inside_templates_do_not_change_indentation() {
        let input = "entity \"rabbit\" {\n  description = \"Small. ${self.BONKED ? \"Not move.\" : \"Nose twitch.\"}\"\n  LIF = 2\n}\n";
        let expected = "entity \"rabbit\" {\n  description = \"Small. ${self.BONKED ? \"Not move.\" : \"Nose twitch.\"}\"\n  LIF         = 2\n}\n";
        assert_eq!(format(input), expected);
    }

    #[test]
    fn comments_and_comparisons_are_left_alone() {
        let input = "rule \"r\" {\n  # a { comment\n  when = trigger.target == entity.rabbit\n}\n";
        assert_eq!(format(input), input);
    }

    #[test]
    fn nested_blocks_and_lists() {
        let input = "a {\nb {\nx = [\n1,\n2,\n]\n}\n}\n";
        let expected = "a {\n  b {\n    x = [\n      1,\n      2,\n    ]\n  }\n}\n";
        assert_eq!(format(input), expected);
    }

    #[test]
    fn heredoc_text_is_kept() {
        let input = "a {\n  text = <<-EOT\n      kept   as is\n    EOT\n  b = 1\n}\n";
        assert_eq!(
            format(input),
            "a {\n  text = <<-EOT\n      kept   as is\n  EOT\n  b = 1\n}\n"
        );
    }

    #[test]
    fn spacing_within_lines_is_tidied() {
        let input = "rule  \"r\"{\n  becomes = self.LIF<=0&&!self.BONKED\n  TAGS = [ \"a\" ,\"b\"  ]\n  x = max( 1,2 )\n}\n";
        let expected = "rule \"r\" {\n  becomes = self.LIF <= 0 && !self.BONKED\n  TAGS    = [\"a\", \"b\"]\n  x       = max(1, 2)\n}\n";
        assert_eq!(format(input), expected);
    }

    #[test]
    fn a_line_starting_with_an_operator_has_no_extra_space() {
        let input = "a {\n  b = (x\n    && y)\n}\n";
        assert_eq!(format(input), "a {\n  b = (x\n    && y)\n}\n");
    }

    #[test]
    fn text_in_quotes_is_not_tidied() {
        let input = "a {\n  m = \"Two  spaces, ${x ? \"a<b\" : \"c\"}  kept\"\n}\n";
        assert_eq!(format(input), input);
    }

    /// A chain of `? :` stays flat, one branch to a line, not a step deeper
    /// with each (see `charming-rpg fmt` and chains of `? :` in MVP36.md).
    #[test]
    fn a_chain_of_conditions_stays_flat() {
        let stair = "a {\n  v = x ? 1 : (\n    y ? 2 : (\n      z ? 3 : 4))\n  w = (p ? 1 : (\n      q ? 2 : 3))\n  u = [(\n    1)]\n}\n";
        let flat = "a {\n  v = x ? 1 : (\n    y ? 2 : (\n    z ? 3 : 4))\n  w = (p ? 1 : (\n    q ? 2 : 3))\n  u = [(\n      1)]\n}\n";
        assert_eq!(format(stair), flat);
        assert_eq!(format(flat), flat);
    }

    #[test]
    fn comments_follow_the_conventions() {
        let warned =
            |text: &str| -> Vec<usize> { comment_warnings(text).iter().map(|w| w.line).collect() };
        // A header, a section heading, and each block's comment above it
        let good = "# Actions\n\n## Moving\n\n# Walk somewhere\naction \"walk\" {\n  # Each step\n  effect \"move\" {\n  }\n}\n";
        assert_eq!(warned(good), Vec::<usize>::new());
        // No header
        assert_eq!(warned("action \"walk\" {\n}\n"), [1]);
        // A comment set apart from its block
        assert_eq!(
            warned("# Actions\n\n# Walk somewhere\n\naction \"walk\" {\n}\n"),
            [3]
        );
        // Set apart, but from no block: a note between arguments
        assert_eq!(
            warned("# Actions\naction \"walk\" {\n  # A note\n\n  label = \"Walk\"\n}\n"),
            Vec::<usize>::new()
        );
        // `//` and `/* */`
        assert_eq!(warned("# Actions\n// Walk\naction \"walk\" {\n}\n"), [2]);
        // A `#` in text or a heredoc is not a comment
        assert_eq!(
            warned("# Text\ntext = <<EOT\n# not a comment\n\nEOT\nx = \"# nor this\"\n"),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn formatting_is_stable() {
        let input = "a {\n  long_name = 1\n  x = 2\n  b {\n    y = 3\n  }\n}\n";
        let once = format(input);
        assert_eq!(format(&once), once);
    }
}
