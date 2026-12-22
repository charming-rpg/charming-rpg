//! Tile sets, read from the content folder's `tilesets` when they are asked
//! for, and kept until a file there changes (see Tile sets in docs/dsl/maps.md). A
//! world keeps only their names, so a set improved reaches every world.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, PoisonError};

use charming_rpg_dsl::model::{TilesetDef, is_art_file};

use super::content::files_stamp;
use super::{WorldError, Worlds, check_name};

/// The folder in a set's folder which holds its pictures' small copies,
/// each named as its picture is (see Tile sets in docs/dsl/maps.md).
pub const SMALL: &str = "small";

/// A stamp of each picture of the tile sets, the first 16 hex digits of the
/// SHA-256 of its bytes, by its path in their folder: `town/grass.webp`,
/// and its small copy's, `town/small/grass.webp`, where it has one. A
/// picture asked for by its stamp is kept by the browser for good.
pub type PictureStamps = BTreeMap<String, String>;

/// The tile sets as last read, with a stamp of their folder, to read them
/// again when a file there changes, and of each picture.
pub(super) type KeptTilesets = (
    super::content::FilesStamp,
    Arc<Vec<TilesetDef>>,
    Arc<PictureStamps>,
);

/// The stamps of every picture the sets name, and of their small copies.
fn picture_stamps(dir: &Path, sets: &[TilesetDef]) -> PictureStamps {
    let mut stamps = PictureStamps::new();
    for set in sets {
        let pictures = set.grounds.iter().flat_map(|g| g.images.iter());
        for file in pictures.chain(set.walls.iter().map(|w| &w.image)) {
            for path in [
                format!("{}/{file}", set.name),
                format!("{}/{SMALL}/{file}", set.name),
            ] {
                if let Ok(bytes) = std::fs::read(dir.join(&path)) {
                    stamps.insert(path, crate::web::stamp(&bytes));
                }
            }
        }
    }
    stamps
}

impl Worlds {
    /// Every tile set the server has, in the order of their names.
    /// Which of the shared tile sets and themes an archive needs this
    /// server's content lacks.
    pub fn lacks_shared(
        &self,
        needs: &charming_rpg_storage::archive::Needs,
    ) -> charming_rpg_storage::archive::Missing {
        needs.missing_in(&self.config.content)
    }

    pub fn tilesets(&self) -> Result<Arc<Vec<TilesetDef>>, WorldError> {
        Ok(self.tilesets_stamped()?.0)
    }

    /// Every tile set, with the stamps of their pictures, read again when
    /// a file in their folder changes.
    pub fn tilesets_stamped(
        &self,
    ) -> Result<(Arc<Vec<TilesetDef>>, Arc<PictureStamps>), WorldError> {
        let dir = self.config.content.join("tilesets");
        let stamp = files_stamp(&dir);
        let lock = || self.tilesets.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stamp) = &stamp
            && let Some((kept, sets, stamps)) = lock().as_ref()
            && kept == stamp
        {
            return Ok((Arc::clone(sets), Arc::clone(stamps)));
        }
        let sets = Arc::new(
            charming_rpg_dsl::load_tilesets(&dir).map_err(|f| WorldError::Content(f.render()))?,
        );
        let stamps = Arc::new(picture_stamps(&dir, &sets));
        if let Some(stamp) = stamp {
            *lock() = Some((stamp, Arc::clone(&sets), Arc::clone(&stamps)));
        }
        Ok((sets, stamps))
    }

    /// A picture of a tile set, by its name, with its media type, or its
    /// small copy. Only a picture a set names is served, or its small copy,
    /// so nothing else in its folder is.
    pub fn tileset_picture(
        &self,
        set: &str,
        file: &str,
        small: bool,
    ) -> Result<(&'static str, Vec<u8>), WorldError> {
        let none = || WorldError::NoContent {
            what: "picture",
            name: file.into(),
        };
        if !is_art_file(file) {
            return Err(none());
        }
        check_name("tile set", set)?;
        let sets = self.tilesets()?;
        let named = sets.iter().find(|s| s.name == set).is_some_and(|s| {
            s.grounds.iter().any(|g| g.images.iter().any(|i| i == file))
                || s.walls.iter().any(|w| w.image == file)
        });
        if !named {
            return Err(none());
        }
        let folder = self.config.content.join("tilesets").join(set);
        let path = match small {
            true => folder.join(SMALL).join(file),
            false => folder.join(file),
        };
        let bytes = std::fs::read(path).map_err(|_| none())?;
        let kind = match file.rsplit('.').next() {
            Some("webp") => "image/webp",
            Some("png") => "image/png",
            _ => "image/jpeg",
        };
        Ok((kind, bytes))
    }

    /// Why a map's tile sets, ground or wall's look cannot be used: a set
    /// the server does not have, or a name none of the map's sets has.
    pub fn tileset_problem(
        &self,
        sets: &[String],
        ground: Option<&str>,
        look: Option<&str>,
    ) -> Option<String> {
        let have = match self.tilesets() {
            Ok(have) => have,
            Err(e) => return Some(e.to_string()),
        };
        let mut used = Vec::new();
        for name in sets {
            match have.iter().find(|s| &s.name == name) {
                Some(set) => used.push(set),
                None => return Some(format!("there is no tile set `{name}`")),
            }
        }
        if let Some(ground) = ground.filter(|g| !g.is_empty())
            && !used.iter().any(|s| s.ground(ground).is_some())
        {
            return Some(match used.is_empty() {
                true => "choose this map's tile sets first, in the Maps dialog".into(),
                false => format!("no tile set of this map has a ground `{ground}`"),
            });
        }
        if let Some(look) = look.filter(|l| !l.is_empty())
            && !used.iter().any(|s| s.wall(look).is_some())
        {
            return Some(match used.is_empty() {
                true => "choose this map's tile sets first, in the Maps dialog".into(),
                false => format!("no tile set of this map has a wall `{look}`"),
            });
        }
        None
    }
}
