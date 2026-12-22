//! Backing up a folder of worlds, while a server has them open (see Backing
//! up in docs/server/stack.md): each world file copied as SQLite sees it at one moment,
//! and checked; what is kept beside the worlds; and the file store.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::files::{Files, FolderFiles};
use charming_rpg_engine::storage::StorageError;

/// What a backup copied, and what it could not.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BackedUp {
    /// The world files copied, by name, in order.
    pub worlds: Vec<String>,
    /// The other files beside them, such as a world's tokens, by name.
    pub beside: Vec<String>,
    /// The files left out on purpose, which the person backing up is told of,
    /// by name: the server's key for secrets.
    pub left_out: Vec<String>,
    /// How many files of a GM's kept house rules, in `layers`, were copied.
    pub layers: usize,
    /// How many files of pictures and sounds were copied.
    pub files: usize,
    /// The world files which could not be copied, and why.
    pub failed: Vec<(String, String)>,
}

/// Files SQLite or Charming keep beside a world file while it is open,
/// which are not copied: a copy of a world is whole without them.
const NOT_COPIED: [&str; 4] = ["-journal", "-wal", "-shm", "-lock"];

/// What is kept beside a world which a backup never copies: its lines and
/// veils, which may say something of a player's health or past, kept for
/// that world alone and never given to read in a backup (see Safety tools
/// in docs/server/api-server.md); and the answers the server keeps to requests sent again,
/// which hold what each asker was shown, and are of no use past an hour.
const NEVER_COPIED: [&str; 3] = [".safety.json", ".safety.json.new", "kept-answers.sqlite"];

/// The server's key for the secrets it keeps in files, such as each Discord
/// webhook's token, sealed. It is never backed up, so a backup holds nothing
/// which opens without it, and a restore costs only linking Discord again
/// (see Backing up in docs/server/stack.md).
pub const SECRETS_KEY: &str = "secrets.key";

/// Copies every world file in `worlds`, the files beside them, and every
/// file in `files`, into `to`, a new folder, or an empty one, which takes
/// the same layout: the worlds and what is beside them at its top, and the
/// file store in `files` within it. The worlds go first, so every file a
/// world copied names is in the store by the time it is copied. A world
/// which cannot be copied is said in `failed`, and the rest are copied.
pub fn back_up(worlds: &Path, files: &dyn Files, to: &Path) -> Result<BackedUp, StorageError> {
    let fail = |what: &str, path: &Path, e: std::io::Error| {
        StorageError(format!("could not {what} {}: {e}", path.display()))
    };
    if to.exists() {
        let mut inside = std::fs::read_dir(to).map_err(|e| fail("read", to, e))?;
        if inside.next().is_some() {
            return Err(StorageError(format!(
                "{} is not empty: back up into a new folder",
                to.display()
            )));
        }
    }
    std::fs::create_dir_all(to).map_err(|e| fail("make", to, e))?;
    let entries = std::fs::read_dir(worlds).map_err(|e| fail("read", worlds, e))?;
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    let mut done = BackedUp::default();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        if name == SECRETS_KEY {
            done.left_out.push(name);
            continue;
        }
        if NOT_COPIED
            .iter()
            .chain(&NEVER_COPIED)
            .any(|end| name.ends_with(end))
            || name == format!("{SECRETS_KEY}.new")
        {
            continue;
        }
        let copy = to.join(&name);
        if path.extension().is_some_and(|e| e == "db") {
            match copy_world(&path, &copy) {
                Ok(()) => done.worlds.push(name),
                Err(e) => {
                    let _ = std::fs::remove_file(&copy);
                    done.failed.push((name, e));
                }
            }
        } else {
            // e.g. `<id>.tokens.json`, and `files.key`, whose mode is copied
            // with it, so a secret stays its owner's alone
            std::fs::copy(&path, &copy).map_err(|e| fail("copy", &path, e))?;
            done.beside.push(name);
        }
    }
    let kept = worlds.join("layers");
    if kept.is_dir() {
        done.layers = copy_folder(&kept, &to.join("layers"))?;
    }
    let store = FolderFiles::new(to.join("files"))?;
    for hash in files.list()? {
        let Some(bytes) = files.get(&hash)? else {
            // Removed since it was listed, so nothing holds it
            continue;
        };
        store.put(&hash, &bytes)?;
        done.files += 1;
    }
    Ok(done)
}

/// Copies the files in a folder, and in the folders in it, as they are, and
/// says how many. Anything else, such as a link, is left.
fn copy_folder(from: &Path, to: &Path) -> Result<usize, StorageError> {
    let fail = |what: &str, path: &Path, e: std::io::Error| {
        StorageError(format!("could not {what} {}: {e}", path.display()))
    };
    std::fs::create_dir_all(to).map_err(|e| fail("make", to, e))?;
    let mut paths: Vec<PathBuf> = std::fs::read_dir(from)
        .map_err(|e| fail("read", from, e))?
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    let mut copied = 0;
    for path in paths {
        let Some(name) = path.file_name() else {
            continue;
        };
        let kind = std::fs::symlink_metadata(&path).map_err(|e| fail("read", &path, e))?;
        if kind.is_dir() {
            copied += copy_folder(&path, &to.join(name))?;
        } else if kind.is_file() {
            std::fs::copy(&path, to.join(name)).map_err(|e| fail("copy", &path, e))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Copies one world file, as it is at one moment, even while a server
/// writes to it, by SQLite's `VACUUM INTO`, and checks the copy is whole
/// and of the same layout.
fn copy_world(from: &Path, to: &Path) -> Result<(), String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let said = |e: rusqlite::Error| e.to_string();
    let source = Connection::open_with_flags(from, flags).map_err(said)?;
    let version: i64 = source
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(said)?;
    let target = to
        .to_str()
        .ok_or_else(|| format!("{} is not a name SQLite can write to", to.display()))?;
    source.execute("VACUUM INTO ?1", [target]).map_err(said)?;
    drop(source);
    let copy = Connection::open_with_flags(to, flags).map_err(said)?;
    let problems = crate::whole(&copy).map_err(said)?;
    if let Some(first) = problems.first() {
        return Err(format!("its copy is damaged: {first}"));
    }
    let copied: i64 = copy
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(said)?;
    if copied != version {
        return Err(format!(
            "its copy says layout {copied}, where the world says {version}"
        ));
    }
    Ok(())
}
