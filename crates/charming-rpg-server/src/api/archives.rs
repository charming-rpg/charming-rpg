//! Archives out and in (see Archives in docs/server/api-server.md): a design as a scenario's
//! or house rules' archive, and any archive looked at, then taken, by one
//! Import, which says what it is, what it needs and what it would become
//! before anything is taken.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use charming_rpg_storage::Design;
use charming_rpg_storage::archive::{self, Archive, Kind, LayerNeed, Made, Manifest, Need, Needs};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::designs::{designer, no_such_design, owned, scenario_id};
use super::extract::{Designer, PathOf, Queried, Session};
use super::library::new_character_id;
use super::{Answer, ApiError, Json, blocking, no_sign_in};
use crate::signin::User;
use crate::worlds::{DESIGN_BYTES, DESIGN_FILE_BYTES, DESIGN_FILES, Worlds, design_files_problem};

/// The most an archive sent to the server may be, in all: a world's file
/// and its pictures are the largest.
pub const MAX_ARCHIVE: usize = 64 * 1024 * 1024;

/// What a design's archive may hold: a design's own files, and pictures and
/// sounds beside them.
const DESIGN_LIMITS: archive::zip::Limits = archive::zip::Limits {
    files: DESIGN_FILES + 256,
    file_bytes: 16 * 1024 * 1024,
    bytes: MAX_ARCHIVE,
    what: "an archive",
};

/// What any archive sent to the server may hold, before its kind says
/// more: a world's file may be as large as the archive is.
const ANY_LIMITS: archive::zip::Limits = archive::zip::Limits {
    files: DESIGN_FILES + 256,
    file_bytes: MAX_ARCHIVE,
    bytes: MAX_ARCHIVE,
    what: "an archive",
};

/// Who made it, and on what terms, as the GM says as they download it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Credits {
    #[serde(default)]
    licence: Option<String>,
    #[serde(default)]
    attribution: Option<String>,
    /// In place of the GM's own name.
    #[serde(default)]
    author: Option<String>,
}

/// A new lineage: 16 random bytes, as hex.
fn new_lineage() -> Result<String, ApiError> {
    new_character_id()
}

/// What a design's files say they are: a scenario, or house rules, with
/// the id, name and version their block gives, and what they need.
fn design_kind(design: &Design) -> (Kind, String, Option<String>, Option<String>, Needs) {
    let texts = design
        .files
        .iter()
        .filter(|(p, _)| charming_rpg_dsl::is_content_file(p))
        .map(|(_, t)| t.as_str());
    if crate::worlds::is_layer_design(&design.files) {
        let header = texts.clone().find_map(charming_rpg_dsl::layer_header_in);
        let needs = Needs {
            system: Some(Need {
                id: design.system.clone(),
                version: None,
            }),
            scenario: header
                .as_ref()
                .and_then(|h| h.scenario.clone())
                .map(|id| Need { id, version: None }),
            layers: Vec::new(),
            ..Needs::default()
        };
        let id = header
            .as_ref()
            .map(|h| h.id.clone())
            .unwrap_or_else(|| scenario_id(&design.name));
        let name = header.as_ref().and_then(|h| h.name.clone());
        let version = header.and_then(|h| h.version);
        return (Kind::Layer, id, name, version, needs);
    }
    let header = texts.clone().find_map(charming_rpg_dsl::scenario_header_in);
    let needs = Needs {
        system: Some(Need {
            id: design.system.clone(),
            version: None,
        }),
        ..Needs::default()
    };
    let id = header
        .as_ref()
        .map(|h| h.id.clone())
        .unwrap_or_else(|| scenario_id(&design.name));
    let name = header.as_ref().and_then(|h| h.name.clone());
    let version = header.and_then(|h| h.version);
    (Kind::Scenario, id, name, version, needs)
}

/// The game system's version on this server, from the content listing.
fn system_version(worlds: &Worlds, id: &str) -> Option<String> {
    worlds
        .content()
        .systems
        .into_iter()
        .find(|s| s.id == id)
        .and_then(|s| s.version)
}

/// Who made it, as the manifest says.
pub(super) fn by() -> String {
    format!(
        "Charming {}, API {}",
        crate::version::VERSION,
        crate::version::API_VERSION
    )
}

/// The owner's design as an archive, and the name of its file.
pub(super) fn design_archive(
    worlds: &Worlds,
    user: &User,
    design: &Design,
    credits: Credits,
) -> Result<(Vec<u8>, String), ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    // Made the first time it goes out, and kept, so a later one is known
    let lineage = match store.design_lineage(&user.id, &design.id)? {
        Some(lineage) => lineage,
        None => {
            let lineage = new_lineage()?;
            store.set_design_lineage(&user.id, &design.id, &lineage)?;
            lineage
        }
    };
    let (kind, id, name, version, mut needs) = design_kind(design);
    if let Some(system) = &mut needs.system {
        system.version = system_version(worlds, &system.id);
    }
    let authors = match credits.author.or_else(|| user.name.clone()) {
        Some(author) if !author.trim().is_empty() => vec![author.trim().to_string()],
        _ => Vec::new(),
    };
    let manifest = Manifest {
        format: archive::FORMAT,
        kind,
        id: id.clone(),
        name: name.unwrap_or_else(|| design.name.clone()),
        version,
        lineage,
        needs,
        made: Made {
            at: design.updated,
            by: by(),
            revision: Some(design.revision),
        },
        authors,
        licence: credits.licence.filter(|l| !l.trim().is_empty()),
        attribution: credits.attribution.filter(|a| !a.trim().is_empty()),
        files: Vec::new(),
    };
    let files = design
        .files
        .iter()
        .map(|(p, t)| (format!("{}/{p}", kind.folder()), t.as_bytes().to_vec()))
        .collect();
    let bytes = archive::write(manifest, &files, &BTreeMap::new()).map_err(ApiError::failed)?;
    Ok((bytes, format!("{id}.charm")))
}

/// A design's files from an upload: an archive, by its manifest, or a plain
/// zip of a folder, as before archives.
pub(super) fn design_files(body: &[u8]) -> Result<Option<Archive>, ApiError> {
    if !is_archive(body) {
        return Ok(None);
    }
    let archive = archive::read(body, &DESIGN_LIMITS).map_err(ApiError::bad_request)?;
    if !matches!(archive.manifest.kind, Kind::Scenario | Kind::Layer) {
        return Err(ApiError::bad_request(format!(
            "this archive is {}, not a design: take it in with Import",
            archive.manifest.kind.words()
        )));
    }
    Ok(Some(archive))
}

/// Whether a zip holds a manifest at its root, read no further than its
/// list of files.
fn is_archive(body: &[u8]) -> bool {
    let name = archive::MANIFEST.as_bytes();
    body.windows(name.len()).any(|w| w == name)
}

/// An archive's own files as a design's, held to a design's limits.
pub(super) fn files_of(archive: &Archive) -> Result<BTreeMap<String, String>, ApiError> {
    let files = archive.own_text().map_err(ApiError::bad_request)?;
    let bytes: usize = files.values().map(String::len).sum();
    if files.len() > DESIGN_FILES || bytes > DESIGN_BYTES {
        return Err(ApiError::bad_request(format!(
            "a design holds at most {DESIGN_FILES} files, and {} MB in all",
            DESIGN_BYTES / (1024 * 1024)
        )));
    }
    if let Some((path, _)) = files.iter().find(|(_, t)| t.len() > DESIGN_FILE_BYTES) {
        return Err(ApiError::bad_request(format!(
            "`{path}` is larger than a design's file may be, {} KB",
            DESIGN_FILE_BYTES / 1024
        )));
    }
    if files.is_empty() {
        return Err(ApiError::bad_request(format!(
            "this archive has nothing in `{}/`",
            archive.manifest.kind.folder()
        )));
    }
    if let Some(problem) = design_files_problem(&files) {
        return Err(ApiError::bad_request(problem));
    }
    Ok(files)
}

/// One thing an archive needs, and what this server has of it.
#[derive(Serialize)]
pub(super) struct NeedSeen {
    pub(super) what: &'static str,
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    /// The version this server has, if it has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    here: Option<String>,
    /// It has it, so the archive can be taken.
    pub(super) found: bool,
    /// Its words: "Plays with Uugh! 0.1.0: this server has 0.1.0".
    pub(super) said: String,
    /// Taken in with the archive, as it carries it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    carried: bool,
}

/// The major part of a version, e.g. `0` of `0.4.2`.
fn major(version: &str) -> &str {
    version.split('.').next().unwrap_or(version)
}

/// What an archive needs, against this server.
pub(super) fn needs_seen(worlds: &Worlds, user: &User, needs: &Needs) -> Vec<NeedSeen> {
    let content = worlds.content();
    let mut seen = Vec::new();
    if let Some(system) = &needs.system {
        let here = content
            .systems
            .iter()
            .find(|s| s.id == system.id && s.errors.is_none());
        let name = here
            .and_then(|s| s.name.clone())
            .unwrap_or_else(|| system.id.clone());
        let at = |v: &Option<String>| v.as_ref().map(|v| format!(" {v}")).unwrap_or_default();
        let said = match here {
            None => format!(
                "Plays with {}{}, which this server does not have: ask its operator for it",
                system.id,
                at(&system.version)
            ),
            Some(s) => match (&system.version, &s.version) {
                (Some(wanted), Some(has)) if wanted == has => {
                    format!("Plays with {name} {wanted}: this server has it")
                }
                (Some(wanted), Some(has)) if major(wanted) == major(has) => {
                    format!("Plays with {name} {wanted}: this server has {has}")
                }
                (Some(wanted), Some(has)) => format!(
                    "Plays with {name} {wanted}: this server has {has}, another major version, so it may not load as it did"
                ),
                _ => format!("Plays with {name}: this server has it"),
            },
        };
        seen.push(NeedSeen {
            what: "game system",
            id: system.id.clone(),
            version: system.version.clone(),
            here: here.and_then(|s| s.version.clone()),
            found: here.is_some(),
            said,
            carried: false,
        });
    }
    if let Some(scenario) = &needs.scenario {
        let found = worlds.may_use_scenario(Some(user), &scenario.id).is_ok();
        // Named as the page names it, by its name where this server has it
        let called = content
            .scenarios
            .iter()
            .find(|s| s.id == scenario.id)
            .and_then(|s| s.name.clone())
            .unwrap_or_else(|| scenario.id.clone());
        seen.push(NeedSeen {
            what: "scenario",
            id: scenario.id.clone(),
            version: scenario.version.clone(),
            here: None,
            found,
            said: if found {
                format!("For the scenario {called}: this server has it")
            } else {
                format!(
                    "For the scenario {called}, which this server does not have, so it is taken, and plays when it has"
                )
            },
            carried: false,
        });
    }
    let lacks = worlds.lacks_shared(needs);
    for (what, names, missing) in [
        ("tile set", &needs.tilesets, &lacks.tilesets),
        ("theme", &needs.themes, &lacks.themes),
    ] {
        for id in names {
            let found = !missing.contains(id);
            seen.push(NeedSeen {
                what,
                id: id.clone(),
                version: None,
                here: None,
                found,
                said: if found {
                    format!("With the {what} {id}: this server has it")
                } else {
                    format!(
                        "With the {what} {id}, which this server does not have: it comes with Charming, so a newer Charming may"
                    )
                },
                carried: false,
            });
        }
    }
    for LayerNeed {
        id,
        version,
        carried,
    } in &needs.layers
    {
        let here = content.layers.iter().find(|l| &l.id == id);
        let found = *carried || here.is_some();
        // By its name where this server has it, as house rules are named
        let called = here
            .and_then(|l| l.name.clone())
            .unwrap_or_else(|| id.clone());
        seen.push(NeedSeen {
            what: "house rules",
            id: id.clone(),
            version: version.clone(),
            here: None,
            found,
            said: match (carried, found) {
                (true, _) => format!("With house rules {called}, carried with it"),
                (false, true) => format!("With house rules {called}: this server has them"),
                (false, false) => format!(
                    "With house rules {called}, which this server does not have: it can be taken without them"
                ),
            },
            carried: *carried,
        });
    }
    seen
}

/// Why an archive cannot be taken: the game system, or the shared tile sets
/// and themes, it needs and this server lacks, said once.
fn refusal(needs: &[NeedSeen]) -> Option<ApiError> {
    if let Some(missing) = needs.iter().find(|n| n.what == "game system" && !n.found) {
        return Some(ApiError::unprocessable(format!("{}.", missing.said)));
    }
    let lacks = |what: &str| -> Vec<&str> {
        needs
            .iter()
            .filter(|n| n.what == what && !n.found)
            .map(|n| n.id.as_str())
            .collect()
    };
    let (tilesets, themes) = (lacks("tile set"), lacks("theme"));
    if tilesets.is_empty() && themes.is_empty() {
        return None;
    }
    let part = |what: &str, names: &[&str]| match names {
        [] => None,
        [one] => Some(format!("the {what} {one}")),
        many => Some(format!("the {what}s {}", many.join(", "))),
    };
    let parts: Vec<String> = [part("tile set", &tilesets), part("theme", &themes)]
        .into_iter()
        .flatten()
        .collect();
    Some(ApiError::unprocessable(format!(
        "this archive needs {}, which this server does not have. Shared tile sets and themes come with Charming, in `content/tilesets/` and `content/themes/`: ask the server's operator for a newer Charming",
        parts.join(" and ")
    )))
}

/// What an archive would become: a new design, or the next version of one.
fn becomes(worlds: &Worlds, user: &User, archive: &Archive) -> Result<serde_json::Value, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    match archive.manifest.kind {
        Kind::Scenario | Kind::Layer => {
            let next = match store.design_of_lineage(&user.id, &archive.manifest.lineage)? {
                Some(id) => store.design(&user.id, &id)?,
                None => None,
            };
            Ok(super::no_nulls(json!({
                "new": "a new design",
                "next": next.as_ref().map(|d| json!({
                    "design": d.id,
                    "name": d.name,
                    "said": format!("the next version of {}, your design", d.name),
                })),
                "publish": (archive.manifest.kind == Kind::Scenario).then_some(true),
            })))
        }
        Kind::World => Ok(super::archive_worlds::becomes(worlds, archive)),
        Kind::Character => Ok(super::archive_characters::becomes()),
        Kind::System => Err(operators_own(archive.manifest.name.as_str())),
    }
}

/// Designs are for the server's GMs: anyone else may take a character in.
fn may_take(user: &User, kind: Kind) -> Result<(), ApiError> {
    if matches!(kind, Kind::Scenario | Kind::Layer | Kind::World) && !user.gm {
        return Err(ApiError::forbidden(format!(
            "taking in {} is for this server's GMs, and you are not one of them",
            kind.words()
        )));
    }
    Ok(())
}

/// A game system is not taken in by a user: it is the operator's, put into
/// the server's content with `charming-rpg install`.
fn operators_own(name: &str) -> ApiError {
    ApiError::bad_request(format!(
        "{name} is a game system, which is the operator's to install, not a GM's to import: whoever runs this server installs it with `charming-rpg install`"
    ))
}

fn not_yet(kind: Kind) -> ApiError {
    ApiError::bad_request(format!(
        "this server does not take {} from an archive yet",
        kind.words()
    ))
}

/// An archive read and checked, of any kind, held to the server's limit.
pub(super) fn read_any(body: &[u8]) -> Result<Archive, ApiError> {
    if body.len() > MAX_ARCHIVE {
        return Err(ApiError::bad_request(format!(
            "an archive is at most {} MB",
            MAX_ARCHIVE / (1024 * 1024)
        )));
    }
    // Read within a world's limits, the largest, then held to its own
    let archive = archive::read(body, &ANY_LIMITS).map_err(ApiError::bad_request)?;
    if archive.manifest.kind == Kind::System {
        return Err(operators_own(&archive.manifest.name));
    }
    if archive.manifest.kind != Kind::World {
        let own = &DESIGN_LIMITS;
        let too_many = archive.files.len() > own.files;
        if too_many || archive.files.values().any(|f| f.len() > own.file_bytes) {
            return Err(ApiError::bad_request(format!(
                "{} holds at most {} files, each up to {} MB",
                own.what,
                own.files,
                own.file_bytes / (1024 * 1024)
            )));
        }
    }
    Ok(archive)
}

/// What Import shows of an archive, taking nothing: what it says of
/// itself, what it needs against this server, and what it would become.
pub(super) async fn look(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    body: axum::body::Bytes,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let archive = read_any(&body)?;
        may_take(&user, archive.manifest.kind)?;
        let needs = needs_seen(&worlds, &user, &archive.manifest.needs);
        let becomes = becomes(&worlds, &user, &archive)?;
        Ok(Json(json!({
            "manifest": archive.manifest,
            "words": archive.manifest.words(),
            "needs": needs,
            "takes": refusal(&needs).is_none(),
            "becomes": becomes,
        })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ImportAs {
    /// `new`, `next`, or `publish`: a new design, or the next version of
    /// the one of its lineage, then published.
    #[serde(rename = "as")]
    taken_as: String,
    /// For a world, the id it is given.
    #[serde(default)]
    id: Option<String>,
}

/// Takes an archive in, as Import's dialog chose, and says what it made.
pub(super) async fn import(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    Session(user): Session,
    Queried(query): Queried<ImportAs>,
    body: axum::body::Bytes,
) -> Result<axum::response::Response, ApiError> {
    // Taking in an archive is the heaviest thing a user asks of the server
    super::quotas::not_too_fast(&worlds, &user)?;
    if query.taken_as == "character" {
        return super::archive_characters::import(worlds, user, body).await;
    }
    if query.taken_as == "world" {
        may_take(&user, Kind::World)?;
        let (w, id) = (Arc::clone(&worlds), query.id);
        let (archive, user, needs) = blocking(move || {
            super::quotas::room_for_a_world(&w, &user)?;
            let archive = read_any(&body)?;
            if archive.manifest.kind != Kind::World {
                return Err(ApiError::bad_request(format!(
                    "this archive is {}, not a world: take it in as that",
                    archive.manifest.kind.words()
                )));
            }
            let needs = needs_seen(&w, &user, &archive.manifest.needs);
            Ok((archive, user, needs))
        })
        .await?;
        if let Some(refused) = refusal(&needs) {
            return Err(refused);
        }
        return super::archive_worlds::import_world(worlds, user, id, archive).await;
    }
    let made = Arc::clone(&worlds);
    let (design, publish, renamed) = blocking(move || {
        let mut renamed = None;
        let worlds = made;
        let archive = read_any(&body)?;
        if archive.manifest.kind == Kind::World {
            return Err(ApiError::bad_request(
                "this archive is a world: take it in as one, with `as=world`",
            ));
        }
        if archive.manifest.kind == Kind::Character {
            return Err(ApiError::bad_request(
                "a character is taken in with `as` set to `character`",
            ));
        }
        if !matches!(archive.manifest.kind, Kind::Scenario | Kind::Layer) {
            return Err(not_yet(archive.manifest.kind));
        }
        may_take(&user, archive.manifest.kind)?;
        let needs = needs_seen(&worlds, &user, &archive.manifest.needs);
        if let Some(refused) = refusal(&needs) {
            return Err(refused);
        }
        let publish = match query.taken_as.as_str() {
            "new" | "next" => false,
            "publish" if archive.manifest.kind == Kind::Scenario => true,
            "publish" => {
                return Err(ApiError::bad_request(
                    "house rules are not published: New world offers them as they are",
                ));
            }
            other => {
                return Err(ApiError::bad_request(format!(
                    "`as` is `new`, `next` or `publish`, not `{other}`"
                )));
            }
        };
        let files = files_of(&archive)?;
        let system = archive
            .manifest
            .needs
            .system
            .as_ref()
            .map(|s| s.id.clone())
            .ok_or_else(|| ApiError::bad_request("the archive does not say which game system it plays with"))?;
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let lineage = &archive.manifest.lineage;
        let next = match store.design_of_lineage(&user.id, lineage)? {
            Some(id) if query.taken_as != "new" => store.design(&user.id, &id)?,
            _ => None,
        };
        let design = match next {
            Some(design) => {
                let changed: Vec<String> = design
                    .files
                    .keys()
                    .chain(files.keys())
                    .filter(|p| design.files.get(*p) != files.get(*p))
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let lines = charming_rpg_storage::lines_changed(&design.files, &files, &changed);
                store
                    .save_design(&user.id, &design.id, design.revision, &files, &lines, worlds.now())?
                    .ok_or_else(|| ApiError::conflict("the design was saved meanwhile: import it again"))?;
                store.design(&user.id, &design.id)?.ok_or_else(|| no_such_design(&design.id))?
            }
            None if query.taken_as == "next" => {
                return Err(ApiError::not_found(
                    "you have no design this archive is a later version of: import it as a new design",
                ));
            }
            None => {
                let mut files = files;
                // To be published, it needs an id no other scenario here has
                // (a play-test, 2026-11-30, was refused in the language's words)
                if publish {
                    renamed = free_scenario_id(&worlds, &mut files)?;
                }
                let now = worlds.now();
                let design = Design {
                    id: new_character_id()?,
                    name: archive.manifest.name.clone(),
                    system,
                    revision: 1,
                    files,
                    created: now,
                    updated: now,
                };
                store.add_design(&user.id, &design)?;
                // The new one goes on as the archive's, unless one has it
                if store.design_of_lineage(&user.id, lineage)?.is_none() {
                    store.set_design_lineage(&user.id, &design.id, lineage)?;
                }
                design
            }
        };
        Ok((design, publish, renamed))
    })
    .await?;
    let published = if publish {
        let (user, id, revision) = (
            designer(&worlds, &headers)?,
            design.id.clone(),
            design.revision,
        );
        let w = Arc::clone(&worlds);
        Some(blocking(move || super::designs::publish_now(&w, &user, &id, revision)).await?)
    } else {
        None
    };
    Ok((
        StatusCode::CREATED,
        Json(super::no_nulls(json!({
            "design": design,
            "published": published,
            "renamed": renamed.map(|(from, to)| json!({ "from": from, "to": to })),
        }))),
    )
        .into_response())
}

/// A scenario's id another here has, the server's own, one published, or one
/// kept for its worlds, made free as a copy's is, by the first number after
/// it which is: `the_old_mill_2`. What it was and is, if it was changed.
fn free_scenario_id(
    worlds: &Worlds,
    files: &mut BTreeMap<String, String>,
) -> Result<Option<(String, String)>, ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    let taken = |id: &str| -> Result<bool, ApiError> {
        Ok(worlds.has_own_scenario(id)
            || worlds.kept_scenario_from(id).is_some()
            || store.published_as(id)?.is_some())
    };
    let Some((path, id)) = files
        .iter()
        .find_map(|(p, t)| charming_rpg_dsl::scenario_header_in(t).map(|h| (p.clone(), h.id)))
    else {
        return Ok(None);
    };
    if !taken(&id)? {
        return Ok(None);
    }
    for n in 2..1000 {
        let free = format!("{id}_{n}");
        if taken(&free)? {
            continue;
        }
        let text = files.get(&path).cloned().unwrap_or_default();
        if let Ok(Some(own)) = charming_rpg_dsl::structure::set_scenario_id(&text, &free) {
            files.insert(path, own);
            return Ok(Some((id, free)));
        }
        return Ok(None);
    }
    Ok(None)
}

/// The design as an archive (see Taking a design away in docs/API.md).
pub(super) async fn download_design(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Queried(credits): Queried<Credits>,
) -> Result<impl IntoResponse, ApiError> {
    let (bytes, file) = blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        design_archive(&worlds, &user, &design, credits)
    })
    .await?;
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/zip".to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file}\""),
            ),
        ],
        bytes,
    ))
}
