//! The API's form of what is stored (see `charming_rpg_dsl::wire`).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use charming_rpg_dsl::wire::MIXED;

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// The enums in `text` which are serialised tagged by their variant's
/// name, as serde does unless told otherwise, and which have both a variant
/// with nothing and one with something.
fn mixed_in(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(rest) = line.trim().strip_prefix("pub enum ") else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        // The attributes above it, up to the line before them
        let attributes: String = lines[..at]
            .iter()
            .rev()
            .take_while(|l| {
                let l = l.trim();
                l.starts_with("#[") || l.starts_with("///") || l.ends_with(')') || l.ends_with(']')
            })
            .copied()
            .collect();
        if !attributes.contains("Serialize")
            || attributes.contains("tag =")
            || attributes.contains("untagged")
        {
            continue;
        }
        // Its variants, at the depth of its body
        let (mut unit, mut data) = (false, false);
        let mut depth = 0i32;
        for body in &lines[at + 1..] {
            let trimmed = body.trim();
            if depth == 0 && trimmed.starts_with('}') {
                break;
            }
            if depth == 0 && trimmed.starts_with(|c: char| c.is_ascii_uppercase()) {
                let variant_end = trimmed
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(trimmed.len());
                let after = trimmed[variant_end..].trim_start();
                if after.is_empty() || after.starts_with(',') || after.starts_with('=') {
                    unit = true;
                } else {
                    data = true;
                }
            }
            for c in body.chars() {
                match c {
                    '{' | '(' => depth += 1,
                    '}' | ')' => depth -= 1,
                    _ => {}
                }
            }
        }
        if unit && data {
            found.push(name);
        }
    }
    found
}

/// A variant with nothing of an enum which also has variants with
/// something is tagged by `kind` as the API writes it, by the enum's name,
/// so the list of them is held to every crate whose types the API sends.
#[test]
fn the_mixed_enums_are_named() {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for name in ["charming-rpg-dsl", "charming-rpg-engine"] {
        sources(&crates.join(name).join("src"), &mut files);
    }
    files.sort();
    let mut found = BTreeSet::new();
    for file in &files {
        found.extend(mixed_in(&std::fs::read_to_string(file).unwrap()));
    }
    let named: BTreeSet<String> = MIXED.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        found, named,
        "`MIXED` in `crates/charming-rpg-dsl/src/wire.rs` must name each of these"
    );
}

/// A source span says nothing to the browser's module, which has no source
/// files, so what it is sent has none (see `wire::module`): every field
/// which holds one is skipped by `wire::no_span`, which is what leaves it out
/// there, unless it is not written at all.
#[test]
fn every_span_in_the_model_is_left_out_of_what_the_module_is_sent() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root.join("model"), &mut files);
    files.push(root.join("expr.rs"));
    let mut loose = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let line = line.trim();
            let named = line
                .trim_start_matches("pub ")
                .split(':')
                .next()
                .unwrap_or_default();
            if !(line.ends_with(": Option<Span>,") && (named == "span" || named.ends_with("_span")))
            {
                continue;
            }
            // The attributes above it
            let above: String = lines[..at]
                .iter()
                .rev()
                .take_while(|l| l.trim().starts_with("#[") || l.trim().starts_with("///"))
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            // A parameter of a function has no attributes
            if above.is_empty() && !line.starts_with("pub ") {
                continue;
            }
            if !above.contains("no_span") && !above.contains("serde(skip)") {
                loose.push(format!("{}:{}", file.display(), at + 1));
            }
        }
    }
    assert!(loose.is_empty(), "spans the module is sent: {loose:#?}");
}

#[test]
fn a_span_is_written_unless_it_is_for_the_module() {
    use charming_rpg_dsl::diag::Span;
    use charming_rpg_dsl::expr::{Expr, ExprKind};
    let e = Expr::new(ExprKind::Null, Some(Span::new(1, 2..5)));
    let stored = serde_json::to_string(&e).unwrap();
    assert!(stored.contains("\"span\""), "{stored}");
    let sent = charming_rpg_dsl::wire::module(|| serde_json::to_string(&e)).unwrap();
    assert!(!sent.contains("span"), "{sent}");
    // The reader takes its absence as no span, the module's, which has no
    // source to point to
    let read: Expr = charming_rpg_dsl::wire::wire(|| charming_rpg_dsl::from_json(&sent)).unwrap();
    assert_eq!(read.span, None);
    assert_eq!(read.kind, ExprKind::Null);
    // And it is back as it was once the module's form is done with
    assert!(!charming_rpg_dsl::wire::spans_off());
    assert!(serde_json::to_string(&e).unwrap().contains("span"));
}
