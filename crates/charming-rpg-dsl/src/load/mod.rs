//! Loading a game system and scenario from directories of `.charmrpg` files into a
//! checked [`GameDefinition`], reporting every error found.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use hcl_edit::structure::{Attribute, Block, Body, Structure};

use crate::diag::{Diagnostic, SourceMap, Span, closest};
use crate::expr::{Expr, ExprKind, MAX_NESTING, convert};
use crate::model::{AttrType, GameDefinition, GmMode, MinVersion, ScenarioDef, SystemDef};

mod abilities;
mod behaviour;
mod creation;
pub(crate) mod csv;
mod effects;
mod layers;
mod maps;
mod reader;
#[cfg(not(target_arch = "wasm32"))]
mod recipes;
// The browser's module never offers a recipe, and is held to a size, so it
// carries no code to read or check one (see Module budget in docs/page/module.md)
#[cfg(target_arch = "wasm32")]
mod recipes {
    use hcl_edit::structure::Body;

    use super::Loader;
    use crate::diag::Diagnostic;
    use crate::model::{GameDefinition, RecipeDef};

    pub(super) struct StandIns {
        pub file: u32,
    }

    impl StandIns {
        pub(super) fn explain(&self, d: Diagnostic) -> Diagnostic {
            d
        }
    }

    impl Loader {
        pub(super) fn read_recipes(&mut self, _: &[(u32, Body)]) -> Vec<RecipeDef> {
            Vec::new()
        }
        pub(super) fn check_recipe_types(&mut self, _: &[RecipeDef]) {}
        pub(super) fn stand_in_file(
            &mut self,
            _: &mut Vec<(u32, Body)>,
            _: &[RecipeDef],
        ) -> Option<StandIns> {
            None
        }
        pub(super) fn forget_stand_ins(&mut self, _: &mut GameDefinition, _: &StandIns) {}
    }
}
mod rolls;
mod rows;
mod scenario;
mod sheets;
mod statuses;
mod syntax;
mod system;
mod tables;
mod themes;
mod tilesets;
pub use tilesets::load_tilesets;

pub use layers::Place;
pub use maps::MARK_ICONS;
pub(crate) use maps::is_colour;
use reader::label_text;
pub use syntax::check_syntax;
pub(crate) use syntax::unclosed_string;

/// Loading failed: the source files and every error found in them.
#[derive(Debug)]
pub struct Failure {
    pub sources: SourceMap,
    pub diagnostics: Vec<Diagnostic>,
}

/// How many errors `render` shows. A file of tens of thousands of mistakes
/// would otherwise fill the screen, or a page, and hide the first.
pub const MAX_RENDERED: usize = 200;

impl Failure {
    pub fn render(&self) -> String {
        let mut out = String::new();
        for d in self.diagnostics.iter().take(MAX_RENDERED) {
            out.push_str(&self.sources.render(d));
            out.push('\n');
        }
        let n = self.diagnostics.len();
        out.push_str(&format!("{n} error{}\n", if n == 1 { "" } else { "s" }));
        if n > MAX_RENDERED {
            out.push_str(&format!(
                "Only the first {MAX_RENDERED} are shown: fix these, and check again for the {} more\n",
                n - MAX_RENDERED
            ));
        }
        out
    }
}

/// Loads and checks a game system and a scenario.
pub fn load_game(system_dir: &Path, scenario_dir: &Path) -> Result<GameDefinition, Failure> {
    load(
        &[system_dir.to_path_buf(), scenario_dir.to_path_buf()],
        &Layers::default(),
        true,
    )
}

/// Loads and checks a game system and a scenario, with layers under and
/// over it, as a world is made with them (see Content Layers in docs/dsl/content-layers.md).
pub fn load_game_with(
    system_dir: &Path,
    scenario_dir: &Path,
    layers: &Layers,
) -> Result<GameDefinition, Failure> {
    load(
        &[system_dir.to_path_buf(), scenario_dir.to_path_buf()],
        layers,
        true,
    )
}

/// The Content Layers a game is loaded with, each a folder: those under
/// its scenario, then those over it, each in order (see Content Layers in
/// DSL.md).
#[derive(Debug, Clone, Default)]
pub struct Layers {
    pub under: Vec<PathBuf>,
    pub over: Vec<PathBuf>,
}

/// Loads and checks a game system, a scenario if one is given, and the
/// layers under and over it.
pub fn load_dirs_with(dirs: &[PathBuf], layers: &Layers) -> Result<GameDefinition, Failure> {
    load(dirs, layers, false)
}

/// As `check_dirs`, with layers.
pub fn check_dirs_with(dirs: &[PathBuf], layers: &Layers) -> Result<Vec<String>, Failure> {
    let game = load(dirs, layers, false)?;
    Ok(warnings_of(&game))
}

/// Loads and checks a game system on its own, without a scenario, e.g. to
/// show its name and version.
pub fn load_system(system_dir: &Path) -> Result<GameDefinition, Failure> {
    load(&[system_dir.to_path_buf()], &Layers::default(), false)
}

/// Loads and checks the files in the given directories: a game system, and
/// a scenario if one is given, e.g. to draw a graph of them.
pub fn load_dirs(dirs: &[PathBuf]) -> Result<GameDefinition, Failure> {
    load(dirs, &Layers::default(), false)
}

/// Checks the files in the given directories. A scenario is optional, so a
/// game system can be checked on its own. With one, what the graph finds is
/// given as warnings too.
pub fn check_dirs(dirs: &[PathBuf]) -> Result<Vec<String>, Failure> {
    let game = load(dirs, &Layers::default(), false)?;
    Ok(warnings_of(&game))
}

/// What `charming-rpg check` warns of in a game loaded already, as text.
pub fn warnings_of(game: &GameDefinition) -> Vec<String> {
    let mut warnings = crate::check::warnings(game);
    // What the graph finds is only so of a whole game: a scenario can hear,
    // send, use or read what its game system declares (see What the graph
    // answers in MVP44.md)
    if !game.scenario.id.is_empty() {
        warnings.extend(crate::graph::findings(game).iter().map(|f| f.diagnostic()));
    }
    warnings
        .iter()
        .map(|w| game.sources.render_warning(w))
        .collect()
}

/// Source text by its display path, in the order of the paths.
fn sources_of(files: &[(&str, &str)]) -> SourceMap {
    let mut sources = SourceMap::default();
    let mut sorted: Vec<_> = files.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    for (path, text) in sorted {
        sources.add(path.to_string(), text.to_string());
    }
    sources
}

/// Adds a file on disk to the sources, or says it cannot be read.
fn read_into(sources: &mut SourceMap, diagnostics: &mut Vec<Diagnostic>, path: &Path) {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            sources.add(path.display().to_string(), text);
        }
        Err(e) => diagnostics.push(Diagnostic::new(
            None,
            format!("cannot read {}: {e}", path.display()),
        )),
    }
}

/// Loads and checks DSL source text directly, e.g. for tests. Each item is a
/// display path and its contents.
pub fn load_sources(
    files: &[(&str, &str)],
    require_scenario: bool,
) -> Result<GameDefinition, Failure> {
    let mut loader = Loader::new(sources_of(files));
    loader.place_designs();
    loader.run(require_scenario)
}

/// As `load_sources`, with where each file is in the stack given by the
/// start of its path, e.g. `("layers/house_rules/", Place::Under(0))`; a
/// file none names is at `rest`, e.g. a layer design's own files.
pub fn load_sources_placed(
    files: &[(&str, &str)],
    places: &[(&str, Place)],
    rest: Place,
    require_scenario: bool,
) -> Result<GameDefinition, Failure> {
    let mut loader = Loader::new(sources_of(files));
    loader.places = places
        .iter()
        .map(|(p, at)| ((*p).to_string(), *at))
        .collect();
    loader.default_place = rest;
    loader.run(require_scenario)
}

/// Loads a design being made, as `load_sources` does with a scenario
/// required, but with its party still to come: a scenario with no `player`
/// or `players` loads, with no seats, so the workshop's forms can work out
/// what it may hold before its first character is made (see No characters
/// yet in PAGE.md). Checking and playing it still need a party.
pub fn load_design_sources(files: &[(&str, &str)]) -> Result<GameDefinition, Failure> {
    let mut loader = Loader::new(sources_of(files));
    loader.party_to_come = true;
    loader.place_designs();
    loader.run(true)
}

/// The folders a game is loaded from, by their names, e.g. `mysystem +
/// myscenario + house_rules`, for the span of loading them.
#[cfg(feature = "trace")]
fn folders(dirs: &[PathBuf], layers: &Layers) -> String {
    layers
        .under
        .iter()
        .chain(dirs)
        .chain(&layers.over)
        .map(|d| {
            d.file_name().map_or_else(
                || d.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg_attr(
    feature = "trace",
    tracing::instrument(
        level = "info",
        name = "load content",
        skip_all,
        fields(charming.content = %folders(dirs, layers))
    )
)]
fn load(
    dirs: &[PathBuf],
    layers: &Layers,
    require_scenario: bool,
) -> Result<GameDefinition, Failure> {
    let mut sources = SourceMap::default();
    let mut diagnostics = Vec::new();
    let mut paths = Vec::new();
    // Where each folder is in the stack: a scenario's, or else the game
    // system's, and each layer's (see Content Layers in docs/dsl/content-layers.md)
    let mut places = Vec::new();
    for dir in dirs {
        let place = if scenario_in(dir).is_some() {
            Place::Scenario
        } else {
            Place::System
        };
        places.push((folder(dir), place));
    }
    let given: Vec<(&PathBuf, Place)> = layers
        .under
        .iter()
        .enumerate()
        .map(|(i, d)| (d, Place::Under(i)))
        .chain(
            layers
                .over
                .iter()
                .enumerate()
                .map(|(i, d)| (d, Place::Over(i))),
        )
        .collect();
    for (dir, place) in &given {
        places.push((folder(dir), *place));
        match hcl_files(dir) {
            Ok(found) => paths.extend(found),
            Err(e) => diagnostics.push(Diagnostic::new(
                None,
                format!("cannot read layer {}: {e}", dir.display()),
            )),
        }
    }
    for dir in dirs {
        match hcl_files(dir) {
            Ok(found) => paths.extend(found),
            Err(e) => diagnostics.push(Diagnostic::new(
                None,
                format!("cannot read directory {}: {e}", dir.display()),
            )),
        }
    }
    paths.extend(shared_themes(dirs));
    paths.extend(tilesets::shared_tilesets(dirs));
    // A scenario built from another has the other's files beneath its own
    // (see A scenario built from another in MVP36.md)
    let base = based_on(dirs, &mut diagnostics);
    paths.extend(base.iter().cloned());
    paths.sort();
    paths.dedup();
    let mut base_files = BTreeSet::new();
    for path in paths {
        if base.contains(&path) && !dirs.iter().any(|d| path.starts_with(d)) {
            base_files.insert(u32::try_from(sources.files.len()).unwrap_or(u32::MAX));
        }
        read_into(&mut sources, &mut diagnostics, &path);
    }
    if !diagnostics.is_empty() {
        return Err(Failure {
            sources,
            diagnostics,
        });
    }
    let mut loader = Loader::new(sources);
    loader.from_disk = true;
    loader.base_files = base_files;
    loader.places = places;
    loader.run(require_scenario)
}

/// A folder's path as its files' paths start, with a `/` after it.
fn folder(dir: &Path) -> String {
    let mut s = dir.display().to_string().replace('\\', "/");
    if !s.ends_with('/') {
        s.push('/');
    }
    s
}

/// The files of the scenarios a scenario among `dirs` is built from, with
/// `extends`, and of those they are built from in turn: each a scenario in
/// a folder beside it (see A scenario built from another in MVP36.md).
fn based_on(dirs: &[PathBuf], diagnostics: &mut Vec<Diagnostic>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending: Vec<PathBuf> = dirs.to_vec();
    let mut seen: Vec<String> = Vec::new();
    while let Some(dir) = pending.pop() {
        let Some((id, Some(base))) = scenario_in(&dir) else {
            continue;
        };
        seen.push(id.clone());
        if seen.contains(&base) {
            diagnostics.push(Diagnostic::new(
                None,
                format!("scenario `{id}` is built from `{base}`, which is built from it"),
            ));
            continue;
        }
        let beside = dir.parent().and_then(|p| std::fs::read_dir(p).ok());
        let found = beside
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && *p != dir)
            .find(|p| scenario_in(p).is_some_and(|(other, _)| other == base));
        match found {
            Some(base_dir) => {
                out.extend(hcl_files(&base_dir).unwrap_or_default());
                pending.push(base_dir);
            }
            None => diagnostics.push(Diagnostic::new(
                None,
                format!(
                    "scenario `{id}` extends `{base}`, which is no scenario in a folder beside it"
                ),
            )),
        }
    }
    out
}

/// The id of the scenario a folder holds, and what it `extends`, if it
/// holds one.
fn scenario_in(dir: &Path) -> Option<(String, Option<String>)> {
    for path in hcl_files(dir).ok()? {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(body) = hcl_edit::parser::parse_body(&text) else {
            continue;
        };
        for b in body.into_blocks() {
            if b.ident.as_str() != "scenario" {
                continue;
            }
            let id = b
                .labels
                .first()
                .map(|l| reader::label_text(l).to_string())?;
            let base = b
                .body
                .get_attribute("extends")
                .and_then(|a| match &a.value {
                    hcl_edit::expr::Expression::String(s) => Some(s.value().clone()),
                    _ => None,
                });
            return Some((id, base));
        }
    }
    None
}

/// What a layer's folder says of itself, read without loading it: its id,
/// the game system it is over, and the scenario it is for, if one, so a
/// server can tell what to load it with (see Content Layers in docs/dsl/content-layers.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerHeader {
    pub id: String,
    pub system: String,
    pub scenario: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
}

/// The `layer` block of a folder, if it has one.
pub fn layer_header(dir: &Path) -> Option<LayerHeader> {
    hcl_files(dir).ok()?.into_iter().find_map(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        layer_header_in(&text)
    })
}

/// What a scenario's file says of it, read without loading it, as an
/// archive's manifest copies it (see Archives in docs/server/api-server.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioHeader {
    pub id: String,
    pub system: String,
    pub name: Option<String>,
    pub version: Option<String>,
}

/// The `scenario` block of a folder, if it has one, read without loading
/// it, e.g. to know which game system to load it with.
pub fn scenario_header(dir: &Path) -> Option<ScenarioHeader> {
    hcl_files(dir).ok()?.into_iter().find_map(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        scenario_header_in(&text)
    })
}

/// The `scenario` block of one file's text, if it has one.
pub fn scenario_header_in(text: &str) -> Option<ScenarioHeader> {
    let header = header_in(text, "scenario")?;
    Some(ScenarioHeader {
        id: header.id,
        system: header.system,
        name: header.name,
        version: header.version,
    })
}

/// The content notes of the `scenario` block of one file's text, if it has
/// one, read without loading it, so a list of designs can say what each holds
/// (see Content notes in docs/dsl/scenarios.md). Only those written as text in quotes; the
/// check holds the rest to account.
pub fn scenario_content_notes_in(text: &str) -> Option<Vec<String>> {
    let body = hcl_edit::parser::parse_body(text).ok()?;
    let block = body
        .into_blocks()
        .find(|b| b.ident.as_str() == "scenario")?;
    let notes = block.body.get_attribute("content_notes")?;
    let hcl_edit::expr::Expression::Array(items) = &notes.value else {
        return Some(Vec::new());
    };
    Some(
        items
            .iter()
            .filter_map(|item| match item {
                hcl_edit::expr::Expression::String(s) => Some(s.value().clone()),
                _ => None,
            })
            .collect(),
    )
}

/// The least age the `scenario` block of one file's text says it suits, if
/// it says one in range, read without loading it, as its content notes are.
pub fn scenario_min_age_in(text: &str) -> Option<u8> {
    let body = hcl_edit::parser::parse_body(text).ok()?;
    let block = body
        .into_blocks()
        .find(|b| b.ident.as_str() == "scenario")?;
    let age = block.body.get_attribute("min_age")?;
    let hcl_edit::expr::Expression::Number(n) = &age.value else {
        return None;
    };
    n.value()
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| scenario::MIN_AGES.contains(n))
}

/// What a game system's file says of it, read without loading it, as an
/// archive's manifest copies it (see Archives in docs/server/api-server.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemHeader {
    pub id: String,
    pub name: Option<String>,
    pub version: Option<String>,
}

/// The `system` block of one file's text, if it has one, read without
/// loading it, e.g. to know that a folder is a game system.
pub fn system_header_in(text: &str) -> Option<SystemHeader> {
    let text_of = |body: &hcl_edit::structure::Body, key: &str| {
        body.get_attribute(key).and_then(|a| match &a.value {
            hcl_edit::expr::Expression::String(s) => Some(s.value().clone()),
            _ => None,
        })
    };
    let body = hcl_edit::parser::parse_body(text).ok()?;
    let block = body
        .into_blocks()
        .find(|b| b.ident.as_str() == "system" && !b.labels.is_empty())?;
    Some(SystemHeader {
        id: reader::label_text(block.labels.first()?).to_string(),
        name: text_of(&block.body, "name"),
        version: text_of(&block.body, "version"),
    })
}

/// The `layer` block of one file's text, if it has one, e.g. a layer
/// design's `layer.charmrpg` in the workshop.
pub fn layer_header_in(text: &str) -> Option<LayerHeader> {
    header_in(text, "layer")
}

/// The first `ident` block of one file's text, by what layers and
/// scenarios both say of themselves.
fn header_in(text: &str, ident: &str) -> Option<LayerHeader> {
    let name = |body: &hcl_edit::structure::Body, key: &str| {
        body.get_attribute(key).and_then(|a| match &a.value {
            hcl_edit::expr::Expression::String(s) => Some(s.value().clone()),
            hcl_edit::expr::Expression::Variable(v) => Some(v.as_str().to_string()),
            _ => None,
        })
    };
    let body = hcl_edit::parser::parse_body(text).ok()?;
    for b in body.into_blocks() {
        if b.ident.as_str() != ident {
            continue;
        }
        let id = b
            .labels
            .first()
            .map(|l| reader::label_text(l).to_string())?;
        return Some(LayerHeader {
            id,
            system: name(&b.body, "system")?,
            scenario: name(&b.body, "scenario"),
            name: name(&b.body, "name"),
            version: name(&b.body, "version"),
            description: name(&b.body, "description"),
        });
    }
    None
}

/// The DSL files of a directory, in no order: those directly in it, and those
/// in a `maps` folder inside it, as a map can live in its own file.
pub fn hcl_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    // Text kept in files of its own, named by `text.<name>` (see Text in
    // files in MVP36.md)
    if let Ok(texts) = std::fs::read_dir(dir.join("text")) {
        for entry in texts.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
                && path.is_file()
            {
                paths.push(path);
            }
        }
    }
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(crate::EXTENSION))
            && path.is_file()
        {
            paths.push(path);
        }
    }
    // A map can live in its own file, and a game system's theme in its own
    // folder (see Themes in docs/dsl/sheets.md).
    for inner in ["maps", "theme"] {
        let inner = dir.join(inner);
        if inner.is_dir() {
            for entry in std::fs::read_dir(inner)?.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(crate::EXTENSION))
                    && path.is_file()
                {
                    paths.push(path);
                }
            }
        }
    }
    Ok(paths)
}

/// The `theme.charmrpg` of each shared theme, in `themes` beside the `systems`
/// folder a game system is in, so any game system can name one.
fn shared_themes(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        let Some(systems) = dir.parent() else {
            continue;
        };
        if systems.file_name().is_none_or(|n| n != "systems") {
            continue;
        }
        let Some(root) = systems.parent() else {
            continue;
        };
        let Ok(entries) = std::fs::read_dir(root.join("themes")) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path().join("theme.charmrpg");
            if path.is_file() && !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found
}

/// The kinds of block, as the loader reads and resolves names of them.
use crate::model::BlockKind as Kind;

/// Names which expressions may use as roots, besides block kinds.
const ROOT_NAMES: &[&str] = &[
    "self", "input", "let", "trigger", "subject", "each", "target", "param", "call", "time",
    "viewer", "under", "instance", "source", "table", "answers", "region",
];

/// Functions DSL.md specifies and the engine does not have yet. A game cannot
/// take their names, so content does not break when they arrive.
const RESERVED_FUNCTIONS: &[&str] = &["select", "has"];

/// Functions provided by the engine (see `Builtin`).
pub const FUNCTIONS: &[&str] = crate::builtins::Builtin::NAMES;

/// The engine's own effects; a procedure cannot have one of these names.
pub const EFFECTS: &[&str] = effects::Effect::NAMES;

/// The words which start a top-level block, besides those of a kind of block,
/// which `Kind::block` gives.
const OTHER_BLOCKS: &[&str] = &[
    "grant",
    "action_modifier",
    "rule",
    "watcher",
    "roll_modifier",
    "function",
    "procedure",
    "reaction",
    "theme",
    "tileset",
    "choice_process",
    "scenario",
    "character_rule",
    "map",
    "table",
    "recipe",
    "workshop",
];

/// Every word which starts a top-level block.
fn top_level() -> impl Iterator<Item = &'static str> {
    Kind::ALL
        .iter()
        .filter_map(|k| k.block())
        .chain(OTHER_BLOCKS.iter().copied())
}

/// What stands for a system which could not be read, so what else is wrong
/// can still be reported.
fn no_system() -> SystemDef {
    SystemDef {
        id: String::new(),
        name: String::new(),
        version: String::new(),
        kind: Default::default(),
        description: None,
        time: None,
        turns: None,
        space: None,
        log_rolls: Vec::new(),
        log_rolls_span: None,
    }
}

/// What stands for a scenario which could not be read.
fn no_scenario() -> ScenarioDef {
    ScenarioDef {
        id: String::new(),
        name: String::new(),
        version: String::new(),
        description: None,
        system: String::new(),
        min_system_version: None,
        content_notes: Vec::new(),
        min_age: None,
        starting_level: None,
        player: String::new(),
        players: Vec::new(),
        gm: GmMode::Auto,
        free_move: None,
        follows: None,
        span: None,
    }
}

/// Blocks of one kind, with the file each is in.
type Blocks<'b> = Vec<(u32, &'b Block)>;

struct Loader {
    sources: SourceMap,
    diags: Vec<Diagnostic>,
    names: BTreeMap<Kind, BTreeMap<String, Option<Span>>>,
    /// The procedures declared anywhere, so effects can use them.
    procedures: BTreeSet<String>,
    /// The rules inside statuses, which go after the others.
    status_rules: Vec<crate::model::RuleDef>,
    /// Tables, read before everything else (see Tables in docs/dsl/tables.md).
    tables: Vec<crate::model::TableDef>,
    /// What `row` is in each copy of a block with `for_each`.
    bindings: Vec<tables::Binding>,
    /// The blocks `for_each` made, by kind and name, with the span of the
    /// key which named each.
    generated: BTreeMap<(String, String), (Option<Span>, Option<String>)>,
    /// While rows a table adds to another are read, the other's name, so
    /// what is wrong with them says so.
    adding_to: Option<String>,
    /// And the other's columns, which the added rows have, and no others.
    adding_columns: Vec<String>,
    /// Entity types named by `definition(...)` columns, checked once types
    /// are known.
    column_entity_types: Vec<(String, Option<Span>)>,
    /// Whether a table's CSV file is read from disk, or only from `sources`.
    from_disk: bool,
    /// The id of the game system, for the themes in its own folder.
    own_system: Option<String>,
    /// The stylesheets and pictures of themes given with the sources, by
    /// path, when they are not read from disk.
    theme_texts: BTreeMap<String, String>,
    /// The tile sets read with the content, which maps are held to (see
    /// Tile sets in docs/dsl/maps.md). A world keeps none of them.
    tilesets: Vec<crate::model::TilesetDef>,
    /// The files of a scenario this one is built from, whose blocks give way
    /// to its own of the same kind and name.
    base_files: BTreeSet<u32>,
    /// Texts kept in files of their own, by name, put in where an
    /// expression names them, `text.<name>`.
    texts: BTreeMap<String, Expr>,
    /// Whether a scenario's party may be still to come, as a design's is
    /// before its first character (see `load_design_sources`).
    party_to_come: bool,
    /// Where each folder is in the stack, by the start of its files' paths,
    /// and where a file in none of them is (see Content Layers in docs/dsl/content-layers.md).
    places: Vec<(String, layers::Place)>,
    default_place: layers::Place,
    /// Each layer's own block, and the id of the layer at each place.
    layer_blocks: Vec<layers::LayerBlock>,
    layer_ids: BTreeMap<layers::Place, String>,
    /// Patches of tables' rows, applied once the tables are read.
    row_patches: Vec<layers::Patch>,
    /// Patches of a block not written, which may be made from a row.
    unfound: Vec<layers::Patch>,
    /// The files patches changed, as pieces of what was written.
    rewritten: BTreeMap<u32, layers::Rope>,
    /// The blocks at the top of each file, by kind and name.
    written_names: BTreeSet<(String, String)>,
    /// Who set each value a patch set: by the target and the key, its place,
    /// the patch, and what is said of the place.
    set_by: BTreeMap<(String, String), (layers::Place, String, String)>,
    /// Two layers setting one value, said as warnings.
    layer_warnings: Vec<Diagnostic>,
    /// A definition's `image` with no file in its game system's `art` folder
    picture_warnings: Vec<Diagnostic>,
    /// What each patch did, kept with the game.
    patched: Vec<crate::model::Patched>,
}

impl Loader {
    fn new(given: SourceMap) -> Self {
        // A theme's stylesheets and pictures are not DSL, and are not kept
        // with the sources (see Themes in docs/dsl/sheets.md).
        let mut sources = SourceMap::default();
        let mut theme_texts = BTreeMap::new();
        for f in given.files {
            if f.path.ends_with(".css") || f.path.ends_with(".svg") {
                theme_texts.insert(f.path, f.text);
            } else {
                sources.add(f.path, f.text);
            }
        }
        Loader {
            own_system: None,
            theme_texts,
            tilesets: Vec::new(),
            base_files: BTreeSet::new(),
            texts: BTreeMap::new(),
            sources,
            diags: Vec::new(),
            names: BTreeMap::new(),
            procedures: BTreeSet::new(),
            status_rules: Vec::new(),
            tables: Vec::new(),
            bindings: Vec::new(),
            generated: BTreeMap::new(),
            adding_to: None,
            adding_columns: Vec::new(),
            column_entity_types: Vec::new(),
            from_disk: false,
            party_to_come: false,
            places: Vec::new(),
            default_place: layers::Place::System,
            layer_blocks: Vec::new(),
            layer_ids: BTreeMap::new(),
            row_patches: Vec::new(),
            unfound: Vec::new(),
            rewritten: BTreeMap::new(),
            written_names: BTreeSet::new(),
            set_by: BTreeMap::new(),
            layer_warnings: Vec::new(),
            picture_warnings: Vec::new(),
            patched: Vec::new(),
        }
    }

    /// Where the files of a design are in the stack: its game system's
    /// are under `systems/`, and the rest are its scenario's (see Designs in
    /// docs/API.md).
    fn place_designs(&mut self) {
        if self
            .sources
            .files
            .iter()
            .any(|f| f.path.starts_with("systems/"))
        {
            self.places = vec![
                ("systems/".into(), Place::System),
                ("themes/".into(), Place::System),
            ];
            self.default_place = Place::Scenario;
        }
    }

    fn error(&mut self, span: Option<Span>, message: impl Into<String>) {
        self.diags.push(Diagnostic::new(span, message));
    }

    fn span(&self, file: u32, s: &dyn hcl_edit::Span) -> Option<Span> {
        s.span().map(|r| Span::new(file, r))
    }

    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "check content", skip_all)
    )]
    fn run(mut self, require_scenario: bool) -> Result<GameDefinition, Failure> {
        reader::take_prose_warnings();
        let mut bodies = self.parse_all();
        // Other errors found after a syntax error are usually caused by it.
        if !self.diags.is_empty() {
            return Err(Failure {
                sources: self.sources,
                diagnostics: self.diags,
            });
        }
        // Patches change the text of what they name before anything reads
        // it (see Content Layers in docs/dsl/content-layers.md)
        self.patch_blocks(&mut bodies);
        self.give_way(&mut bodies);
        self.read_texts();
        self.read_tables(&bodies);
        self.patch_rows();
        self.expand_for_each(&mut bodies);
        self.say_unfound();
        // A recipe is read as it is, then answered with stand-ins, whose
        // blocks are read with the rest (see Recipes in docs/dsl/recipes.md)
        let recipes = self.read_recipes(&bodies);
        let stand_in = self.stand_in_file(&mut bodies, &recipes);
        let blocks = self.collect_blocks(&bodies);
        self.declare_names(&blocks);
        self.check_recipe_types(&recipes);
        self.check_column_types();
        let get = |ident: &str| blocks.get(ident).cloned().unwrap_or_default();
        let (functions, procedures, rejected) = self.sort_callables(&get);

        let system = self.read_system(&get("system"));
        self.own_system = system.as_ref().map(|s| s.id.clone());
        let entity_types = self.read_each(&get("entity_type"), Self::read_entity_type);
        let mut definitions = self.read_each(&get("definition"), Self::read_definition);
        let apart = self.read_each(&get("grant"), |l, file, b| l.read_grant(file, b, None));
        self.give_apart(&mut definitions, apart);
        let events = self.read_each(&get("event"), Self::read_event);
        let actions = self.read_each(&get("action"), Self::read_action);
        let action_modifiers = self.read_each(&get("action_modifier"), Self::read_action_modifier);
        let commands = self.read_each(&get("command"), Self::read_command);
        let asks = self.read_each(&get("ask"), Self::read_ask);
        let rules = self.read_each(&get("rule"), Self::read_rule);
        let watchers = self.read_each(&get("watcher"), Self::read_watcher);
        let roll_tags = self.read_each(&get("roll_tag"), Self::read_name_def);
        let roll_flags = self.read_each(&get("roll_flag"), Self::read_name_def);
        let groups = self.read_each(&get("group"), Self::read_name_def);
        let stackings = self.read_each(&get("stacking"), Self::read_stacking);
        let outcomes = self.read_each(&get("outcome"), Self::read_outcome);
        let clocks = self.read_each(&get("clock"), Self::read_clock);
        let encounters = self.read_each(&get("encounter"), Self::read_encounter);
        let endings = self.read_each(&get("ending"), Self::read_ending);
        let session_questions =
            self.read_each(&get("session_question"), Self::read_session_question);
        let workshops = self.read_each(&get("workshop"), Self::read_workshop);
        let symbols = self.read_each(&get("symbol"), Self::read_name_def);
        let dice = self.read_each(&get("die"), Self::read_die);
        let roll_modifiers = self.read_each(&get("roll_modifier"), Self::read_roll_modifier);
        let statuses = self.read_each(&get("status"), Self::read_status);
        let sustains = self.read_each(&get("sustain"), Self::read_sustain);
        let functions = self.read_each(&functions, Self::read_function);
        let procedures = self.read_each(&procedures, Self::read_procedure);
        for (ident, file, b) in &rejected {
            if *ident == "function" {
                self.read_function(*file, b);
            } else {
                self.read_procedure(*file, b);
            }
        }
        self.check_reaction_names(&get("reaction"));
        let reactions = self.read_each(&get("reaction"), Self::read_reaction);
        let ready = self.read_each(&get("ready"), Self::read_ready);
        let recoveries = self.read_each(&get("recovery"), Self::read_recovery);
        let panels = self.read_each(&get("panel"), Self::read_panel);
        let views = self.read_each(&get("view"), Self::read_view);
        let sheets = self.read_each(&get("sheet"), Self::read_sheet);
        let sheets: Vec<crate::model::SheetDef> = sheets.into_iter().flatten().collect();
        let themes = self.read_themes(&get("theme"), &sheets);
        let (mut choice_process, advancement) = self.read_choice_processes(&get("choice_process"));
        let scenarios = self.read_each(&get("scenario"), Self::read_scenario);
        self.read_character_rules(
            &get("character_rule"),
            &mut choice_process,
            !scenarios.is_empty(),
        );
        self.tilesets = self.read_tilesets(&get("tileset"));
        // A map is an entity, written out in a block of its own, and takes
        // its place among the others (see Ordering in docs/dsl/language-rules.md).
        let mut entity_blocks = get("entity");
        entity_blocks.extend(get("map"));
        entity_blocks.sort_by_key(|(file, b)| (*file, self.span(*file, *b).map(|s| s.start)));
        let entities = self.read_each(&entity_blocks, Self::read_entity);
        // Entities which could not be read are already reported, so
        // references to them are not reported again.
        let broken: std::collections::BTreeSet<String> = entity_blocks
            .iter()
            .zip(&entities)
            .filter(|(_, e)| e.is_none())
            .map(|((_, b), _)| label_text(&b.labels[0]).to_string())
            .collect();
        let scenario = self.one_scenario(scenarios, &get("scenario"), require_scenario);

        let mut game = GameDefinition {
            system: system.unwrap_or_else(no_system),
            entity_types,
            definitions: definitions.into_iter().flatten().collect(),
            events,
            actions: actions.into_iter().flatten().collect(),
            action_modifiers: action_modifiers.into_iter().flatten().collect(),
            commands: commands.into_iter().flatten().collect(),
            asks: asks.into_iter().flatten().collect(),
            ready: ready.into_iter().flatten().collect(),
            recoveries: recoveries.into_iter().flatten().collect(),
            rules: self.ordered_rules(rules),
            watchers: watchers.into_iter().flatten().collect(),
            roll_modifiers: roll_modifiers.into_iter().flatten().collect(),
            roll_tags,
            roll_flags,
            groups,
            stackings: stackings.into_iter().flatten().collect(),
            outcomes: outcomes.into_iter().flatten().collect(),
            clocks: clocks.into_iter().flatten().collect(),
            encounters: encounters.into_iter().flatten().collect(),
            endings: endings.into_iter().flatten().collect(),
            session_questions: session_questions.into_iter().flatten().collect(),
            recipes,
            workshops: workshops.into_iter().flatten().collect(),
            symbols,
            dice: dice.into_iter().flatten().collect(),
            sustains: sustains.into_iter().flatten().collect(),
            statuses: statuses.into_iter().flatten().collect(),
            functions: functions.into_iter().flatten().collect(),
            procedures: procedures.into_iter().flatten().collect(),
            reactions: reactions.into_iter().flatten().collect(),
            panels: panels.into_iter().flatten().collect(),
            views,
            sheets,
            themes,
            choice_process,
            advancement,
            scenario: scenario.unwrap_or_else(no_scenario),
            layers: Vec::new(),
            patched: Vec::new(),
            entities: entities.into_iter().flatten().collect(),
            tables: std::mem::take(&mut self.tables),
            sources: SourceMap::default(),
            names: Default::default(),
            warnings: Vec::new(),
            rows: self.generated_rows(),
        };

        self.check_content_layers(&mut game);
        game.patched = std::mem::take(&mut self.patched);
        crate::model::equip_entities(&mut game);
        if crate::check::complete(&mut game, &mut self.diags) {
            // The checker says what was written as it was written
            std::mem::swap(&mut game.sources, &mut self.sources);
            game.warnings = crate::check::check(&game, &mut self.diags, &broken);
            std::mem::swap(&mut game.sources, &mut self.sources);
        }
        game.warnings
            .extend(std::mem::take(&mut self.layer_warnings));
        game.warnings
            .extend(std::mem::take(&mut self.picture_warnings));
        game.warnings.extend(reader::take_prose_warnings());
        // What a recipe made with stand-ins did not load as is said of the
        // recipe, and the stand-ins go, so nothing but the checks saw them
        if let Some(stand) = &stand_in {
            self.drop_stand_ins(&mut game, stand);
        }
        // A copy of a block for each row repeats what is wrong in what the
        // rows share.
        let mut seen = BTreeSet::new();
        self.diags
            .retain(|d| seen.insert((d.span.map(|s| (s.file, s.start, s.end)), d.message.clone())));
        self.finish(game)
    }

    /// The game, if nothing was reported, and what was, in file and line
    /// order, if something was.
    fn finish(mut self, mut game: GameDefinition) -> Result<GameDefinition, Failure> {
        if self.diags.is_empty() {
            game.sources = self.sources;
            Ok(game)
        } else {
            // In file and line order. Files are in path order already.
            self.diags
                .sort_by_key(|d| d.span.map(|s| (s.file, s.start)));
            Err(Failure {
                sources: self.sources,
                diagnostics: self.diags,
            })
        }
    }

    /// The one `scenario` block's scenario. None, and reported, if there is
    /// none and one is required, or more than one.
    fn one_scenario(
        &mut self,
        scenarios: Vec<Option<ScenarioDef>>,
        blocks: &Blocks,
        require_scenario: bool,
    ) -> Option<ScenarioDef> {
        match scenarios.len() {
            1 => scenarios.into_iter().next().flatten(),
            0 => {
                if require_scenario {
                    self.diags.push(
                        Diagnostic::new(None, "no `scenario` block found in the scenario directory")
                            .with_help(
                                "a scenario directory needs one `scenario` block, by convention in scenario.charmrpg (see Scenarios in docs/dsl/scenarios.md)",
                            ),
                    );
                }
                None
            }
            _ => {
                // The second one, so the author is told where to look.
                let span = blocks
                    .get(1)
                    .and_then(|(file, b)| self.span(*file, &b.labels[0]));
                self.error(
                    span,
                    "more than one `scenario` block found; a scenario directory has one",
                );
                None
            }
        }
    }

    /// The rules read, and a status's own, in the order they run.
    fn ordered_rules(
        &mut self,
        rules: Vec<Option<crate::model::RuleDef>>,
    ) -> Vec<crate::model::RuleDef> {
        let mut rules: Vec<crate::model::RuleDef> = rules
            .into_iter()
            .flatten()
            .chain(std::mem::take(&mut self.status_rules))
            .collect();
        // Rules of equal priority run in the order of the path of the
        // file they are in, then their position in it (see Ordering in
        // DSL.md), so a status's own rules take their place among the
        // rest rather than all coming last.
        rules.sort_by_key(|r| r.span.map_or((u32::MAX, u32::MAX), |s| (s.file, s.start)));
        rules
    }

    /// Where each row a block made for a table's rows came from.
    fn generated_rows(&self) -> crate::model::Rows {
        crate::model::Rows(
            self.generated
                .iter()
                .filter_map(|((kind, name), (span, table))| {
                    Some((
                        format!("{kind}:{name}"),
                        crate::model::RowAt {
                            span: (*span)?,
                            table: table.clone()?,
                        },
                    ))
                })
                .collect(),
        )
    }

    /// What a recipe made with stand-ins did not load as is said of the
    /// recipe, and the stand-ins go, so nothing but the checks saw them.
    fn drop_stand_ins(&mut self, game: &mut GameDefinition, stand: &recipes::StandIns) {
        self.diags = std::mem::take(&mut self.diags)
            .into_iter()
            .map(|d| {
                if d.span.is_some_and(|s| s.file == stand.file) {
                    stand.explain(d)
                } else {
                    d
                }
            })
            .collect();
        self.forget_stand_ins(game, stand);
        if self.sources.files.len() == stand.file as usize + 1 {
            self.sources.files.pop();
        }
    }

    /// Each `.txt` file in a `text` folder, read as a template named by the
    /// file (see Text in files in MVP36.md).
    fn read_texts(&mut self) {
        for (index, file) in self.sources.files.iter().enumerate() {
            let path = file.path.replace('\\', "/");
            let Some(name) = crate::has_extension(&path, "txt")
                .then(|| path.get(..path.len() - ".txt".len()))
                .flatten()
                .and_then(|p| p.rsplit_once("text/"))
                .map(|(_, n)| n.to_string())
            else {
                continue;
            };
            let id = u32::try_from(index).unwrap_or(u32::MAX);
            match crate::expr::template_from_file(&file.text, id) {
                Ok(e) => {
                    self.texts.insert(name, e);
                }
                Err(d) => self.diags.push(d),
            }
        }
    }

    /// `text.<name>` in `e` replaced by that text, worked out where it is
    /// used, with that place's names.
    fn put_in_texts(&mut self, e: &mut Expr) {
        let texts = &self.texts;
        let mut unknown = Vec::new();
        e.walk_mut(&mut |x| {
            let Some(("text", rest)) = x.path() else {
                return true;
            };
            let [name] = rest.as_slice() else {
                return true;
            };
            match texts.get(*name) {
                Some(t) => *x = t.clone(),
                None => {
                    unknown.push((x.span, (*name).to_string()));
                    *x = Expr::new(ExprKind::Null, x.span);
                }
            }
            false
        });
        for (span, name) in unknown {
            let mut d = Diagnostic::new(
                span,
                format!("there is no text `{name}`, a file `text/{name}.txt`"),
            );
            if let Some(c) = closest(&name, self.texts.keys().map(String::as_str)) {
                d = d.with_help(format!("did you mean `text.{c}`?"));
            }
            self.diags.push(d);
        }
    }

    /// What a scenario built from another writes replaces the other's
    /// block of the same kind and name, and its `scenario` block the
    /// other's (see A scenario built from another in MVP36.md).
    fn give_way(&self, bodies: &mut [(u32, Body)]) {
        if self.base_files.is_empty() {
            return;
        }
        let key = |b: &Block| {
            (
                b.ident.as_str().to_string(),
                b.labels.first().map(|l| reader::label_text(l).to_string()),
            )
        };
        let own: BTreeSet<(String, Option<String>)> = bodies
            .iter()
            .filter(|(file, _)| !self.base_files.contains(file))
            .flat_map(|(_, body)| body.blocks().map(key).collect::<Vec<_>>())
            .collect();
        for (file, body) in bodies.iter_mut() {
            if !self.base_files.contains(file) {
                continue;
            }
            let mut i = 0;
            while i < body.len() {
                let replaced = body
                    .get(i)
                    .and_then(Structure::as_block)
                    .is_some_and(|b| b.ident.as_str() == "scenario" || own.contains(&key(b)));
                if replaced {
                    body.remove(i);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// Parses every file.
    fn parse_all(&mut self) -> Vec<(u32, Body)> {
        let mut bodies = Vec::new();
        for (index, file) in self.sources.files.iter().enumerate() {
            let id = u32::try_from(index).unwrap_or(u32::MAX);
            // A table's CSV file is read by its table, and a text by its name.
            if crate::has_extension(&file.path, "csv") || crate::has_extension(&file.path, "txt") {
                continue;
            }
            match syntax::parse_content(&self.sources, id) {
                Ok(body) => bodies.push((id, body)),
                Err(d) => self.diags.push(d),
            }
        }
        bodies
    }

    /// The top-level blocks, by what they are.
    fn collect_blocks<'b>(&mut self, bodies: &'b [(u32, Body)]) -> BTreeMap<&'b str, Blocks<'b>> {
        let mut blocks: BTreeMap<&str, Blocks<'b>> = BTreeMap::new();
        for (file, body) in bodies {
            for s in body {
                match s {
                    Structure::Attribute(a) => {
                        let span = self.span(*file, a);
                        self.error(span, format!("`{}` must be inside a block", a.key.as_str()));
                    }
                    Structure::Block(b) => {
                        let ident = b.ident.as_str();
                        if !top_level().any(|w| w == ident) {
                            let span = self.span(*file, b);
                            let mut d = Diagnostic::new(span, format!("unknown block `{ident}`"));
                            if ident == "card" {
                                d = d.with_help(
                                    "`card` is now `panel`, and a view's `cards` is `panels`",
                                );
                            } else if let Some(c) = closest(ident, top_level()) {
                                d = d.with_help(format!("did you mean `{c}`?"));
                            }
                            self.diags.push(d);
                            continue;
                        }
                        let expected_labels = 1;
                        if b.labels.len() != expected_labels {
                            let span = self.span(*file, b);
                            self.error(
                                span,
                                format!("`{ident}` blocks need one name, e.g. `{ident} \"name\" {{ ... }}`"),
                            );
                            continue;
                        }
                        blocks.entry(ident).or_default().push((*file, b));
                    }
                }
            }
        }
        blocks
    }

    /// Notes the names blocks declare, and which are declared twice.
    fn declare_names(&mut self, blocks: &BTreeMap<&str, Blocks<'_>>) {
        // A `map` is an entity, and is declared with the entities
        for (ident, kind) in Kind::ALL.iter().flat_map(|k| {
            let maps = (*k == Kind::Entity).then_some(("map", Kind::Entity));
            k.block().map(|block| (block, *k)).into_iter().chain(maps)
        }) {
            for (file, b) in blocks.get(ident).cloned().unwrap_or_default() {
                let name = label_text(&b.labels[0]).to_string();
                let span = self.span(file, &b.labels[0]).or_else(|| {
                    self.generated
                        .get(&(ident.to_string(), name.clone()))
                        .and_then(|(span, _)| *span)
                });
                let first = match self.names.entry(kind).or_default().entry(name.clone()) {
                    std::collections::btree_map::Entry::Vacant(v) => {
                        v.insert(span);
                        None
                    }
                    std::collections::btree_map::Entry::Occupied(o) => Some(*o.get()),
                };
                if let Some(first) = first {
                    self.defined_twice(kind.noun(), &name, span, first);
                }
            }
        }
    }

    /// Functions and procedures, whose names must not clash with the engine's
    /// own functions and effects, or with each other. One which clashes is
    /// rejected: it is read, so mistakes inside it are still reported, but
    /// left out of the game, so it hides nothing else. Gives the functions
    /// and the procedures accepted, then those rejected.
    fn sort_callables<'b>(
        &mut self,
        get: &impl Fn(&str) -> Blocks<'b>,
    ) -> (Blocks<'b>, Blocks<'b>, Vec<(&'static str, u32, &'b Block)>) {
        let mut accepted = [Vec::new(), Vec::new()];
        let mut rejected = Vec::new();
        for (index, (ident, builtin, noun)) in [
            ("function", FUNCTIONS, "a built-in function"),
            ("procedure", EFFECTS, "a built-in effect"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut seen: BTreeMap<String, Option<Span>> = BTreeMap::new();
            for (file, b) in get(ident) {
                let name = label_text(&b.labels[0]).to_string();
                let span = self.span(file, &b.labels[0]);
                let reserved = ident == "function" && RESERVED_FUNCTIONS.contains(&name.as_str());
                if builtin.contains(&name.as_str()) || reserved {
                    let noun = if reserved {
                        "kept for a built-in function to come"
                    } else {
                        noun
                    };
                    self.diags.push(
                        Diagnostic::new(
                            span,
                            format!("`{name}` is {noun}, so a {ident} cannot have that name"),
                        )
                        .with_help(format!("give the {ident} another name")),
                    );
                    rejected.push((ident, file, b));
                } else if let Some(first) = seen.insert(name.clone(), span) {
                    self.defined_twice(ident, &name, span, first);
                    rejected.push((ident, file, b));
                } else {
                    accepted[index].push((file, b));
                }
            }
            if ident == "procedure" {
                self.procedures = seen.into_keys().collect();
            }
        }
        let [functions, procedures] = accepted;
        (functions, procedures, rejected)
    }

    fn check_reaction_names(&mut self, blocks: &[(u32, &Block)]) {
        let mut seen: BTreeMap<String, Option<Span>> = BTreeMap::new();
        for (file, b) in blocks {
            let name = label_text(&b.labels[0]).to_string();
            let span = self.span(*file, &b.labels[0]);
            if let Some(first) = seen.insert(name.clone(), span) {
                self.defined_twice("reaction", &name, span, first);
            }
        }
    }

    fn read_each<T>(
        &mut self,
        blocks: &[(u32, &Block)],
        mut read: impl FnMut(&mut Self, u32, &Block) -> T,
    ) -> Vec<T> {
        blocks.iter().map(|(f, b)| read(self, *f, b)).collect()
    }

    // ----- helpers for reading values

    fn expr(&mut self, file: u32, attr: Option<&Attribute>) -> Option<Expr> {
        let attr = attr?;
        match convert(&attr.value, file) {
            Ok(mut e) => {
                let nesting = e.nesting();
                if nesting > MAX_NESTING {
                    self.diags.push(
                        Diagnostic::new(
                            e.span,
                            format!("this nests {nesting} deep, more than the {MAX_NESTING} an expression may"),
                        )
                        .with_help("give part of it a name, with a `let` or a `function`"),
                    );
                }
                if !self.bindings.is_empty() {
                    self.fill_rows(&mut e);
                }
                self.put_in_texts(&mut e);
                Some(e)
            }
            Err(d) => {
                self.diags.push(d);
                None
            }
        }
    }

    /// Reports a name given to two blocks of a kind, where it is given again
    /// and, if it is known, where it was first.
    fn defined_twice(&mut self, noun: &str, name: &str, again: Option<Span>, first: Option<Span>) {
        let d = self.sources.defined_twice(noun, name, again, first);
        self.diags.push(d);
    }

    /// Reports a missing argument, unless the block has a misspelling of it,
    /// which is already reported as an unknown argument with a suggestion.
    fn missing(&mut self, file: u32, block: &Block, key: &str, message: String) {
        if !Self::misspelt(block, key) {
            let span = self.span(file, block);
            self.error(span, message);
        }
    }

    /// As `missing`, with help saying how to give it.
    fn missing_with_help(
        &mut self,
        file: u32,
        block: &Block,
        key: &str,
        message: String,
        help: &str,
    ) {
        if !Self::misspelt(block, key) {
            let span = self.span(file, block);
            self.diags
                .push(Diagnostic::new(span, message).with_help(help));
        }
    }

    /// Whether `key` is in the block misspelt, which is said of its own.
    fn misspelt(block: &Block, key: &str) -> bool {
        block.body.iter().any(|s| {
            let name = match s {
                Structure::Attribute(a) => a.key.as_str(),
                Structure::Block(b) => b.ident.as_str(),
            };
            name != key && closest(name, [key]).is_some()
        })
    }

    fn required_expr(
        &mut self,
        file: u32,
        attr: Option<&Attribute>,
        block: &Block,
        key: &str,
        what: &str,
    ) -> Option<Expr> {
        if attr.is_none() {
            self.missing(file, block, key, format!("{what} needs `{key}`"));
        }
        self.expr(file, attr)
    }

    fn string(&mut self, file: u32, attr: Option<&Attribute>) -> Option<String> {
        let e = self.expr(file, attr)?;
        match e.kind {
            ExprKind::String(s) => Some(s),
            _ => {
                self.error(e.span, "expected text in quotes, e.g. \"Strength\"");
                None
            }
        }
    }

    /// Words which are read as they are shown: text in quotes, which may work
    /// values out, e.g. `"${entity.wren.name} wins"` (see Words read as they
    /// are shown in docs/dsl/text-templates.md).
    fn words(&mut self, file: u32, attr: Option<&Attribute>) -> Option<Expr> {
        let e = self.expr(file, attr)?;
        match e.kind {
            ExprKind::String(_) | ExprKind::Template(_) => Some(e),
            _ => {
                self.error(
                    e.span,
                    "expected text in quotes, e.g. \"The village gathers\"",
                );
                None
            }
        }
    }

    /// One of a fixed set of words, written as text, and the value each
    /// stands for (see Language limits 7 in docs/dsl/language-rules.md). Nothing if it is not
    /// written, and, with what is wrong said, nothing if it is not one of
    /// them: the caller says what it is then.
    fn keyword<T: Copy>(
        &mut self,
        file: u32,
        attr: Option<&Attribute>,
        key: &str,
        words: &[(&str, T)],
    ) -> Option<T> {
        self.keyword_helped(file, attr, key, words, None)
    }

    /// As `keyword`, with help of its own where what each word does needs
    /// saying.
    fn keyword_helped<T: Copy>(
        &mut self,
        file: u32,
        attr: Option<&Attribute>,
        key: &str,
        words: &[(&str, T)],
        help: Option<&str>,
    ) -> Option<T> {
        let e = self.expr(file, attr)?;
        let said = match &e.kind {
            ExprKind::String(s) => Some(s.as_str()),
            _ => None,
        };
        if let Some((_, value)) = words.iter().find(|(word, _)| Some(*word) == said) {
            return Some(*value);
        }
        let quoted: Vec<String> = words.iter().map(|(w, _)| format!("\"{w}\"")).collect();
        let list = match quoted.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
            _ => quoted.join(""),
        };
        let not = said.map_or_else(String::new, |s| format!(", not \"{s}\""));
        let help = help.map(str::to_string).or_else(|| {
            words
                .first()
                .map(|(word, _)| format!("e.g. `{key} = \"{word}\"`"))
        });
        let mut d = Diagnostic::new(e.span, format!("`{key}` must be {list}{not}"));
        if let Some(help) = help {
            d = d.with_help(help);
        }
        self.diags.push(d);
        None
    }

    /// A least version, which must be in semver so it can be compared.
    fn min_version(&mut self, file: u32, attr: Option<&Attribute>) -> Option<MinVersion> {
        let span = self.expr(file, attr)?.span;
        let version = self.string(file, attr)?;
        if crate::version::Least::parse(&version).is_none() {
            self.diags.push(
                Diagnostic::new(span, format!("`{version}` is not a version in semver"))
                    .with_help("write three whole numbers, major.minor.patch, e.g. \"0.2.0\", or \"^0.2.0\" to also keep below the next version which may break it"),
            );
            return None;
        }
        Some(MinVersion { version, span })
    }

    fn bool(&mut self, file: u32, attr: Option<&Attribute>) -> bool {
        match self.expr(file, attr) {
            Some(Expr {
                kind: ExprKind::Bool(b),
                ..
            }) => b,
            Some(e) => {
                self.error(e.span, "expected `true` or `false`");
                false
            }
            None => false,
        }
    }

    /// A whole number of 0 or more, or `problem` if it is less.
    fn count(&mut self, file: u32, attr: &Attribute, problem: &str) -> Option<u64> {
        let n = self.number(file, Some(attr))?;
        let count = u64::try_from(n).ok();
        if count.is_none() {
            let span = self.span(file, attr);
            self.error(span, problem);
        }
        count
    }

    fn number(&mut self, file: u32, attr: Option<&Attribute>) -> Option<i64> {
        let e = self.expr(file, attr)?;
        let value = match &e.kind {
            ExprKind::Number(n) => n.to_int(),
            ExprKind::Unary(crate::expr::UnaryOp::Neg, inner) => match &inner.kind {
                ExprKind::Number(n) => n.to_int().and_then(i64::checked_neg),
                _ => None,
            },
            _ => None,
        };
        if value.is_none() {
            self.error(e.span, "expected a whole number");
        }
        value
    }

    /// Resolves a reference to a block of one of `kinds`, written either as a
    /// bare name or in full (e.g. `entity_type.item`).
    fn resolve_expr(&mut self, e: &Expr, kinds: &[Kind]) -> Option<String> {
        match e.path() {
            Some((name, rest)) if rest.is_empty() => self.resolve_name(name, e.span, kinds),
            Some(("engine", rest)) if kinds.contains(&Kind::Event) => {
                let name = format!("engine.{}", rest.join("."));
                self.diags.push(
                    Diagnostic::new(e.span, format!("`{name}` is one of the engine's own events, which only the engine sends"))
                        .with_help("rules and reactions can use it with `on`; to send an event, declare one with an `event` block"),
                );
                None
            }
            Some((prefix, rest)) if rest.len() == 1 => match Kind::from_prefix(prefix) {
                Some(kind) if kinds.contains(&kind) => {
                    if self
                        .names
                        .get(&kind)
                        .is_some_and(|t| t.contains_key(rest[0]))
                    {
                        Some(rest[0].to_string())
                    } else {
                        self.unknown(rest[0], e.span, &[kind]);
                        None
                    }
                }
                _ => {
                    self.expected(e.span, kinds);
                    None
                }
            },
            _ => {
                self.expected(e.span, kinds);
                None
            }
        }
    }

    fn resolve_name(&mut self, name: &str, span: Option<Span>, kinds: &[Kind]) -> Option<String> {
        let matches: Vec<Kind> = kinds
            .iter()
            .copied()
            .filter(|k| self.names.get(k).is_some_and(|t| t.contains_key(name)))
            .collect();
        match matches.as_slice() {
            [_] => Some(name.to_string()),
            [] => {
                self.unknown(name, span, kinds);
                None
            }
            many => {
                let forms: Vec<String> = many
                    .iter()
                    .filter_map(|k| k.prefix().map(|p| format!("`{p}.{name}`")))
                    .collect();
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("`{name}` could mean more than one thing here"),
                    )
                    .with_help(format!("write it in full, as {}", forms.join(" or "))),
                );
                None
            }
        }
    }

    fn unknown(&mut self, name: &str, span: Option<Span>, kinds: &[Kind]) {
        let nouns: Vec<&str> = kinds.iter().map(|k| k.noun()).collect();
        let mut d = Diagnostic::new(span, format!("unknown {} `{name}`", nouns.join(" or ")));
        let candidates: Vec<&str> = kinds
            .iter()
            .filter_map(|k| self.names.get(k))
            .flat_map(|t| t.keys().map(String::as_str))
            .collect();
        if let Some(c) = closest(name, candidates) {
            d = d.with_help(format!("did you mean `{c}`?"));
        }
        self.diags.push(d);
    }

    fn expected(&mut self, span: Option<Span>, kinds: &[Kind]) {
        let nouns: Vec<&str> = kinds.iter().map(|k| k.noun()).collect();
        self.error(span, format!("expected the name of {}", nouns.join(" or ")));
    }

    fn reference(&mut self, file: u32, attr: Option<&Attribute>, kinds: &[Kind]) -> Option<String> {
        let e = self.expr(file, attr)?;
        self.resolve_expr(&e, kinds)
    }

    fn type_expr(&mut self, e: &Expr) -> Option<AttrType> {
        if let Some(arg) = definition_of(e) {
            return self
                .resolve_expr(arg, &[Kind::EntityType])
                .map(|t| AttrType::Definition(Some(t)));
        }
        if let Some((arg, collection)) = collection_of(e) {
            return Some(collection(Box::new(self.type_expr(arg)?)));
        }
        match &e.kind {
            ExprKind::Var(name) => match type_word(name) {
                // Only a table's column holds one, as nothing else reads it
                Some(AttrType::Encounter) => {
                    self.error(
                        e.span,
                        "only a table's column holds an encounter, e.g. a random table of wandering creatures, whose row a rule starts with `start_encounter`",
                    );
                    None
                }
                Some(ty) => Some(ty),
                None => self
                    .resolve_expr(e, &[Kind::EntityType])
                    .map(AttrType::Entity),
            },
            ExprKind::GetAttr(..) => self
                .resolve_expr(e, &[Kind::EntityType])
                .map(AttrType::Entity),
            _ => {
                self.error(
                    e.span,
                    "expected a type: number, string, bool, point, enum, definition, definition(...), set(...), list(...) or an entity type",
                );
                None
            }
        }
    }

    /// What `values = [...]` of an attribute or a column holds: text in
    /// quotes, with none twice. `what` says whose they are, in an error.
    pub(super) fn fixed_values(
        &mut self,
        file: u32,
        values: Option<&Attribute>,
        what: &str,
    ) -> Option<Vec<String>> {
        let e = self.expr(file, values)?;
        let ExprKind::Array(items) = &e.kind else {
            self.error(
                e.span,
                "`values` must be a list of text, e.g. [\"near\", \"far\"]",
            );
            return None;
        };
        let mut list: Vec<String> = Vec::new();
        for item in items {
            let ExprKind::String(s) = &item.kind else {
                self.error(item.span, "`values` must be text in quotes");
                return None;
            };
            if list.contains(s) {
                self.diags.push(
                    Diagnostic::new(
                        item.span,
                        format!("\"{s}\" is in the `values` of {what} twice"),
                    )
                    .with_help("a value is listed once"),
                );
                continue;
            }
            list.push(s.clone());
        }
        Some(list)
    }

    // ----- top-level blocks
}

/// The part of a type which `values` fills: an `enum`, or the text a `set`
/// or `list` holds (which is then an `enum` of those values, so what
/// reads an `enum` holds each item to them), or `None` for any other type.
pub(super) fn values_slot(ty: &mut AttrType) -> Option<&mut AttrType> {
    match ty {
        AttrType::Enum(_) => Some(ty),
        AttrType::Set(inner) | AttrType::List(inner)
            if matches!(**inner, AttrType::String | AttrType::Enum(_)) =>
        {
            Some(inner.as_mut())
        }
        _ => None,
    }
}

/// The type a word names by itself, as an attribute, a column or a parameter
/// is declared with it: `enum` with no values yet, and `definition` of no
/// entity type in particular.
pub(super) fn type_word(word: &str) -> Option<AttrType> {
    Some(match word {
        "number" => AttrType::Number,
        "string" => AttrType::String,
        "bool" => AttrType::Bool,
        "point" => AttrType::Point,
        "region" => AttrType::Region,
        "status" => AttrType::Status,
        "encounter" => AttrType::Encounter,
        "enum" => AttrType::Enum(Vec::new()),
        "definition" => AttrType::Definition(None),
        _ => return None,
    })
}

/// What `definition(...)` is given, if that is what `e` is.
pub(super) fn definition_of(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Call(f, args) if f == "definition" && args.len() == 1 => Some(&args[0]),
        _ => None,
    }
}

/// How to make the type of a collection of another type.
type Collection = fn(Box<AttrType>) -> AttrType;

/// What `set(...)` or `list(...)` is given, and how to make the type of the
/// collection of it, if that is what `e` is.
pub(super) fn collection_of(e: &Expr) -> Option<(&Expr, Collection)> {
    match &e.kind {
        ExprKind::Call(f, args) if f == "set" && args.len() == 1 => Some((&args[0], AttrType::Set)),
        ExprKind::Call(f, args) if f == "list" && args.len() == 1 => {
            Some((&args[0], AttrType::List))
        }
        _ => None,
    }
}

/// An entity type as a column or an attribute names it, `beast` or
/// `entity_type.beast`.
pub(super) fn entity_type_named(e: &Expr) -> Option<&str> {
    match e.path().as_ref().map(|(r, x)| (*r, x.as_slice())) {
        Some((name, [])) | Some(("entity_type", &[name])) => Some(name),
        _ => None,
    }
}

/// Whether `name` can be used as the root of an expression.
pub(crate) fn is_root_name(name: &str) -> bool {
    ROOT_NAMES.contains(&name) || Kind::from_prefix(name).is_some()
}
