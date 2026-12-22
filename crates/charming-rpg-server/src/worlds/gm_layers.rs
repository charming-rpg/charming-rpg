//! A GM's own Content Layers, made in the workshop (see Content Layers in
//! DSL.md). A layer design is kept as a folder, by the layer's id, beside
//! the world files, as it is used: so a world made with it, its next
//! chapter, a character made for one of its seats, and Explain, load it as
//! they load the server's own layers, by its id, without the design.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use charming_rpg_storage::Design;

use super::content::{LayerInfo, design_path_problem, is_layer_design, text_files};
use super::{WorldError, Worlds, check_name};
use crate::signin::User;

/// The file in a kept layer's folder naming the design it was kept from.
const FROM: &str = ".design";

/// One layer kept at a time, so two requests never write one folder.
static KEEPING: Mutex<()> = Mutex::new(());

impl Worlds {
    /// Where a GM's layers are kept, each a folder by its id.
    pub(super) fn kept_layers(&self) -> PathBuf {
        self.config.worlds.join("layers")
    }

    /// The folder of a kept layer, if it has been kept.
    pub(super) fn kept_layer(&self, id: &str) -> Option<PathBuf> {
        check_name("layer", id).ok()?;
        let dir = self.kept_layers().join(id);
        dir.join(FROM).is_file().then_some(dir)
    }

    /// Makes sure each of these layers can be loaded by its id: one of the
    /// server's; one of `user`'s layer designs, kept now as it is; or one
    /// kept before, as a world made with it was, whose players make their
    /// characters with it.
    pub fn resolve_layers<'a>(
        &self,
        user: Option<&User>,
        ids: impl IntoIterator<Item = &'a String>,
    ) -> Result<(), WorldError> {
        for id in ids {
            check_name("layer", id)?;
            if self.config.content.join("layers").join(id).is_dir() {
                continue;
            }
            if let Some(user) = user
                && let Some(design) = self.own_layer_design(user, id)?
            {
                self.keep_layer_design(&design)?;
                continue;
            }
            if self.kept_layer(id).is_none() {
                return Err(no_layer(id));
            }
        }
        Ok(())
    }

    /// What a layer the server can load says of itself: its own, or a
    /// GM's kept, by its id.
    pub fn layer_header(&self, id: &str) -> Option<charming_rpg_dsl::LayerHeader> {
        let dir = self.content_dir("layer", "layers", id).ok()?;
        charming_rpg_dsl::layer_header(&dir)
    }

    /// The user's layer design whose layer has this id, if they have one.
    fn own_layer_design(&self, user: &User, id: &str) -> Result<Option<Design>, WorldError> {
        let Some(sign_in) = self.sign_in() else {
            return Ok(None);
        };
        let store = sign_in.users();
        for summary in store.designs(&user.id)? {
            let Some(design) = store.design(&user.id, &summary.id)? else {
                continue;
            };
            if layer_id(&design.files).as_deref() == Some(id) {
                return Ok(Some(design));
            }
        }
        Ok(None)
    }

    /// The user's layer designs, as the server's layers are listed, so New
    /// world, Make a character and a world's House rules offer them.
    pub fn own_layers(&self, user: &User) -> Result<Vec<LayerInfo>, WorldError> {
        let Some(sign_in) = self.sign_in() else {
            return Ok(Vec::new());
        };
        let store = sign_in.users();
        let mut out = Vec::new();
        for summary in store.designs(&user.id)? {
            let Some(design) = store.design(&user.id, &summary.id)? else {
                continue;
            };
            if !is_layer_design(&design.files) {
                continue;
            }
            let Some(header) = header(&design.files) else {
                continue;
            };
            let errors = if self.config.content.join("layers").join(&header.id).is_dir() {
                Some(format!(
                    "this server has house rules of its own with the id `{}`: give yours another in layer.charmrpg",
                    header.id
                ))
            } else {
                check_name("layer", &header.id).err().map(|e| e.to_string())
            };
            out.push(LayerInfo {
                id: header.id,
                name: header.name.or(Some(design.name)),
                version: header.version,
                description: header.description,
                system: Some(header.system),
                scenario: header.scenario,
                errors,
                design: Some(design.id),
            });
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Keeps a layer design as a folder by its layer's id, as it is now,
    /// and says the id. A folder kept from another design is not written
    /// over, nor is a layer of the server's shadowed.
    pub fn keep_layer_design(&self, design: &Design) -> Result<String, WorldError> {
        let id = layer_id(&design.files).ok_or_else(|| {
            WorldError::Content(format!(
                "{} has no `layer` block, so it is not house rules",
                design.name
            ))
        })?;
        check_name("layer", &id)?;
        if self.config.content.join("layers").join(&id).is_dir() {
            return Err(WorldError::Content(format!(
                "this server has house rules of its own with the id `{id}`: give {} another id in layer.charmrpg",
                design.name
            )));
        }
        let _one = KEEPING.lock().unwrap_or_else(PoisonError::into_inner);
        let root = self.kept_layers();
        let dir = root.join(&id);
        if let Ok(from) = std::fs::read_to_string(dir.join(FROM))
            && from.trim() != design.id
        {
            return Err(WorldError::Content(format!(
                "another GM's house rules have the id `{id}`: give {} another id in layer.charmrpg",
                design.name
            )));
        }
        // Not written again while it is the same, so what is kept loaded
        // from it stays kept
        if dir.is_dir() && text_files(&dir).is_ok_and(|kept| same(&kept, &design.files)) {
            return Ok(id);
        }
        let from = [(FROM, design.id.as_str())];
        replace_folder(&root, &id, &design.files, &from, "house rules")?;
        Ok(id)
    }
}

/// Writes a design's `files`, and `kept` beside them, as the folder `id` in
/// `root`, in place of what was there. They are written to a folder of
/// their own first, and swapped in whole, so the folder is never half one
/// and half the other. A path a design may not have stops it, and nothing
/// is swapped in.
pub(super) fn replace_folder(
    root: &Path,
    id: &str,
    files: &BTreeMap<String, String>,
    kept: &[(&str, &str)],
    what: &str,
) -> Result<PathBuf, WorldError> {
    let dir = root.join(id);
    let new = root.join(format!(".{id}.new"));
    let old = root.join(format!(".{id}.old"));
    let failed = |e: std::io::Error| {
        WorldError::Storage(format!(
            "cannot keep {what} `{id}` in {}: {e}",
            root.display()
        ))
    };
    // Left by a swap cut short, which is no matter now.
    let _ = std::fs::remove_dir_all(&new);
    let _ = std::fs::remove_dir_all(&old);
    std::fs::create_dir_all(&new).map_err(failed)?;
    for (path, text) in files {
        if let Some(problem) = design_path_problem(path) {
            return Err(WorldError::Content(problem));
        }
        write(&new.join(path), text).map_err(failed)?;
    }
    for (path, text) in kept {
        write(&new.join(path), text).map_err(failed)?;
    }
    if dir.is_dir() {
        std::fs::rename(&dir, &old).map_err(failed)?;
    }
    std::fs::rename(&new, &dir).map_err(failed)?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(dir)
}

/// Whether a kept folder's files are a design's, as its text files read.
fn same(kept: &BTreeMap<String, String>, files: &BTreeMap<String, String>) -> bool {
    let texts: BTreeMap<&String, &String> = files
        .iter()
        .filter(|(p, _)| [".charmrpg", ".csv", ".txt"].iter().any(|e| p.ends_with(e)))
        .collect();
    kept.len() == texts.len() && kept.iter().all(|(p, t)| texts.get(p) == Some(&t))
}

pub(super) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)
}

/// The `layer` block of a design's files.
fn header(files: &BTreeMap<String, String>) -> Option<charming_rpg_dsl::LayerHeader> {
    files
        .iter()
        .filter(|(p, _)| charming_rpg_dsl::is_content_file(p))
        .find_map(|(_, text)| charming_rpg_dsl::layer_header_in(text))
}

/// The id of a design's layer, if it is one.
pub(super) fn layer_id(files: &BTreeMap<String, String>) -> Option<String> {
    header(files).map(|h| h.id)
}

fn no_layer(id: &str) -> WorldError {
    WorldError::NoContent {
        what: "layer",
        name: id.into(),
    }
}
