//! Syntax errors, and checking the syntax of one file.

use crate::diag::{Diagnostic, SourceMap};
use crate::scan::Scanner;
use hcl_edit::structure::Body;

/// A diagnostic for a syntax error. HCL's parser reports an unclosed string
/// where it gives up, often lines later, so an unclosed string before that
/// point is reported instead.
fn syntax_diagnostic(sources: &SourceMap, file: u32, e: &hcl_edit::parser::Error) -> Diagnostic {
    let loc = e.location();
    let text = sources.file(file).map_or("", |f| f.text.as_str());
    if let Some((line, column)) = unclosed_string(text)
        && line <= loc.line()
    {
        return unclosed_diagnostic(sources, file, line, column);
    }
    Diagnostic::new(
        Some(sources.span_at(file, loc.line(), loc.column())),
        format!("syntax error: {}", e.message()),
    )
}

fn unclosed_diagnostic(sources: &SourceMap, file: u32, line: usize, column: usize) -> Diagnostic {
    Diagnostic::new(
        Some(sources.span_at(file, line, column)),
        "syntax error: this text has no closing `\"`",
    )
    .with_help("text in quotes must be closed on the same line; longer text goes in a heredoc, `<<-EOT ... EOT`")
}

/// Parses one content file of `sources`. Text in quotes ends on its own
/// line, as HCL says, though the parser takes one which runs on: so a
/// string left open is refused here, rather than read as one which runs
/// on, and a later mistake blamed on it (see Text Templates in
/// docs/dsl/text-templates.md).
pub(crate) fn parse_content(sources: &SourceMap, file: u32) -> Result<Body, Diagnostic> {
    let text = sources.file(file).map_or("", |f| f.text.as_str());
    let body =
        hcl_edit::parser::parse_body(text).map_err(|e| syntax_diagnostic(sources, file, &e))?;
    match unclosed_string(text) {
        Some((line, column)) => Err(unclosed_diagnostic(sources, file, line, column)),
        None => Ok(body),
    }
}

/// The line and column of the first opening `"` which is not closed on the
/// same line, outside comments and heredocs.
pub(crate) fn unclosed_string(text: &str) -> Option<(usize, usize)> {
    let mut scanner = Scanner::new();
    for (index, line) in text.lines().enumerate() {
        if scanner.heredoc_line(line).is_some() {
            continue;
        }
        scanner.scan(line);
        if let Some(column) = scanner.left_open() {
            return Some((index + 1, column + 1));
        }
    }
    None
}

/// Checks the syntax of one file, e.g. before formatting it. The error is
/// rendered for display.
pub fn check_syntax(path: &str, text: &str) -> Result<(), String> {
    let mut sources = SourceMap::default();
    let file = sources.add(path.to_string(), text.to_string());
    parse_content(&sources, file)
        .map(|_| ())
        .map_err(|d| sources.render(&d))
}
