//! Pictures on layers (see Pictures on layers in docs/server/api-server.md). A picture is
//! checked as any file is (see `files`), and cut into tiles, so a viewer can
//! be sent only what is on the cells they know.

use charming_rpg_engine::Game;
use charming_rpg_engine::world::EntityId;
use charming_rpg_storage::files::{FileHash, Files};
use charming_rpg_storage::{SqliteStorage, WorldAsset};
use image::codecs::webp::WebPEncoder;

use crate::files::{self, Checked};

/// The most assets a world can hold, and all their files can come to.
pub const MAX_IN_WORLD: u64 = 256;
pub const MAX_BYTES_IN_WORLD: u64 = 512 * 1024 * 1024;

/// What a world knows of a file just checked, before it is given a number.
pub fn world_asset(checked: &Checked, hash: FileHash, added_by: &str, added: u64) -> WorldAsset {
    WorldAsset {
        id: 0,
        name: None,
        hash,
        kind: checked.kind.name().to_string(),
        media: checked.media.to_string(),
        width: checked.size.map(|s| s.0),
        height: checked.size.map(|s| s.1),
        length_ms: checked.length_ms,
        size: checked.bytes.len() as u64,
        label: String::new(),
        description: String::new(),
        licence: String::new(),
        credit: String::new(),
        source: None,
        added_by: added_by.to_string(),
        seat: None,
        added,
    }
}

/// Cuts a picture into tiles, left to right and top to bottom, each WebP. A
/// tile is the pixels whose cells it covers, by whole pixels.
pub fn cut(bytes: &[u8], across: u32, down: u32) -> Result<Vec<Vec<u8>>, String> {
    let picture = files::decode(bytes)?;
    let (width, height) = (picture.width(), picture.height());
    let edge = |n: u32, of: u32, side: u32| {
        u32::try_from(u64::from(n) * u64::from(side) / u64::from(of.max(1))).unwrap_or(side)
    };
    let mut tiles = Vec::new();
    for y in 0..down {
        for x in 0..across {
            // A picture with fewer pixels than tiles still gives each one.
            let left = edge(x, across, width).min(width - 1);
            let top = edge(y, down, height).min(height - 1);
            let right = edge(x + 1, across, width).clamp(left + 1, width);
            let bottom = edge(y + 1, down, height).clamp(top + 1, height);
            let piece = picture.crop_imm(left, top, right - left, bottom - top);
            let mut out = Vec::new();
            piece
                .to_rgba8()
                .write_with_encoder(WebPEncoder::new_lossless(&mut out))
                .map_err(|e| format!("a tile could not be made: {e}"))?;
            tiles.push(out);
        }
    }
    Ok(tiles)
}

/// Stores the pictures a scenario's maps name, which are relative to it, as
/// a world keeps its own copy of everything: each file in the file store,
/// and what the world knows of it in its world file. One which cannot be
/// read is left, and the GM is told on its map.
pub fn store_from_scenario(
    g: &Game<SqliteStorage>,
    store: &dyn Files,
    scenario: &std::path::Path,
    now: u64,
) {
    let names: Vec<(EntityId, String)> = g
        .world()
        .maps
        .iter()
        .flat_map(|(id, held)| held.def.layers.iter().map(move |l| (*id, l.image.clone())))
        .filter_map(|(id, image)| Some((id, image?)))
        .filter(|(_, image)| !image.starts_with('#'))
        .collect();
    for (_, name) in names {
        if g.storage().asset_named(&name).ok().flatten().is_some() {
            continue;
        }
        let Ok(bytes) = std::fs::read(scenario.join(&name)) else {
            continue;
        };
        let Ok(found) = files::check_picture_header(&bytes) else {
            continue;
        };
        let hash = FileHash::of(&found.bytes);
        if let Err(e) = store.put(&hash, &found.bytes) {
            tracing::warn!("the picture {name} could not be kept: {}", e.0);
            continue;
        }
        let mut asset = world_asset(&found, hash, "gm", now);
        asset.label = name.rsplit('/').next().unwrap_or(&name).to_string();
        asset.name = Some(name.clone());
        if let Err(e) = g.storage().put_asset(&asset) {
            tracing::warn!("the picture {name} could not be stored: {}", e.0);
        }
    }
}

/// The picture a layer's `image` means, by its number or its name.
pub fn asset_of(g: &Game<SqliteStorage>, image: &str) -> Option<u64> {
    match image.strip_prefix('#') {
        Some(number) => number.parse().ok(),
        None => g.storage().asset_named(image).ok().flatten(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;
    use std::io::Cursor;

    #[test]
    fn a_picture_smaller_than_its_tiles_is_still_cut() {
        let picture = image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]));
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap_or_else(|e| panic!("{e}"));
        let tiles = cut(&bytes, 6, 4).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(tiles.len(), 24);
    }
}
