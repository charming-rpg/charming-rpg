//! The files a server keeps, and the archives of its worlds: `charming-rpg sweep`,
//! `pack`, `unpack`, `verify` and `backup`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

/// Where `charming-rpg serve` keeps files, and serves them from (see The file
/// store in docs/server/api-server.md). An object store's keys come from the environment
/// alone, as a flag shows in a list of processes.
pub(super) fn files_config(
    files: Option<&str>,
    origin: Option<String>,
    link_hosts: &[String],
    no_links: bool,
) -> Result<charming_rpg_server::FilesConfig, String> {
    let store = file_store(files)?;
    let key = match std::env::var("CHARMING_FILES_KEY")
        .ok()
        .filter(|v| !v.is_empty())
    {
        None => None,
        Some(hex) => {
            let key: Option<Vec<u8>> = (0..hex.len())
                .step_by(2)
                .map(|i| {
                    hex.get(i..i + 2)
                        .and_then(|p| u8::from_str_radix(p, 16).ok())
                })
                .collect();
            Some(key.filter(|k| k.len() >= 16).ok_or(
                "CHARMING_FILES_KEY must be at least 32 hex digits, e.g. from `openssl rand -hex 32`",
            )?)
        }
    };
    let hosts: Vec<String> = link_hosts
        .iter()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .collect();
    // Only the page's tests set this: they serve the picture to fetch from
    // one stand-in host on the stack's own network (web-tests/links.yml)
    let own_host = std::env::var("CHARMING_TEST_LINKS_OWN_HOST")
        .ok()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty());
    let links = match (no_links, hosts.is_empty(), own_host) {
        (true, true, _) => charming_rpg_server::Links::Off,
        (true, false, _) => {
            return Err("--no-links and --link-hosts cannot be given together".into());
        }
        (false, true, Some(host)) => charming_rpg_server::Links::OwnHost(host),
        (false, true, None) => charming_rpg_server::Links::Anywhere,
        (false, false, _) => charming_rpg_server::Links::Hosts(hosts),
    };
    Ok(charming_rpg_server::FilesConfig {
        store,
        key,
        origin,
        links,
    })
}

/// `charming-rpg files sweep`: removes every file nothing holds.
pub(super) fn sweep(
    worlds: &Path,
    files: Option<&str>,
    database: Option<&str>,
    dry_run: bool,
) -> ExitCode {
    let run = || -> Result<String, String> {
        let store = match file_store(files)? {
            Some(store) => store,
            None => Arc::new(
                charming_rpg_storage::files::FolderFiles::new(worlds.join("files"))
                    .map_err(|e| e.0)?,
            ),
        };
        let users = database
            .map(charming_rpg_storage::PostgresUsers::open)
            .transpose()
            .map_err(|e| e.0)?;
        let users = users
            .as_ref()
            .map(|u| u as &dyn charming_rpg_storage::UserStore);
        if users.is_none() {
            eprintln!(
                "Note: no --database-url, so files only users' libraries hold are counted as held by nothing"
            );
        }
        let swept = charming_rpg_storage::files::sweep(store.as_ref(), worlds, users, dry_run)
            .map_err(|e| e.0)?;
        if !swept.unread.is_empty() {
            let names: Vec<String> = swept
                .unread
                .iter()
                .map(|p| p.display().to_string())
                .collect();
            return Err(format!(
                "these world files could not be read, and may hold files, so nothing was removed: {}",
                names.join(", ")
            ));
        }
        let verb = if dry_run {
            "would be removed"
        } else {
            "removed"
        };
        Ok(format!(
            "{} files held by nothing {verb}, {}; {} held",
            swept.removed.len(),
            store.describe(),
            swept.held
        ))
    };
    match run() {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Each archive among `dirs` unpacked, and its kind's folder put in its
/// place; a note said for each whose game system is not the version it
/// names, beside the game system's folder given.
/// Each folder an archive is unpacked into is new, and only this process's,
/// and removed when what is returned for it is dropped.
pub(super) fn archives_as_folders(
    dirs: Vec<PathBuf>,
) -> Result<(Vec<PathBuf>, Vec<tempfile::TempDir>), String> {
    let mut out = Vec::new();
    let mut kept = Vec::new();
    let mut named = Vec::new();
    for dir in dirs {
        if !dir.is_file() {
            out.push(dir);
            continue;
        }
        let bytes =
            std::fs::read(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        let archive =
            charming_rpg_storage::archive::read(&bytes, &charming_rpg_storage::archive::ANY)
                .map_err(|e| format!("{} is not checked: {e}", dir.display()))?;
        let unpacked = tempfile::Builder::new()
            .prefix("charming-check-")
            .tempdir()
            .map_err(|e| format!("cannot make a folder to unpack {} into: {e}", dir.display()))?;
        let to = unpacked.path().to_path_buf();
        write_out(&archive, &to)?;
        kept.push(unpacked);
        if let Some(system) = archive.manifest.needs.system.clone() {
            named.push(system);
        }
        out.push(to.join(archive.manifest.kind.folder()));
    }
    for need in named {
        let Some(wanted) = need.version else { continue };
        let found = out.iter().find_map(|d| {
            let defs = charming_rpg_dsl::load_system(d).ok()?;
            (defs.system.id == need.id).then_some(defs.system.version)
        });
        if let Some(has) = found.filter(|has| *has != wanted) {
            eprintln!(
                "Note: the archive was made with {} {wanted}, and is checked with {has}",
                need.id
            );
        }
    }
    Ok((out, kept))
}

/// A scenario's, a layer's or a game system's folder as an archive; a game
/// system's with the scenarios in `with`.
pub(super) fn pack(
    folder: &Path,
    to: &Path,
    authors: Vec<String>,
    licence: Option<String>,
    attribution: Option<String>,
    system_dir: Option<&Path>,
    with: &[PathBuf],
) -> ExitCode {
    match packed(folder, authors, licence, attribution, system_dir, with) {
        Ok((bytes, manifest)) => match std::fs::write(to, bytes) {
            Ok(()) => {
                for line in manifest.words() {
                    println!("{line}");
                }
                println!("Written to {}", to.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Error: cannot write {}: {e}", to.display());
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The file in a packed folder keeping its lineage.
pub(super) const LINEAGE: &str = ".charming-lineage";

pub(super) fn packed(
    folder: &Path,
    authors: Vec<String>,
    licence: Option<String>,
    attribution: Option<String>,
    system_dir: Option<&Path>,
    with: &[PathBuf],
) -> Result<(Vec<u8>, charming_rpg_storage::archive::Manifest), String> {
    use charming_rpg_storage::archive::{Kind, Made, Manifest, Need, Needs};
    let files = folder_files(folder, true)?;
    let texts = files
        .iter()
        .filter(|(p, _)| charming_rpg_dsl::is_content_file(p))
        .filter_map(|(_, b)| std::str::from_utf8(b).ok());
    if !texts.clone().any(|t| {
        charming_rpg_dsl::layer_header_in(t).is_some()
            || charming_rpg_dsl::scenario_header_in(t).is_some()
    }) && texts
        .clone()
        .any(|t| charming_rpg_dsl::system_header_in(t).is_some())
    {
        if system_dir.is_some() {
            return Err(format!(
                "{} is a game system, which needs no game system named with --system",
                folder.display()
            ));
        }
        return packed_system(folder, files, authors, licence, attribution, with);
    }
    if !with.is_empty() {
        return Err(format!(
            "{} is not a game system, and only a game system carries scenarios with --with",
            folder.display()
        ));
    }
    let files = folder_files(folder, false)?;
    let texts = files
        .iter()
        .filter(|(p, _)| charming_rpg_dsl::is_content_file(p))
        .filter_map(|(_, b)| std::str::from_utf8(b).ok());
    let (kind, id, name, version, system, scenario) = if let Some(h) =
        texts.clone().find_map(charming_rpg_dsl::layer_header_in)
    {
        (Kind::Layer, h.id, h.name, h.version, h.system, h.scenario)
    } else if let Some(h) = texts.clone().find_map(charming_rpg_dsl::scenario_header_in) {
        (Kind::Scenario, h.id, h.name, h.version, h.system, None)
    } else {
        return Err(format!(
            "{} has no `system`, `scenario` or `layer` block, so it is neither a game system, a scenario nor house rules",
            folder.display()
        ));
    };
    let mut shared = (Vec::new(), Vec::new());
    let system_version = match system_dir {
        Some(dir) => {
            let defs = charming_rpg_dsl::load_system(dir).map_err(|f| f.render())?;
            // What the scenario or the house rules name beside the game
            // system, which is a need of its own
            let beside = shared_names(&defs);
            let loaded = if kind == Kind::Layer {
                // A layer which does not load without its scenario names none here
                charming_rpg_dsl::load_dirs_with(
                    &[dir.to_path_buf()],
                    &charming_rpg_dsl::Layers {
                        under: Vec::new(),
                        over: vec![folder.to_path_buf()],
                    },
                )
                .ok()
            } else {
                Some(
                    charming_rpg_dsl::load_dirs(&[dir.to_path_buf(), folder.to_path_buf()])
                        .map_err(|f| {
                            format!(
                                "{} is not checked with {system}:\n{}",
                                folder.display(),
                                f.render()
                            )
                        })?,
                )
            };
            if let Some(loaded) = loaded {
                let (tilesets, themes) = shared_names(&loaded);
                shared = (
                    tilesets
                        .into_iter()
                        .filter(|n| !beside.0.contains(n))
                        .collect(),
                    themes
                        .into_iter()
                        .filter(|n| !beside.1.contains(n))
                        .collect(),
                );
            }
            if defs.system.id != system {
                return Err(format!(
                    "{} is game system `{}`, and {} plays with `{system}`",
                    dir.display(),
                    defs.system.id,
                    folder.display()
                ));
            }
            (!defs.system.version.is_empty()).then_some(defs.system.version)
        }
        None => None,
    };
    let lineage = lineage_of(folder)?;
    let at = newest(folder, &files);
    let manifest = Manifest {
        format: charming_rpg_storage::archive::FORMAT,
        kind,
        id: id.clone(),
        name: name.unwrap_or_else(|| id.clone()),
        version,
        lineage,
        needs: Needs {
            system: Some(Need {
                id: system,
                version: system_version,
            }),
            scenario: scenario.map(|id| Need { id, version: None }),
            layers: Vec::new(),
            tilesets: shared.0,
            themes: shared.1,
        },
        made: Made {
            at,
            by: format!(
                "Charming {}, API {}",
                charming_rpg_server::VERSION,
                charming_rpg_server::API_VERSION
            ),
            revision: None,
        },
        authors,
        licence,
        attribution,
        files: Vec::new(),
    };
    let in_folder = files
        .into_iter()
        .map(|(p, b)| (format!("{}/{p}", kind.folder()), b))
        .collect();
    let bytes = charming_rpg_storage::archive::write(manifest, &in_folder, &BTreeMap::new())?;
    // Read back, so what is said of it counts its files
    let manifest =
        charming_rpg_storage::archive::read(&bytes, &charming_rpg_storage::archive::ANY)?.manifest;
    Ok((bytes, manifest))
}

/// The lineage kept in a folder, made and kept there the first time.
fn lineage_of(folder: &Path) -> Result<String, String> {
    Ok(match std::fs::read_to_string(folder.join(LINEAGE)) {
        Ok(kept) => kept.trim().to_string(),
        // One there, but not read, is not made again: the archive would be
        // another's
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!(
                "cannot read the lineage kept in {}: {e}",
                folder.join(LINEAGE).display()
            ));
        }
        Err(_) => {
            // Made once, and kept: it need not be secret, only not another's
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let seed = format!("{}\n{now}\n{}", folder.display(), std::process::id());
            let made: String = charming_rpg_storage::files::FileHash::of(seed.as_bytes())
                .hex()
                .chars()
                .take(32)
                .collect();
            std::fs::write(
                folder.join(LINEAGE),
                format!(
                    "{made}
"
                ),
            )
            .map_err(|e| format!("cannot keep its lineage in {}: {e}", folder.display()))?;
            made
        }
    })
}

/// The newest file's time among `files` of `folder`, in milliseconds, so the
/// same folder makes the same archive.
fn newest(folder: &Path, files: &BTreeMap<String, Vec<u8>>) -> u64 {
    files
        .keys()
        .filter_map(|p| std::fs::metadata(folder.join(p)).ok()?.modified().ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .max()
        .unwrap_or(0)
}

/// A name which is a folder's own: what an id is made of, as the server
/// reads it.
pub(super) fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// A game system's folder as an archive, with the scenarios of the folders
/// in `with`, which play with it. The system, and each scenario with it, is
/// checked first.
fn packed_system(
    folder: &Path,
    files: BTreeMap<String, Vec<u8>>,
    authors: Vec<String>,
    licence: Option<String>,
    attribution: Option<String>,
    with: &[PathBuf],
) -> Result<(Vec<u8>, charming_rpg_storage::archive::Manifest), String> {
    use charming_rpg_storage::archive::{Kind, Made, Manifest, Needs, SCENARIOS};
    let defs = charming_rpg_dsl::load_system(folder).map_err(|f| f.render())?;
    let (mut tilesets, mut themes) = shared_names(&defs);
    let system = defs.system;
    if !plain_name(&system.id) {
        return Err(format!(
            "the game system's id `{}` is not a plain name (lower case letters, digits, `_` and `-`), so it cannot be a folder's",
            system.id
        ));
    }
    let lineage = lineage_of(folder)?;
    let mut at = newest(folder, &files);
    let mut in_archive: BTreeMap<String, Vec<u8>> = files
        .into_iter()
        .map(|(p, b)| (format!("system/{p}"), b))
        .collect();
    let mut problems = Vec::new();
    let mut ids = Vec::new();
    for dir in with {
        let scenario = match carried_scenario(dir, &system.id) {
            Ok(scenario) => scenario,
            Err(e) => {
                problems.push(e);
                continue;
            }
        };
        if ids.contains(&scenario.id) {
            problems.push(format!(
                "{} is the scenario `{}`, which is carried already",
                dir.display(),
                scenario.id
            ));
            continue;
        }
        match charming_rpg_engine::draft::check_dirs_with(
            &[folder.to_path_buf(), dir.clone()],
            &charming_rpg_dsl::Layers::default(),
        ) {
            Err(failure) => {
                problems.push(format!(
                    "{} is not checked with {}:\n{}",
                    dir.display(),
                    system.id,
                    failure.render()
                ));
                continue;
            }
            Ok(_) => {
                // Loaded again, for what its maps and sheets name
                if let Ok(loaded) =
                    charming_rpg_dsl::load_dirs(&[folder.to_path_buf(), dir.clone()])
                {
                    let (t, h) = shared_names(&loaded);
                    tilesets.extend(t);
                    themes.extend(h);
                }
            }
        }
        at = at.max(newest(dir, &scenario.files));
        for (p, b) in scenario.files {
            in_archive.insert(format!("{SCENARIOS}/{}/{p}", scenario.id), b);
        }
        ids.push(scenario.id);
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let manifest = Manifest {
        format: charming_rpg_storage::archive::FORMAT,
        kind: Kind::System,
        id: system.id.clone(),
        name: if system.name.is_empty() {
            system.id.clone()
        } else {
            system.name
        },
        version: (!system.version.is_empty()).then_some(system.version),
        lineage,
        needs: Needs {
            tilesets,
            themes,
            ..Needs::default()
        },
        made: Made {
            at,
            by: format!(
                "Charming {}, API {}",
                charming_rpg_server::VERSION,
                charming_rpg_server::API_VERSION
            ),
            revision: None,
        },
        authors,
        licence,
        attribution,
        files: Vec::new(),
    };
    let bytes = charming_rpg_storage::archive::write(manifest, &in_archive, &BTreeMap::new())?;
    // Read back, so what is said of it counts its files
    let manifest =
        charming_rpg_storage::archive::read(&bytes, &charming_rpg_storage::archive::ANY)?.manifest;
    Ok((bytes, manifest))
}

/// The shared tile sets, and the shared themes, a game loaded names, each
/// once, in order: the tile sets its maps are drawn from, and the themes
/// (and what they extend) which are in `content/themes/`, not a game
/// system's own.
fn shared_names(defs: &charming_rpg_dsl::model::GameDefinition) -> (Vec<String>, Vec<String>) {
    let tilesets: std::collections::BTreeSet<String> = defs
        .entities
        .iter()
        .filter_map(|e| e.map.as_ref())
        .flat_map(|m| m.tilesets.iter().cloned())
        .collect();
    let themes: std::collections::BTreeSet<String> = defs
        .themes
        .iter()
        .flat_map(|t| t.chain.iter())
        .filter(|home| home.system.is_none())
        .map(|home| home.theme.clone())
        .collect();
    (tilesets.into_iter().collect(), themes.into_iter().collect())
}

/// A scenario carried: its id, and every file of its folder.
struct Carried {
    id: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// A scenario's folder, which plays with game system `system`.
fn carried_scenario(dir: &Path, system: &str) -> Result<Carried, String> {
    let files = folder_files(dir, true)?;
    let header = files
        .iter()
        .filter(|(p, _)| charming_rpg_dsl::is_content_file(p))
        .filter_map(|(_, b)| std::str::from_utf8(b).ok())
        .find_map(charming_rpg_dsl::scenario_header_in)
        .ok_or_else(|| {
            format!(
                "{} has no `scenario` block, so it is not a scenario to carry",
                dir.display()
            )
        })?;
    if header.system != system {
        return Err(format!(
            "{} is the scenario `{}`, which plays with `{}`, not with `{system}`",
            dir.display(),
            header.id,
            header.system
        ));
    }
    if !plain_name(&header.id) {
        return Err(format!(
            "the scenario's id `{}` is not a plain name (lower case letters, digits, `_` and `-`), so it cannot be a folder's",
            header.id
        ));
    }
    Ok(Carried {
        id: header.id,
        files,
    })
}

/// A folder's content files, `.charmrpg`, `.csv` and `.txt`, by their paths
/// in it, passing over those whose names start with `.`. With `all`, every
/// file, as a game system's pictures, stylesheets and notices are carried.
pub(super) fn folder_files(folder: &Path, all: bool) -> Result<BTreeMap<String, Vec<u8>>, String> {
    fn walk(
        root: &Path,
        dir: &Path,
        all: bool,
        out: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<(), String> {
        let entries =
            std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, all, out)?;
            } else if all
                || [".charmrpg", ".csv", ".txt"]
                    .iter()
                    .any(|e| name.to_ascii_lowercase().ends_with(e))
            {
                let rel = path
                    .strip_prefix(root)
                    .map_err(|e| e.to_string())?
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .collect::<Vec<_>>()
                    .join("/");
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                out.insert(rel, bytes);
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(folder, folder, all, &mut out)?;
    if out.is_empty() {
        return Err(format!("{} has no content files", folder.display()));
    }
    Ok(out)
}

/// An archive checked, then its files written into a new folder.
pub(super) fn unpack(path: &Path, folder: &Path) -> ExitCode {
    let run = || -> Result<charming_rpg_storage::archive::Manifest, String> {
        let bytes =
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let archive =
            charming_rpg_storage::archive::read(&bytes, &charming_rpg_storage::archive::ANY)?;
        if folder.exists()
            && std::fs::read_dir(folder)
                .map_err(|e| format!("cannot read {}: {e}", folder.display()))?
                .next()
                .is_some()
        {
            return Err(format!(
                "{} is not empty: unpack into a new folder",
                folder.display()
            ));
        }
        write_out(&archive, folder)?;
        Ok(archive.manifest)
    };
    match run() {
        Ok(manifest) => {
            for line in manifest.words() {
                println!("{line}");
            }
            println!("Written to {}", folder.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {} is not unpacked: {e}", path.display());
            ExitCode::FAILURE
        }
    }
}

/// An archive's files, and its manifest, written into `folder`, each at its
/// path, which the archive's reader has held to stay inside it.
pub(super) fn write_out(
    archive: &charming_rpg_storage::archive::Archive,
    folder: &Path,
) -> Result<(), String> {
    let manifest = serde_json::to_vec_pretty(&archive.manifest).map_err(|e| e.to_string())?;
    let all = archive
        .files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .chain([(charming_rpg_storage::archive::MANIFEST, manifest.as_slice())]);
    for (rel, bytes) in all {
        let to = folder.join(rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot make {}: {e}", parent.display()))?;
        }
        std::fs::write(&to, bytes).map_err(|e| format!("cannot write {}: {e}", to.display()))?;
    }
    Ok(())
}

/// Checks an archive as the server does as it is imported, up to what it
/// needs, which only the server it goes to can say, and says what it is.
pub(super) fn verify(path: &Path) -> ExitCode {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("Error: cannot read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    match charming_rpg_storage::archive::read(&bytes, &charming_rpg_storage::archive::ANY) {
        Ok(archive) => {
            for line in archive.manifest.words() {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {} is not taken: {e}", path.display());
            ExitCode::FAILURE
        }
    }
}

pub(super) fn backup(worlds: &Path, files: Option<&str>, to: &Path) -> ExitCode {
    let run = || -> Result<charming_rpg_storage::backup::BackedUp, String> {
        let store = match file_store(files)? {
            Some(store) => store,
            None => Arc::new(
                charming_rpg_storage::files::FolderFiles::new(worlds.join("files"))
                    .map_err(|e| e.0)?,
            ),
        };
        charming_rpg_storage::backup::back_up(worlds, store.as_ref(), to).map_err(|e| e.0)
    };
    match run() {
        Ok(done) => {
            println!(
                "Backed up {} worlds, {} files beside them, {} of kept house rules and {} pictures and sounds into {}",
                done.worlds.len(),
                done.beside.len(),
                done.layers,
                done.files,
                to.display()
            );
            for name in &done.left_out {
                println!(
                    "Not copied, on purpose: {name}, the key which seals each Discord webhook. After a restore, link Discord again in each world"
                );
            }
            if done.failed.is_empty() {
                return ExitCode::SUCCESS;
            }
            for (world, why) in &done.failed {
                eprintln!("Error: {world} could not be backed up: {why}");
            }
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Where files are kept, by `--files`: a folder, or an S3-compatible object
/// store whose keys come from the environment. `None` for the default, a
/// folder beside the world files.
pub(super) fn file_store(
    files: Option<&str>,
) -> Result<Option<Arc<dyn charming_rpg_storage::files::Files>>, String> {
    use charming_rpg_storage::files::{FolderFiles, S3Config, S3Files};
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    Ok(match files {
        None | Some("") => None,
        Some(s3) if s3.starts_with("s3://") => {
            let rest = &s3["s3://".len()..];
            let (bucket, prefix) = rest.split_once('/').unwrap_or((rest, ""));
            let need = |name: &str| {
                env(name).ok_or_else(|| format!("--files {s3} needs {name} in the environment"))
            };
            let config = S3Config {
                endpoint: need("CHARMING_S3_ENDPOINT")?,
                region: env("CHARMING_S3_REGION").unwrap_or_else(|| "us-east-1".into()),
                bucket: bucket.to_string(),
                prefix: prefix.trim_matches('/').to_string(),
                access_key: need("CHARMING_S3_ACCESS_KEY_ID")?,
                secret_key: need("CHARMING_S3_SECRET_ACCESS_KEY")?,
            };
            Some(Arc::new(S3Files::new(config).map_err(|e| e.0)?))
        }
        Some(folder) => Some(Arc::new(FolderFiles::new(folder).map_err(|e| e.0)?)),
    })
}
