//! Tile sets, for the page to draw maps with (see Tile sets in docs/dsl/maps.md). No
//! sign-in, as themes need none: a set says nothing of any world, and its
//! pictures are no secret.

use super::extract::PathOf;
use std::sync::Arc;

use axum::extract::{RawQuery, State};
use axum::http::HeaderMap;
use serde::Serialize;

use super::{ApiError, blocking};
use crate::worlds::Worlds;
use crate::worlds::{PictureStamps, SMALL_PICTURES as SMALL};

#[derive(Serialize)]
struct Listing {
    tilesets: Vec<Set>,
}

#[derive(Serialize)]
struct Set {
    name: String,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    /// Lowest first.
    grounds: Vec<Ground>,
    walls: Vec<Wall>,
}

#[derive(Serialize)]
struct Ground {
    name: String,
    label: String,
    /// Each picture's address, relative to the page, with the stamp of its
    /// bytes, so a browser keeps it for good.
    images: Vec<String>,
    /// Each picture's small copy, in the same order, where every picture
    /// has one, for where a picture is drawn small.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    small: Vec<String>,
    /// Cells one picture covers.
    span: u32,
    turn: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credit: Option<String>,
}

#[derive(Serialize)]
struct Wall {
    name: String,
    label: String,
    image: String,
    /// A fraction of a cell, as text, e.g. `"0.25"`.
    width: charming_rpg_dsl::decimal::Decimal,
    span: u32,
}

/// A picture's address, relative to the page, with the stamp of its bytes
/// where it has one, `api/v1/tilesets/town/grass.webp?v=0123456789abcdef`.
fn address(stamps: &PictureStamps, set: &str, file: &str) -> String {
    let path = format!("{set}/{file}");
    match stamps.get(&path) {
        Some(stamp) => format!("api/v1/tilesets/{path}?v={stamp}"),
        None => format!("api/v1/tilesets/{path}"),
    }
}

/// The small copies of `images`, in their order, or none unless each has one.
fn small(stamps: &PictureStamps, set: &str, images: &[String]) -> Vec<String> {
    let copies: Vec<String> = images
        .iter()
        .filter(|i| stamps.contains_key(&format!("{set}/{SMALL}/{i}")))
        .map(|i| address(stamps, set, &format!("{SMALL}/{i}")))
        .collect();
    match copies.len() == images.len() {
        true => copies,
        false => Vec::new(),
    }
}

/// Every tile set, with the address of each picture.
pub(super) async fn list(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let (sets, stamps) = blocking(move || Ok(worlds.tilesets_stamped()?)).await?;
    let listing = Listing {
        tilesets: sets
            .iter()
            .map(|s| Set {
                label: s.label.clone().unwrap_or_else(|| s.name.clone()),
                licence: s.licence.clone(),
                credit: s.credit.clone(),
                source: s.source.clone(),
                grounds: s
                    .grounds
                    .iter()
                    .map(|g| Ground {
                        label: g.label.clone().unwrap_or_else(|| g.name.clone()),
                        images: g
                            .images
                            .iter()
                            .map(|i| address(&stamps, &s.name, i))
                            .collect(),
                        small: small(&stamps, &s.name, &g.images),
                        span: g.span_cells,
                        turn: g.turn,
                        color: g.color.clone(),
                        licence: g.licence.clone(),
                        credit: g.credit.clone(),
                        name: g.name.clone(),
                    })
                    .collect(),
                walls: s
                    .walls
                    .iter()
                    .map(|w| Wall {
                        label: w.label.clone().unwrap_or_else(|| w.name.clone()),
                        image: address(&stamps, &s.name, &w.image),
                        width: w.width,
                        span: w.span_cells,
                        name: w.name.clone(),
                    })
                    .collect(),
                name: s.name.clone(),
            })
            .collect(),
    };
    let bytes = serde_json::to_vec(&listing).map_err(|e| ApiError::failed(e.to_string()))?;
    Ok(crate::web::checked("application/json", bytes, &headers))
}

/// A picture of a tile set, kept for good when asked for by its stamp.
pub(super) async fn picture(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
    PathOf((set, file)): PathOf<(String, String)>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let (kind, bytes) = blocking(move || Ok(worlds.tileset_picture(&set, &file, false)?)).await?;
    Ok(crate::web::checked_keeping(
        kind,
        bytes,
        &headers,
        query.as_deref(),
    ))
}

/// A picture's small copy, as its picture is served.
pub(super) async fn small_picture(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
    PathOf((set, file)): PathOf<(String, String)>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let (kind, bytes) = blocking(move || Ok(worlds.tileset_picture(&set, &file, true)?)).await?;
    Ok(crate::web::checked_keeping(
        kind,
        bytes,
        &headers,
        query.as_deref(),
    ))
}
