//! Parsing and load-time checking of the game definition language (see DSL.md).
//!
//! Turns a directory of `.charmrpg` files into checked definitions, reporting every
//! error with its file, line and column.

pub mod builtins;
pub mod changes;
pub mod chapters;
mod check;
pub mod chosen;
pub mod decimal;
pub mod design;
pub mod diag;
pub mod dice;
pub mod expr;
pub mod fmt;
pub mod geometry;
pub mod graph;
pub mod guide;

mod load;
pub mod map_hcl;
pub mod model;
pub mod paths;
pub mod prose;
#[cfg(not(target_arch = "wasm32"))]
pub mod recipe;
mod scan;
pub mod shapes;
pub mod structure;
pub mod themes;
pub mod version;
pub mod wire;

/// Reads back what was written as JSON from definitions, or from anything
/// holding their expressions, such as a map's plans. Each level of an
/// expression is about three of JSON, so one nested 43 deep is past
/// `serde_json`'s limit of 128, though the loader allows 64
/// (`expr::MAX_NESTING`). That limit stands instead, as the loader made
/// what is read.
pub fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    let mut read = serde_json::Deserializer::from_str(text);
    read.disable_recursion_limit();
    let value = T::deserialize(&mut read)?;
    read.end()?;
    Ok(value)
}

/// The extension of a content file, e.g. `system.charmrpg` (see Files in
/// DSL.md). It is HCL inside, named so that nothing takes it for another
/// tool's HCL.
pub const EXTENSION: &str = "charmrpg";

/// Whether `path` names a content file, by its extension, whatever its case.
pub fn is_content_file(path: impl AsRef<std::path::Path>) -> bool {
    path.as_ref()
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Whether `path` ends in `.extension`, whatever its case, as a content
/// file's does (see `is_content_file`): a table's `.csv` and a text's `.txt`.
pub fn has_extension(path: impl AsRef<std::path::Path>, extension: &str) -> bool {
    path.as_ref()
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

pub use check::{endings_named, trigger_problems, warnings};
pub use load::{
    FUNCTIONS, Failure, LayerHeader, Layers, MARK_ICONS, Place, ScenarioHeader, SystemHeader,
    check_dirs, check_dirs_with, check_syntax, hcl_files, layer_header, layer_header_in,
    load_design_sources, load_dirs, load_dirs_with, load_game, load_game_with, load_sources,
    load_sources_placed, load_system, load_tilesets, scenario_content_notes_in, scenario_header,
    scenario_header_in, scenario_min_age_in, system_header_in, warnings_of,
};
