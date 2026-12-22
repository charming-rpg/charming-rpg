//! Follows HCL text line by line: whether each place is code, text in quotes,
//! a comment or a heredoc, and how deep the brackets are. The parser does not
//! say any of this for a file it cannot read, so the formatter and syntax
//! errors share this.

#[derive(Clone, Copy, PartialEq)]
enum State {
    Code,
    String,
    BlockComment,
}

pub(crate) struct Scanner {
    state: State,
    /// Bracket depth outside any `${ ... }`, which lays lines out.
    depth: usize,
    /// The brackets open outside any `${ ... }`, innermost last, and
    /// whether each adds to `depth`. A `(` which ends a line after `:`
    /// inside another `(`, the next branch of a chain of `? :`, does not,
    /// so a chain stays flat (see `charming-rpg fmt` and chains of `? :` in
    /// MVP36.md).
    open: Vec<(char, bool)>,
    /// Depth of `${ ... }` nesting inside strings; each entry is the bracket
    /// depth within that interpolation.
    interpolations: Vec<usize>,
    heredoc: Option<String>,
    /// The column of the `"` of the text last opened, from 0.
    opened_at: usize,
}

impl Scanner {
    pub(crate) fn new() -> Self {
        Scanner {
            state: State::Code,
            depth: 0,
            open: Vec::new(),
            interpolations: Vec::new(),
            heredoc: None,
            opened_at: 0,
        }
    }

    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    /// Whether a line starting here starts in code, and not in a comment or
    /// quotes.
    pub(crate) fn in_code(&self) -> bool {
        self.state == State::Code && self.interpolations.is_empty()
    }

    pub(crate) fn in_string(&self) -> bool {
        self.state == State::String
    }

    /// Whether the line just scanned left text in quotes open, outside any
    /// interpolation.
    pub(crate) fn left_open(&self) -> Option<usize> {
        (self.in_string() && self.interpolations.is_empty()).then_some(self.opened_at)
    }

    /// If a heredoc is open, takes `line` as part of it and says whether it
    /// was the closing marker. Lines of a heredoc are not to be scanned.
    pub(crate) fn heredoc_line(&mut self, line: &str) -> Option<bool> {
        let done = line.trim() == self.heredoc.as_ref()?;
        if done {
            self.heredoc = None;
        }
        Some(done)
    }

    /// Moves past one line which is not in a heredoc.
    pub(crate) fn scan(&mut self, line: &str) {
        let chars: Vec<char> = line.chars().collect();
        let mut k = 0;
        while k < chars.len() {
            let c = chars[k];
            let next = chars.get(k + 1).copied();
            match self.state {
                State::BlockComment => {
                    if c == '*' && next == Some('/') {
                        self.state = State::Code;
                        k += 1;
                    }
                }
                State::String => match c {
                    '\\' => k += 1,
                    '"' => self.state = State::Code,
                    '$' | '%' if next == Some('{') => {
                        self.interpolations.push(0);
                        self.state = State::Code;
                        k += 1;
                    }
                    _ => {}
                },
                State::Code => {
                    let Some(skip) = self.scan_code(&chars, k, c, next) else {
                        return;
                    };
                    k += skip;
                }
            }
            k += 1;
        }
    }

    /// Moves past one character in code. Says how many more characters of the line
    /// it took, or `None` when the rest of the line is not to be scanned.
    fn scan_code(
        &mut self,
        chars: &[char],
        k: usize,
        c: char,
        next: Option<char>,
    ) -> Option<usize> {
        let mut skip = 0;
        match c {
            '"' => {
                self.state = State::String;
                self.opened_at = k;
            }
            '#' => return None,
            '/' if next == Some('/') => return None,
            '/' if next == Some('*') => {
                self.state = State::BlockComment;
                skip = 1;
            }
            '<' if next == Some('<') && self.interpolations.is_empty() => {
                let marker: String = chars[k + 2..]
                    .iter()
                    .skip_while(|c| **c == '-')
                    .take_while(|c| c.is_alphanumeric() || **c == '_')
                    .collect();
                if !marker.is_empty() {
                    self.heredoc = Some(marker);
                    return None;
                }
            }
            '{' | '[' | '(' => match self.interpolations.last_mut() {
                Some(n) => *n += 1,
                None => {
                    // Only a `(` inside a `(` can be flat, and what
                    // decides it is the text next to it, found
                    // without copying the line.
                    let flat = c == '('
                        && self.open.last().is_some_and(|(k, _)| *k == '(')
                        && chars[..k]
                            .iter()
                            .rev()
                            .find(|c| !c.is_whitespace())
                            .is_some_and(|c| *c == ':')
                        && {
                            let mut after = chars[k + 1..].iter().skip_while(|c| c.is_whitespace());
                            matches!(
                                (after.next(), after.next()),
                                (None, _) | (Some('#'), _) | (Some('/'), Some('/'))
                            )
                        };
                    self.open.push((c, !flat));
                    if !flat {
                        self.depth += 1;
                    }
                }
            },
            '}' | ']' | ')' => match self.interpolations.last_mut() {
                Some(0) if c == '}' => {
                    self.interpolations.pop();
                    self.state = State::String;
                }
                Some(n) => *n = n.saturating_sub(1),
                None => {
                    if self.open.pop().is_none_or(|(_, counts)| counts) {
                        self.depth = self.depth.saturating_sub(1);
                    }
                }
            },
            _ => {}
        }
        Some(skip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scanned(lines: &[&str]) -> Scanner {
        let mut scanner = Scanner::new();
        for line in lines {
            scanner.scan(line);
        }
        scanner
    }

    #[test]
    fn an_interpolation_may_span_lines() {
        assert_eq!(scanned(&["a = \"x ${", "y } z\""]).left_open(), None);
    }

    #[test]
    fn a_shift_in_an_interpolation_starts_no_heredoc() {
        let scanner = scanned(&["a = \"${b<<c}\""]);
        assert!(scanner.heredoc.is_none());
    }

    #[test]
    fn text_left_open_says_where_it_opened() {
        assert_eq!(scanned(&["  a = \"b"]).left_open(), Some(6));
    }

    #[test]
    fn a_long_line_of_brackets_is_scanned_in_linear_time() {
        // Each bracket once copied the rest of its line, so this took minutes.
        let line = format!("X = {}{}", "[".repeat(100_000), "]".repeat(100_000));
        let started = std::time::Instant::now();
        let scanner = scanned(&[&line]);
        assert_eq!(scanner.depth(), 0);
        let line = format!("X = {}", "f(".repeat(100_000));
        assert_eq!(scanned(&[&line]).depth(), 100_000);
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn brackets_are_counted_outside_quotes_and_comments() {
        assert_eq!(scanned(&["a { b = [", "\"]\" /* ) */"]).depth(), 2);
    }
}
