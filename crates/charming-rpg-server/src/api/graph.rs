//! The graph of a game system and scenario, for the page's Graph view (see
//! The graph in MVP44.md): what each block reads, changes, emits and
//! calls, the questions asked of it, what is wrong that no picture shows,
//! and flags, choices and statuses as states.
//!
//! A scenario's content holds its secrets, so these are for the server's
//! GMs and its token alone: unlike making worlds, a server with no token
//! and no sign-in does not let everyone see them. A design's graph is its
//! owner's, as the design is, with each node marked if it is the design's
//! own, not the game system's.

use super::extract::{Designer, GraphReader, PathOf, Queried};
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use charming_rpg_dsl::graph::{FocusError, Look, Machine, Question};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::designs::{designs_own, loaded};
use super::{Answer, ApiError, bearer, blocking};
use crate::worlds::{ContentGraph, Worlds};

/// The most steps out from a focus a request may ask for.
const MAX_STEPS: usize = 8;

/// For a signed-in GM of the server, or whoever sends the server's own
/// token. A server with no token and no sign-in lets anyone make worlds,
/// but not see every scenario's secrets: it shows the graph to no one, and
/// says how to start it so it can.
pub(super) fn designer(worlds: &Worlds, headers: &HeaderMap) -> Result<(), ApiError> {
    let token = bearer(headers);
    if let Some(user) = token.and_then(|t| worlds.session(t)) {
        if user.gm {
            return Ok(());
        }
        return Err(ApiError::forbidden(
            "the graph shows a scenario's secrets, so it is for this server's GMs, and you are not one of them",
        ));
    }
    if token.is_some_and(|t| worlds.is_server_token(t)) {
        return Ok(());
    }
    if worlds.sign_in().is_some() {
        return Err(ApiError::unauthorized(
            "the graph is for this server's GMs: sign in as one, or send the server's token, as `Authorization: Bearer <token>`",
        ));
    }
    Err(ApiError::unauthorized(
        "the graph shows a scenario's secrets, so it needs the server's token, as `Authorization: Bearer <token>`; a server started without `--token` or sign-in shows it to no one",
    ))
}

fn from_focus(e: FocusError) -> ApiError {
    match e {
        FocusError::Ambiguous(..) | FocusError::NoSuchKind(_) => {
            ApiError::bad_request(e.to_string())
        }
        FocusError::NotFound(_) | FocusError::NoPath(..) => ApiError::not_found(e.to_string()),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GraphQuery {
    /// The game system and scenario, for an installed scenario's graph;
    /// a design's is the design's, and names neither.
    system: Option<String>,
    scenario: Option<String>,
    /// What is within `steps` wires of this, looking `look` way.
    focus: Option<String>,
    /// `up`, `down` or `both`, the default.
    look: Option<String>,
    steps: Option<usize>,
    /// Every way from `from` to `to`.
    from: Option<String>,
    to: Option<String>,
    /// What can affect this block's rolls.
    roll: Option<String>,
    /// A design's own blocks, and what is within `steps` wires of them.
    own: Option<bool>,
    /// Kinds of card and wire to leave out, by their words, between commas,
    /// e.g. `attribute,reads`.
    hide: Option<String>,
}

/// The game system and scenario a question of an installed scenario's
/// graph names, which it must.
fn installed(
    system: Option<String>,
    scenario: Option<String>,
) -> Result<(String, String), ApiError> {
    match (system, scenario) {
        (Some(system), Some(scenario)) => Ok((system, scenario)),
        _ => Err(ApiError::bad_request(
            "name the game system and scenario, as `system` and `scenario`",
        )),
    }
}

/// A design's graph is of the design, so a question of it names no game
/// system or scenario.
fn of_the_design(system: Option<&String>, scenario: Option<&String>) -> Result<(), ApiError> {
    if system.is_some() || scenario.is_some() {
        return Err(ApiError::bad_request(
            "a design's graph is of the design: leave out `system` and `scenario`",
        ));
    }
    Ok(())
}

impl GraphQuery {
    /// The one question asked, and the kinds of card and wire left out.
    fn question(&self) -> Result<(Question, Vec<String>), ApiError> {
        let own = self.own == Some(true);
        let question = match (&self.focus, &self.from, &self.to, &self.roll) {
            (None, None, None, None) if own => {
                let steps = self.steps.unwrap_or(1);
                if steps > MAX_STEPS {
                    return Err(ApiError::bad_request(format!(
                        "`steps` is at most {MAX_STEPS}"
                    )));
                }
                // The design's own are told by the design's graph, which
                // fills in the ids
                Question::Nodes {
                    ids: Vec::new(),
                    steps,
                }
            }
            _ if own => {
                return Err(ApiError::bad_request(
                    "ask one question: `own` is not asked with `focus`, `from`, `to` or `roll`",
                ));
            }
            (Some(focus), None, None, None) => {
                let look = match self.look.as_deref() {
                    None | Some("both") => Look::Both,
                    Some("up") => Look::Up,
                    Some("down") => Look::Down,
                    Some(other) => {
                        return Err(ApiError::bad_request(format!(
                            "`look` is `up`, `down` or `both`, not `{other}`"
                        )));
                    }
                };
                let steps = self.steps.unwrap_or(1);
                if steps > MAX_STEPS {
                    return Err(ApiError::bad_request(format!(
                        "`steps` is at most {MAX_STEPS}"
                    )));
                }
                Question::Around {
                    focus: focus.clone(),
                    steps,
                    look,
                }
            }
            (None, Some(from), Some(to), None) => Question::Between {
                from: from.clone(),
                to: to.clone(),
            },
            (None, None, None, Some(focus)) => Question::Rolls {
                focus: focus.clone(),
            },
            (None, None, None, None) => Question::Whole,
            _ => {
                return Err(ApiError::bad_request(
                    "ask one question: `focus`, `from` and `to`, or `roll`",
                ));
            }
        };
        let hide = self
            .hide
            .iter()
            .flat_map(|h| h.split(','))
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .map(String::from)
            .collect();
        Ok((question, hide))
    }
}

/// The answer to a question of loaded content, with where each node is
/// drawn. `own`, for a design, marks the nodes written in its own files.
fn answer(
    worlds: &Worlds,
    content: &ContentGraph,
    question: &Question,
    hide: &[String],
    own: Option<fn(&str) -> bool>,
) -> Result<serde_json::Value, ApiError> {
    let mut answer = content
        .graph
        .answer_without(question, hide)
        .map_err(from_focus)?;
    for node in &mut answer.nodes {
        node.at = node.at.as_deref().map(|at| worlds.in_content(at));
    }
    for wire in &mut answer.wires {
        for place in &mut wire.made_by {
            place.file = worlds.in_content(&place.file);
        }
    }
    let layout = answer.layout();
    let mut nodes = json!(answer.nodes);
    if let (Some(own), Some(nodes)) = (own, nodes.as_array_mut()) {
        for node in nodes {
            let mine = node["at"].as_str().is_some_and(own);
            node["own"] = json!(mine);
        }
    }
    Ok(json!({
        "nodes": nodes,
        "wires": answer.wires,
        "layout": layout,
    }))
}

/// The answer to one question, with where each node is drawn.
pub(super) async fn graph(
    State(worlds): State<Arc<Worlds>>,
    GraphReader: GraphReader,
    Queried(q): Queried<GraphQuery>,
) -> Answer<serde_json::Value> {
    let (question, hide) = q.question()?;
    if q.own.is_some() {
        return Err(ApiError::bad_request(
            "`own` is for a design's graph: an installed scenario's has no blocks of its own",
        ));
    }
    let (system, scenario) = installed(q.system, q.scenario)?;
    blocking(move || {
        let content = worlds.graph(&system, &scenario)?;
        Ok(Json(answer(&worlds, &content, &question, &hide, None)?))
    })
    .await
}

/// A design's graph, as an installed scenario's, with `own` on each node
/// written in the design's files, and `loads`, false where the design has
/// errors other than a party still to come, so the graph is the game
/// system's alone.
pub(super) async fn design_graph(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Queried(q): Queried<GraphQuery>,
) -> Answer<serde_json::Value> {
    of_the_design(q.system.as_ref(), q.scenario.as_ref())?;
    let (question, hide) = q.question()?;
    let (content, loads) = loaded(Arc::clone(&worlds), user, id).await?;
    blocking(move || {
        let question = match question {
            // The design's own blocks, as the graph tells which are written
            // in its files
            Question::Nodes { steps, .. } => Question::Nodes {
                ids: content
                    .graph
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.at.as_deref()
                            .is_some_and(|at| designs_own(&worlds.in_content(at)))
                    })
                    .map(|n| n.id.clone())
                    .collect(),
                steps,
            },
            other => other,
        };
        let mut said = answer(&worlds, &content, &question, &hide, Some(designs_own))?;
        said["loads"] = json!(loads);
        Ok(Json(said))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ContentQuery {
    system: String,
    scenario: String,
}

/// A finding, with where it was written.
#[derive(Serialize)]
pub(super) struct Found {
    #[serde(flatten)]
    finding: charming_rpg_dsl::graph::Finding,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
}

/// What is wrong that no picture shows, in loaded content, with where
/// each was written; for a design, only what is written in its own files,
/// as the game system's are its author's.
fn found(worlds: &Worlds, content: &ContentGraph, own: Option<fn(&str) -> bool>) -> Vec<Found> {
    charming_rpg_dsl::graph::findings(&content.game)
        .into_iter()
        .map(|finding| {
            let at = finding.span.and_then(|s| content.game.sources.location(s));
            Found {
                file: at.as_ref().map(|l| worlds.in_content(l.path)),
                line: at.as_ref().map(|l| l.line),
                finding,
            }
        })
        .filter(|f| own.is_none_or(|own| f.file.as_deref().is_some_and(own)))
        .collect()
}

/// What is wrong that no picture shows.
pub(super) async fn findings(
    State(worlds): State<Arc<Worlds>>,
    GraphReader: GraphReader,
    Queried(q): Queried<ContentQuery>,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let content = worlds.graph(&q.system, &q.scenario)?;
        Ok(Json(json!({ "findings": found(&worlds, &content, None) })))
    })
    .await
}

/// What is wrong that no picture shows in a design's own files.
pub(super) async fn design_findings(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (content, _) = loaded(Arc::clone(&worlds), user, id).await?;
    blocking(move || {
        Ok(Json(
            json!({ "findings": found(&worlds, &content, Some(designs_own)) }),
        ))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StatesQuery {
    system: Option<String>,
    scenario: Option<String>,
    focus: Option<String>,
}

/// Flags, choices and statuses as states, in loaded content, or only
/// those of a focus.
fn machines(content: &ContentGraph, focus: Option<&str>) -> Result<Vec<Machine>, ApiError> {
    let mut machines: Vec<Machine> = charming_rpg_dsl::graph::states(&content.game);
    if let Some(focus) = focus {
        let ids: Vec<String> = content
            .graph
            .find(focus)
            .map_err(from_focus)?
            .iter()
            .map(|n| n.id.clone())
            .collect();
        machines.retain(|m| ids.contains(&m.id));
    }
    Ok(machines)
}

/// Flags, choices and statuses as states.
pub(super) async fn states(
    State(worlds): State<Arc<Worlds>>,
    GraphReader: GraphReader,
    Queried(q): Queried<StatesQuery>,
) -> Answer<serde_json::Value> {
    let (system, scenario) = installed(q.system, q.scenario)?;
    blocking(move || {
        let content = worlds.graph(&system, &scenario)?;
        Ok(Json(
            json!({ "states": machines(&content, q.focus.as_deref())? }),
        ))
    })
    .await
}

/// A design's flags, choices and statuses as states, the game system's
/// with its own.
pub(super) async fn design_states(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Queried(q): Queried<StatesQuery>,
) -> Answer<serde_json::Value> {
    of_the_design(q.system.as_ref(), q.scenario.as_ref())?;
    let (content, _) = loaded(worlds, user, id).await?;
    blocking(move || {
        Ok(Json(
            json!({ "states": machines(&content, q.focus.as_deref())? }),
        ))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BlockQuery {
    system: Option<String>,
    scenario: Option<String>,
    /// A node of the graph, by its id, e.g. `rule:bonk_hurts`.
    node: String,
}

/// A block of loaded content as it is written, with the comments above it.
fn written(
    worlds: &Worlds,
    content: &ContentGraph,
    id: &str,
) -> Result<charming_rpg_dsl::graph::Written, ApiError> {
    let mut written = content.graph.written(&content.game, id).ok_or_else(|| {
        ApiError::not_found(format!(
            "`{id}` is not written as a block of its own, or is not in the game"
        ))
    })?;
    written.file = worlds.in_content(&written.file);
    Ok(written)
}

/// A block as it is written, with the comments above it.
pub(super) async fn block(
    State(worlds): State<Arc<Worlds>>,
    GraphReader: GraphReader,
    Queried(q): Queried<BlockQuery>,
) -> Answer<charming_rpg_dsl::graph::Written> {
    let (system, scenario) = installed(q.system, q.scenario)?;
    blocking(move || {
        let content = worlds.graph(&system, &scenario)?;
        Ok(Json(written(&worlds, &content, &q.node)?))
    })
    .await
}

/// A block of a design, or of its game system, as it is written.
pub(super) async fn design_block(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Queried(q): Queried<BlockQuery>,
) -> Answer<charming_rpg_dsl::graph::Written> {
    of_the_design(q.system.as_ref(), q.scenario.as_ref())?;
    let (content, _) = loaded(Arc::clone(&worlds), user, id).await?;
    blocking(move || Ok(Json(written(&worlds, &content, &q.node)?))).await
}
