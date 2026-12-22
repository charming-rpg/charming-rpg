//! Starting the next chapter of a world (see Chapters in docs/engine/worlds.md). Like a restart, it is
//! for a keeper: a world with an automatic GM has nobody else to do it.

use std::sync::Arc;

use super::Json;
use super::extract::{Keeper, WorldRole};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::{ChapterReport, Outcome};
use charming_rpg_storage::Role;
use serde::Deserialize;
use serde_json::json;

use super::{Answer, ApiError, Sent, as_seat, bearer, blocking, on_world, viewer_of};
use crate::worlds::Worlds;

/// The scenario a world is to go on with, by its directory's name, and the
/// Content Layers over it to keep, by id: those under it go on (see Content
/// Layers in docs/dsl/content-layers.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NextScenario {
    scenario: String,
    #[serde(default)]
    over: Vec<String>,
    /// The ending the chapter follows from, if the GM chooses one other
    /// than the last chapter reached: `{"ending": "red_wins"}`, or
    /// `{"ending": null}` for none (see Endings in docs/dsl/scenarios.md).
    #[serde(default)]
    follows: Option<Following>,
}

/// The ending a chapter follows from, as the GM chose it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Following {
    ending: Option<String>,
}

/// The scenario, loaded with the world's own game system, the layers under
/// its scenario now, and those over it the GM keeps.
async fn definitions(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
    next: NextScenario,
) -> Result<GameDefinition, ApiError> {
    // One of the server's, or one the GM asking has published, which asks
    // the users' store, so in a blocking thread: the store's client blocks,
    // and blocking on the server's own threads brings the server down
    let user = bearer(headers).and_then(|t| worlds.session(t));
    let (w, scenario) = (Arc::clone(worlds), next.scenario.clone());
    blocking(move || Ok(w.may_use_scenario(user.as_ref(), &scenario)?)).await?;
    let (system, under) = on_world(Arc::clone(worlds), world.to_string(), |g| {
        let game = g.definition();
        let under = game
            .layers
            .iter()
            .filter(|l| !l.over)
            .map(|l| l.id.clone())
            .collect();
        Ok((game.system.id.clone(), under))
    })
    .await?;
    let layers = crate::worlds::LayerIds {
        under,
        over: next.over,
    };
    let w = Arc::clone(worlds);
    blocking(move || Ok(w.definitions_layered(&system, &next.scenario, &layers)?)).await
}

/// The scenarios which can follow in this world, as they use its game system.
pub(super) async fn scenarios(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole { path: world, .. }: WorldRole<Keeper>,
) -> Answer<serde_json::Value> {
    let system = on_world(Arc::clone(&worlds), world.clone(), |g| {
        Ok(g.definition().system.id.clone())
    })
    .await?;
    let user = bearer(&headers).and_then(|t| worlds.session(t));
    blocking(move || {
        let lines = worlds.safety().items(&world, None)?;
        let mut scenarios = worlds.content().scenarios;
        if let Some(user) = user.filter(|u| u.gm) {
            scenarios.extend(worlds.own_scenarios(&user)?);
        }
        scenarios.retain(|s| s.system.as_ref() == Some(&system));
        // Each with its content notes marked where they meet one of the
        // world's lines or veils, as its Safety setting marks them
        let scenarios: Vec<serde_json::Value> = scenarios
            .into_iter()
            .map(|s| {
                let mut listed = json!(s);
                if !s.content_notes.is_empty()
                    && let Some(map) = listed.as_object_mut()
                {
                    let notes = super::safety::marked(s.content_notes, &lines);
                    map.insert("notes".into(), json!(notes));
                }
                listed
            })
            .collect();
        Ok(Json(json!({ "scenarios": scenarios })))
    })
    .await
}

pub(super) async fn check_scenario(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
    Sent(body): Sent<NextScenario>,
) -> Answer<ChapterReport> {
    let next = definitions(&worlds, &world, &headers, body).await?;
    let report = on_world(worlds, world, move |g| Ok(g.check_scenario(next))).await?;
    Ok(Json(seen_by(report, role)))
}

pub(super) async fn start_scenario(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
    Sent(mut body): Sent<NextScenario>,
) -> Answer<ChapterReport> {
    let scenario = body.scenario.clone();
    let follows = body.follows.take();
    // Whether they may use it is asked first, in `definitions`; then where
    // its pictures are, as a published scenario's folder may be written
    // again from the users' store, in a blocking thread too
    let next = definitions(&worlds, &world, &headers, body).await?;
    let w = Arc::clone(&worlds);
    let pictures_from = blocking(move || Ok(w.scenario_dir(&scenario)?)).await?;
    let id = world.clone();
    let store = Arc::clone(worlds.served().store());
    let now = worlds.now();
    let report = on_world(Arc::clone(&worlds), id, move |g| {
        let report = match follows {
            Some(f) => g.start_scenario_following(next, f.ending)?,
            None => g.start_scenario(next)?,
        };
        crate::pictures::store_from_scenario(g, store.as_ref(), &pictures_from, now);
        Ok(report)
    })
    .await?;
    let gone = report.seats_gone.clone();
    blocking(move || {
        for seat in &gone {
            worlds.free_seat(&world, seat).map_err(|e| {
                ApiError::internal(
                    StatusCode::SERVICE_UNAVAILABLE,
                    format!("the chapter started, but seat `{seat}` could not be freed"),
                    e.to_string(),
                )
            })?;
        }
        Ok(())
    })
    .await?;
    Ok(Json(seen_by(report, role)))
}

/// A chapter's report as the keeper asking may read it: all of it for a GM,
/// and for a creator who is a player, nothing which may be secret.
fn seen_by(report: ChapterReport, role: Role) -> ChapterReport {
    if role == Role::Gm {
        report
    } else {
        report.withheld()
    }
}

/// Runs `engine.chapter_started`, when the GM chooses. Its outcome is told
/// as whoever asked sees it: a creator who is a player is not told why it
/// halted, which may quote the GM's rules.
pub(super) async fn run_event(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
) -> Answer<Outcome> {
    let outcome = on_world(Arc::clone(&worlds), world.clone(), |g| {
        Ok(g.run_chapter_event()?)
    })
    .await?;
    as_seat(worlds, world, &headers, role, move |g, seat| {
        Ok(Json(g.outcome_as(outcome, viewer_of(seat, role))))
    })
    .await
}
