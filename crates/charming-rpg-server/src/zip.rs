//! A design's files from a plain `.zip` of text, as before archives (see
//! Taking a design away in docs/API.md), through the archives' own zip (see
//! `charming_rpg_storage::archive::zip`).

use std::collections::BTreeMap;

use charming_rpg_storage::archive::zip as raw;

/// What a design's zip may hold.
pub struct Limits {
    pub files: usize,
    pub file_bytes: usize,
    pub bytes: usize,
}

/// The text files of a zip, by path, without a folder they are all in, as a
/// downloaded design is.
pub fn read(zip: &[u8], limits: &Limits) -> Result<BTreeMap<String, String>, String> {
    let limits = raw::Limits {
        files: limits.files,
        file_bytes: limits.file_bytes,
        bytes: limits.bytes,
        what: "a design",
    };
    raw::without_folder(raw::read(zip, &limits)?)
        .into_iter()
        .map(|(name, bytes)| {
            String::from_utf8(bytes)
                .map(|text| (name.clone(), text))
                .map_err(|_| format!("`{name}` is not text, and a design's files are"))
        })
        .collect()
}
