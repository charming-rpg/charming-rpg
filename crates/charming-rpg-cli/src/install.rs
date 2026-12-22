//! `charming-rpg install`: a game system's archive put into the content
//! directory, with the scenarios it carries, only once all of it checks (see
//! Installing a game system in docs/server/command-line.md).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use charming_rpg_storage::archive::{self, Archive, Kind};

use crate::archives::{LINEAGE, plain_name};

/// A folder to put in place: where it is staged, and where it goes.
struct Place {
    /// What it is called in words, e.g. "the game system mysystem".
    what: String,
    staged: PathBuf,
    to: PathBuf,
}

/// The staged folders, removed when this is dropped, so nothing is left
/// whatever went wrong. A folder moved into place is not there to remove.
struct Staging(Vec<PathBuf>);

impl Drop for Staging {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

pub(super) fn install(archive_path: &Path, content: &Path, replace: bool) -> ExitCode {
    match installed(archive_path, content, replace) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {} is not installed: {e}", archive_path.display());
            ExitCode::FAILURE
        }
    }
}

fn installed(archive_path: &Path, content: &Path, replace: bool) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(archive_path)
        .map_err(|e| format!("cannot read {}: {e}", archive_path.display()))?;
    let held = archive::read(&bytes, &archive::ANY)?;
    let manifest = &held.manifest;
    if manifest.kind != Kind::System {
        return Err(format!(
            "it is {}, not a game system. A scenario or house rules are taken in by their GM, with Import in the page; `charming-rpg install` is for a game system",
            manifest.kind.words()
        ));
    }
    if !content.is_dir() {
        return Err(format!(
            "{} is not a directory: give the content directory `charming-rpg serve` is given",
            content.display()
        ));
    }
    // What it relies on, which it does not carry, is there to be found
    let missing = manifest.needs.missing_in(content);
    if !missing.is_empty() {
        return Err(missing.words());
    }
    let carried = held.carried();
    for id in std::iter::once(&manifest.id).chain(carried.keys()) {
        if !plain_name(id) {
            return Err(format!(
                "`{id}` is not a plain name (lower case letters, digits, `_` and `-`), so it cannot be a folder's"
            ));
        }
    }
    let systems = content.join("systems");
    let scenarios = content.join("scenarios");
    let tag = std::process::id();
    let mut places = vec![Place {
        what: format!("the game system {}", manifest.id),
        staged: systems.join(format!(".install-{}-{tag}", manifest.id)),
        to: systems.join(&manifest.id),
    }];
    for id in carried.keys() {
        places.push(Place {
            what: format!("the scenario {id}"),
            staged: scenarios.join(format!(".install-{id}-{tag}")),
            to: scenarios.join(id),
        });
    }

    // What is in the way: only a folder of the same lineage, or any with
    // --replace, is replaced
    let refused: Vec<String> = places
        .iter()
        .filter(|p| p.to.exists())
        .filter_map(|p| {
            if p.to.is_file() {
                return Some(format!(
                    "{} is a file, where {} goes",
                    p.to.display(),
                    p.what
                ));
            }
            match std::fs::read_to_string(p.to.join(LINEAGE)) {
                Ok(kept) if kept.trim() == manifest.lineage => None,
                _ if replace => None,
                Ok(_) => Some(format!(
                    "{} holds {}, installed from another archive than this one (another lineage), and replacing it would lose it. Give --replace if that is meant",
                    p.to.display(),
                    p.what
                )),
                Err(_) => Some(format!(
                    "{} holds {}, which was not installed from an archive, and replacing it would lose what is in it. Give --replace if that is meant",
                    p.to.display(),
                    p.what
                )),
            }
        })
        .collect();
    if !refused.is_empty() {
        return Err(refused.join("\n"));
    }

    // Written to staging folders in the content directory itself, where
    // the server does not look, and where the shared themes and tile sets
    // are found as they are for the server
    for dir in [&systems, &scenarios] {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    }
    let mut staging = Staging(Vec::new());
    for place in &places {
        let _ = std::fs::remove_dir_all(&place.staged);
        staging.0.push(place.staged.clone());
    }
    stage(&held, &places)?;
    check(&places, &manifest.id)?;

    let said = places
        .iter()
        .map(|p| (p.what.clone(), version_in(&p.to), p.to.exists()))
        .collect::<Vec<_>>();
    put_in_place(&places)?;
    // Moved, so not to be removed as staging
    staging.0.clear();

    let mut lines = Vec::new();
    let mut first = format!(
        "Installed {}{}, a game system with {}",
        manifest.name,
        manifest
            .version
            .as_ref()
            .map_or(String::new(), |v| format!(" {v}")),
        match carried.len() {
            0 => "no scenarios".to_string(),
            1 => "1 scenario".to_string(),
            n => format!("{n} scenarios"),
        }
    );
    if let Some(licence) = &manifest.licence {
        first.push_str(&format!(", {licence}"));
    }
    lines.push(first);
    if let Some(attribution) = &manifest.attribution {
        lines.push(attribution.clone());
    }
    lines.push(format!("Made with {}", manifest.made.by));
    for (place, (what, old, existed)) in places.iter().zip(said) {
        let line = match (existed, old) {
            (true, Some(old)) => format!(
                "{} is in {}, replacing its version {old}",
                capital(&what),
                place.to.display()
            ),
            (true, None) => format!(
                "{} is in {}, replacing what was there",
                capital(&what),
                place.to.display()
            ),
            (false, _) => format!(
                "{} is in {}, which is new",
                capital(&what),
                place.to.display()
            ),
        };
        lines.push(line);
    }
    lines.push(
        "A running server reads them when it next looks at its content, and needs no restart"
            .into(),
    );
    Ok(lines)
}

fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// The version a folder says of itself: its game system's or its
/// scenario's.
fn version_in(dir: &Path) -> Option<String> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| charming_rpg_dsl::is_content_file(p) && p.is_file())
        .collect();
    paths.sort();
    paths.iter().find_map(|p| {
        let text = std::fs::read_to_string(p).ok()?;
        charming_rpg_dsl::system_header_in(&text)
            .and_then(|h| h.version)
            .or_else(|| charming_rpg_dsl::scenario_header_in(&text).and_then(|h| h.version))
    })
}

/// The archive's files written into the staging folders, each with its
/// lineage.
fn stage(held: &Archive, places: &[Place]) -> Result<(), String> {
    let carried = held.carried();
    let own = held.own();
    for place in places {
        let files: Vec<(&String, &[u8])> = match place.what.strip_prefix("the scenario ") {
            Some(id) => carried
                .get(id)
                .into_iter()
                .flatten()
                .map(|(p, b)| (p, *b))
                .collect(),
            None => own.iter().map(|(p, b)| (p, *b)).collect(),
        };
        for (rel, bytes) in files {
            let to = place.staged.join(rel);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot make {}: {e}", parent.display()))?;
            }
            std::fs::write(&to, bytes)
                .map_err(|e| format!("cannot write {}: {e}", to.display()))?;
        }
        std::fs::create_dir_all(&place.staged)
            .map_err(|e| format!("cannot make {}: {e}", place.staged.display()))?;
        let lineage = place.staged.join(LINEAGE);
        std::fs::write(&lineage, format!("{}\n", held.manifest.lineage))
            .map_err(|e| format!("cannot write {}: {e}", lineage.display()))?;
    }
    Ok(())
}

/// The staged game system, and each staged scenario with it, checked as the
/// server loads them, with the content directory's own themes and tile sets.
/// Every error is reported.
fn check(places: &[Place], system: &str) -> Result<(), String> {
    let Some((first, scenarios)) = places.split_first() else {
        return Ok(());
    };
    let named = |text: String| -> String {
        // The staging folders are called by what they will be
        let mut text = text;
        for p in places {
            if let (Some(from), Some(to)) = (p.staged.file_name(), p.to.file_name()) {
                text = text.replace(&*from.to_string_lossy(), &to.to_string_lossy());
            }
        }
        text
    };
    let mut problems = Vec::new();
    let mut warnings = Vec::new();
    let run = |dirs: &[PathBuf], what: &str| -> Result<Vec<String>, String> {
        charming_rpg_engine::draft::check_dirs_with(dirs, &charming_rpg_dsl::Layers::default())
            .map(|found| found.into_iter().map(&named).collect())
            .map_err(|failure| format!("{what} does not check:\n{}", named(failure.render())))
    };
    let mut done = |checked: Result<Vec<String>, String>| match checked {
        Ok(found) => warnings.extend(found),
        Err(e) => problems.push(e),
    };
    if scenarios.is_empty() {
        done(run(std::slice::from_ref(&first.staged), &first.what));
    }
    for scenario in scenarios {
        match charming_rpg_dsl::scenario_header(&scenario.staged) {
            Some(h) if h.system != system => done(Err(format!(
                "{} plays with `{}`, not with `{system}`",
                scenario.what, h.system
            ))),
            _ => done(run(
                &[first.staged.clone(), scenario.staged.clone()],
                &scenario.what,
            )),
        }
    }
    for warning in &warnings {
        eprintln!("{warning}");
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Each staged folder moved to its place, an older one renamed aside first
/// and removed once all are in. If any step fails, what was done is undone,
/// and the older folders are back.
fn put_in_place(places: &[Place]) -> Result<(), String> {
    let tag = std::process::id();
    // (where it is now, the older one put aside)
    let mut done: Vec<(&Place, Option<PathBuf>)> = Vec::new();
    for place in places {
        let aside = place.to.exists().then(|| {
            let name = place
                .to
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            place.to.with_file_name(format!(".old-{name}-{tag}"))
        });
        let step = (|| {
            if let Some(aside) = &aside {
                let _ = std::fs::remove_dir_all(aside);
                std::fs::rename(&place.to, aside)
                    .map_err(|e| format!("cannot put {} aside: {e}", place.to.display()))?;
            }
            std::fs::rename(&place.staged, &place.to).map_err(|e| {
                // Its older one back first, as it is the one in the way
                if let Some(aside) = &aside {
                    let _ = std::fs::rename(aside, &place.to);
                }
                format!("cannot put {} in place: {e}", place.to.display())
            })
        })();
        if let Err(e) = step {
            for (undone, aside) in done.iter().rev() {
                let _ = std::fs::remove_dir_all(&undone.to);
                if let Some(aside) = aside {
                    let _ = std::fs::rename(aside, &undone.to);
                }
            }
            return Err(format!("{e}; nothing was changed"));
        }
        done.push((place, aside));
    }
    for (_, aside) in done {
        if let Some(aside) = aside
            && let Err(e) = std::fs::remove_dir_all(&aside)
        {
            eprintln!(
                "Note: the older version, set aside in {}, could not be removed: {e}",
                aside.display()
            );
        }
    }
    Ok(())
}
