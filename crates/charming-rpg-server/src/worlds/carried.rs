//! A world carried out as an archive, and in again as a new world (see A
//! world in Archives in docs/server/api-server.md): the folder its copy and a world coming
//! in are staged in, and how a world file from outside is checked and moved
//! into place.

use std::path::PathBuf;
use std::sync::PoisonError;

use charming_rpg_engine::storage::Storage;
use charming_rpg_storage::{Role, SqliteStorage};

use super::tokens::new_token;
use super::{Tokens, WorldError, Worlds, check_name};
use crate::signin::User;

/// The folder inside the worlds folder a world's copy, and a world coming
/// in, are staged in. Nothing in it is a world: its files end in `.db`
/// only inside a folder of their own, which is removed as it is done with.
const STAGING: &str = "importing";

/// A staging folder of its own, removed when it is dropped, whatever
/// happened.
pub struct Staged {
    dir: PathBuf,
}

impl Staged {
    /// A file in the folder, which is not there yet.
    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        // The folder they were in goes when it is empty
        if let Some(parent) = self.dir.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

impl Worlds {
    /// A new folder to stage a world's file in, inside the worlds folder, so
    /// a file moved from it is moved on the same disc, whole or not at all.
    pub fn staging(&self) -> Result<Staged, WorldError> {
        let named = new_token()?;
        let dir = self.config.worlds.join(STAGING).join(&named[..16]);
        std::fs::create_dir_all(&dir).map_err(|e| {
            WorldError::Storage(format!("cannot make the folder {}: {e}", dir.display()))
        })?;
        Ok(Staged { dir })
    }

    /// Takes the server's ids for people, and for library characters, out
    /// of `copy`, a world's copy made for an archive, each replaced by a hash
    /// salted for this copy alone, which is dropped with this call (see What
    /// an archive carries in SERVER.md). `known` are the ids the server
    /// holds for the world's members and the library characters in its
    /// seats; others are found in the copy as it says who came and who ran.
    ///
    /// The salt is the server's randomness, not the world's generator, as no
    /// game result reads the copy (see Determinism in AGENTS.md).
    pub fn hide_people(&self, copy: &std::path::Path, known: &[String]) -> Result<(), WorldError> {
        let salt = new_token()?;
        charming_rpg_storage::hidden::hide_people(copy, known, &salt)
            .map(|_| ())
            .map_err(|e| {
                WorldError::Storage(format!(
                    "the copy of the world could not be made anonymous: {}",
                    e.0
                ))
            })
    }

    /// Takes in a world file from outside as world `id`, which the user
    /// runs: new tokens are made, they are its GM, every seat is free, and
    /// nothing else of the world it was is carried.
    ///
    /// The file is never trusted: it is written to a folder of its own and
    /// opened there as any world file is, which checks it is whole and of a
    /// layout this Charming reads, and upgrades it if it is older, and its
    /// definitions, world and Timeline are read, before it is moved to
    /// `<id>.db` in one step. Where it fails, nothing is left in the worlds
    /// folder.
    pub fn take_in(&self, id: &str, file: &[u8], creator: &User) -> Result<Tokens, WorldError> {
        check_name("world", id)?;
        let staged = self.staging()?;
        let staged_file = staged.file("world.db");
        std::fs::write(&staged_file, file).map_err(|e| {
            WorldError::Storage(format!("cannot write {}: {e}", staged_file.display()))
        })?;
        let bad = |why: String| {
            WorldError::Content(format!(
                "the world file in this archive cannot be taken: {why}"
            ))
        };
        if SqliteStorage::is_damaged(&staged_file) {
            return Err(bad(
                "it is damaged, or not a Charming world file at all, as SQLite finds it".into(),
            ));
        }
        if SqliteStorage::is_other_layout(&staged_file) {
            return Err(bad(
                "it is of a layout this Charming does not read, so the server which made it is of a later version, or it is not a world file".into(),
            ));
        }
        {
            let mut storage = SqliteStorage::open_file(&staged_file)
                .map_err(|e| bad(e.0.replace(&staged_file.display().to_string(), "it")))?;
            // Its definitions, world and Timeline read, as opening it will
            storage
                .load()
                .map_err(|e| bad(format!("what it holds cannot be read: {}", e.0)))?;
        }
        let path = self.path(id);
        let lifecycle = self.lifecycle(id);
        let _lifecycle = lifecycle.lock().unwrap_or_else(PoisonError::into_inner);
        if path.exists() {
            return Err(WorldError::WorldExists(id.into()));
        }
        self.make_room(id, Some((creator, Role::Gm)))?;
        let moved =
            self.write_tokens(id)
                .and_then(|tokens| match std::fs::rename(&staged_file, &path) {
                    Ok(()) => Ok(tokens),
                    Err(e) => Err(WorldError::Storage(format!(
                        "cannot move the world into place as {}: {e}",
                        path.display()
                    ))),
                });
        if moved.is_err() {
            self.undo_making(id, "taken in");
        }
        moved
    }
}
