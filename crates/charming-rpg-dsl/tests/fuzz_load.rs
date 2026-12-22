//! Generated input to the loader, `charming-rpg check` and `charming-rpg fmt` (see
//! Tests from generated input in docs/DEVELOPERS.md): arbitrary bytes, and
//! mutations of the real content. Nothing panics, every error says its file
//! and line, and what loads formats the same twice and loads the same again.
//!
//! The cases are fixed by a seed, so a run is the same each time;
//! `CHARMING_FUZZ_CASES` and `CHARMING_FUZZ_SEED` make a longer one by hand.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

mod support;

use std::path::{Path, PathBuf};

use charming_rpg_dsl::diag::SourceMap;
use charming_rpg_dsl::{Failure, check_dirs, fmt, load_sources};
use support::{Rng, cases, caught, first_difference, mutate, panics, seed, shrink, soup};

fn root(tree: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(tree)
}

/// The game systems and scenarios to break, each as a folder of `content/`.
const GAMES: &[(&str, &str)] = &[
    ("uugh", "morning_bonk"),
    ("uugh", "bunny_trouble"),
    ("dicey", "dicey_start"),
    ("lanterns", "lanterns_quay"),
    ("Kinetic Campus", "campus_dash"),
    ("vigil", "vigil_night"),
    ("whiskers", "cheese_run"),
    ("pipsqueak", "pipsqueak_burrow"),
    ("pipsqueak", "pipsqueak_site"),
    ("pipsqueak", "pipsqueak_bell"),
    ("pipsqueak", "pipsqueak_cat"),
];

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// A copy of a game system and scenario to be written over, in the target
/// folder, laid out as `content/` is so the themes and tile sets are found.
struct Tree {
    dirs: Vec<PathBuf>,
    /// Each file of the two folders, with its text.
    files: Vec<(PathBuf, String)>,
}

impl Tree {
    fn new(name: &str, source: &str, system: &str, scenario: &str) -> Tree {
        let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fuzz-{name}"));
        let _ = std::fs::remove_dir_all(&base);
        let from = root(source);
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for (kind, dir) in [("systems", system), ("scenarios", scenario)] {
            let to = base.join(kind).join(dir);
            copy_dir(&from.join(kind).join(dir), &to);
            dirs.push(to.clone());
            collect(&to, &mut files);
        }
        for shared in ["themes", "tilesets"] {
            if from.join(shared).is_dir() {
                copy_dir(&from.join(shared), &base.join(shared));
            }
        }
        files.sort();
        Tree { dirs, files }
    }

    /// What is wrong with loading with `path` holding `text`, if anything,
    /// and the files as they were after.
    fn problem(&self, path: &Path, text: &str) -> Option<String> {
        std::fs::write(path, text).unwrap();
        let found = [loading_problem, fmt_problem].iter().find_map(|check| {
            caught(|| check(&self.dirs)).unwrap_or_else(|p| Some(format!("panicked: {p}")))
        });
        let original = &self.files.iter().find(|(p, _)| p == path).unwrap().1;
        std::fs::write(path, original).unwrap();
        found
    }
}

/// What is wrong with what `charming-rpg check` says of the folders: an error
/// with no file and line, or a failure which names no error.
fn loading_problem(dirs: &[PathBuf]) -> Option<String> {
    match check_dirs(dirs) {
        Ok(_) => None,
        Err(failure) => failure_problem(&failure),
    }
}

fn failure_problem(failure: &Failure) -> Option<String> {
    if failure.diagnostics.is_empty() {
        return Some("failed with no error".to_string());
    }
    for d in &failure.diagnostics {
        let placed = d
            .span
            .and_then(|s| failure.sources.location(s))
            .is_some_and(|l| l.line >= 1 && l.column >= 1 && !l.path.is_empty());
        // What is missing, or cannot be read, has no line to point at
        let nowhere = d.span.is_none()
            && (d.message.starts_with("no `")
                || d.message.starts_with("cannot read")
                || d.message.contains("holds no `"));
        if !placed && !nowhere {
            return Some(format!("an error with no file and line: {}", d.message));
        }
    }
    // Rendering is what an author reads
    if failure.diagnostics.iter().all(|d| d.span.is_none()) {
        return None;
    }
    let rendered = failure.render();
    (!rendered.contains(".charmrpg:") && !rendered.contains(".csv:") && !rendered.contains(".txt:"))
        .then(|| format!("no file and line in what is shown: {rendered}"))
}

/// Which of the definitions a definition's JSON holds, with where it was
/// written taken out, as formatting moves that.
fn without_places(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("span");
            map.remove("spans");
            map.remove("sources");
            // A value's own place, e.g. a random table's `dice_span`
            map.retain(|key, _| !key.ends_with("_span"));
            // A recipe keeps each `make` block as written, and formats it
            // as it makes it, so it is compared as `charming-rpg fmt` writes it
            if let Some(serde_json::Value::Array(makes)) = map.get_mut("makes") {
                for make in makes {
                    if let Some(serde_json::Value::String(text)) = make.get_mut("text") {
                        *text = fmt::format(text);
                    }
                }
            }
            map.values_mut().for_each(without_places);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(without_places),
        _ => {}
    }
}

fn definitions(dirs: &[PathBuf]) -> Option<serde_json::Value> {
    let game = charming_rpg_dsl::load_dirs(dirs).ok()?;
    let mut json = serde_json::to_value(&game).unwrap();
    without_places(&mut json);
    Some(json)
}

fn charmrpg_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        let mut files = Vec::new();
        collect(dir, &mut files);
        found.extend(
            files
                .into_iter()
                .map(|(p, _)| p)
                .filter(|p| charming_rpg_dsl::is_content_file(p)),
        );
    }
    found
}

/// For folders which load: formatting each file twice gives what once does,
/// and the formatted files load to the same definitions. The files are
/// put back as they were.
fn fmt_problem(dirs: &[PathBuf]) -> Option<String> {
    let before = definitions(dirs)?;
    let files = charmrpg_files(dirs);
    let texts: Vec<String> = files
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    let mut found = None;
    for (path, text) in files.iter().zip(&texts) {
        let once = fmt::format(text);
        let twice = fmt::format(&once);
        if once != twice {
            found = Some(format!(
                "formatting {} twice differs from once, from line {:?}",
                path.display(),
                once.lines().zip(twice.lines()).position(|(a, b)| a != b)
            ));
            break;
        }
        std::fs::write(path, once).unwrap();
    }
    if found.is_none() {
        match definitions(dirs) {
            Some(after) if after == before => {}
            Some(after) => {
                found = Some(format!(
                    "formatted, it loads to other definitions, first at {}",
                    first_difference(&before, &after, "")
                ))
            }
            None => found = Some("formatted, it no longer loads".to_string()),
        }
    }
    for (path, text) in files.iter().zip(&texts) {
        std::fs::write(path, text).unwrap();
    }
    found
}

fn collect(dir: &Path, files: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if let Ok(text) = std::fs::read_to_string(&path) {
            files.push((path, text));
        }
    }
}

/// Whitespace changed, where the language does not mind: what `charming-rpg fmt`
/// puts right.
fn unformat(text: &str, rng: &mut Rng) -> String {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let mut line = line.trim_start().to_string();
        if rng.chance(3) {
            line = format!("{}{line}", " ".repeat(rng.below(9)));
        }
        if rng.chance(4) {
            line.push_str(&" ".repeat(rng.below(4)));
        }
        if rng.chance(5) {
            line = line.replace(
                " = ",
                &format!("{}={}", " ".repeat(rng.below(3)), " ".repeat(rng.below(3))),
            );
        }
        out.push(line);
        if rng.chance(8) {
            out.push(String::new());
        }
    }
    out.join("\n")
}

fn run_on_games(name: &str, per_game: usize, edit: fn(&str, &mut Rng) -> String) {
    let mut rng = Rng::new(seed());
    for (system, scenario) in GAMES {
        let tree = Tree::new(
            &format!("{name}-{system}-{scenario}"),
            "content",
            system,
            scenario,
        );
        for _ in 0..per_game {
            let (path, text) = rng.pick(&tree.files).clone();
            if path.extension().is_some_and(|e| e == "md") {
                continue;
            }
            let broken = edit(&text, &mut rng);
            if let Some(why) = tree.problem(&path, &broken) {
                let small = shrink(&broken, &|t| tree.problem(&path, t).is_some());
                let why = tree.problem(&path, &small).unwrap_or(why);
                panic!(
                    "{why}\nin {} of {system} and {scenario}, which as it is:\n{small}\n",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn mutated_content_loads_or_says_where_it_is_wrong() {
    run_on_games("mutate", cases(12), mutate);
}

#[test]
fn content_with_its_spacing_disturbed_formats_the_same_twice_and_loads_the_same() {
    run_on_games("unformat", cases(8), unformat);
}

/// Text which is no definition at all.
#[test]
fn arbitrary_text_never_panics_the_loader_or_the_formatter() {
    let mut rng = Rng::new(seed());
    for case in 0..cases(300) {
        let text = if case % 2 == 0 {
            soup(&mut rng)
        } else {
            support::bytes(&mut rng)
        };
        let bad = |t: &str| {
            panics(|| {
                let formatted = fmt::format(t);
                let _ = fmt::comment_warnings(t);
                // Again, as a formatted file is read once more
                let _ = fmt::format(&formatted);
                for require in [true, false] {
                    if let Err(f) = load_sources(&[("a.charmrpg", t)], require)
                        && let Some(why) = failure_problem(&f)
                    {
                        panic!("{why}");
                    }
                }
            })
        };
        if let Some(why) = bad(&text) {
            let small = shrink(&text, &|t| bad(t).is_some());
            panic!("{why}\nfor:\n{small:?}");
        }
    }
}

#[test]
fn a_source_map_places_every_span_it_is_given() {
    // Rendering with a span past the end of its file or in no file is no panic
    let mut map = SourceMap::default();
    map.add("a.charmrpg".into(), "one\ntwo".into());
    for (file, start, end) in [(0, 0, 0), (0, 5, 99), (0, 99, 100), (3, 0, 1), (0, 7, 7)] {
        let d = charming_rpg_dsl::diag::Diagnostic::new(
            Some(charming_rpg_dsl::diag::Span::new(file, start..end)),
            "x",
        );
        assert!(panics(|| map.render(&d)).is_none(), "{file} {start} {end}");
    }
}

/// Found by the generated input, shrunk: a `for_each` copy which reads the
/// whole `row` is told so with no file and line (`fill_rows` in
/// `load/tables.rs`: the `row` the loader fills in has no span, as the
/// copy's attributes are made without one).
#[test]
fn a_whole_row_read_in_a_copy_says_where() {
    let tree = Tree::new("whole-row", "content", "uugh", "morning_bonk");
    let items = tree.dirs[0].join("items.charmrpg");
    std::fs::write(
        items,
        "table \"items\" {\n  source = \"items.csv\"\n  key    = \"id\"\n  type   = item\n}\n\ndefinition \"\" {\n  for_each = table.items\n  e        = row\n}\n",
    )
    .unwrap();
    let Err(failure) = check_dirs(&tree.dirs) else {
        panic!("this should be an error");
    };
    let row: Vec<_> = failure
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("whole row"))
        .collect();
    assert!(!row.is_empty(), "{}", failure.render());
    for d in row {
        assert!(d.span.is_some(), "{}", failure.render());
    }
}

/// Found by the generated input, shrunk: a quoted label with a newline in it
/// loads, and formatting indents the line it goes on to, which changes the
/// label from `"\n"` to `"\n  "` (`charming_rpg_dsl::fmt::format` takes the text
/// of a string as kept only within a line).
#[test]
fn formatting_keeps_a_string_which_goes_on_to_another_line() {
    let text =
        "panel \"\" {\n  kind = \"summary\"\n  list \"\n\" {\n    items = subject.S\n  }\n}\n";
    let formatted = fmt::format(text);
    assert!(formatted.contains("list \"\n\" {"), "{formatted}");
}
