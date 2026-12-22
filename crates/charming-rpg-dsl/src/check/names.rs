//! Words a scenario writes to be read as they are shown, which name a
//! character in a seat as it was written, not as it is now (see Where
//! templates are allowed in DSL.md).

use crate::diag::Diagnostic;
use crate::expr::{Expr, ExprKind, TemplatePart};
use crate::model::{GameDefinition, StepChoice, StepKind};

/// The name of each character in a seat, as the scenario writes it, with its
/// key: a player may rename any of them, and what is written out then keeps
/// the name it was made with.
fn seat_names(game: &GameDefinition) -> Vec<(&str, String)> {
    let name_step = game.choice_process.as_ref().and_then(|p| {
        p.steps
            .iter()
            .find(|s| matches!(&s.kind, StepKind::Text { attribute, .. } if attribute == "name"))
            .map(|s| s.id.as_str())
    });
    game.scenario
        .seats()
        .iter()
        .filter_map(|key| {
            let entity = game.entities.iter().find(|e| &e.key == key)?;
            let written = entity.display_name.as_ref().and_then(Expr::literal);
            let chosen = || {
                let steps = &entity.choices.as_ref()?.steps;
                steps.iter().find_map(|s| match &s.choice {
                    StepChoice::Text(t) if Some(s.step.as_str()) == name_step => Some(t.as_str()),
                    _ => None,
                })
            };
            let of_definition = || {
                let d = game
                    .definitions
                    .iter()
                    .find(|d| Some(&d.name) == entity.definition.as_ref())?;
                d.display_name.as_ref()?.literal()
            };
            let name = written.or_else(chosen).or_else(of_definition)?;
            (!name.trim().is_empty()).then(|| (key.as_str(), name.trim().to_string()))
        })
        .collect()
}

/// The text a template writes as it is, with a break in place of what it
/// works out, and the words of each way it may go.
fn written(e: &Expr, out: &mut String) {
    fn parts(list: &[TemplatePart], out: &mut String) {
        for p in list {
            match p {
                TemplatePart::Literal(s) => out.push_str(s),
                TemplatePart::Interp(_) => {}
                TemplatePart::If {
                    then, otherwise, ..
                } => {
                    parts(then, out);
                    out.push('\0');
                    parts(otherwise, out);
                }
                TemplatePart::For { body, .. } => parts(body, out),
            }
            out.push('\0');
        }
    }
    match &e.kind {
        ExprKind::String(s) => out.push_str(s),
        ExprKind::Template(p) => parts(p, out),
        _ => {}
    }
}

/// Whether `name` is written as a word in `text`.
fn names(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(word)
            && !text[at + name.len()..].chars().next().is_some_and(word)
    })
}

/// A warning for each field of words which writes out the name of a
/// character in a seat.
pub(super) fn written_out(game: &GameDefinition) -> Vec<Diagnostic> {
    let seats = seat_names(game);
    if seats.is_empty() {
        return Vec::new();
    }
    let mut fields: Vec<(String, &str, &Expr)> = Vec::new();
    for e in &game.endings {
        for (key, words) in [
            ("read_aloud", &e.read_aloud),
            ("notes", &e.notes),
            ("rewards", &e.rewards),
        ] {
            if let Some(w) = words {
                fields.push((format!("ending `{}`", e.name), key, w));
            }
        }
    }
    for e in &game.encounters {
        for (key, words) in [
            ("read_aloud", &e.read_aloud),
            ("notes", &e.notes),
            ("treasure", &e.treasure),
            ("rewards", &e.rewards),
        ] {
            if let Some(w) = words {
                fields.push((format!("encounter `{}`", e.name), key, w));
            }
        }
    }
    for entity in &game.entities {
        let Some(map) = &entity.map else {
            continue;
        };
        for t in &map.triggers {
            for (key, words) in [("message", &t.message), ("remind", &t.remind)] {
                if let Some(w) = words {
                    fields.push((format!("trigger `{}`", t.name), key, w));
                }
            }
        }
    }
    let mut out = Vec::new();
    for (what, key, words) in fields {
        let mut text = String::new();
        written(words, &mut text);
        for (seat, name) in &seats {
            if names(&text, name) {
                out.push(
                    Diagnostic::new(
                        words.span,
                        format!("{what} writes `{name}` in its `{key}`, the name of the character in seat `{seat}`, which its player may rename"),
                    )
                    .with_help(format!(
                        "write `${{entity.{seat}.name}}`, so a renamed {name} is called by the new name"
                    )),
                );
            }
        }
    }
    out
}
