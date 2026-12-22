//! Each member's layout of the page's windows, kept in the world (see Where a layout is kept in docs/page/gm-screen.md): which windows they keep, the panels of each
//! in columns, and the map each shows. It is the page's, not the game's: off
//! the Timeline, and read by nobody else.

use std::sync::Arc;

use super::Json;
use super::extract::{Player, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use super::{Answer, ApiError, Sent, bearer, on_world};
use crate::worlds::Worlds;
use charming_rpg_storage::Role;

/// The panels a window of the page can show (see Windows in docs/page/gm-screen.md).
pub const PANELS: &[&str] = &[
    "map", "turns", "party", "world", "chosen", "log", "time", "people", "timeline", "dice",
    "media",
];

/// At most how big a layout is, as JSON.
pub const MAX_LAYOUT_BYTES: usize = 4096;

/// A member's windows, the first being the page they open the world in.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layout {
    windows: Vec<Window>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    /// Its panels, by name, in columns, left to right.
    columns: Vec<Vec<String>>,
    /// The map it shows, if it shows one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    map: Option<u64>,
    /// The character it sees as, for a table display.
    #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
    looking_as: Option<u64>,
}

#[derive(Serialize)]
pub(super) struct Kept {
    #[serde(skip_serializing_if = "Option::is_none")]
    layout: Option<Layout>,
}

/// Whose layout a request reads or keeps: the signed-in user's, by their id,
/// or else the role of the world's token it was sent with.
fn owner(worlds: &Worlds, headers: &HeaderMap, role: Role) -> String {
    match bearer(headers).and_then(|t| worlds.session(t)) {
        Some(user) => format!("user {}", user.id),
        None => match role {
            Role::Gm => "token gm".into(),
            Role::Player => "token player".into(),
        },
    }
}

/// Why a layout cannot be kept, if it cannot.
fn problem(layout: &Layout) -> Option<String> {
    for window in &layout.windows {
        if window.columns.is_empty() || window.columns.iter().any(Vec::is_empty) {
            return Some("each window needs a panel, and each column a panel".into());
        }
        for name in window.columns.iter().flatten() {
            if !PANELS.contains(&name.as_str()) {
                return Some(format!(
                    "there is no panel `{name}`; the panels are {}",
                    PANELS.join(", ")
                ));
            }
        }
    }
    None
}

pub(super) async fn read_layout(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Kept> {
    let owner = owner(&worlds, &headers, role);
    on_world(worlds, world, move |g| {
        let layout = match g.storage().layout(&owner).map_err(ApiError::world_file)? {
            Some(text) => Some(serde_json::from_str(&text).map_err(|e| {
                ApiError::failed(format!("the layout kept could not be read: {e}"))
            })?),
            None => None,
        };
        Ok(Json(Kept { layout }))
    })
    .await
}

pub(super) async fn keep_layout(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(layout): Sent<Layout>,
) -> Answer<Kept> {
    if let Some(problem) = problem(&layout) {
        return Err(ApiError::bad_request(problem));
    }
    let text = serde_json::to_string(&layout)
        .map_err(|e| ApiError::failed(format!("the layout could not be written: {e}")))?;
    if text.len() > MAX_LAYOUT_BYTES {
        return Err(ApiError::bad_request(format!(
            "a layout is kept up to {MAX_LAYOUT_BYTES} bytes, and this one is {}",
            text.len()
        )));
    }
    let owner = owner(&worlds, &headers, role);
    on_world(worlds, world, move |g| {
        g.storage()
            .put_layout(&owner, &text)
            .map_err(ApiError::world_file)?;
        Ok(Json(Kept {
            layout: Some(layout),
        }))
    })
    .await
}
