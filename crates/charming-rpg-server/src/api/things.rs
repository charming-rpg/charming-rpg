//! What a GM has made, across their designs, for the GM's page (see The
//! GM's page in PAGE.md): each design, whether a scenario or house rules,
//! with the things of the game's kinds it adds or changes, its prepared
//! encounters, and the worlds made to play-test it.

use super::extract::Designer;
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use serde_json::json;

use charming_rpg_storage::{Design, DesignWorld};

use super::designs::{designs_own, owned};
use super::{Answer, ApiError, blocking, no_sign_in};
use crate::worlds::Worlds;

/// How many designs are read at once.
const READ_AT_ONCE: usize = 4;

/// A design, as the GM's page lists it.
#[derive(Serialize)]
struct Made {
    id: String,
    name: String,
    system: String,
    /// `None` if the game system has left this server's content.
    #[serde(skip_serializing_if = "Option::is_none")]
    system_name: Option<String>,
    /// `scenario`, or `layer` for house rules.
    kind: &'static str,
    revision: u64,
    updated: u64,
    /// It loads with its game system; one with errors has no things.
    loads: bool,
    /// Its own of each of the game's kinds, by kind, those it has none of
    /// left out.
    things: Vec<Things>,
    /// Its prepared encounters, in the order it writes them.
    encounters: Vec<Prepared>,
    /// The worlds made from it to play-test it, oldest first.
    worlds: Vec<NamedTest>,
}

/// A world made from a design to play-test it, with the world's own name,
/// its id unless its GM renamed it (`name` is the design's).
#[derive(Serialize)]
struct NamedTest {
    #[serde(flatten)]
    world: DesignWorld,
    #[serde(skip_serializing_if = "Option::is_none")]
    world_name: Option<String>,
}

/// A design's own of one of the game's kinds.
#[derive(Serialize, Clone)]
struct Things {
    kind: String,
    /// The kind's label, e.g. "Armour (magic armour)".
    label: String,
    entity_type: String,
    /// What its type is called, e.g. "Armour", the same for every kind of
    /// it, so kinds of one type, and of another game's type of that name,
    /// are listed together.
    type_label: String,
    entries: Vec<Thing>,
}

#[derive(Serialize, Clone)]
struct Thing {
    key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    file: String,
    line: usize,
}

#[derive(Serialize, Clone)]
struct Prepared {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

/// What a design holds of its own, which only its files and its revision
/// change, so it is read once for each revision (`Worlds::design_things`).
#[derive(Serialize)]
pub(crate) struct Own {
    layer: bool,
    loads: bool,
    things: Vec<Things>,
    encounters: Vec<Prepared>,
}

fn own_things(worlds: &Worlds, user: &str, design: &Design) -> Arc<Own> {
    worlds.design_things(user, &design.id, design.revision, || {
        let layer = crate::worlds::is_layer_design(&design.files);
        // One whose game system has gone, or which does not load, is
        // listed with none of its things
        let loaded = worlds
            .design_graph(user, design)
            .ok()
            .filter(|(_, loads)| *loads)
            .map(|(loaded, _)| loaded);
        let loads = loaded.is_some();
        let things: Vec<Things> = loaded.as_ref().map_or_else(Vec::new, |loaded| {
            let game = &loaded.game;
            charming_rpg_dsl::design::kinds(game, &loaded.graph)
                .into_iter()
                // A kind within a kind holds some of its parent's,
                // listed there
                .filter(|k| k.parent.is_none())
                .filter_map(|k| {
                    let entries: Vec<Thing> =
                        charming_rpg_dsl::design::entries(game, &loaded.graph, &k, &designs_own)
                            .into_iter()
                            .filter(|e| e.own)
                            .map(|e| Thing {
                                key: e.key,
                                name: e.name,
                                file: e.file,
                                line: e.line,
                            })
                            .collect();
                    (!entries.is_empty()).then(|| Things {
                        type_label: charming_rpg_dsl::design::type_label(&k.entity_type),
                        kind: k.id,
                        label: k.label,
                        entity_type: k.entity_type,
                        entries,
                    })
                })
                .collect()
        });
        let encounters: Vec<Prepared> = match &loaded {
            Some(loaded) if !layer => loaded
                .game
                .encounters
                .iter()
                .map(|e| Prepared {
                    name: e.name.clone(),
                    label: e.label.clone(),
                })
                .collect(),
            _ => Vec::new(),
        };
        Own {
            layer,
            loads,
            things,
            encounters,
        }
    })
}

/// Everything the GM has made in their designs, each design by name, then
/// id, as the designs' list gives them.
pub(super) async fn things(
    State(worlds): State<Arc<Worlds>>,
    Designer(user): Designer,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let tests = store.design_worlds(&user.id)?;
        let summaries = store.designs(&user.id)?;
        // Each design is read for its things on a thread of its own, as a
        // design which loads is parsed with its game system, a second or
        // more of a large one; a few at a time, as each holds the game in
        // memory while it is read, and put back in the list's order
        let mut owns: Vec<Result<(Design, Arc<Own>), ApiError>> = Vec::new();
        for some in summaries.chunks(READ_AT_ONCE) {
            std::thread::scope(|scope| {
                let reading: Vec<_> = some
                    .iter()
                    .map(|summary| {
                        let (worlds, user) = (&worlds, &user);
                        scope.spawn(move || {
                            let design = owned(worlds, user, &summary.id)?;
                            let own = own_things(worlds, &user.id, &design);
                            Ok((design, own))
                        })
                    })
                    .collect();
                owns.extend(reading.into_iter().map(|r| {
                    r.join().unwrap_or_else(|_| {
                        Err(ApiError::internal(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "a design could not be read",
                            "a thread reading a design for the GM page panicked",
                        ))
                    })
                }));
            });
        }
        let mut made = Vec::new();
        for read in owns {
            let (design, own) = read?;
            made.push(Made {
                system_name: worlds.system(&design.system).ok().and_then(|s| s.name),
                kind: if own.layer { "layer" } else { "scenario" },
                revision: design.revision,
                updated: design.updated,
                loads: own.loads,
                things: own.things.clone(),
                encounters: own.encounters.clone(),
                worlds: tests
                    .iter()
                    .filter(|t| t.design == design.id)
                    .map(|t| NamedTest {
                        world_name: worlds.name_of(&t.world),
                        world: t.clone(),
                    })
                    .collect(),
                id: design.id,
                name: design.name,
                system: design.system,
            });
        }
        Ok(Json(json!({ "designs": made })))
    })
    .await
}
