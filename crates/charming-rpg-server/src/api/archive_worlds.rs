//! A world out as an archive, by its GM, and in again as a new world (see A
//! world in Archives in docs/server/api-server.md): its world file as it is at one moment,
//! its seats' names, and its pictures and sounds, with none of what is this
//! server's, such as its tokens and members.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use charming_rpg_storage::WorldAsset;
use charming_rpg_storage::archive::{
    self, About, Archive, Kind, LayerNeed, Made, Manifest, Need, Needs,
};
use charming_rpg_storage::files::FileHash;
use serde::Serialize;
use serde_json::json;

use super::archives::{MAX_ARCHIVE, by};
use super::extract::{Gm, WorldRole};
use super::{ApiError, Json, bearer, blocking, on_world};
use crate::files;
use crate::pictures::{MAX_BYTES_IN_WORLD, MAX_IN_WORLD};
use crate::signin::User;
use crate::worlds::{MAX_TITLE, Worlds, check_name};

/// A seat, as `seats.json` says it: its key and name, and the name of who
/// played it, for the GM to invite again. Nothing more of a user is carried.
#[derive(Serialize, serde::Deserialize)]
struct SeatCarried {
    key: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    played_by: Option<String>,
}

/// The seats a world archive carries, with who played each, for the
/// importing GM to invite them again: what `seats.json` says, or none where
/// it says nothing readable (see Import in docs/API.md).
fn seats_of(archive: &Archive) -> Vec<SeatCarried> {
    archive
        .own()
        .get("seats.json")
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or_default()
}

/// What a world says of itself as its copy is made, on its own worker.
struct Gathered {
    name: String,
    system: Need,
    scenario: Need,
    layers: Vec<LayerNeed>,
    seats: Vec<(String, String)>,
    /// The library characters in its seats, by their ids in the users' store.
    library: Vec<String>,
    assets: Vec<WorldAsset>,
    /// The time of its last Timeline entry.
    at: u64,
    /// Made from its first Timeline entry, which no other world has.
    lineage: String,
}

/// A world's lineage: from its first Timeline entry, which holds when it
/// was made and its seed, so the same world is known as one wherever it
/// goes, and gives the same archive each time.
fn lineage_of(first: Option<&charming_rpg_engine::timeline::Entry>) -> String {
    let text = first
        .and_then(|e| serde_json::to_vec(e).ok())
        .unwrap_or_default();
    FileHash::of(&text).hex()[..32].to_string()
}

/// The world as an archive, and the name of its file (see Taking a world
/// away in docs/API.md): its GM's alone, as it holds every secret.
pub(super) async fn download_world(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Result<Response, ApiError> {
    let author = bearer(&headers)
        .and_then(|t| worlds.session(t))
        .and_then(|u| u.name)
        .filter(|n| !n.trim().is_empty());
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let staged = blocking(move || Ok(w.staging()?)).await?;
    let copy = staged.file("world.db");
    let target = copy.clone();
    // On the world's own worker, so a tick is never half written in it
    let gathered = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        g.storage()
            .copy_to(&target)
            .map_err(|e| ApiError::failed(format!("the world could not be copied: {}", e.0)))?;
        let definition = g.definition();
        Ok(Gathered {
            name: definition.scenario.name.clone(),
            system: Need {
                id: definition.system.id.clone(),
                version: Some(definition.system.version.clone()).filter(|v| !v.is_empty()),
            },
            scenario: Need {
                id: definition.scenario.id.clone(),
                version: Some(definition.scenario.version.clone()).filter(|v| !v.is_empty()),
            },
            layers: definition
                .layers
                .iter()
                .map(|l| LayerNeed {
                    id: l.id.clone(),
                    version: None,
                    carried: false,
                })
                .collect(),
            seats: g
                .all_seats()
                .into_iter()
                .filter_map(|id| Some((g.world().entity(id)?.key.clone()?, g.name(id))))
                .collect(),
            library: g.library_seats().values().cloned().collect(),
            assets: g
                .storage()
                .assets()
                .map_err(|e| ApiError::failed(format!("its pictures cannot be read: {}", e.0)))?,
            at: g.held_timeline().last().map_or(0, |e| e.time),
            lineage: lineage_of(g.find_entry(1)?.as_ref()),
        })
    })
    .await?;
    let (bytes, file) = blocking(move || {
        let holders = worlds.seat_holders(&id)?;
        // The server's ids for people are taken out of the copy alone, each
        // by a hash salted for this archive, which is not kept, so the same
        // person is one hash all through it and none in another archive. The
        // salt is the server's own randomness, not the world's generator:
        // no game result reads the copy (see Determinism in AGENTS.md).
        let mut known: Vec<String> = worlds.members(&id)?.into_iter().map(|m| m.id).collect();
        known.extend(gathered.library.iter().cloned());
        worlds.hide_people(&copy, &known)?;
        let file = std::fs::read(&copy).map_err(|e| {
            ApiError::failed(format!("the copy of the world could not be read: {e}"))
        })?;
        drop(staged);
        let seats: Vec<SeatCarried> = gathered
            .seats
            .iter()
            .map(|(key, name)| SeatCarried {
                key: key.clone(),
                name: name.clone(),
                played_by: holders.get(key).and_then(|m| m.name.clone()),
            })
            .collect();
        let seats = serde_json::to_vec_pretty(&seats)
            .map_err(|e| ApiError::failed(format!("seats could not be written: {e}")))?;
        let mut held = BTreeMap::new();
        let mut about = BTreeMap::new();
        held.insert("world/world.db".to_string(), file);
        held.insert("world/seats.json".to_string(), seats);
        let store = worlds.served().store();
        for asset in &gathered.assets {
            let Some(ending) = files::ending_of(&asset.media) else {
                continue;
            };
            let path = archive::asset_path(&asset.hash, ending);
            if held.contains_key(&path) {
                continue;
            }
            // One lost from the file store is left out, as the page shows it
            let Some(bytes) = store.get(&asset.hash).map_err(|e| {
                ApiError::failed(format!("a picture could not be read: {}", e.0))
            })?
            else {
                continue;
            };
            let said = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty());
            about.insert(
                path.clone(),
                About {
                    label: said(&asset.label),
                    licence: said(&asset.licence),
                    credit: said(&asset.credit),
                },
            );
            held.insert(path, bytes);
        }
        let all: usize = held.values().map(Vec::len).sum();
        if all > MAX_ARCHIVE {
            return Err(ApiError::unprocessable(format!(
                "this world, with its pictures and sounds, is {} MB, and an archive can be at most {} MB for Import to take it",
                all / (1024 * 1024),
                MAX_ARCHIVE / (1024 * 1024)
            )));
        }
        let manifest = Manifest {
            format: archive::FORMAT,
            kind: Kind::World,
            id: id.clone(),
            name: gathered.name,
            version: None,
            lineage: gathered.lineage,
            needs: Needs {
                system: Some(gathered.system),
                scenario: Some(gathered.scenario),
                layers: gathered.layers,
                ..Needs::default()
            },
            made: Made {
                at: gathered.at,
                by: by(),
                revision: None,
            },
            authors: author.into_iter().collect(),
            licence: None,
            attribution: None,
            files: Vec::new(),
        };
        let bytes = archive::write(manifest, &held, &about).map_err(ApiError::failed)?;
        Ok((bytes, format!("{id}.charm")))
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
    )
        .into_response())
}

/// An id for a world coming in: the archive's own if it is free, else the
/// first of `-2`, `-3` and so on which is.
pub(super) fn suggested_id(worlds: &Worlds, archive: &Archive) -> String {
    let named = &archive.manifest.id;
    let base = if check_name("world", named).is_ok() {
        named.as_str()
    } else {
        "world"
    };
    let free = |id: &str| check_name("world", id).is_ok() && worlds.exists(id).is_err();
    if free(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| free(id))
        .unwrap_or_else(|| base.to_string())
}

/// A name for a world coming in which no other world of the server has: its
/// own if it is free, else it with ` (2)`, ` (3)` and so on, the first which
/// is. The name is cut to fit the limit, never the suffix.
fn free_name(taken: &[String], name: &str) -> String {
    if !taken.iter().any(|t| t == name) {
        return name.to_string();
    }
    (2..)
        .map(|n| {
            let suffix = format!(" ({n})");
            let room = MAX_TITLE.saturating_sub(suffix.chars().count());
            let cut: String = name.chars().take(room).collect();
            format!("{}{suffix}", cut.trim_end())
        })
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or_else(|| name.to_string())
}

/// What Import says a world would become.
pub(super) fn becomes(worlds: &Worlds, archive: &Archive) -> serde_json::Value {
    json!({
        "world": "a new world, which you run",
        "id": suggested_id(worlds, archive),
        "seats": seats_of(archive),
    })
}

/// Takes a world archive in as a new world, which `user` runs, and says
/// what it made, as creating a world does (see Import in docs/API.md).
pub(super) async fn import_world(
    worlds: Arc<Worlds>,
    user: User,
    id: Option<String>,
    archive: Archive,
) -> Result<Response, ApiError> {
    let made = Arc::clone(&worlds);
    let seats = seats_of(&archive);
    let (id, tokens) = blocking(move || {
        let worlds = made;
        let id = id.unwrap_or_else(|| suggested_id(&worlds, &archive));
        check_name("world", &id)?;
        let own = archive.own();
        let file = own.get("world.db").ok_or_else(|| {
            ApiError::bad_request("this archive has no `world/world.db`, so it holds no world")
        })?;
        // Every picture and sound is held to what an upload is, and none is
        // changed by it, as the world's own list names each by its hash
        let held = archive.assets();
        if held.len() as u64 > MAX_IN_WORLD
            || held.iter().map(|(_, b, _)| b.len() as u64).sum::<u64>() > MAX_BYTES_IN_WORLD
        {
            return Err(ApiError::unprocessable(format!(
                "a world holds at most {MAX_IN_WORLD} pictures and sounds, and {} MB of them",
                MAX_BYTES_IN_WORLD / (1024 * 1024)
            )));
        }
        for (hash, bytes, about) in &held {
            let kept = files::check(bytes).map_err(|e| {
                let called = about.label.clone().unwrap_or_else(|| hash.hex());
                ApiError::unprocessable(format!("`{called}` in this archive is refused: {e}"))
            })?;
            if FileHash::of(&kept.bytes) != *hash {
                let called = about.label.clone().unwrap_or_else(|| hash.hex());
                return Err(ApiError::unprocessable(format!(
                    "`{called}` in this archive is not as Charming keeps a picture or a sound, with more in its file than it needs: it is not taken"
                )));
            }
        }
        // The world first, which says if it can be taken; its files in the
        // store once it is
        let tokens = worlds.take_in(&id, file, &user)?;
        let store = worlds.served().store();
        for (hash, bytes, _) in &held {
            if !store.has(hash).map_err(|e| ApiError::failed(e.0))? {
                store.put(hash, bytes).map_err(|e| ApiError::failed(e.0))?;
            }
        }
        Ok((id, tokens))
    })
    .await?;
    // Named as it was, unless another world of the server has that name
    let others = Arc::clone(&worlds);
    let own = id.clone();
    let name = blocking(move || {
        let taken: Vec<String> = others
            .list()?
            .into_iter()
            .filter(|other| *other != own)
            .map(|other| others.name_of(&other).unwrap_or(other))
            .collect();
        let named = others.name_of(&own).unwrap_or_else(|| own.clone());
        Ok(free_name(&taken, &named))
    })
    .await?;
    let kept = name.clone();
    let summary = on_world(worlds, id.clone(), move |g| {
        g.storage().set_name(&kept).map_err(ApiError::world_file)?;
        Ok(g.summary())
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "name": name,
            "summary": summary,
            "tokens": super::worlds::shown(tokens, true),
            "seats": seats,
        })),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_in_use_takes_the_lowest_free_number_and_is_cut_not_its_suffix() {
        let taken = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(free_name(&taken(&["Other"]), "Temple"), "Temple");
        assert_eq!(free_name(&taken(&["Temple"]), "Temple"), "Temple (2)");
        assert_eq!(
            free_name(&taken(&["Temple", "Temple (2)", "Temple (4)"]), "Temple"),
            "Temple (3)"
        );
        // At the limit, the name is cut to make room, and the suffix is whole
        let long = "x".repeat(MAX_TITLE);
        let made = free_name(std::slice::from_ref(&long), &long);
        assert_eq!(made.chars().count(), MAX_TITLE);
        assert!(made.ends_with(" (2)"), "{made}");
        let again = free_name(&[long.clone(), made], &long);
        assert!(again.ends_with(" (3)") && again.chars().count() == MAX_TITLE);
    }
}
