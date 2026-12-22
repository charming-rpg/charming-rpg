//! A world's Content Layers: what they are and what they change, and the
//! GM changing them in play (see Content Layers in docs/dsl/content-layers.md). Like a chapter's
//! start, it is for a keeper.

use std::sync::Arc;

use super::Json;
use super::extract::{Keeper, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::ChapterReport;
use charming_rpg_storage::Role;
use serde::Deserialize;
use serde_json::json;

use super::{Answer, ApiError, Sent, blocking, on_world};
use crate::worlds::{LayerIds, Worlds};

/// The layers a world is to have, by id, under its scenario and over it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WantedLayers {
    #[serde(default)]
    under: Vec<String>,
    #[serde(default)]
    over: Vec<String>,
}

/// The world's layers, what each patch did, and the server's layers it
/// could have.
pub(super) async fn layers(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
) -> Answer<serde_json::Value> {
    let user = super::bearer(&headers).and_then(|t| worlds.session(t));
    let (layers, patched, added, system, scenario) = on_world(Arc::clone(&worlds), world, |g| {
        let game = g.definition();
        Ok((
            game.layers.clone(),
            game.patched.clone(),
            added_by_layers(game),
            game.system.id.clone(),
            game.scenario.id.clone(),
        ))
    })
    .await?;
    blocking(move || {
        let mut available = worlds.content().layers;
        // A GM's own, made in the workshop, beside the server's
        if let Some(user) = user.filter(|u| u.gm) {
            available.extend(worlds.own_layers(&user)?);
        }
        available.retain(|l| {
            l.system.as_ref() == Some(&system) && l.scenario.as_ref().is_none_or(|s| *s == scenario)
        });
        // A creator who plays is told which layers, not what each patch did
        let (patched, added) = if role == Role::Gm {
            (patched, added)
        } else {
            (Vec::new(), Vec::new())
        };
        Ok(Json(
            json!({ "layers": layers, "patched": patched, "added": added, "available": available }),
        ))
    })
    .await
}

/// The world's scenario, with its game system, loaded with these layers.
async fn definitions(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
    wanted: WantedLayers,
) -> Result<GameDefinition, ApiError> {
    let user = super::bearer(headers).and_then(|t| worlds.session(t));
    let (system, scenario, had) = on_world(Arc::clone(worlds), world.to_string(), |g| {
        let game = g.definition();
        let had: Vec<String> = game.layers.iter().map(|l| l.id.clone()).collect();
        Ok((game.system.id.clone(), game.scenario.id.clone(), had))
    })
    .await?;
    let layers = LayerIds {
        under: wanted.under,
        over: wanted.over,
    };
    let w = Arc::clone(worlds);
    blocking(move || {
        // A GM's own, made in the workshop, kept to be loaded by its id;
        // those the world has are kept already, whoever made them
        let new = layers.under.iter().chain(&layers.over);
        w.resolve_layers(user.as_ref(), new.filter(|id| !had.contains(id)))?;
        Ok(w.definitions_layered(&system, &scenario, &layers)?)
    })
    .await
}

/// What changing the world's layers to these would do. Nothing changes.
pub(super) async fn check_layers(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
    Sent(body): Sent<WantedLayers>,
) -> Answer<ChapterReport> {
    let next = definitions(&worlds, &world, &headers, body).await?;
    let report = on_world(worlds, world, move |g| Ok(g.check_layers(next))).await?;
    Ok(Json(seen_by(report, role)))
}

/// Changes the world's layers to these, as one step.
pub(super) async fn change_layers(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
    Sent(body): Sent<WantedLayers>,
) -> Answer<ChapterReport> {
    let next = definitions(&worlds, &world, &headers, body).await?;
    let report = on_world(worlds, world, move |g| Ok(g.change_layers(next)?)).await?;
    Ok(Json(seen_by(report, role)))
}

fn seen_by(report: ChapterReport, role: Role) -> ChapterReport {
    if role == Role::Gm {
        report
    } else {
        report.withheld()
    }
}

/// What the world's layers add, rather than patch, such as a homebrew item
/// or species: each definition one wrote, by the layer's name and its own,
/// as the game names it.
fn added_by_layers(game: &GameDefinition) -> Vec<serde_json::Value> {
    game.definitions
        .iter()
        .filter_map(|d| {
            let span = d.values.first().and_then(|(_, e)| e.span).or(d.span)?;
            // What a patch wrote is in the layer's files too, and is said
            // with the patches
            if game.set_by(span).is_some() {
                return None;
            }
            let layer = game.added_by(span)?;
            Some(json!({
                "layer": layer.name,
                "name": charming_rpg_engine::draft::definition_name(game, &d.name),
            }))
        })
        .collect()
}
