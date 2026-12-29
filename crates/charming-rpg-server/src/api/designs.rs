//! A GM's designs: scenarios being made on a game system, kept in the
//! users' store as their files, with versions, and checked as `charming
//! check` checks a scenario (see Designs in MVP44.md, and Designs in
//! docs/API.md).
//!
//! Only its owner reaches a design: another user is told there is none.

use super::extract::{Designer, PathOf, Queried};
use charming_rpg_dsl::wire::Wire;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use super::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use serde_json::json;

use charming_rpg_engine::Game;
use charming_rpg_storage::{
    Design, DesignSummary, DesignVersion, DesignWorld, Role, SqliteStorage, TestKind,
};

use super::library::new_character_id;
use super::{Answer, ApiError, Sent, blocking, no_sign_in, signed_in};
use crate::signin::User;
use crate::worlds::Worlds;
use crate::worlds::{
    CheckReport, DESIGN_BYTES, DESIGN_FILE_BYTES, DESIGN_FILES, design_files_problem,
    design_path_problem,
};
use crate::zip;

/// The longest a design's name may be.
const MAX_DESIGN_NAME: usize = 100;

/// The largest zip taken: a design's files, stored, with room for what a
/// zip adds to each.
pub(super) const MAX_UPLOAD: usize = DESIGN_BYTES + 256 * 1024;

/// How long a check may take, so a design which is slow to load holds up
/// no request waiting on it.
const CHECK_TIME: Duration = Duration::from_secs(5);

/// The signed-in user, if they are one of the server's GMs (see Who may
/// design in MVP44.md).
pub(super) fn designer(worlds: &Worlds, headers: &HeaderMap) -> Result<User, ApiError> {
    let user = signed_in(worlds, headers)?;
    if !user.gm {
        return Err(ApiError::forbidden(
            "designs are for this server's GMs, and you are not one of them",
        ));
    }
    Ok(user)
}

pub(super) fn no_such_design(id: &str) -> ApiError {
    ApiError::not_found(format!("you have no design `{id}`"))
}

fn stale(now: u64) -> ApiError {
    ApiError::conflict(format!(
        "the design has changed since you read it: it is at revision {now}; read it again, and make your change to that"
    ))
}

fn check_design_name(name: &str) -> Result<(), ApiError> {
    let chars = name.chars().count();
    if name.trim().is_empty()
        || chars > MAX_DESIGN_NAME
        || name.chars().any(char::is_control)
        || name.contains(['<', '>'])
    {
        return Err(ApiError::bad_request(format!(
            "a design's name must be from 1 to {MAX_DESIGN_NAME} characters of plain text, with no `<` or `>`"
        )));
    }
    Ok(())
}

/// A scenario's id made from a name: `The Old Mill` is `the_old_mill`.
pub(super) fn scenario_id(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.is_empty() && !id.ends_with('_') {
            id.push('_');
        }
    }
    let id = id.trim_end_matches('_');
    if id.starts_with(|c: char| c.is_ascii_alphabetic()) {
        id.to_string()
    } else {
        format!("scenario_{id}").trim_end_matches('_').to_string()
    }
}

/// Text written in HCL quotes as it is read: no `\`, `"`, `${` or `%{`
/// taken as the language's own.
fn quoted(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace("${", "$${")
        .replace("%{", "%%{");
    format!("\"{escaped}\"")
}

/// A new design's one file: its scenario, on its game system, with no
/// characters yet. Its GM is a person, as a GM making a design means to run
/// it: an automatic GM would pass the monsters' turns and never choose an
/// ending.
fn new_scenario(name: &str, system: &str, system_name: &str) -> String {
    let id = scenario_id(name);
    let name = quoted(name);
    format!(
        "# {id}: a scenario on {system_name}, made in the workshop.\n\
         #\n\
         # It needs its characters before it can be played: an entity for\n\
         # each, named here as `player`, or as `players`.\n\
         scenario {id:?} {{\n  name   = {name}\n  system = {system}\n  gm     = \"manual\"\n}}\n"
    )
}

/// What a check found, or that it ran over its time.
async fn checked(
    worlds: Arc<Worlds>,
    system: String,
    files: BTreeMap<String, String>,
) -> Result<CheckReport, ApiError> {
    // A check cannot be cancelled once begun, so after the time it is given
    // it still holds a thread. Its turn is held with it, until it is done, so
    // they cannot fill the pool the server's other work needs.
    let Some(turn) = worlds.try_design_check() else {
        return Err(ApiError::unavailable(
            "the server is busy checking other designs; try again in a moment",
        ));
    };
    let check = blocking(move || {
        let _turn = turn;
        Ok(worlds.check_design(&system, &files)?)
    });
    match tokio::time::timeout(CHECK_TIME, check).await {
        Ok(report) => report,
        Err(_) => Ok(CheckReport {
            ok: false,
            errors: Vec::new(),
            report: format!(
                "the design took more than {} seconds to check, so it was not finished",
                CHECK_TIME.as_secs()
            ),
            warnings: Vec::new(),
        }),
    }
}

/// The user's designs, by name.
pub(super) async fn list_designs(
    State(worlds): State<Arc<Worlds>>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let designs: Vec<DesignSummary> = store.designs(&user.id)?;
        // Each with what its scenario says it holds, so the list shows it
        // before the design is published (see Content notes in docs/dsl/scenarios.md)
        let mut listed = Vec::new();
        for summary in designs {
            let design = store.design(&user.id, &summary.id)?;
            let notes = design
                .as_ref()
                .and_then(|d| {
                    d.files
                        .values()
                        .find_map(|t| charming_rpg_dsl::scenario_content_notes_in(t))
                })
                .unwrap_or_default();
            let age = design.as_ref().and_then(|d| {
                d.files
                    .values()
                    .find_map(|t| charming_rpg_dsl::scenario_min_age_in(t))
            });
            let mut item = json!(summary);
            if !notes.is_empty()
                && let Some(map) = item.as_object_mut()
            {
                map.insert("content_notes".into(), json!(notes));
            }
            if let Some(age) = age
                && let Some(map) = item.as_object_mut()
            {
                map.insert("min_age".into(), json!(age));
            }
            listed.push(item);
        }
        Ok(Json(json!({ "designs": listed })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewDesign {
    name: String,
    system: String,
    /// A scenario the server offers, on the same game system, to start from.
    #[serde(default)]
    from: Option<String>,
    /// `"layer"` for a Content Layer of house rules over the game system,
    /// rather than a scenario (see Content Layers in docs/dsl/content-layers.md).
    #[serde(default)]
    kind: Option<String>,
}

/// A new layer design's one file: its `layer` block, and what a patch
/// looks like, to begin from. Its id ends with the start of the design's,
/// as a GM's layer is kept by its id beside every other GM's (see Content
/// Layers in docs/dsl/content-layers.md), so two GMs' House Rules are not one.
fn new_layer(name: &str, system: &str, system_name: &str, design: &str) -> String {
    let stem: String = scenario_id(name).chars().take(56).collect();
    let id = format!("{stem}_{}", design.get(..6).unwrap_or(design));
    let name = quoted(name);
    format!(
        "# {id}: house rules over {system_name}, made in the workshop.\n\
         #\n\
         # Each change is a patch of one of the game's things, which the\n\
         # Editor's Change and Remove write for you, in patches.charmrpg. One\n\
         # looks like this, in a game with stones:\n\
         #\n\
         # patch \"harder_stones\" {{\n\
         #   target = table.items[\"stone\"]\n\
         #   set {{\n\
         #     BONK = 2\n\
         #   }}\n\
         # }}\n\
         layer {id:?} {{\n  name   = {name}\n  system = {system}\n}}\n"
    )
}

pub(super) async fn create_design(
    State(worlds): State<Arc<Worlds>>,
    Designer(user): Designer,
    Sent(body): Sent<NewDesign>,
) -> Result<impl IntoResponse, ApiError> {
    check_design_name(&body.name)?;
    let id = new_character_id()?;
    let made_id = id.clone();
    let design = blocking(move || {
        let system = worlds.system(&body.system)?;
        let layer = match body.kind.as_deref() {
            None | Some("scenario") => false,
            Some("layer") => true,
            Some(other) => {
                return Err(ApiError::bad_request(format!(
                    "a design is a `scenario` or a `layer`, not `{other}`"
                )));
            }
        };
        let files = match &body.from {
            None if layer => BTreeMap::from([(
                "layer.charmrpg".to_string(),
                new_layer(
                    &body.name,
                    &body.system,
                    system.name.as_deref().unwrap_or(&body.system),
                    &made_id,
                ),
            )]),
            Some(_) if layer => {
                return Err(ApiError::bad_request(
                    "a layer is house rules over a game system, so it does not start from a scenario",
                ));
            }
            None => BTreeMap::from([(
                "scenario.charmrpg".to_string(),
                new_scenario(
                    &body.name,
                    &body.system,
                    system.name.as_deref().unwrap_or(&body.system),
                ),
            )]),
            Some(from) => {
                let offered = worlds.content().scenarios;
                let scenario = offered.iter().find(|s| s.id == *from).ok_or_else(|| {
                    ApiError::not_found(format!("this server offers no scenario `{from}`"))
                })?;
                if scenario.system.as_deref() != Some(body.system.as_str()) {
                    return Err(ApiError::bad_request(format!(
                        "`{from}` is not played with `{}`, so a design on it cannot start from it",
                        body.system
                    )));
                }
                // A copy is the GM's own: its scenario takes the design's
                // name, not the original's, and an id from it, so it can be
                // published beside the original (see Published scenarios in docs/server/api-server.md)
                let mut files = worlds.scenario_files(from)?;
                for text in files.values_mut() {
                    if let Ok(Some(named)) =
                        charming_rpg_dsl::structure::set_scenario_name(text, &body.name)
                    {
                        *text = named;
                        if let Ok(Some(own)) =
                            charming_rpg_dsl::structure::set_scenario_id(text, &scenario_id(&body.name))
                        {
                            *text = own;
                        }
                        break;
                    }
                }
                files
            }
        };
        if let Some(problem) = design_files_problem(&files) {
            return Err(ApiError::bad_request(problem));
        }
        let now = worlds.now();
        let design = Design {
            id,
            name: body.name,
            system: body.system,
            revision: 1,
            files,
            created: now,
            updated: now,
        };
        worlds
            .sign_in()
            .ok_or_else(no_sign_in)?
            .users()
            .add_design(&user.id, &design)?;
        Ok(design)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(design)))
}

/// The design, and its files, if it is the user's.
pub(super) fn owned(worlds: &Worlds, user: &User, id: &str) -> Result<Design, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    store
        .design(&user.id, id)?
        .ok_or_else(|| no_such_design(id))
}

/// A design, with the worlds made from it to play-test it.
#[derive(Serialize)]
pub(super) struct DesignRead {
    #[serde(flatten)]
    design: Design,
    worlds: Vec<TestWorld>,
    /// What it published, if it has, and whether it has changed since.
    #[serde(skip_serializing_if = "Option::is_none")]
    published: Option<serde_json::Value>,
}

/// What the owner's design `design` has published, as `GET` says it.
fn published_of(
    worlds: &Worlds,
    user: &User,
    design: &Design,
) -> Result<Option<serde_json::Value>, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    Ok(store
        .published(&user.id)?
        .into_iter()
        .find(|p| p.design == design.id)
        .map(|p| {
            super::no_nulls(json!({
                "revision": p.revision,
                "scenario": p.scenario,
                "changed": (p.files != design.files).then_some(true),
            }))
        }))
}

/// A test world, and whether someone besides the designer is in it, so
/// Play again and Remove design keep it.
#[derive(Serialize)]
pub(super) struct TestWorld {
    #[serde(flatten)]
    world: DesignWorld,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    joined: bool,
}

/// Whether anyone but `user` is a member of `world`.
fn joined(worlds: &Worlds, user: &User, world: &str) -> Result<bool, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    Ok(store.members(world)?.iter().any(|m| m.id != user.id))
}

/// The worlds made from the user's design `id` which are still there.
fn tests_of(worlds: &Worlds, user: &User, id: &str) -> Result<Vec<DesignWorld>, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    let there = worlds.list()?;
    Ok(store
        .design_worlds(&user.id)?
        .into_iter()
        .filter(|w| w.design == id && there.contains(&w.world))
        .collect())
}

pub(super) async fn read_design(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<DesignRead> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let tests = tests_of(&worlds, &user, &id)?
            .into_iter()
            .map(|world| {
                let joined = joined(&worlds, &user, &world.world)?;
                Ok(TestWorld { world, joined })
            })
            .collect::<Result<_, ApiError>>()?;
        let published = published_of(&worlds, &user, &design)?;
        Ok(Json(DesignRead {
            design,
            worlds: tests,
            published,
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlayDesign {
    #[serde(default)]
    seed: Option<super::worlds::Seed>,
    /// A prepared encounter started in the world at once, so a fight is
    /// tried without playing up to it (see The builder in MVP44.md).
    #[serde(default)]
    encounter: Option<String>,
    /// For a layer design, the server's scenario it is tried under (see
    /// Content Layers in docs/dsl/content-layers.md).
    #[serde(default)]
    scenario: Option<String>,
    /// Made to draw the maps in, which Back to the design takes into it
    /// (see Test worlds in docs/server/api-server.md).
    #[serde(default)]
    draw: bool,
    /// The design's newest play test is removed once this world is made,
    /// unless someone else is in it or it is open (see Test worlds in docs/server/api-server.md).
    #[serde(default)]
    replace: bool,
}

/// How many worlds of one design's name are tried, for one free.
const MOST_TESTS: usize = 1000;

/// The most test worlds a design has (see Test worlds in docs/server/api-server.md).
pub const TESTS_OF_A_DESIGN: usize = 10;

/// Why test world `world` is kept, not replaced or removed with its design,
/// if it is: someone else is in it, or it is open.
fn kept_because(worlds: &Worlds, user: &User, world: &str) -> Result<Option<String>, ApiError> {
    if joined(worlds, user, world)? {
        return Ok(Some(format!("someone else is in {world}, so it is kept")));
    }
    if worlds.is_open(world) {
        return Ok(Some(format!(
            "{world} is open, perhaps in another tab, so it is kept"
        )));
    }
    Ok(None)
}

/// A world made from a design, with the designer as its GM, to play-test
/// it (see Play-testing in MVP44.md). It keeps the definitions it was made
/// with, so editing the design changes no world.
pub(super) async fn play(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(body): Sent<PlayDesign>,
) -> Result<impl IntoResponse, ApiError> {
    let seed = super::worlds::seed_of(body.seed)?;
    let made = Arc::clone(&worlds);
    let (world, tokens, replaced, kept) = blocking(move || {
        let worlds = made;
        let design = owned(&worlds, &user, &id)?;
        // The newest play test, which this one replaces, unless it is kept
        let tests = tests_of(&worlds, &user, &id)?;
        let last = tests
            .iter()
            .rev()
            .find(|t| t.kind == TestKind::Play)
            .filter(|_| body.replace && !body.draw);
        let kept = match last {
            Some(last) => kept_because(&worlds, &user, &last.world)?
                .map(|why| (last.world.clone(), why)),
            None => None,
        };
        let replacing = last.filter(|_| kept.is_none()).map(|t| t.world.clone());
        if tests.len() >= TESTS_OF_A_DESIGN && replacing.is_none() {
            return Err(ApiError::conflict(format!(
                "{} has {TESTS_OF_A_DESIGN} test worlds, the most a design has: remove one first",
                design.name
            )));
        }
        let loaded = if crate::worlds::is_layer_design(&design.files) {
            let scenario = body.scenario.clone().ok_or_else(|| {
                ApiError::bad_request(
                    "a layer is tried under a scenario: give `scenario`, one of this server's on its game system",
                )
            })?;
            // Kept as a folder, so the world goes on loading it by its id,
            // for its seats' characters and its next chapter, as a world
            // made with the server's own does
            let layer = worlds.keep_layer_design(&design)?;
            let for_one = worlds.layer_header(&layer).and_then(|h| h.scenario).is_some();
            let layers = crate::worlds::LayerIds {
                under: if for_one { Vec::new() } else { vec![layer.clone()] },
                over: if for_one { vec![layer] } else { Vec::new() },
            };
            match worlds.definitions_layered(&design.system, &scenario, &layers) {
                Ok(defs) => Ok(defs),
                Err(crate::worlds::WorldError::Content(report)) => Err(report),
                Err(e) => return Err(e.into()),
            }
        } else {
            worlds.design_game(&design.system, &design.files)?
        };
        let defs = loaded
            .map_err(|report| {
                ApiError::unprocessable(format!(
                        "{} cannot be played until it has no errors:\n{report}",
                        design.name
                    ),
                )
            })?;
        // Named for its scenario, the first number free; a layer's for the
        // layer, so its tries are told apart from the scenario's own
        let named = match defs.layers.first() {
            Some(layer) if crate::worlds::is_layer_design(&design.files) => &layer.id,
            _ => &defs.scenario.id,
        };
        let stem: String = format!("{}-test", named.replace('_', "-"))
            .chars()
            .take(56)
            .collect();
        let there = worlds.list()?;
        let world = (1..=MOST_TESTS)
            .map(|n| format!("{stem}-{n}"))
            .find(|w| !there.contains(w))
            .ok_or_else(|| {
                ApiError::bad_request(format!(
                    "{} has {MOST_TESTS} worlds already; remove some",
                    design.name
                ))
            })?;
        // Named by its id, "the-old-mill-test-1", as the workshop lists its
        // test worlds by number
        let tokens = worlds.create_with_title(
            &world,
            defs,
            seed,
            Some(&user),
            Some(Role::Gm),
            None,
            Some(&world),
        )?;
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let kind = if body.draw {
            TestKind::Draw
        } else {
            TestKind::Play
        };
        store.add_design_world(&user.id, &design.id, &world, worlds.now(), kind)?;
        // Removed once the new one is made, so a failure leaves the last
        let (replaced, kept) = match replacing {
            Some(last) => match worlds.remove(&last) {
                Ok(()) => (Some(last), kept),
                Err(e) => (None, Some((last, format!("it could not be removed: {e}")))),
            },
            None => (None, kept),
        };
        Ok((world, tokens, replaced, kept))
    })
    .await?;
    // Started as the GM's Start does, with the party in it
    let encounter = body.encounter;
    let (summary, refused) = super::on_world(worlds, world.clone(), move |g| {
        let refused = match encounter {
            // With the party in it, brought to its map (see Test worlds in
            // docs/server/api-server.md)
            Some(name) => match g.start_prepared_with_party(&name)? {
                charming_rpg_engine::Outcome::Rejected { reason } => Some(reason),
                _ => None,
            },
            None => None,
        };
        Ok((g.summary(), refused))
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(super::no_nulls(json!({
            "id": world,
            "summary": summary,
            "tokens": super::worlds::shown(tokens, true),
            "refused": refused,
            "replaced": replaced,
            "kept": kept.map(|(world, why)| json!({ "world": world, "why": why })),
        }))),
    ))
}

/// Publishes a design as it is now, checked, as a scenario New world offers
/// its owner, by the scenario's id (see Published scenarios in docs/server/api-server.md).
/// It takes the revision the caller shows, and a stale one publishes nothing.
pub(super) async fn publish(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(body): Sent<AtRevision>,
) -> Answer<serde_json::Value> {
    blocking(move || publish_now(&worlds, &user, &id, body.revision).map(Json)).await
}

/// Publishes the user's design `id` as it is at `revision`, as Publish and
/// Import and publish do, and says what it published.
pub(super) fn publish_now(
    worlds: &Worlds,
    user: &User,
    id: &str,
    revision: u64,
) -> Result<serde_json::Value, ApiError> {
    let design = owned(worlds, user, id)?;
    if design.revision != revision {
        return Err(stale(design.revision));
    }
    if crate::worlds::is_layer_design(&design.files) {
        return Err(ApiError::bad_request(
            "house rules are not published: New world offers them as they are",
        ));
    }
    let defs = worlds
        .design_game(&design.system, &design.files)?
        .map_err(|report| {
            ApiError::unprocessable(format!(
                "{} cannot be published until it has no errors:\n{report}",
                design.name
            ))
        })?;
    let scenario = defs.scenario.id.clone();
    if worlds.has_own_scenario(&scenario) {
        return Err(ApiError::conflict(format!(
            "this server has a scenario of its own with the id `{scenario}`: give {} another in its `scenario` block",
            design.name
        )));
    }
    // Worlds made from another design's, since removed, still load it
    if worlds
        .kept_scenario_from(&scenario)
        .is_some_and(|from| from != design.id)
    {
        return Err(taken(&scenario, &design.name));
    }
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    let published = charming_rpg_storage::Published {
        owner: user.id.clone(),
        design: design.id.clone(),
        name: design.name.clone(),
        system: design.system.clone(),
        revision: design.revision,
        scenario: scenario.clone(),
        files: design.files.clone(),
    };
    // Kept as published, then written out: a folder which cannot be
    // written now is written from the store when it is next needed
    let mut info =
        crate::worlds::ScenarioInfo::of(scenario.clone(), &design.system, &defs.scenario);
    info.design = Some(design.id.clone());
    match store.publish_design(
        &user.id,
        &design.id,
        design.revision,
        &scenario,
        &design.files,
    )? {
        charming_rpg_storage::Publishing::Published => {}
        charming_rpg_storage::Publishing::NoDesign => return Err(no_such_design(id)),
        charming_rpg_storage::Publishing::Taken => return Err(taken(&scenario, &design.name)),
    }
    worlds.keep_published(&published, &info)?;
    Ok(json!({ "revision": design.revision, "scenario": scenario }))
}

/// A scenario id another design has published, or kept for its worlds.
fn taken(scenario: &str, name: &str) -> ApiError {
    ApiError::conflict(format!(
        "{name} cannot be published as `{scenario}`: another scenario on this server goes by that id. Give {name}'s scenario another, in its first line, e.g. `scenario \"{scenario}_2\"`, then publish it again"
    ))
}

/// Takes a design out of New world. Worlds made from it go on, as each
/// keeps its definitions, and its folder is kept for them.
pub(super) async fn unpublish(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        owned(&worlds, &user, &id)?;
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if !store.unpublish_design(&user.id, &id)? {
            return Err(ApiError::not_found("the design is not published"));
        }
        Ok(Json(json!({ "unpublished": id })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RemoveDesign {
    /// `remove` removes its test worlds with it, but for any kept; `keep`,
    /// as before, leaves them as ordinary worlds (see Test worlds in docs/server/api-server.md).
    #[serde(default)]
    worlds: Option<String>,
}

pub(super) async fn remove_design(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Queried(query): Queried<RemoveDesign>,
) -> Answer<serde_json::Value> {
    let with_worlds = match query.worlds.as_deref() {
        None | Some("keep") => false,
        Some("remove") => true,
        Some(other) => {
            return Err(ApiError::bad_request(format!(
                "`worlds` is `remove` or `keep`, not `{other}`"
            )));
        }
    };
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        // Read before the design goes, as its rows go with it
        let tests = if with_worlds {
            tests_of(&worlds, &user, &id)?
        } else {
            Vec::new()
        };
        if !store.remove_design(&user.id, &id)? {
            return Err(no_such_design(&id));
        }
        let mut removed = Vec::new();
        let mut kept = Vec::new();
        for test in tests {
            let world = test.world;
            match kept_because(&worlds, &user, &world)? {
                Some(why) => kept.push(json!({ "world": world, "why": why })),
                None => match worlds.remove(&world) {
                    Ok(()) => removed.push(world),
                    Err(e) => kept.push(json!({
                        "world": world,
                        "why": format!("it could not be removed: {e}"),
                    })),
                },
            }
        }
        Ok(Json(super::no_nulls(json!({
            "removed": id,
            "worlds_removed": (!removed.is_empty()).then_some(removed),
            "worlds_kept": (!kept.is_empty()).then_some(kept),
        }))))
    })
    .await
}

/// A design's files saved: its new revision, and what checking it found.
#[derive(Serialize)]
pub(super) struct Saved {
    pub(super) revision: u64,
    pub(super) check: CheckReport,
}

/// Saves `files` as the design's next revision, if it is still at `from`,
/// and checks them.
pub(super) async fn save(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
    from: u64,
    change: impl FnOnce(&mut BTreeMap<String, String>) -> Result<Vec<String>, ApiError> + Send + 'static,
) -> Answer<Saved> {
    save_unless_same(worlds, user, id, from, false, change).await
}

/// As `save`, but if `same_unsaved` and `change` changes no file, nothing is
/// saved, and the revision is the design's own.
async fn save_unless_same(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
    from: u64,
    same_unsaved: bool,
    change: impl FnOnce(&mut BTreeMap<String, String>) -> Result<Vec<String>, ApiError> + Send + 'static,
) -> Answer<Saved> {
    let w = Arc::clone(&worlds);
    let (revision, system, files) = blocking(move || {
        let design = owned(&w, &user, &id)?;
        if design.revision != from {
            return Err(stale(design.revision));
        }
        let before = design.files.clone();
        let mut files = design.files;
        let changed = change(&mut files)?;
        if same_unsaved && changed.is_empty() {
            return Ok((design.revision, design.system, files));
        }
        let lines = charming_rpg_storage::lines_changed(&before, &files, &changed);
        if let Some(problem) = design_files_problem(&files) {
            return Err(ApiError::bad_request(problem));
        }
        let store = w.sign_in().ok_or_else(no_sign_in)?.users();
        let revision = store
            .save_design(&user.id, &id, from, &files, &lines, w.now())?
            .ok_or_else(|| stale(from + 1))?;
        Ok((revision, design.system, files))
    })
    .await?;
    let check = checked(worlds, system, files).await?;
    Ok(Json(Saved { revision, check }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileText {
    text: String,
    /// The revision the change was made to.
    revision: u64,
}

pub(super) async fn save_file(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, path)): PathOf<(String, String)>,
    Designer(user): Designer,
    Sent(body): Sent<FileText>,
) -> Answer<Saved> {
    if let Some(problem) = design_path_problem(&path) {
        return Err(ApiError::bad_request(problem));
    }
    save(worlds, user, id, body.revision, move |files| {
        files.insert(path.clone(), body.text);
        Ok(vec![path])
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AtRevision {
    revision: u64,
}

pub(super) async fn remove_file(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, path)): PathOf<(String, String)>,
    Designer(user): Designer,
    Queried(query): Queried<AtRevision>,
) -> Answer<Saved> {
    save(worlds, user, id, query.revision, move |files| {
        if files.remove(&path).is_none() {
            return Err(ApiError::not_found(format!(
                "the design has no file `{path}`"
            )));
        }
        Ok(vec![path])
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TakeMaps {
    /// One of the design's play-test worlds.
    world: String,
    revision: u64,
    /// The maps to take, by key; every one the design has, if it does not say.
    #[serde(default)]
    maps: Option<Vec<String>>,
}

#[derive(Serialize)]
pub(super) struct Taken {
    #[serde(flatten)]
    saved: Saved,
    /// The maps taken back, by key.
    maps: Vec<String>,
    /// What was not taken, each said for the GM: a trigger made on the page
    /// which a scenario cannot say the same of.
    left_out: Vec<String>,
    /// The party's characters written with where they stand, by name.
    placed: Vec<String>,
}

/// Maps as they are in one of the design's play-test worlds, taken back
/// into the design: the geometry of each `map` block, and where its doors
/// run (see Exporting a map in docs/engine/maps.md).
pub(super) async fn take_maps(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(body): Sent<TakeMaps>,
) -> Answer<Taken> {
    let (w, u, design) = (Arc::clone(&worlds), user.clone(), id.clone());
    let world = body.world.clone();
    blocking(move || {
        if tests_of(&w, &u, &design)?.iter().any(|t| t.world == world) {
            Ok(())
        } else {
            Err(ApiError::not_found(format!(
                "`{world}` is not a play-test world of this design"
            )))
        }
    })
    .await?;
    let asked = body.maps.clone();
    let (written, places) = super::on_world(Arc::clone(&worlds), body.world, move |g| {
        Ok((maps_taken(g, asked)?, g.party_places()))
    })
    .await?;
    let left_out: Vec<String> = written
        .iter()
        .flat_map(|map| map.left.iter().cloned())
        .collect();
    let taken = Arc::new(std::sync::Mutex::new((Vec::new(), Vec::new())));
    let told = Arc::clone(&taken);
    // Maps as the design has them are no new version
    let saved = save_unless_same(worlds, user, id, body.revision, true, move |files| {
        if written.is_empty() {
            return Err(ApiError::not_found(
                "that world has no map with a grid to take back: in the world, Maps... gives a map a grid".to_string(),
            ));
        }
        let mut changed = Vec::new();
        let mut changed_keys = Vec::new();
        // One as the design has it is left as it is written
        for map in written.iter().filter(|map| !map.as_written) {
            write_taken(files, map, &mut changed)?;
            changed_keys.push(map.key.clone());
        }
        let put = write_party(files, &places, &mut changed)?;
        if let Ok(mut told) = told.lock() {
            *told = (changed_keys, put);
        }
        Ok(changed)
    })
    .await?;
    let Json(saved) = saved;
    let (maps, placed) = taken.lock().map(|t| t.clone()).unwrap_or_default();
    Ok(Json(Taken {
        saved,
        maps,
        left_out,
        placed,
    }))
}

/// A map taken written into the design's files. An area left out is kept
/// where anything else still names it, so taking the maps never leaves a
/// design naming what is gone.
fn write_taken(
    files: &mut BTreeMap<String, String>,
    map: &MapTaken,
    changed: &mut Vec<String>,
) -> Result<(), ApiError> {
    let mut tried = files.clone();
    write_map(&mut tried, map, &map.hcl, &mut Vec::new())?;
    let hcl = if map
        .areas_removed
        .iter()
        .any(|area| names_area(&tried, area))
    {
        &map.hcl_keeping_areas
    } else {
        &map.hcl
    };
    write_map(files, map, hcl, changed)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DrawEdit {
    /// The revision the edit is made to.
    revision: u64,
    /// The map, by its key.
    map: String,
    /// The edit, as the GM's edits of a world are (see Editing the world in
    /// docs/API.md).
    edit: super::gm_edits::EditRequest,
}

#[derive(Serialize)]
pub(super) struct Drawn {
    /// What the engine says of the edit, as it does of a world's.
    outcome: charming_rpg_engine::Outcome,
    /// The files the edit changes, each as it would be written: the design
    /// is not changed until the page saves them.
    files: BTreeMap<String, String>,
}

/// An edit of a design's map, made as a GM's edit of a world is, in a world
/// made in memory from the design, and its map written back into the
/// design's files (see Drawing a design's maps in docs/page/gm-screen.md).
/// Nothing is kept: the files come back for the page to save, so the
/// workshop's own undo has them. The design needs no party.
pub(super) async fn draw_map(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(body): Sent<DrawEdit>,
) -> Answer<Drawn> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        if design.revision != body.revision {
            return Err(stale(design.revision));
        }
        let loaded = super::builder::loaded(&worlds, &user, &design, "maps")?;
        let mut g = worlds.scratch_world(loaded.game.clone())?;
        let key = body.map;
        if !g.maps_by_key().iter().any(|(_, k)| *k == key) {
            return Err(ApiError::not_found(format!(
                "the design has no map `{key}` with a grid"
            )));
        }
        let outcome = super::gm_edits::design_edit(&worlds, &mut g, body.edit)?;
        let mut files = design.files.clone();
        if matches!(outcome, charming_rpg_engine::Outcome::Accepted { .. }) {
            for map in maps_taken(&g, Some(vec![key]))? {
                if !map.as_written {
                    write_taken(&mut files, &map, &mut Vec::new())?;
                }
            }
        }
        let files = files
            .into_iter()
            .filter(|(path, text)| design.files.get(path) != Some(text))
            .collect();
        Ok(Json(Drawn { outcome, files }))
    })
    .await
}

/// What the workshop's Doors tool can make along a line of a design's map,
/// as a world's catalogue says (`barriers` in `GET .../catalogue`, see
/// Drawing on a design's maps in docs/API.md).
pub(super) async fn draw_doors(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = super::builder::loaded(&worlds, &user, &design, "doors")?;
        let g = worlds.scratch_world(loaded.game.clone())?;
        Ok(Json(
            json!({ "revision": design.revision, "barriers": super::records::barrier_kinds(&g) }),
        ))
    })
    .await
}

/// What the workshop's Triggers tool offers on a design's map, worked out from
/// the design alone as a world's `GET .../maps/{map}/triggers` does: the
/// events, kinds of who, places, encounters and endings the design has.
pub(super) async fn draw_triggers(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, key)): PathOf<(String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = super::builder::loaded(&worlds, &user, &design, "triggers")?;
        let g = worlds.scratch_world(loaded.game.clone())?;
        let Some((map, _)) = g.maps_by_key().into_iter().find(|(_, k)| *k == key) else {
            return Err(ApiError::not_found(format!(
                "the design has no map `{key}` with a grid"
            )));
        };
        let triggers = g.triggers_on(map).unwrap_or_default();
        Ok(Json(json!({
            "revision": design.revision,
            "triggers": Wire(&triggers),
            "offers": Wire(g.trigger_offers()),
        })))
    })
    .await
}

/// A map of a play-test world as it is taken back into a design.
struct MapTaken {
    key: String,
    /// The map's block.
    hcl: String,
    /// The map's block with every area kept, for a design which names one
    /// of `areas_removed` outside the map's triggers.
    hcl_keeping_areas: String,
    /// The hidden areas only a trigger taken out in the world used.
    areas_removed: Vec<String>,
    /// Where each door runs, by key.
    doors: Vec<(String, String)>,
    /// The design's triggers taken out in the world, by name.
    triggers_removed: Vec<String>,
    /// The design's layers taken out in the world, by name.
    layers_removed: Vec<String>,
    /// The design's doors taken out in the world, by key.
    doors_removed: Vec<String>,
    /// A door the world has made, written as a block, by key.
    door_blocks: Vec<(String, String)>,
    /// What the GM set on each door in the world, e.g. locked.
    door_values: Vec<(String, Vec<(String, String)>)>,
    /// What was not taken, each said for the GM.
    left: Vec<String>,
    as_written: bool,
}

/// The maps of a world to take back, those `asked` for by key, or all of them.
fn maps_taken(
    g: &Game<SqliteStorage>,
    asked: Option<Vec<String>>,
) -> Result<Vec<MapTaken>, ApiError> {
    let all = g.maps_by_key();
    let keys: Vec<(charming_rpg_engine::world::EntityId, String)> = match asked {
        Some(keys) => {
            keys.into_iter()
                .map(|key| {
                    all.iter().find(|(_, k)| *k == key).cloned().ok_or_else(|| {
                        ApiError::not_found(format!("that world has no map `{key}`"))
                    })
                })
                .collect::<Result<_, _>>()?
        }
        None => all,
    };
    keys.into_iter()
        .map(|(map, key)| {
            let (hcl, left) = g.map_hcl_taken(map).ok_or_else(|| {
                ApiError::not_found(format!("`{key}` is not a map with a grid in that world"))
            })?;
            let areas_removed = g.map_areas_removed(map);
            let hcl_keeping_areas = if areas_removed.is_empty() {
                hcl.clone()
            } else {
                g.map_hcl_taken_keeping_areas(map)
                    .map(|(hcl, _)| hcl)
                    .unwrap_or_else(|| hcl.clone())
            };
            Ok(MapTaken {
                key,
                hcl,
                hcl_keeping_areas,
                areas_removed,
                doors: g.map_doors(map),
                triggers_removed: g.map_triggers_removed(map),
                layers_removed: g.map_layers_removed(map),
                doors_removed: g.map_doors_removed(map),
                door_blocks: g.map_door_blocks(map),
                door_values: g.map_door_values(map),
                left,
                as_written: g.map_as_written(map),
            })
        })
        .collect()
}

/// Whether any of the design's content files names `region.<area>`.
fn names_area(files: &BTreeMap<String, String>, area: &str) -> bool {
    let named = format!("region.{area}");
    files
        .iter()
        .filter(|(path, _)| charming_rpg_dsl::is_content_file(path))
        .any(|(_, text)| {
            text.match_indices(&named).any(|(at, _)| {
                let after = text[at + named.len()..].chars().next();
                let before = text[..at].chars().next_back();
                !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    && !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
            })
        })
}

/// A file's path, once, among those changed.
fn note_changed(changed: &mut Vec<String>, path: &str) {
    if !changed.iter().any(|c| c == path) {
        changed.push(path.to_string());
    }
}

/// A map written into the design's files: its block, where its doors run,
/// and what the GM set on them.
fn write_map(
    files: &mut BTreeMap<String, String>,
    map: &MapTaken,
    hcl: &str,
    changed: &mut Vec<String>,
) -> Result<(), ApiError> {
    let key = &map.key;
    let mut found = false;
    // The file the map is written in
    let mut map_file = None;
    for (path, text) in files.iter_mut() {
        if !charming_rpg_dsl::is_content_file(path) {
            continue;
        }
        let bad = |e| ApiError::bad_request(format!("{path}: {e}"));
        let mut now = text.clone();
        if let Some(t) = charming_rpg_dsl::structure::take_map_removing(
            &now,
            key,
            hcl,
            &map.triggers_removed,
            &map.layers_removed,
        )
        .map_err(bad)?
        {
            now = t;
            found = true;
            map_file = Some(path.clone());
        }
        for (door, line) in &map.doors {
            if let Some(set) =
                charming_rpg_dsl::structure::set_entity_at(&now, door, line).map_err(bad)?
            {
                now = set;
            }
        }
        // What the GM set on a door in the world, e.g. locked
        for (door, values) in &map.door_values {
            for (attribute, value) in values {
                if let Some(set) = charming_rpg_dsl::structure::set_entity_value(
                    &now,
                    door,
                    attribute,
                    Some(value),
                )
                .map_err(bad)?
                {
                    now = set;
                }
            }
        }
        // A door taken out in the world has its block taken out
        for door in &map.doors_removed {
            if let Some(gone) =
                charming_rpg_dsl::structure::remove_entity(&now, door).map_err(bad)?
            {
                now = gone;
            }
        }
        if now != *text {
            *text = now;
            note_changed(changed, path);
        }
    }
    // One the design has no block for, as a map made in the test
    // world, is added in a file of its own
    if !found {
        let path = format!("maps/{key}.charmrpg");
        let text = match files.get(&path) {
            Some(there) => format!("{}\n\n{}", there.trim_end(), hcl),
            None => hcl.to_string(),
        };
        files.insert(path.clone(), text);
        note_changed(changed, &path);
        map_file = Some(path);
    }
    // A door the design has no block for, as one made in the test
    // world with the Doors tool, is written after its map
    if let (Some(path), false) = (&map_file, map.door_blocks.is_empty())
        && let Some(text) = files.get_mut(path)
    {
        for (_, block) in &map.door_blocks {
            *text = format!("{}\n\n{block}", text.trim_end());
        }
        note_changed(changed, path);
    }
    Ok(())
}

/// Where the party stands, written beside each character's choices; the
/// names of those written.
fn write_party(
    files: &mut BTreeMap<String, String>,
    places: &[(String, String, String, String)],
    changed: &mut Vec<String>,
) -> Result<Vec<String>, ApiError> {
    let mut put = Vec::new();
    for (who, name, map, at) in places {
        let mut done = false;
        for (path, text) in files.iter_mut() {
            if !charming_rpg_dsl::is_content_file(path) {
                continue;
            }
            let set =
                charming_rpg_dsl::structure::set_entity_value(text, who, "location", Some(map))
                    .and_then(|t| match t {
                        Some(t) => {
                            charming_rpg_dsl::structure::set_entity_value(&t, who, "at", Some(at))
                        }
                        None => Ok(None),
                    })
                    .map_err(|e| ApiError::bad_request(format!("{path}: {e}")))?;
            if let Some(now) = set {
                done = true;
                if now != *text {
                    *text = now;
                    note_changed(changed, path);
                }
                break;
            }
        }
        if done {
            put.push(name.clone());
        }
    }
    Ok(put)
}

pub(super) async fn check_design(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<CheckReport> {
    let w = Arc::clone(&worlds);
    let design = blocking(move || owned(&w, &user, &id)).await?;
    Ok(Json(checked(worlds, design.system, design.files).await?))
}

pub(super) async fn list_versions(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        if store.design(&user.id, &id)?.is_none() {
            return Err(no_such_design(&id));
        }
        let versions: Vec<DesignVersion> = store.design_versions(&user.id, &id)?;
        let listed = compared(&versions, VERSIONS_COMPARED_BYTES, |revision| {
            let version = store.design_version(&user.id, &id, revision)?;
            Ok(version.map(|v| v.files))
        })?;
        Ok(Json(json!({ "versions": listed })))
    })
    .await
}

/// The most text one listing of a design's versions compares, in bytes of
/// the files parsed, so that the largest design's list takes about a second
/// and holds one of the server's blocking threads no longer (see Limits in
/// docs/server/api-server.md). Bytes, not time, so the answer is the same
/// every time.
const VERSIONS_COMPARED_BYTES: usize = 16 * 1024 * 1024;

/// Each version with what it changed by name, newest first, until `budget`
/// bytes of files have been compared: the older are then left as they are
/// kept, and their files not read. The last compared may go over, by no
/// more than its own two sets of files.
fn compared(
    versions: &[DesignVersion],
    mut budget: usize,
    files_of: impl Fn(u64) -> Result<Option<BTreeMap<String, String>>, ApiError>,
) -> Result<Vec<Listed<'_>>, ApiError> {
    // Each one's files beside the save before it, read once between them.
    // The first save, and a named one whose save before is no longer kept,
    // have nothing to compare with
    let mut held: Option<(u64, BTreeMap<String, String>)> = None;
    let mut listed = Vec::with_capacity(versions.len());
    let mut older = versions.iter().skip(1);
    for version in versions {
        let before = older
            .next()
            .map(|b| b.revision)
            .filter(|b| b + 1 == version.revision);
        let mut changes = Vec::new();
        if let Some(before) = before.filter(|_| budget > 0) {
            let after = match held.take() {
                Some((revision, files)) if revision == version.revision => Some(files),
                _ => files_of(version.revision)?,
            };
            let was = files_of(before)?;
            if let (Some(after), Some(was)) = (after, was) {
                budget = budget.saturating_sub(charming_rpg_dsl::changes::bytes_read(
                    &was,
                    &after,
                    &version.changed,
                ));
                changes = charming_rpg_dsl::changes::between(&was, &after, &version.changed);
                held = Some((before, was));
            }
        }
        listed.push(Listed { version, changes });
    }
    Ok(listed)
}

/// A version as the list has it: what is kept of it, and what it changed, by
/// name (see Versions in docs/API.md).
#[derive(Serialize)]
struct Listed<'a> {
    #[serde(flatten)]
    version: &'a DesignVersion,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    changes: Vec<charming_rpg_dsl::changes::Change>,
}

fn version_of(
    worlds: &Worlds,
    user: &User,
    id: &str,
    revision: u64,
) -> Result<DesignVersion, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    store
        .design_version(&user.id, id, revision)?
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "the design `{id}` keeps no version {revision}: it keeps its last {}",
                charming_rpg_storage::DESIGN_VERSIONS_KEPT
            ))
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VersionName {
    /// Its name, or null, or nothing but spaces, to take it off.
    name: Option<String>,
}

/// The most characters a version's name may have.
const VERSION_NAME_AT_MOST: usize = 100;

/// Names a version, which keeps it however many are saved after it, or
/// takes its name off (see Versions in MVP44.md).
pub(super) async fn name_version(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, revision)): PathOf<(String, u64)>,
    Designer(user): Designer,
    Sent(body): Sent<VersionName>,
) -> Answer<DesignVersion> {
    let name = body
        .name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    if name
        .as_ref()
        .is_some_and(|n| n.chars().count() > VERSION_NAME_AT_MOST)
    {
        return Err(ApiError::bad_request(format!(
            "a version's name is at most {VERSION_NAME_AT_MOST} characters"
        )));
    }
    if let Some(n) = &name {
        super::maps::plain(n, "a version's name", VERSION_NAME_AT_MOST)?;
    }
    blocking(move || {
        let version = version_of(&worlds, &user, &id, revision)?;
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let named = store
            .design_versions(&user.id, &id)?
            .iter()
            .filter(|v| v.name.is_some())
            .count();
        if name.is_some()
            && version.name.is_none()
            && named >= charming_rpg_storage::DESIGN_VERSIONS_NAMED
        {
            return Err(ApiError::bad_request(format!(
                "the design has {} versions with names, the most it may: take the name off one first",
                charming_rpg_storage::DESIGN_VERSIONS_NAMED
            )));
        }
        if !store.name_design_version(&user.id, &id, revision, name.as_deref())? {
            return Err(no_such_design(&id));
        }
        Ok(Json(DesignVersion {
            files: BTreeMap::new(),
            name,
            ..version
        }))
    })
    .await
}

pub(super) async fn read_version(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, revision)): PathOf<(String, u64)>,
    Designer(user): Designer,
) -> Answer<DesignVersion> {
    blocking(move || version_of(&worlds, &user, &id, revision).map(Json)).await
}

/// Goes back to a version: its files saved as the next revision, so going
/// back is itself a version, and can be undone.
pub(super) async fn restore_version(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, revision)): PathOf<(String, u64)>,
    Designer(user): Designer,
    Sent(body): Sent<AtRevision>,
) -> Answer<Saved> {
    let w = Arc::clone(&worlds);
    let (u, i) = (user.clone(), id.clone());
    let old = blocking(move || version_of(&w, &u, &i, revision)).await?;
    save(worlds, user, id, body.revision, move |files| {
        let changed = changed_between(files, &old.files);
        *files = old.files;
        Ok(changed)
    })
    .await
}

/// A zip's files, held to a design's limits: an archive's own, by its
/// manifest, or a plain zip of a folder's.
fn unzipped(body: &[u8]) -> Result<BTreeMap<String, String>, ApiError> {
    if let Some(archive) = super::archives::design_files(body)? {
        return super::archives::files_of(&archive);
    }
    let limits = zip::Limits {
        files: DESIGN_FILES,
        file_bytes: DESIGN_FILE_BYTES,
        bytes: DESIGN_BYTES,
    };
    let files = zip::read(body, &limits).map_err(ApiError::bad_request)?;
    if files.is_empty() {
        return Err(ApiError::bad_request(
            "this zip has no files: it should be a design's folder, zipped",
        ));
    }
    if let Some(problem) = design_files_problem(&files) {
        return Err(ApiError::bad_request(problem));
    }
    Ok(files)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Upload {
    name: String,
    system: String,
}

/// A zipped folder taken as a new design.
pub(super) async fn upload_new(
    State(worlds): State<Arc<Worlds>>,
    Designer(user): Designer,
    Queried(query): Queried<Upload>,
    body: axum::body::Bytes,
) -> Result<impl IntoResponse, ApiError> {
    check_design_name(&query.name)?;
    let files = unzipped(&body)?;
    let id = new_character_id()?;
    let design = blocking(move || {
        worlds.system(&query.system)?;
        let now = worlds.now();
        let design = Design {
            id,
            name: query.name,
            system: query.system,
            revision: 1,
            files,
            created: now,
            updated: now,
        };
        worlds
            .sign_in()
            .ok_or_else(no_sign_in)?
            .users()
            .add_design(&user.id, &design)?;
        Ok(design)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(design)))
}

/// A zipped folder taken as a design's next version: its files are the
/// folder's, and those not in it are gone.
pub(super) async fn upload_version(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Queried(query): Queried<AtRevision>,
    body: axum::body::Bytes,
) -> Answer<Saved> {
    let new = unzipped(&body)?;
    save(worlds, user, id, query.revision, move |files| {
        let changed = changed_between(files, &new);
        *files = new;
        Ok(changed)
    })
    .await
}

/// The design loaded with its game system, for the editor, and whether its
/// own files loaded.
pub(super) async fn loaded(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
) -> Result<(Arc<crate::worlds::ContentGraph>, bool), ApiError> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        Ok(worlds.design_graph(&user.id, &design)?)
    })
    .await
}

/// The design loaded as `loaded` has it, and, where it does not load, its
/// files, from which its own rows are read as written.
async fn loaded_with_files(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
) -> Result<
    (
        Arc<crate::worlds::ContentGraph>,
        bool,
        BTreeMap<String, String>,
    ),
    ApiError,
> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let (graph, loads) = worlds.design_graph(&user.id, &design)?;
        let files = if loads { BTreeMap::new() } else { design.files };
        Ok((graph, loads, files))
    })
    .await
}

/// A kind's entries: the game's and the design's, from the loaded game. A
/// design which does not load is the game system alone, so its own rows are
/// read as written from its files (see The Editor in docs/page/editor.md),
/// with what could not be read.
fn kind_listed(
    loaded: &crate::worlds::ContentGraph,
    loads: bool,
    files: &BTreeMap<String, String>,
    kinds: &[charming_rpg_dsl::design::Kind],
    k: &charming_rpg_dsl::design::Kind,
) -> (
    Vec<charming_rpg_dsl::design::Entry>,
    Vec<charming_rpg_dsl::design::Unread>,
) {
    let mut entries =
        charming_rpg_dsl::design::entries(&loaded.game, &loaded.graph, k, &designs_own);
    if loads {
        return (entries, Vec::new());
    }
    let written = charming_rpg_dsl::design::written_entries(files, kinds, k, &designs_own);
    entries.retain(|e| !written.entries.iter().any(|w| w.key == e.key));
    entries.extend(written.entries);
    entries.sort_by(|a, b| a.key.cmp(&b.key));
    (entries, written.unread)
}

/// A design's own file, not the game system's.
pub(super) fn designs_own(path: &str) -> bool {
    !path.starts_with("systems/")
}

/// What a scenario on the design's game system may add, each kind with its
/// form, and how many of each the design has (see The editor in MVP44.md).
pub(super) async fn kinds(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (loaded, loads, files) = loaded_with_files(worlds, user, id).await?;
    blocking(move || {
        let kinds = charming_rpg_dsl::design::kinds(&loaded.game, &loaded.graph);
        let entries: Vec<_> = kinds
            .iter()
            .map(|k| kind_listed(&loaded, loads, &files, &kinds, k).0)
            .collect();
        let listed: Vec<serde_json::Value> = kinds
            .iter()
            .zip(&entries)
            .map(|(k, entries)| {
                json!({
                    "kind": k,
                    "own": entries.iter().filter(|e| e.own).count(),
                })
            })
            .collect();
        // The Editor's groups, in the order the game writes them (see The
        // workshop block in docs/dsl/workshop.md)
        let groups = charming_rpg_dsl::design::groups(&loaded.game);
        // The design's own, each under the narrowest kind holding it, for
        // the Editor's Yours (see The editor in PAGE.md)
        let yours = charming_rpg_dsl::design::own(&kinds, &entries);
        Ok(Json(
            json!({ "kinds": listed, "groups": groups, "yours": yours, "loads": loads }),
        ))
    })
    .await
}

/// What the workshop's What it gives and Statuses forms offer: the game's
/// conditions, statuses, abilities, each type's numbers, roll tags and
/// flags, and every grant with where it is written (see What it gives and
/// Statuses in the Editor in PAGE.md).
pub(super) async fn gives(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (loaded, loads) = loaded(worlds, user, id).await?;
    blocking(move || {
        let offers = charming_rpg_dsl::design::offers(&loaded.game);
        Ok(Json(json!({ "offers": offers, "loads": loads })))
    })
    .await
}

/// Each entity type, for the workshop's blocks: its attributes' and derived
/// values' labels by name, its own and its ancestors', the nearest first;
/// and which colour its entities are, by the sheet the game draws them by,
/// the nearest on its chain, or, with none, the type of the scenario's
/// players' characters it is, or else its root type, numbered in the
/// game's order, so characters, monsters and items are told apart by
/// colour in any game.
fn types_of(
    game: &charming_rpg_dsl::model::GameDefinition,
) -> serde_json::Map<String, serde_json::Value> {
    let mut looks: Vec<String> = Vec::new();
    // The types of the characters the scenario's players play
    let scenario = &game.scenario;
    let players: Vec<&str> = std::iter::once(&scenario.player)
        .chain(&scenario.players)
        .filter_map(|key| game.entities.iter().find(|e| e.key == *key))
        .map(|e| e.entity_type.as_str())
        .collect();
    game.entity_types
        .iter()
        .map(|t| {
            let chain = game.type_chain(&t.name);
            let mut labels = serde_json::Map::new();
            // Each stored attribute's help, for a field's tooltip
            let mut helps = serde_json::Map::new();
            for ty in chain.iter().rev() {
                for a in &ty.attributes {
                    if let Some(help) = charming_rpg_dsl::design::help_of(game, a) {
                        helps.insert(a.name.clone(), json!(help));
                    }
                }
                for (name, label) in ty
                    .attributes
                    .iter()
                    .map(|a| (&a.name, &a.label))
                    .chain(ty.derived.iter().map(|d| (&d.name, &d.label)))
                {
                    if let Some(label) = label {
                        labels.insert(name.clone(), json!(label));
                    }
                }
            }
            // With no sheet, the players' characters' type, so a game's
            // characters and creatures differ though both are beings; then
            // its root type, so all its items are one
            let look = game
                .sheet_of(&t.name)
                .map(|s| s.subject_type.clone())
                .or_else(|| {
                    chain
                        .iter()
                        .find(|ty| players.contains(&ty.name.as_str()))
                        .map(|ty| ty.name.clone())
                })
                .or_else(|| chain.last().map(|r| r.name.clone()))
                .unwrap_or_else(|| t.name.clone());
            let colour = looks.iter().position(|l| *l == look).unwrap_or_else(|| {
                looks.push(look.clone());
                looks.len() - 1
            });
            let mut said =
                json!({ "labels": labels, "helps": helps, "looks_like": look, "colour": colour });
            if let (Some(words), Some(fields)) = (
                super::given::type_words(game, [t.name.as_str()]).remove(&t.name),
                said.as_object_mut(),
            ) {
                fields.insert("words".into(), words);
            }
            (t.name.clone(), said)
        })
        .collect()
}

/// What the workshop's blocks are drawn from: the shapes of the blocks
/// the language declares, and from the design's graph, the events a rule
/// can hear, the attributes, statuses and definitions a block can name,
/// and what each of the design's own blocks touches (see the block editor study,
/// docs/STUDY_BLOCK_EDITOR.md).
pub(super) async fn blocks(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (loaded, loads) = loaded(worlds, user, id).await?;
    blocking(move || {
        use charming_rpg_dsl::graph::{Graph, NodeKind};
        let graph = &loaded.graph;
        let names = |kind: NodeKind| -> Vec<&str> {
            graph
                .nodes
                .iter()
                .filter(|n| n.kind == kind)
                .map(|n| n.name.as_str())
                .collect()
        };
        // Each of the design's own blocks, by its node, with what it touches
        let touches: serde_json::Map<String, serde_json::Value> = graph
            .nodes
            .iter()
            .filter(|n| n.at.as_deref().is_some_and(designs_own))
            .map(|n| (n.id.clone(), json!(graph.touching(&n.id))))
            .filter(|(_, t)| t.as_array().is_some_and(|t| !t.is_empty()))
            .collect();
        let definitions: Vec<String> = loaded
            .game
            .definitions
            .iter()
            .map(|d| format!("definition.{}", d.name))
            .collect();
        // What each event takes, for an `emit`'s `args` to have a slot for
        // each: a default or an option written out, as a GM is shown it
        let literal = |e: &charming_rpg_dsl::expr::Expr| {
            charming_rpg_dsl::chosen::is_literal(e).then(|| charming_rpg_dsl::chosen::literal_hcl(e))
        };
        let event_params: serde_json::Map<String, serde_json::Value> = loaded
            .game
            .events
            .iter()
            .filter(|e| !e.params.is_empty())
            .map(|e| {
                let params: Vec<_> = e
                    .params
                    .iter()
                    .map(|p| {
                        let options: Option<Vec<String>> = p.options.as_ref().and_then(|o| {
                            match &o.kind {
                                charming_rpg_dsl::expr::ExprKind::Array(items) => {
                                    items.iter().map(literal).collect()
                                }
                                _ => None,
                            }
                        });
                        json!({
                            "name": p.name,
                            "label": p.label,
                            "default": p.default.as_ref().and_then(literal),
                            "options": options,
                        })
                    })
                    .collect();
                (e.name.clone(), json!({ "label": e.label, "params": params }))
            })
            .collect();
        Ok(Json(super::no_nulls(json!({
            "shapes": charming_rpg_dsl::shapes::all().collect::<Vec<_>>(),
            "events": Graph::events(&loaded.game),
            "event_params": event_params,
            "attributes": names(NodeKind::Attribute),
            "statuses": names(NodeKind::Status),
            "definitions": definitions,
            "entity_types": loaded.game.entity_types.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            "who_types": who_types(&loaded.game),
            "types": types_of(&loaded.game),
            "definition_types": loaded
                .game
                .definitions
                .iter()
                .map(|d| (d.name.clone(), json!(d.entity_type)))
                .collect::<serde_json::Map<_, _>>(),
            "touches": touches,
            "loads": loads,
        }))))
    })
    .await
}

/// One kind, with each of it, the game system's own and the design's.
pub(super) async fn kind_entries(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind)): PathOf<(String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (loaded, loads, files) = loaded_with_files(worlds, user, id).await?;
    blocking(move || {
        let kinds = charming_rpg_dsl::design::kinds(&loaded.game, &loaded.graph);
        let k = kinds
            .iter()
            .find(|k| k.id == kind)
            .ok_or_else(|| ApiError::not_found(format!("the game system has no kind `{kind}`")))?;
        let (mut entries, unread) = kind_listed(&loaded, loads, &files, &kinds, k);
        // Each says which kind within this one holds it, for the Editor's
        // tree (see The workshop block in docs/dsl/workshop.md); those read
        // as written said so as they were read
        charming_rpg_dsl::design::within(&loaded.game, &kinds, k, &mut entries);
        Ok(Json(
            json!({ "kind": k, "entries": entries, "loads": loads, "unread": unread }),
        ))
    })
    .await
}

/// One of a kind as it is written: a row, column by column, or a block.
pub(super) async fn entry(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, _kind, key)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<charming_rpg_dsl::graph::Written> {
    let (loaded, _) = loaded(worlds, user, id).await?;
    blocking(move || {
        loaded
            .graph
            .written(&loaded.game, &format!("definition:{key}"))
            .map(Json)
            .ok_or_else(|| ApiError::not_found(format!("nothing in the game is called `{key}`")))
    })
    .await
}

/// The design loaded for one kind's preview: with the kind's own sheet, or
/// else one made from its sections. The kind, and the sheet to show it by.
async fn loaded_for_preview(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
    kind: String,
) -> Result<(Arc<crate::worlds::ContentGraph>, String), ApiError> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let (base, loads) = worlds.design_graph(&user.id, &design)?;
        let kinds = charming_rpg_dsl::design::kinds(&base.game, &base.graph);
        let k = kinds
            .iter()
            .find(|k| k.id == kind)
            .ok_or_else(|| ApiError::not_found(format!("the game system has no kind `{kind}`")))?;
        if let Some(sheet) = &k.sheet {
            return Ok((base, sheet.clone()));
        }
        // A design with errors is its game system alone: the sheet is made
        // for that, and shows the game's own
        let name = format!("made_for_{}", k.entity_type);
        let text = charming_rpg_dsl::design::draft_sheet(&base.game, k, &name);
        let files = if loads { design.files } else { BTreeMap::new() };
        let (with, _) = worlds.design_graph_with_sheet(
            &user.id,
            &design.id,
            design.revision,
            &design.system,
            &files,
            (&k.entity_type, &text),
        )?;
        Ok((with, name))
    })
    .await
}

/// One of a kind as its sheet's card shows it, every value worked out, for
/// the editor's preview: `{"card": ..., "sheet": ..., "made": true}`, where
/// `made` says the sheet was made from the kind's sections, as its type has
/// none with a card.
pub(super) async fn card(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind, key)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (loaded, sheet) = loaded_for_preview(worlds, user, id, kind).await?;
    blocking(move || {
        let made = sheet.starts_with("made_for_");
        let card = charming_rpg_engine::draft::definition_card(&loaded.game, &key, &sheet)
            .map_err(|e| ApiError::not_found(e.to_string()))?;
        Ok(Json(
            json!({ "card": Wire(&card), "sheet": sheet, "made": made }),
        ))
    })
    .await
}

/// One of a kind on its whole sheet, the page asked for or its first, for
/// the editor's preview to show as a stat block: the sheet's model, as a
/// world's entity's is given.
pub(super) async fn entry_sheet(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind, key)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    whole_sheet(worlds, user, id, kind, key, None).await
}

/// A page of one's whole sheet.
pub(super) async fn entry_sheet_page(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind, key, page)): PathOf<(String, String, String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    whole_sheet(worlds, user, id, kind, key, Some(page)).await
}

async fn whole_sheet(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
    kind: String,
    key: String,
    page: Option<String>,
) -> Answer<serde_json::Value> {
    let (loaded, sheet) = loaded_for_preview(worlds, user, id, kind).await?;
    blocking(move || {
        let model = charming_rpg_engine::draft::definition_sheet(
            &loaded.game,
            &key,
            &sheet,
            page.as_deref(),
        )
        .map_err(|e| ApiError::not_found(e.to_string()))?;
        Ok(Json(
            charming_rpg_dsl::wire::to_value(model).map_err(|e| ApiError::failed(e.to_string()))?,
        ))
    })
    .await
}

/// How a value of one's preview was worked out (see Explain in docs/engine/explain.md).
pub(super) async fn explain(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind, key, attribute)): PathOf<(String, String, String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    let (loaded, _) = loaded_for_preview(worlds, user, id, kind).await?;
    blocking(move || {
        let e = charming_rpg_engine::draft::explain_definition(&loaded.game, &key, &attribute)
            .map_err(|e| ApiError::not_found(e.to_string()))?;
        Ok(Json(
            charming_rpg_dsl::wire::to_value(e).map_err(|e| ApiError::failed(e.to_string()))?,
        ))
    })
    .await
}

/// The paths whose text differs between two sets of files, or which only
/// one has.
fn changed_between(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    let mut changed: Vec<String> = a
        .keys()
        .chain(b.keys())
        .filter(|p| a.get(*p) != b.get(*p))
        .cloned()
        .collect();
    changed.sort();
    changed.dedup();
    changed
}

/// The types a trigger may be for, as a map's Add a trigger offers them:
/// those which can stand on a map, as a token or an entity placed with `at`
/// has, with their parents.
fn who_types(game: &charming_rpg_dsl::model::GameDefinition) -> Vec<String> {
    let mut used = std::collections::BTreeSet::new();
    let mut stand = |name: &str| {
        for t in game.type_chain(name) {
            used.insert(t.name.clone());
        }
    };
    for t in &game.entity_types {
        if game.type_chain(&t.name).iter().any(|c| c.token.is_some()) {
            stand(&t.name);
        }
    }
    for e in game.entities.iter().filter(|e| e.at.is_some()) {
        stand(&e.entity_type);
    }
    game.entity_types
        .iter()
        .filter(|t| used.contains(&t.name))
        .map(|t| t.name.clone())
        .collect()
}

/// The game's own blocks of a kind, by name, for a layer's forms: `GET
/// .../game/entity_type`, `{"blocks": [{"name", "file", "line"}]}`.
pub(super) async fn game_blocks(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind)): PathOf<(String, String)>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let blocks = worlds.game_blocks(&design.system, &kind)?;
        let listed: Vec<serde_json::Value> = blocks
            .iter()
            .map(|b| json!({ "name": b.name, "file": b.file, "line": b.line }))
            .collect();
        Ok(Json(json!({ "blocks": listed })))
    })
    .await
}

/// One of the game's own blocks, as written: `{"name", "file", "line",
/// "text"}`.
pub(super) async fn game_block(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, kind, name)): PathOf<(String, String, String)>,
    Designer(user): Designer,
) -> Answer<charming_rpg_dsl::structure::TopBlock> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        worlds
            .game_blocks(&design.system, &kind)?
            .into_iter()
            .find(|b| b.name == name)
            .map(Json)
            .ok_or_else(|| ApiError::not_found(format!("the game has no {kind} `{name}`")))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{check_design_name, compared, quoted, scenario_id, who_types};
    use charming_rpg_storage::DesignVersion;
    use std::collections::BTreeMap;

    #[test]
    fn versions_past_the_budget_are_not_compared_or_read() {
        // Revision n's only file, with one block named for it
        let files = |n: u64| {
            let text = format!("entity \"cave\" {{\n  name = \"Cave {n}\"\n}}\n");
            BTreeMap::from([("a.charmrpg".to_string(), text)])
        };
        let versions: Vec<DesignVersion> = (1..=5)
            .rev()
            .map(|revision| DesignVersion {
                revision,
                saved: 0,
                changed: vec!["a.charmrpg".to_string()],
                lines: BTreeMap::new(),
                name: None,
                files: BTreeMap::new(),
            })
            .collect();
        let pair = 2 * files(5)["a.charmrpg"].len();
        let read = std::cell::RefCell::new(Vec::new());
        // Room for one version and part of the next, which is the last
        let listed = compared(&versions, pair + 1, |n| {
            read.borrow_mut().push(n);
            Ok(Some(files(n)))
        });
        let Ok(listed) = listed else {
            panic!("the versions were not listed");
        };
        let named: Vec<bool> = listed.iter().map(|v| !v.changes.is_empty()).collect();
        assert_eq!(named, [true, true, false, false, false]);
        assert_eq!(*read.borrow(), [5, 4, 3]);
    }

    #[test]
    fn a_design_name_is_plain_text_of_a_limit() {
        assert!(check_design_name("The Old Mill").is_ok());
        assert!(check_design_name("<script>x</script>").is_err());
        assert!(check_design_name("a > b").is_err());
        assert!(check_design_name("two\nlines").is_err());
        assert!(check_design_name(&"n".repeat(101)).is_err());
    }

    /// A trigger is for types which stand on a map, not for every type there is.
    #[test]
    fn a_trigger_is_offered_the_types_which_stand_on_a_map() {
        let text = r##"
system "g" {
  name    = "G"
  version = "1"
}
entity_type "creature" {}
entity_type "hero" {
  extends = creature
}
entity_type "kit" {}
entity_type "place" {
  is_map = true
}
entity_type "beast" {
  token {
    color = "#aa3333"
  }
}
scenario "s" {
  name    = "S"
  version = "1"
  system  = g
  player  = ann
}
map "yard" {
  type    = place
  name    = "Yard"
  grid    = "square"
  columns = 4
  rows    = 4
  scale   = 5
}
entity "ann" {
  type     = hero
  location = yard
  at       = point(0, 0)
}
entity "box" {
  type = kit
}
"##;
        let game = charming_rpg_dsl::load_sources(&[("g.charmrpg", text)], true)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        assert_eq!(who_types(&game), ["creature", "hero", "beast"]);
    }

    #[test]
    fn a_scenarios_id_is_made_from_its_name() {
        assert_eq!(scenario_id("The Old Mill"), "the_old_mill");
        assert_eq!(scenario_id("  Crypt -- 2 "), "crypt_2");
        assert_eq!(scenario_id("2 Bonks"), "scenario_2_bonks");
        assert_eq!(scenario_id("!!!"), "scenario");
    }

    #[test]
    fn a_name_is_quoted_as_it_is_read() {
        assert_eq!(quoted(r#"A "b" ${c} \d"#), r#""A \"b\" $${c} \\d""#);
    }
}
