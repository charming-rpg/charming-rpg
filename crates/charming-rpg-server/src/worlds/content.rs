//! The server's content: game systems and scenarios, listed and checked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError, Weak};

use serde::{Deserialize, Serialize};

use charming_rpg_dsl::Failure;
use charming_rpg_dsl::model::{GameDefinition, is_art_file};

use super::{WorldError, Worlds, check_name};

/// Every file under a directory, by path, with its length and when it was
/// last changed: what a kept game system was loaded from.
pub type FilesStamp = Vec<(PathBuf, u64, Option<std::time::SystemTime>)>;

/// A game system and scenario loaded, with the graph of them, for the
/// graph's questions (see The graph in MVP44.md).
pub struct ContentGraph {
    pub game: GameDefinition,
    pub graph: charming_rpg_dsl::graph::Graph,
}

/// The graphs kept, by game system and scenario, with a stamp of their files.
pub type Graphs = std::collections::BTreeMap<(String, String), (FilesStamp, Arc<ContentGraph>)>;

/// At most this many graphs are kept, as a fifth edition game's holds the whole game.
const GRAPHS_KEPT: usize = 8;

/// The designs loaded for the editor: by owner, id and revision, a design
/// loaded with its game system and its graph, and whether the design's own
/// files loaded, or only the game system's. The newest is last.
pub type DesignGraphs = Vec<((String, String, u64), Arc<ContentGraph>, bool)>;

/// At most this many designs are kept loaded.
const DESIGN_GRAPHS_KEPT: usize = 4;

/// What each design holds of its own, by owner, id and revision, for the GM
/// page. It is a few lines of words, not a game loaded, so a GM's designs
/// are all kept, as the graphs above, which hold a whole game each, cannot be.
pub type DesignThings = BTreeMap<(String, String, u64), Arc<crate::api::Own>>;

/// At most this many designs' things are kept.
const DESIGN_THINGS_KEPT: usize = 512;

/// The stamp of a directory's files, in path order, or `None` if one cannot
/// be read, so the system is loaded every time rather than kept.
pub(super) fn files_stamp(dir: &Path) -> Option<FilesStamp> {
    let mut stamp = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).ok()? {
            let entry = entry.ok()?;
            let meta = entry.metadata().ok()?;
            if meta.is_dir() {
                // A directory is in the stamp too, so one added or removed
                // is a change, though it holds no file.
                stamp.push((entry.path(), 0, meta.modified().ok()));
                todo.push(entry.path());
            } else {
                stamp.push((entry.path(), meta.len(), meta.modified().ok()));
            }
        }
    }
    stamp.sort();
    Some(stamp)
}

/// What the browser's module is sent of a game system for making a
/// character (`GET /api/v1/systems/{system}/creation`): its JSON, gzipped,
/// and a stamp of it for its `ETag`. One is made for every game which sends
/// something else, not for every world: worlds of one scenario, or games
/// which differ in nothing the module is sent, share it (see What the
/// module is sent in docs/page/module.md).
pub struct CreationRules {
    pub tag: String,
    pub json: Vec<u8>,
    pub gzipped: Vec<u8>,
    /// The games it was made for, so asking again for one of them is not
    /// worked out again. Not held: a world closed lets its game go.
    made_for: std::sync::Mutex<Vec<Weak<GameDefinition>>>,
}

/// The most sets of rules the server keeps for the module, the least lately
/// asked for forgotten first, and made again if asked for again: a server
/// plays a handful of game systems, each with its Content Layers, and a
/// scenario's worlds share theirs, so sixteen hold them all; a set is a few
/// megabytes at most (a fifth edition game's is about 2 MB, 0.3 gzipped), so what is kept
/// is bounded, whatever the worlds there are.
pub const MOST_CREATION_RULES: usize = 16;

/// The most games a set of rules remembers it was made for.
const MOST_GAMES_NOTED: usize = 64;

impl CreationRules {
    /// Whether it was made for this very game.
    fn made_for(&self, game: &Arc<GameDefinition>) -> bool {
        let noted = self.made_for.lock().unwrap_or_else(PoisonError::into_inner);
        let wanted = Arc::downgrade(game);
        noted
            .iter()
            .any(|w| w.strong_count() > 0 && w.ptr_eq(&wanted))
    }

    /// Notes a game it was found to suit, forgetting those which have gone,
    /// and the oldest beyond the most.
    fn note(&self, game: &Arc<GameDefinition>) {
        let mut noted = self.made_for.lock().unwrap_or_else(PoisonError::into_inner);
        noted.retain(|w| w.strong_count() > 0);
        let wanted = Arc::downgrade(game);
        if !noted.iter().any(|w| w.ptr_eq(&wanted)) {
            noted.push(wanted);
        }
        if noted.len() > MOST_GAMES_NOTED {
            noted.remove(0);
        }
    }
}

/// What the content list says of a game system which can be used.
fn system_info(id: &str, defs: &GameDefinition) -> SystemInfo {
    SystemInfo {
        id: id.into(),
        name: Some(defs.system.name.clone()),
        version: Some(defs.system.version.clone()),
        creation: defs.choice_process.as_ref().map(|p| p.label.clone()),
        description: defs.system.description.clone(),
        kind: Some(defs.system.kind.as_str().into()),
        errors: None,
    }
}

/// Why a game system cannot be used: a library holds characters by its id,
/// and looks it up by its directory, so a server needs them to be the same.
/// A directory whose name could not be an id, e.g. with a space in it, is the
/// exception, and is known by the id its game system gives.
pub(super) fn unmatched_system(directory: &str, id: &str) -> String {
    format!(
        "the game system in directory `{directory}` says its id is `{id}`; a server needs them to match, so rename the directory or change the id"
    )
}

/// The game systems and scenarios in the content directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub systems: Vec<SystemInfo>,
    pub scenarios: Vec<ScenarioInfo>,
    /// The Content Layers a world can be made with (see Content Layers in
    /// DSL.md).
    #[serde(default)]
    pub layers: Vec<LayerInfo>,
}

/// A Content Layer in the server's `layers` folder, or a GM's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerInfo {
    /// Its directory's name, used to make a world with it.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The game system it is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The one scenario it is for, which it goes over, if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    /// Why it cannot be used, if it has errors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errors: Option<String>,
    /// The design it is, for a GM's own, made in the workshop; none for the
    /// server's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
}

/// The layers a world is made with, by their ids: under the scenario, then
/// over it, each in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerIds {
    pub under: Vec<String>,
    pub over: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfo {
    /// Its id, used to create a world. Its directory's name too, unless that
    /// could not be an id.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Why it cannot be used, if it has errors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<String>,
    /// What making a character is called, if the game system says how.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creation: Option<String>,
    /// What the game is, if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What it is for, `game`, `example` or `test`, if it loads (see What a
    /// game system is for in DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioInfo {
    /// Its directory's name, used to create a world.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// e.g. "0.1.0", if it loads, and says its version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// What is going on, in a sentence or two, if it loads and says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The game system it is played with, if it loads with one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The least version of the game system it needs, if it says, e.g.
    /// "0.1.0".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_system_version: Option<String>,
    /// What it holds which a player may want to know first, e.g.
    /// "spiders", if it loads and says (see Content notes in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_notes: Vec<String>,
    /// The least age it suits, if it loads and says (see Content notes in
    /// DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_age: Option<u8>,
    /// Who answers for the GM as it starts, `auto` or `manual`, if it loads:
    /// with `auto`, its creator is a player unless they choose to be its GM
    /// (see A world with an automatic GM in docs/server/roles.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gm: Option<String>,
    /// Why it cannot be used, if its directory's name could not be an id.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<String>,
    /// The design it was published from, for a GM's own, made in the
    /// workshop; none for the server's (see Published scenarios in docs/server/api-server.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
}

impl ScenarioInfo {
    /// What is listed of a scenario which loads with game system `system`.
    pub fn of(id: String, system: &str, scenario: &charming_rpg_dsl::model::ScenarioDef) -> Self {
        ScenarioInfo {
            id,
            name: Some(scenario.name.clone()),
            version: (!scenario.version.is_empty()).then(|| scenario.version.clone()),
            description: scenario.description.clone(),
            system: Some(system.to_string()),
            min_system_version: scenario
                .min_system_version
                .as_ref()
                .map(|m| m.version.clone()),
            content_notes: scenario.content_notes.clone(),
            min_age: scenario.min_age,
            gm: Some(
                match scenario.gm {
                    charming_rpg_dsl::model::GmMode::Auto => "auto",
                    charming_rpg_dsl::model::GmMode::Manual => "manual",
                }
                .into(),
            ),
            errors: None,
            design: None,
        }
    }

    /// What is listed of a scenario which loads with no game system.
    fn bare(id: String, errors: Option<String>) -> Self {
        ScenarioInfo {
            id,
            name: None,
            version: None,
            description: None,
            system: None,
            min_system_version: None,
            content_notes: Vec::new(),
            min_age: None,
            gm: None,
            errors,
            design: None,
        }
    }
}

/// What checking a game system and scenario found, as `charming-rpg check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckReport {
    pub ok: bool,
    pub errors: Vec<Problem>,
    /// Every error as `charming-rpg check` shows it, with the source lines.
    pub report: String,
    /// What `charming-rpg check` warns of: allowed, and likely a mistake. Only a
    /// design's check gives them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Problem>,
}

/// The most files a design holds (see Designs in MVP44.md).
pub const DESIGN_FILES: usize = 64;
/// The most bytes one of its files holds.
pub const DESIGN_FILE_BYTES: usize = 256 * 1024;
/// The most bytes all its files hold.
pub const DESIGN_BYTES: usize = 2 * 1024 * 1024;

/// Why a design cannot have a file at `path`, if it cannot: a path within
/// it, with no `..`, ending `.charmrpg`, `.csv` or `.txt`, as a table's `source`
/// may be (see Declaring a table in docs/dsl/tables.md).
pub fn design_path_problem(path: &str) -> Option<String> {
    let inside = !path.is_empty()
        && path.len() <= 200
        && !path.contains('\\')
        && !path.contains('\0')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !inside {
        return Some(format!(
            "`{path}` is not a file in a design: a design's files are in its own folder, or one inside it, e.g. `monsters.csv` or `maps/crypt.charmrpg`"
        ));
    }
    // Named as content files were before they were `.charmrpg`, e.g. in a
    // design downloaded then
    if Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("hcl"))
    {
        let renamed = Path::new(path).with_extension(charming_rpg_dsl::EXTENSION);
        return Some(format!(
            "`{path}` is named as content files were before they were `.charmrpg`: rename it `{}`, and each `.hcl` file with it",
            renamed.display()
        ));
    }
    if !(charming_rpg_dsl::is_content_file(path)
        || charming_rpg_dsl::has_extension(path, "csv")
        || charming_rpg_dsl::has_extension(path, "txt"))
    {
        return Some(format!(
            "`{path}` is not a file a design holds: a design is text, its files ending `.charmrpg`, `.csv` or `.txt`; pictures and themes are not yet kept in one"
        ));
    }
    if path.starts_with("systems/") {
        return Some(format!(
            "`{path}` would be read as the game system's: a design's files cannot be in a folder called `systems`"
        ));
    }
    None
}

/// Why a design's files cannot be kept, if they cannot: each path, and the
/// limits on how many and how large.
pub fn design_files_problem(files: &BTreeMap<String, String>) -> Option<String> {
    if files.len() > DESIGN_FILES {
        return Some(format!(
            "a design holds at most {DESIGN_FILES} files, and this has {}",
            files.len()
        ));
    }
    let mut total = 0;
    for (path, text) in files {
        if let Some(problem) = design_path_problem(path) {
            return Some(problem);
        }
        if text.len() > DESIGN_FILE_BYTES {
            return Some(format!(
                "`{path}` is {} KB, and a design's file is at most {} KB",
                text.len().div_ceil(1024),
                DESIGN_FILE_BYTES / 1024
            ));
        }
        if text.contains('\0') {
            return Some(format!(
                "`{path}` has a NUL character, which cannot be stored"
            ));
        }
        total += text.len();
    }
    if total > DESIGN_BYTES {
        return Some(format!(
            "a design's files are at most {} MB in all, and these are {} KB",
            DESIGN_BYTES / (1024 * 1024),
            total.div_ceil(1024)
        ));
    }
    None
}

/// The files of a directory and those inside it, by their paths within
/// it: the text a game is written in, not its pictures.
pub(super) fn text_files(dir: &Path) -> Result<BTreeMap<String, String>, WorldError> {
    files_ending(dir, &[charming_rpg_dsl::EXTENSION, "csv", "txt"])
}

/// A game system's files, as it is loaded from memory: its text, and its
/// themes' stylesheets and drawings, which the loader reads (see Themes in
/// DSL.md).
fn system_files(dir: &Path) -> Result<BTreeMap<String, String>, WorldError> {
    files_ending(
        dir,
        &[charming_rpg_dsl::EXTENSION, "csv", "txt", "css", "svg"],
    )
}

/// The files of a directory and those inside it ending in one of `endings`.
fn files_ending(dir: &Path, endings: &[&str]) -> Result<BTreeMap<String, String>, WorldError> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    let unreadable =
        |e: std::io::Error| WorldError::Content(format!("cannot read {}: {e}", dir.display()));
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).map_err(unreadable)? {
            let path = entry.map_err(unreadable)?.path();
            if path.is_dir() {
                todo.push(path);
                continue;
            }
            let text_file = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| endings.contains(&e));
            if !text_file {
                continue;
            }
            let within = path
                .strip_prefix(dir)
                .map_err(|e| WorldError::Content(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path).map_err(unreadable)?;
            out.insert(within, text);
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// The file, relative to the content directory where it is inside it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

impl Worlds {
    /// The directory of a game system or scenario in the content directory.
    pub(super) fn content_dir(
        &self,
        what: &'static str,
        dir: &str,
        name: &str,
    ) -> Result<PathBuf, WorldError> {
        check_name(what, name)?;
        let path = self.config.content.join(dir).join(name);
        if path.is_dir() {
            return Ok(path);
        }
        // A GM's own layer, kept as it was used (see `gm_layers.rs`)
        if dir == "layers"
            && let Some(kept) = self.kept_layer(name)
        {
            return Ok(kept);
        }
        // A GM's published design (see `published.rs`)
        if dir == "scenarios"
            && let Some(kept) = self.kept_scenario(name)
        {
            return Ok(kept);
        }
        let found = if dir == "systems" {
            self.system_in_unplain_directory(name)
        } else {
            None
        };
        found.ok_or_else(|| WorldError::NoContent {
            what,
            name: name.into(),
        })
    }

    /// The directory of a game system whose directory could not be an id.
    /// Each such directory is loaded to know its id, and not again until a
    /// file in the game systems has changed, as this is asked for on every
    /// request for a picture of a game system which is not in a plain
    /// directory.
    fn system_in_unplain_directory(&self, id: &str) -> Option<PathBuf> {
        let root = self.config.content.join("systems");
        let stamp = files_stamp(&root);
        let lock = || self.unplain.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stamp) = &stamp
            && let Some((kept, found)) = &*lock()
            && kept == stamp
        {
            return found.get(id).cloned();
        }
        self.content_reads.fetch_add(1, Ordering::Relaxed);
        let unplain = self.directories("systems").into_iter();
        let unplain = unplain.filter(|d| check_name("content", d).is_err());
        let mut found = BTreeMap::new();
        for dir in unplain.map(|d| root.join(d)) {
            if let Ok(defs) = charming_rpg_dsl::load_system(&dir) {
                // The first, in directory order, has an id which two have
                found.entry(defs.system.id).or_insert(dir);
            }
        }
        let answer = found.get(id).cloned();
        if let Some(stamp) = stamp {
            *lock() = Some((stamp, found));
        }
        answer
    }

    /// How many times the content directory has been read to list it, or
    /// to find a game system in a directory which is not its id, since the
    /// server started.
    pub fn content_loads(&self) -> u64 {
        self.content_reads.load(Ordering::Relaxed)
    }

    /// The directories in a content directory, in order.
    fn directories(&self, dir: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.config.content.join(dir)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().to_str().map(String::from))
            .filter(|n| !n.starts_with('.'))
            .collect();
        names.sort();
        names
    }

    /// The plain names of the directories in a content directory, in order.
    pub(super) fn names(&self, dir: &str) -> Vec<String> {
        let mut names = self.directories(dir);
        names.retain(|n| check_name("content", n).is_ok());
        names
    }

    /// The game systems and scenarios which can be used to create worlds.
    /// A scenario is listed with the first game system it loads with.
    ///
    /// Every game system and scenario is loaded and checked to make the
    /// list, so it is kept, and made again only when a file in the game
    /// systems or scenarios has changed.
    ///
    /// One request makes it at a time: any which come while it is being
    /// made wait for it, rather than each making it again, as the first
    /// page to open after a restart asks several things which need it.
    pub fn content(&self) -> Content {
        let stamp = || {
            files_stamp(&self.config.content.join("systems"))
                .zip(files_stamp(&self.config.content.join("scenarios")))
                .map(|(mut a, b)| {
                    a.extend(b);
                    // A server with no layers has no folder of them
                    a.extend(files_stamp(&self.config.content.join("layers")).unwrap_or_default());
                    a
                })
        };
        let lock = || self.listing.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = |stamp: &Option<FilesStamp>| match (stamp, &*lock()) {
            (Some(stamp), Some((kept, content))) if kept == stamp => Some(content.clone()),
            _ => None,
        };
        if let Some(content) = kept(&stamp()) {
            return content;
        }
        let _making = self
            .listing_made
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let stamp = stamp();
        if let Some(content) = kept(&stamp) {
            return content;
        }
        let content = self.list_content();
        if let Some(stamp) = stamp {
            *lock() = Some((stamp, content.clone()));
        }
        content
    }

    fn list_content(&self) -> Content {
        self.content_reads.fetch_add(1, Ordering::Relaxed);
        let root = &self.config.content;
        let mut systems = Vec::new();
        let mut usable = Vec::new();
        let plain = self.names("systems");
        for directory in self.directories("systems") {
            let dir = root.join("systems").join(&directory);
            let is_plain = plain.contains(&directory);
            let stamp = files_stamp(&dir);
            self.definitions_read.fetch_add(1, Ordering::Relaxed);
            let info = match charming_rpg_dsl::load_system(&dir) {
                Ok(defs) if is_plain && defs.system.id != directory => SystemInfo {
                    errors: Some(unmatched_system(&directory, &defs.system.id)),
                    id: directory,
                    name: None,
                    version: None,
                    creation: None,
                    description: None,
                    kind: None,
                },
                Ok(defs) if !is_plain && plain.contains(&defs.system.id) => SystemInfo {
                    errors: Some(format!(
                        "the game system in directory `{directory}` has the id of directory `{}`",
                        defs.system.id
                    )),
                    id: directory,
                    name: None,
                    version: None,
                    creation: None,
                    description: None,
                    kind: None,
                },
                Ok(defs) => {
                    let id = defs.system.id.clone();
                    usable.push((id.clone(), dir));
                    let info = system_info(&id, &defs);
                    // Kept for drafts too, which would otherwise load it again
                    self.keep_system(id, stamp, Arc::new(defs));
                    info
                }
                Err(f) => SystemInfo {
                    id: directory,
                    name: None,
                    version: None,
                    creation: None,
                    description: None,
                    kind: None,
                    errors: Some(f.render()),
                },
            };
            systems.push(info);
        }
        systems.sort_by(|a: &SystemInfo, b| a.id.cmp(&b.id));
        let plain = self.names("scenarios");
        let unusable: Vec<ScenarioInfo> = self
            .directories("scenarios")
            .into_iter()
            .filter(|d| !plain.contains(d))
            .map(|id| {
                let errors = format!(
                    "the name of scenario directory `{id}` could not be an id; rename the directory, with lower case letters, digits, `_` and `-`"
                );
                ScenarioInfo::bare(id, Some(errors))
            })
            .collect();
        let mut scenarios = plain
            .into_iter()
            .map(|id| {
                let dir = root.join("scenarios").join(&id);
                // A scenario loads only with the game system it names, as
                // `charming-rpg check` holds it to, so that one alone is tried,
                // or each in turn if it names none this server can use:
                // loading it with each would read a fifth edition game for every scenario
                // of a game system after it
                let named = charming_rpg_dsl::scenario_header(&dir).map(|h| h.system);
                let named = usable.iter().find(|(s, _)| Some(s) == named.as_ref());
                let tried = named.map_or_else(|| usable.iter().collect(), |n| vec![n]);
                let found = tried.into_iter().find_map(|(system, system_dir)| {
                    self.definitions_read.fetch_add(1, Ordering::Relaxed);
                    let defs = charming_rpg_dsl::load_game(system_dir, &dir).ok()?;
                    Some((system.clone(), defs.scenario))
                });
                match found {
                    Some((system, scenario)) => ScenarioInfo::of(id, &system, &scenario),
                    None => ScenarioInfo::bare(id, None),
                }
            })
            .chain(unusable)
            .collect::<Vec<ScenarioInfo>>();
        scenarios.sort_by(|a, b| a.id.cmp(&b.id));
        let layers = self.list_layers(&usable);
        Content {
            systems,
            scenarios,
            layers,
        }
    }

    /// Each layer, loaded with the game system it is over, and the scenario
    /// it is for if it names one, to say whether it can be used.
    fn list_layers(&self, usable: &[(String, PathBuf)]) -> Vec<LayerInfo> {
        let root = &self.config.content;
        let mut layers: Vec<LayerInfo> = self
            .directories("layers")
            .into_iter()
            .map(|id| {
                let dir = root.join("layers").join(&id);
                let unusable = |errors: String| LayerInfo {
                    id: id.clone(),
                    name: None,
                    version: None,
                    description: None,
                    system: None,
                    scenario: None,
                    errors: Some(errors),
                    design: None,
                };
                if check_name("layer", &id).is_err() {
                    return unusable(format!(
                        "the name of layer directory `{id}` could not be an id; rename the directory, with lower case letters, digits, `_` and `-`"
                    ));
                }
                let Some(header) = charming_rpg_dsl::layer_header(&dir) else {
                    return unusable(format!(
                        "layer directory `{id}` has no `layer` block, saying the game system it is over"
                    ));
                };
                let Some((_, system_dir)) = usable.iter().find(|(s, _)| *s == header.system) else {
                    return unusable(format!(
                        "layer `{id}` is over game system `{}`, which this server has not, or cannot use",
                        header.system
                    ));
                };
                let loaded = match &header.scenario {
                    Some(scenario) => charming_rpg_dsl::load_dirs_with(
                        &[system_dir.clone(), root.join("scenarios").join(scenario)],
                        &charming_rpg_dsl::Layers {
                            under: Vec::new(),
                            over: vec![dir],
                        },
                    ),
                    None => charming_rpg_dsl::load_dirs_with(
                        std::slice::from_ref(system_dir),
                        &charming_rpg_dsl::Layers {
                            under: vec![dir],
                            over: Vec::new(),
                        },
                    ),
                };
                match loaded {
                    Ok(game) => match game.layers.first() {
                        Some(l) => LayerInfo {
                            id: id.clone(),
                            name: Some(l.name.clone()),
                            version: (!l.version.is_empty()).then(|| l.version.clone()),
                            description: l.description.clone(),
                            system: Some(header.system.clone()),
                            scenario: header.scenario.clone(),
                            errors: None,
                            design: None,
                        },
                        None => unusable(format!("layer `{id}` did not load as a layer")),
                    },
                    Err(f) => unusable(self.in_content(&f.render())),
                }
            })
            .collect();
        layers.sort_by(|a, b| a.id.cmp(&b.id));
        layers
    }

    /// Where each layer of a world is, by its id.
    pub fn layer_dirs(&self, ids: &LayerIds) -> Result<charming_rpg_dsl::Layers, WorldError> {
        let dirs = |list: &[String]| -> Result<Vec<PathBuf>, WorldError> {
            list.iter()
                .map(|id| self.content_dir("layer", "layers", id))
                .collect()
        };
        Ok(charming_rpg_dsl::Layers {
            under: dirs(&ids.under)?,
            over: dirs(&ids.over)?,
        })
    }

    /// The name and version of a game system, if it can be used.
    ///
    /// It is kept, as `system_definitions` keeps it: a library's list of
    /// characters, and the workshop's of designs, ask it of each, and
    /// A fifth edition game takes half a second to read and check.
    pub fn system(&self, id: &str) -> Result<SystemInfo, WorldError> {
        Ok(system_info(id, &*self.system_definitions(id)?))
    }

    /// What the browser's module is sent of a game system with Content
    /// Layers under it (see `creation_rules_of`).
    pub fn creation_rules(
        &self,
        id: &str,
        layers: &[String],
    ) -> Result<Arc<CreationRules>, WorldError> {
        let game = self.draft_definitions(id, layers)?;
        self.creation_rules_of(game)
    }

    /// What the browser's module is sent of a game already loaded: a world's,
    /// which has its scenario's rules too (see Characters fitting a scenario
    /// in docs/dsl/scenarios.md).
    ///
    /// Kept by what is sent, not by the game: worlds of one scenario, each
    /// with a game of its own, share one set, written and gzipped once. The
    /// game is cut and written for each new game asked about, to see whether
    /// it sends what a set kept does; the same game again is known. Only
    /// `MOST_CREATION_RULES` are kept.
    pub fn creation_rules_of(
        &self,
        game: Arc<GameDefinition>,
    ) -> Result<Arc<CreationRules>, WorldError> {
        use std::io::Write;
        let lock = || {
            self.creation_rules
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        // Kept in the order last asked for, the oldest first
        let used = |kept: &mut Vec<Arc<CreationRules>>, at: usize| {
            let rules = kept.remove(at);
            kept.push(Arc::clone(&rules));
            rules
        };
        {
            let mut kept = lock();
            if let Some(at) = kept.iter().position(|r| r.made_for(&game)) {
                return Ok(used(&mut kept, at));
            }
        }
        // In the API's form, as the module reads it, with no source spans
        // (see `charming_rpg_dsl::wire`)
        let cut = charming_rpg_engine::draft::for_module(&game);
        let json = charming_rpg_dsl::wire::module(|| serde_json::to_vec(&cut))
            .map_err(|e| WorldError::Content(format!("cannot write the game system: {e}")))?;
        let tag = format!("\"{}\"", crate::web::stamp(&json));
        let mut kept = lock();
        if let Some(at) = kept.iter().position(|r| r.tag == tag) {
            let rules = used(&mut kept, at);
            rules.note(&game);
            return Ok(rules);
        }
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let gzipped = encoder
            .write_all(&json)
            .and_then(|()| encoder.finish())
            .map_err(|e| WorldError::Content(format!("cannot compress the game system: {e}")))?;
        let made = Arc::new(CreationRules {
            tag,
            json,
            gzipped,
            made_for: std::sync::Mutex::default(),
        });
        made.note(&game);
        kept.push(Arc::clone(&made));
        if kept.len() > MOST_CREATION_RULES {
            kept.remove(0);
        }
        Ok(made)
    }

    /// How many sets of rules for the module are kept now.
    pub fn creation_rules_kept(&self) -> usize {
        self.creation_rules
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// How many times a game system's files have been read and checked,
    /// alone or with a scenario, to list the content or for drafts, since
    /// the server started.
    pub fn definitions_loads(&self) -> u64 {
        self.definitions_read.load(Ordering::Relaxed)
    }

    /// The definitions kept by `key`, if they were loaded from files
    /// stamped `stamp`.
    fn kept_system(&self, key: &str, stamp: &Option<FilesStamp>) -> Option<Arc<GameDefinition>> {
        let systems = self.systems.lock().unwrap_or_else(PoisonError::into_inner);
        match (stamp, systems.get(key)) {
            (Some(stamp), Some((kept, defs))) if kept == stamp => Some(Arc::clone(defs)),
            _ => None,
        }
    }

    /// Definitions kept by `key`, with the stamp of the files they were
    /// loaded from, if it could be had.
    fn keep_system(&self, key: String, stamp: Option<FilesStamp>, defs: Arc<GameDefinition>) {
        if let Some(stamp) = stamp {
            let mut systems = self.systems.lock().unwrap_or_else(PoisonError::into_inner);
            systems.insert(key, (stamp, defs));
        }
    }

    /// The definitions kept by `key`, or loaded by `load` and kept, from
    /// files stamped by `stamp`. One load at a time: requests which come
    /// together, as a page's do, wait for the one under way, rather than
    /// each loading the game again.
    fn kept_or_loaded(
        &self,
        key: &str,
        stamp: impl Fn() -> Option<FilesStamp>,
        load: impl FnOnce() -> Result<GameDefinition, WorldError>,
    ) -> Result<Arc<GameDefinition>, WorldError> {
        if let Some(defs) = self.kept_system(key, &stamp()) {
            return Ok(defs);
        }
        let _loading = self
            .systems_loading
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let stamp = stamp();
        if let Some(defs) = self.kept_system(key, &stamp) {
            return Ok(defs);
        }
        self.definitions_read.fetch_add(1, Ordering::Relaxed);
        let defs = Arc::new(load()?);
        self.keep_system(key.to_string(), stamp, Arc::clone(&defs));
        Ok(defs)
    }

    /// A picture from a game system's `art` folder, with its media type.
    pub fn art(&self, system: &str, file: &str) -> Result<(&'static str, Vec<u8>), WorldError> {
        let none = || WorldError::NoContent {
            what: "picture",
            name: file.into(),
        };
        if !is_art_file(file) {
            return Err(none());
        }
        let dir = self.content_dir("game system", "systems", system)?;
        let bytes = std::fs::read(dir.join("art").join(file)).map_err(|_| none())?;
        let kind = match file.rsplit('.').next() {
            Some("webp") => "image/webp",
            Some("png") => "image/png",
            _ => "image/jpeg",
        };
        Ok((kind, bytes))
    }

    /// A file of a theme, as it is served: a stylesheet kept to the sheets
    /// using its theme, or a picture, each checked again (see Themes in
    /// DSL.md). A game system's own theme is in its `theme` folder, and a
    /// shared one in `themes/<theme>`.
    pub fn theme_file(
        &self,
        system: Option<&str>,
        theme: &str,
        file: &str,
    ) -> Result<(&'static str, String), WorldError> {
        let none = || WorldError::NoContent {
            what: "theme file",
            name: file.into(),
        };
        if !charming_rpg_dsl::themes::is_theme_file(file) {
            return Err(none());
        }
        let dir = match system {
            Some(system) => self
                .content_dir("game system", "systems", system)?
                .join("theme"),
            None => {
                check_name("theme", theme)?;
                self.config.content.join("themes").join(theme)
            }
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).map_err(|_| none());
        let text = read(file)?;
        if file.ends_with(".svg") {
            return match charming_rpg_dsl::themes::svg_problem(&text) {
                None => Ok(("image/svg+xml", text)),
                Some(_) => Err(none()),
            };
        }
        if charming_rpg_dsl::themes::css_problem(&text).is_some() {
            return Err(none());
        }
        let name =
            charming_rpg_dsl::themes::theme_name(&read("theme.charmrpg")?).ok_or_else(none)?;
        Ok((
            "text/css; charset=utf-8",
            charming_rpg_dsl::themes::scoped_css(&name, &text),
        ))
    }

    /// A game system on its own, which is all a draft needs. It is loaded
    /// once and kept, and loaded again when any of its files changes: a big
    /// game system takes a quarter of a second to read and check, which
    /// every request of a draft would otherwise spend.
    pub fn system_definitions(&self, id: &str) -> Result<Arc<GameDefinition>, WorldError> {
        let dir = self.content_dir("game system", "systems", id)?;
        self.kept_or_loaded(
            id,
            || files_stamp(&dir),
            || {
                let defs = charming_rpg_dsl::load_system(&dir)
                    .map_err(|f| WorldError::Content(f.render()))?;
                if defs.system.id != id {
                    return Err(WorldError::Content(unmatched_system(id, &defs.system.id)));
                }
                Ok(defs)
            },
        )
    }

    /// A game system with Content Layers under it, by id, as a draft made
    /// with them needs: kept, and loaded again when a file of either
    /// changes, as `system_definitions` is (see Content Layers in docs/dsl/content-layers.md).
    pub fn draft_definitions(
        &self,
        id: &str,
        layers: &[String],
    ) -> Result<Arc<GameDefinition>, WorldError> {
        if layers.is_empty() {
            return self.system_definitions(id);
        }
        let dir = self.content_dir("game system", "systems", id)?;
        let ids = LayerIds {
            under: layers.to_vec(),
            over: Vec::new(),
        };
        let dirs = self.layer_dirs(&ids)?;
        let stamp = || {
            std::iter::once(&dir)
                .chain(&dirs.under)
                .map(|d| files_stamp(d))
                .collect::<Option<Vec<_>>>()
                .map(|all| all.into_iter().flatten().collect::<Vec<_>>())
        };
        let key = format!("{id} with {}", layers.join(", "));
        self.kept_or_loaded(&key, stamp, || {
            let defs = charming_rpg_dsl::load_dirs_with(std::slice::from_ref(&dir), &dirs)
                .map_err(|f| WorldError::Content(self.in_content(&f.render())))?;
            if defs.system.id != id {
                return Err(WorldError::Content(unmatched_system(id, &defs.system.id)));
            }
            Ok(defs)
        })
    }

    /// A game system and scenario, loaded and checked, with their graph,
    /// worked out again only when a file of either has changed.
    pub fn graph(&self, system: &str, scenario: &str) -> Result<Arc<ContentGraph>, WorldError> {
        let system_dir = self.content_dir("game system", "systems", system)?;
        let scenario_dir = self.content_dir("scenario", "scenarios", scenario)?;
        let stamp = files_stamp(&system_dir)
            .zip(files_stamp(&scenario_dir))
            .map(|(mut a, b)| {
                a.extend(b);
                a
            });
        let key = (system.to_string(), scenario.to_string());
        let lock = || self.graphs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stamp) = &stamp
            && let Some((kept, graph)) = lock().get(&key)
            && kept == stamp
        {
            return Ok(Arc::clone(graph));
        }
        let game = charming_rpg_dsl::load_game(&system_dir, &scenario_dir)
            .map_err(|f| WorldError::Content(f.render()))?;
        if game.system.id != system {
            return Err(WorldError::Content(unmatched_system(
                system,
                &game.system.id,
            )));
        }
        let graph = charming_rpg_dsl::graph::Graph::of(&game);
        let made = Arc::new(ContentGraph { game, graph });
        if let Some(stamp) = stamp {
            let mut kept = lock();
            if kept.len() >= GRAPHS_KEPT && !kept.contains_key(&key) {
                kept.clear();
            }
            kept.insert(key, (stamp, Arc::clone(&made)));
        }
        Ok(made)
    }

    /// A path the loader gave, as it is within the content directory, so
    /// the server's own folders are not shown, e.g. `systems/uugh/rules.charmrpg`.
    pub fn in_content(&self, path: &str) -> String {
        let shown = Path::new(path)
            .strip_prefix(&self.config.content)
            .map_or_else(|_| path.to_string(), |p| p.to_string_lossy().into_owned());
        // A GM's own layer, kept beside the worlds, as its folder is named
        let kept = format!("{}/", self.kept_layers().display());
        shown.replace(&kept, "layers/")
    }

    /// Where a scenario's files are.
    pub fn scenario_dir(&self, scenario: &str) -> Result<std::path::PathBuf, WorldError> {
        self.content_dir("scenario", "scenarios", scenario)
    }

    /// A game system and scenario loaded and checked, with Content Layers
    /// under and over it, by id, to go on with or to change a world's layers
    /// to (see Content Layers in docs/dsl/content-layers.md).
    pub fn definitions_layered(
        &self,
        system: &str,
        scenario: &str,
        layers: &LayerIds,
    ) -> Result<GameDefinition, WorldError> {
        if layers.under.is_empty()
            && layers.over.is_empty()
            && let Some(kept) = self.kept_game(system, scenario)
        {
            return Ok(kept);
        }
        let system = self.content_dir("game system", "systems", system)?;
        let scenario = self.content_dir("scenario", "scenarios", scenario)?;
        let dirs = self.layer_dirs(layers)?;
        charming_rpg_dsl::load_game_with(&system, &scenario, &dirs)
            .map_err(|f| WorldError::Content(self.in_content(&f.render())))
    }

    /// A game system and scenario with no Content Layers, as `graph` keeps
    /// them until a file of either changes, so a world is made or a chapter
    /// started without reading a big game system again. A pair which does
    /// not load is none: the caller reads it, to say why.
    pub(super) fn kept_game(&self, system: &str, scenario: &str) -> Option<GameDefinition> {
        self.graph(system, scenario)
            .ok()
            .map(|kept| kept.game.clone())
    }

    /// A game system and scenario loaded and checked, to go on with.
    pub fn definitions(&self, system: &str, scenario: &str) -> Result<GameDefinition, WorldError> {
        if let Some(kept) = self.kept_game(system, scenario) {
            return Ok(kept);
        }
        let system = self.content_dir("game system", "systems", system)?;
        let scenario = self.content_dir("scenario", "scenarios", scenario)?;
        charming_rpg_dsl::load_game(&system, &scenario).map_err(|f| WorldError::Content(f.render()))
    }

    /// Checks a game system and scenario, and reports every error.
    pub fn check(&self, system: &str, scenario: &str) -> Result<CheckReport, WorldError> {
        let name = system;
        let system = self.content_dir("game system", "systems", system)?;
        let scenario = self.content_dir("scenario", "scenarios", scenario)?;
        Ok(match charming_rpg_dsl::load_game(&system, &scenario) {
            Ok(defs) if defs.system.id != name => {
                let message = unmatched_system(name, &defs.system.id);
                CheckReport {
                    ok: false,
                    errors: vec![Problem {
                        file: None,
                        line: None,
                        column: None,
                        message: message.clone(),
                        help: None,
                    }],
                    report: message,
                    warnings: Vec::new(),
                }
            }
            Ok(_) => CheckReport {
                ok: true,
                errors: Vec::new(),
                report: String::new(),
                warnings: Vec::new(),
            },
            Err(f) => CheckReport {
                ok: false,
                errors: self.problems(&f),
                report: f.render(),
                warnings: Vec::new(),
            },
        })
    }

    /// A scenario's files, to start a design from.
    pub fn scenario_files(&self, scenario: &str) -> Result<BTreeMap<String, String>, WorldError> {
        text_files(&self.content_dir("scenario", "scenarios", scenario)?)
    }

    /// A game system's files, by their paths as a design is loaded with
    /// them, `systems/<its folder>/...`.
    fn design_system_files(&self, system: &str) -> Result<Vec<(String, String)>, WorldError> {
        let dir = self.content_dir("game system", "systems", system)?;
        let named = dir
            .file_name()
            .map_or_else(|| system.to_string(), |n| n.to_string_lossy().into_owned());
        let mut files: Vec<(String, String)> = system_files(&dir)?
            .into_iter()
            .map(|(path, text)| (format!("systems/{named}/{path}"), text))
            .collect();
        // The shared themes beside the game systems, which any may name
        let themes = self.config.content.join("themes");
        if let Ok(entries) = std::fs::read_dir(&themes) {
            let mut dirs: Vec<std::path::PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.join("theme.charmrpg").is_file())
                .collect();
            dirs.sort();
            for theme in dirs {
                let name = theme
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                files.extend(
                    system_files(&theme)?
                        .into_iter()
                        .map(|(path, text)| (format!("themes/{name}/{path}"), text)),
                );
            }
        }
        Ok(files)
    }

    /// A design loaded with its game system, from memory, as `charming
    /// check` loads a scenario.
    fn load_design(
        &self,
        system: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<Result<GameDefinition, Failure>, WorldError> {
        self.load_design_as(system, files, false)
    }

    /// A design loaded as `load_design` does, or with its party still to
    /// come, for the workshop's forms (see `charming_rpg_dsl::load_design_sources`).
    fn load_design_as(
        &self,
        system: &str,
        files: &BTreeMap<String, String>,
        party_to_come: bool,
    ) -> Result<Result<GameDefinition, Failure>, WorldError> {
        let game_files = self.design_system_files(system)?;
        let all: Vec<(&str, &str)> = game_files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .chain(files.iter().map(|(p, t)| (p.as_str(), t.as_str())))
            .collect();
        // A layer design is checked as a layer over its game system alone,
        // as `charming-rpg check <system> --under <layer>` does (see Content
        // Layers in docs/dsl/content-layers.md)
        if is_layer_design(files) {
            return Ok(charming_rpg_dsl::load_sources_placed(
                &all,
                &SYSTEM_PLACES,
                charming_rpg_dsl::Place::Under(0),
                false,
            ));
        }
        Ok(charming_rpg_engine::draft::checked(if party_to_come {
            charming_rpg_dsl::load_design_sources(&all)
        } else {
            charming_rpg_dsl::load_sources(&all, true)
        }))
    }

    /// The game system's own blocks of a kind, as written, for a layer
    /// design's forms to change (see Content Layers in docs/dsl/content-layers.md).
    pub fn game_blocks(
        &self,
        system: &str,
        kind: &str,
    ) -> Result<Vec<charming_rpg_dsl::structure::TopBlock>, WorldError> {
        let files = self.design_system_files(system)?;
        let all: Vec<(&str, &str)> = files
            .iter()
            .filter(|(p, _)| p.starts_with("systems/"))
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        Ok(charming_rpg_dsl::structure::top_blocks(&all, kind))
    }

    /// A design loaded with its party still to come, for what the workshop's
    /// forms make, such as a recipe's blocks, which a design just made may
    /// take before its first character; or what else is wrong with it.
    pub fn design_game_for_forms(
        &self,
        system: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<Result<GameDefinition, String>, WorldError> {
        Ok(self
            .load_design_as(system, files, true)?
            .map_err(|f| f.render()))
    }

    /// A design loaded with its game system, to make a world from (see
    /// Play-testing in MVP44.md), or what is wrong with it, as `charming
    /// check` shows it.
    pub fn design_game(
        &self,
        system: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<Result<GameDefinition, String>, WorldError> {
        Ok(self.load_design(system, files)?.map_err(|f| f.render()))
    }

    /// A design checked with its game system, as `charming-rpg check` checks a
    /// scenario, with what it warns of. The design's files are read from
    /// memory beside the game system's, so nothing of a design is on disk.
    pub fn check_design(
        &self,
        system: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<CheckReport, WorldError> {
        Ok(match self.load_design(system, files)? {
            Ok(game) => {
                // All that `charming-rpg check` warns of: what the load found,
                // what the check of the game finds, and, of a whole game,
                // what its graph does (see `charming_rpg_dsl::warnings_of`)
                let mut diagnostics = charming_rpg_dsl::warnings(&game);
                // Only what is written in the design's own files: the game
                // system's findings are its author's, and its GM can neither
                // find nor change them, e.g. an event a scenario may send
                if !game.scenario.id.is_empty() {
                    diagnostics.extend(
                        charming_rpg_dsl::graph::findings(&game)
                            .iter()
                            .filter(|f| {
                                f.span
                                    .and_then(|s| game.sources.location(s))
                                    .is_none_or(|l| {
                                        !l.path.starts_with("systems/")
                                            && !l.path.starts_with("themes/")
                                    })
                            })
                            .map(|f| f.diagnostic()),
                    );
                }
                let failure = Failure {
                    diagnostics,
                    sources: game.sources,
                };
                CheckReport {
                    ok: true,
                    errors: Vec::new(),
                    report: String::new(),
                    warnings: self.problems(&failure),
                }
            }
            Err(f) => CheckReport {
                ok: false,
                errors: self.problems(&f),
                report: f.render(),
                warnings: Vec::new(),
            },
        })
    }

    /// A design loaded with its game system, and its graph, for the editor;
    /// and whether the design's own files loaded. A design with errors is
    /// its game system alone, so the editor can still offer the game's own.
    /// Kept by its owner, id and revision, so asking again costs nothing.
    pub fn design_graph(
        &self,
        owner: &str,
        design: &charming_rpg_storage::Design,
    ) -> Result<(Arc<ContentGraph>, bool), WorldError> {
        self.design_graph_with(
            owner,
            &design.id,
            design.revision,
            &design.system,
            &design.files,
        )
    }

    /// A design loaded as `design_graph` does, with a sheet made from a
    /// kind's sections for its type, which has none of its own, for the
    /// editor's preview (see The editor in MVP44.md). Kept apart from the
    /// design alone, by the type.
    pub fn design_graph_with_sheet(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        system: &str,
        files: &BTreeMap<String, String>,
        (ty, sheet): (&str, &str),
    ) -> Result<(Arc<ContentGraph>, bool), WorldError> {
        let mut with = files.clone();
        with.insert(format!("_sheet_made_for_{ty}.charmrpg"), sheet.to_string());
        self.design_graph_with(owner, &format!("{id}#{ty}"), revision, system, &with)
    }

    /// What a design holds of its own, worked out by `read` the first time
    /// it is asked for at a revision and kept. Reading it loads the design
    /// with its game system, so a GM with more designs than
    /// `DESIGN_GRAPHS_KEPT` loaded every one of them again each time the GM
    /// page was opened.
    pub(crate) fn design_things(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        read: impl FnOnce() -> crate::api::Own,
    ) -> Arc<crate::api::Own> {
        let key = (owner.to_string(), id.to_string(), revision);
        let kept = || {
            self.design_things
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(own) = kept().get(&key) {
            return Arc::clone(own);
        }
        let own = Arc::new(read());
        let mut kept = kept();
        // An older revision of the design is no longer wanted
        kept.retain(|k, _| !(k.0 == key.0 && k.1 == key.1));
        if kept.len() >= DESIGN_THINGS_KEPT {
            kept.clear();
        }
        kept.insert(key, Arc::clone(&own));
        own
    }

    /// How many times a design has been loaded with its game system, a miss
    /// of `design_graph`'s kept ones: what a slow page has been waiting on.
    pub fn design_loads(&self) -> usize {
        self.design_loads.load(Ordering::Relaxed)
    }

    fn design_graph_with(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        system: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<(Arc<ContentGraph>, bool), WorldError> {
        let key = (owner.to_string(), id.to_string(), revision);
        let kept = || {
            self.design_graphs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some((_, graph, loads)) = kept().iter().find(|(k, ..)| *k == key) {
            return Ok((Arc::clone(graph), *loads));
        }
        self.design_loads.fetch_add(1, Ordering::Relaxed);
        // Its party may be still to come: a design just made has none, and
        // the forms work it out all the same
        let (game, loads) = match self.load_design_as(system, files, true)? {
            Ok(game) => (game, true),
            Err(_) => {
                let game_files = self.design_system_files(system)?;
                let all: Vec<(&str, &str)> = game_files
                    .iter()
                    .map(|(p, t)| (p.as_str(), t.as_str()))
                    .collect();
                let game = charming_rpg_dsl::load_sources(&all, false)
                    .map_err(|f| WorldError::Content(f.render()))?;
                (game, false)
            }
        };
        let graph = charming_rpg_dsl::graph::Graph::of(&game);
        let loaded = Arc::new(ContentGraph { game, graph });
        let mut kept = kept();
        kept.retain(|(k, ..)| !(k.0 == key.0 && k.1 == key.1));
        kept.push((key, Arc::clone(&loaded), loads));
        if kept.len() > DESIGN_GRAPHS_KEPT {
            kept.remove(0);
        }
        Ok((loaded, loads))
    }

    pub(super) fn problems(&self, failure: &Failure) -> Vec<Problem> {
        failure
            .diagnostics
            .iter()
            .map(|d| {
                let at = d.span.and_then(|s| failure.sources.location(s));
                Problem {
                    file: at.as_ref().map(|l| {
                        Path::new(l.path)
                            .strip_prefix(&self.config.content)
                            .map_or_else(|_| l.path.to_string(), |p| p.display().to_string())
                    }),
                    line: at.as_ref().map(|l| l.line),
                    column: at.as_ref().map(|l| l.column),
                    message: d.message.clone(),
                    help: d.help.clone(),
                }
            })
            .collect()
    }
}

/// Where a design's game system's files are, as it is loaded with them.
const SYSTEM_PLACES: [(&str, charming_rpg_dsl::Place); 2] = [
    ("systems/", charming_rpg_dsl::Place::System),
    ("themes/", charming_rpg_dsl::Place::System),
];

/// Whether a design is a Content Layer, not a scenario: one of its files
/// has a `layer` block (see Content Layers in docs/dsl/content-layers.md).
pub fn is_layer_design(files: &BTreeMap<String, String>) -> bool {
    files
        .iter()
        .filter(|(path, _)| charming_rpg_dsl::is_content_file(path))
        .any(|(_, text)| text.lines().any(|l| l.starts_with("layer \"")))
}

#[cfg(test)]
mod tests {
    use super::design_path_problem;

    /// A table's `.csv` and a text's `.txt` are told whatever their case, as
    /// the loader reads them (see Files in docs/dsl/files.md)
    #[test]
    fn a_design_keeps_a_table_or_text_whatever_the_case_of_its_extension() {
        for path in [
            "monsters.csv",
            "Monsters.CSV",
            "text/Name.TXT",
            "maps/crypt.Charmrpg",
        ] {
            assert_eq!(design_path_problem(path), None, "{path}");
        }
        for path in ["art/face.PNG", "notes.md", "csv"] {
            assert!(design_path_problem(path).is_some(), "{path}");
        }
    }
}
