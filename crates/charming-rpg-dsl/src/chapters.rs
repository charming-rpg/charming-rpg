//! Checking a scenario as the chapter after another, for its author, with no
//! world (see Checking first in docs/engine/worlds.md).

use crate::diag::Diagnostic;
use crate::expr::Expr;
use crate::model::{EntityDef, GameDefinition};

/// What is wrong with playing one scenario after another. An error stops the
/// chapter starting. A warning may be meant, so it is only pointed out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChapterCheck {
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
}

impl ChapterCheck {
    /// Writes them out, errors first, with `next`'s files and lines.
    pub fn render(&self, next: &GameDefinition) -> String {
        let mut out = String::new();
        for d in &self.errors {
            out.push_str(&next.sources.render(d));
            out.push('\n');
        }
        for d in &self.warnings {
            out.push_str(&next.sources.render_warning(d));
            out.push('\n');
        }
        out
    }
}

/// An entity's name as written, from its definition if it has none itself.
fn written_name<'a>(game: &'a GameDefinition, entity: &EntityDef) -> Option<&'a str> {
    let by_definition = || {
        let definition = entity.definition.as_deref()?;
        game.definition(definition)?.display_name.as_ref()
    };
    let name: &Expr = entity.display_name.as_ref().or_else(by_definition)?;
    game.sources.text(name.span?)
}

/// Compares the keys `next` shares with `before`, which are the same things
/// to a world going from one to the other.
pub fn check_chapter(before: &GameDefinition, next: &GameDefinition) -> ChapterCheck {
    let mut check = ChapterCheck::default();
    let from = &before.scenario.id;
    for entity in &next.entities {
        let key = &entity.key;
        let Some(old) = before.entities.iter().find(|e| e.key == *key) else {
            continue;
        };
        let (kind, was) = (&entity.entity_type, &old.entity_type);
        if kind != was {
            check.errors.push(
                Diagnostic::new(
                    entity.span,
                    format!("`{key}` is a {was} in {from}, and a {kind} here"),
                )
                .with_help(format!(
                    "a chapter cannot start with this. If this is something new, give it a new key, e.g. `new_{key}`"
                )),
            );
            continue;
        }
        if entity.definition != old.definition {
            let says = |d: &Option<String>| d.clone().unwrap_or_else(|| "no definition".into());
            check.warnings.push(
                Diagnostic::new(
                    entity.span,
                    format!(
                        "`{key}` has {} in {from}, and {} here",
                        says(&old.definition),
                        says(&entity.definition)
                    ),
                )
                .with_help(format!(
                    "the world's {key} is used. If this is a different {kind}, give it a new key"
                )),
            );
            continue;
        }
        let names = (written_name(before, old), written_name(next, entity));
        if let (Some(was_named), Some(named)) = names
            && was_named != named
        {
            let plain = |s: &'_ str| s.trim_matches('"').to_string();
            check.warnings.push(
                Diagnostic::new(
                    entity.span,
                    format!(
                        "`{key}` is a {kind} named {} in {from}, and a {kind} named {} here",
                        plain(was_named),
                        plain(named)
                    ),
                )
                .with_help(format!("if this is a different {kind}, give it a new key")),
            );
        }
    }
    check_follows(before, next, &mut check);
    check
}

/// The endings `next` says it `follows`, against those `before` has: an
/// ending renamed there would never be the one `previous_ending()` reads
/// (see Endings in docs/dsl/scenarios.md).
fn check_follows(before: &GameDefinition, next: &GameDefinition, check: &mut ChapterCheck) {
    let Some(follows) = &next.scenario.follows else {
        return;
    };
    let (from, span) = (&before.scenario.id, next.scenario.span);
    if follows.scenario != *from {
        check.warnings.push(
            Diagnostic::new(
                span,
                format!(
                    "this scenario follows {}, and is checked after {from}",
                    follows.scenario
                ),
            )
            .with_help("its endings are checked only after the scenario it follows"),
        );
        return;
    }
    for key in &follows.endings {
        if before.ending(key).is_none() {
            let has: Vec<String> = before
                .endings
                .iter()
                .map(|e| format!("\"{}\"", e.name))
                .collect();
            let help = match has.len() {
                0 => format!("{from} has no endings, so `previous_ending()` is always `null`"),
                _ => format!("{from}'s endings are {}", has.join(", ")),
            };
            check.warnings.push(
                Diagnostic::new(
                    span,
                    format!("{from} has no ending \"{key}\", which this scenario follows"),
                )
                .with_help(help),
            );
        }
    }
}
