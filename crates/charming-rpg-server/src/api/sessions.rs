//! Sessions: the GM starts one and ends it, counting it for each character
//! who played (see Sessions in docs/API.md, and Sessions in docs/engine/seats.md).

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use charming_rpg_engine::world::{Attending, Cover, Edit, EntityId, Here};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::{Member, Role, SqliteStorage};

use super::Json;
use super::extract::{Gm, Player, Queried, WorldRole};
use super::play::{Named, found};
use super::{Answer, ApiError, Sent, bearer, blocking, on_world, seat_by_key, seat_keys};
use crate::notices::UserNotice;
use crate::worlds::Worlds;

/// A member at a session, as a client says it: the member by id, whether
/// they came, and who plays their seat while they are away.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Came {
    member: String,
    here: Here,
    /// Who plays their seat while they are away.
    covered: Option<Covered>,
}

/// Who plays an away member's seat, as the API says it, tagged by `kind`
/// (see Tags in docs/API.md): `{"kind": "gm"}`, `{"kind": "sat_out"}` or
/// `{"kind": "member", "member": id}`.
#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Covered {
    Gm,
    Member { member: String },
    SatOut,
}

impl From<Covered> for Cover {
    fn from(c: Covered) -> Self {
        match c {
            Covered::Gm => Cover::Gm,
            Covered::Member { member } => Cover::Member { member },
            Covered::SatOut => Cover::SatOut,
        }
    }
}

impl From<&Cover> for Covered {
    fn from(c: &Cover) -> Self {
        match c {
            Cover::Gm => Covered::Gm,
            Cover::Member { member } => Covered::Member {
                member: member.clone(),
            },
            Cover::SatOut => Covered::SatOut,
        }
    }
}

/// What the GM does with the session.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum SessionRequest {
    /// Starts the next session, with who is here, if the GM says.
    Start {
        #[serde(default)]
        attendance: Vec<Came>,
    },
    /// Says again who came to a session, in place of what was said.
    Attendance {
        session: u64,
        attendance: Vec<Came>,
        /// The GMs who ran it, by id, said again; left out to leave it.
        #[serde(default)]
        ran: Option<Vec<String>>,
    },
    /// Records a session played away from Charming, as the next one, ended:
    /// its date (milliseconds since 1970), who came, and counting it for
    /// each of `played`. It runs nothing.
    Away {
        started: u64,
        #[serde(default)]
        attendance: Vec<Came>,
        #[serde(default)]
        ran: Option<Vec<String>>,
        #[serde(default)]
        played: Vec<Named>,
    },
    /// Ends the session being played, counting it for each of `played`.
    End {
        #[serde(default)]
        played: Vec<Named>,
    },
}

/// The session, and each character in a seat, with whether its player
/// acted in the session and the sessions counted for it, for the GM to say
/// who played; and what the game asks the GM as the next session starts,
/// each question with the command each answer runs (see Session questions
/// in docs/dsl/session-questions.md).
pub(super) async fn session(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let members = blocking(move || Ok(w.members(&id)?)).await?;
    let presence = Arc::clone(&worlds.presence);
    let named = world.clone();
    on_world(worlds, world, move |g| {
        let keys = seat_keys(g);
        // Each player, with the seat they hold and whether they have the
        // world open now, which the page ticks as here
        let people: Vec<serde_json::Value> = players(&members)
            .map(|m| {
                let seat = m.character.as_deref().and_then(|k| seat_by_key(g, k));
                serde_json::json!({
                    "member": m.id,
                    "name": name_of(m),
                    "seat": m.character,
                    "character": seat.map(|s| g.name(s)),
                    "aside": seat.is_some_and(|s| g.world().aside(s)),
                    "online": presence.seen(&named, &m.id).online,
                })
            })
            .collect();
        let free: Vec<serde_json::Value> = keys
            .iter()
            .filter(|(key, _)| !members.iter().any(|m| m.character.as_deref() == Some(key)))
            .map(|(key, id)| serde_json::json!({ "seat": key, "character": g.name(*id) }))
            .collect();
        Ok(Json(super::no_nulls(serde_json::json!({
            "session": g.session(),
            "players": g.session_players(),
            "questions": g.session_questions(),
            "members": people,
            "gms": gms(&members).map(|m| serde_json::json!({ "member": m.id, "name": name_of(m) })).collect::<Vec<_>>(),
            "free": free,
            "attendance": g.attendance().last().map(|a| said(g, &members, a)),
        }))))
    })
    .await
}

/// The members who may play: everyone but the GMs.
fn players(members: &[Member]) -> impl Iterator<Item = &Member> {
    members.iter().filter(|m| m.role != Role::Gm)
}

/// The members who are GMs.
fn gms(members: &[Member]) -> impl Iterator<Item = &Member> {
    members.iter().filter(|m| m.role == Role::Gm)
}

/// What a member is called on the page: their name, or their address, or
/// their id.
fn name_of(m: &Member) -> String {
    m.name
        .clone()
        .or_else(|| m.email.clone())
        .unwrap_or_else(|| m.id.clone())
}

/// A session's attendance as a client reads it: its number, when it
/// started, and each member said, by id and name, with the seat they held
/// by its key and its character's name.
fn said(
    g: &Game<SqliteStorage>,
    members: &[Member],
    a: &charming_rpg_engine::world::Attendance,
) -> serde_json::Value {
    let people: Vec<serde_json::Value> = a
        .people
        .iter()
        .map(|p| {
            let m = members.iter().find(|m| m.id == p.member);
            serde_json::json!({
                "member": p.member,
                "name": m.map_or_else(|| "Someone no longer here".to_string(), name_of),
                "here": p.here,
                "seat": p.seat.and_then(|s| g.world().entity(s)?.key.clone()),
                "character": p.seat.map(|s| g.name(s)),
                "covered": p.covered.as_ref().map(Covered::from),
            })
        })
        .collect();
    let ran: Vec<serde_json::Value> = a
        .ran
        .iter()
        .map(|id| {
            let m = members.iter().find(|m| m.id == *id);
            serde_json::json!({
                "member": id,
                "name": m.map_or_else(|| "Someone no longer here".to_string(), name_of),
            })
        })
        .collect();
    serde_json::json!({ "session": a.session, "started": a.started, "people": people, "ran": ran })
}

/// What a client said of who came, as the world keeps it: each a member of
/// the world, with the seat they hold now.
fn attending(
    g: &Game<SqliteStorage>,
    members: &[Member],
    came: Vec<Came>,
) -> Result<Vec<Attending>, ApiError> {
    came.into_iter()
        .map(|c| {
            let Some(m) = players(members).find(|m| m.id == c.member) else {
                return Err(ApiError::bad_request(format!(
                    "`{}` is no player of this world",
                    c.member
                )));
            };
            let seat: Option<EntityId> = m.character.as_deref().and_then(|k| seat_by_key(g, k));
            Ok(Attending {
                member: c.member,
                here: c.here,
                seat,
                covered: c
                    .covered
                    .filter(|_| c.here == Here::Away && seat.is_some())
                    .map(Cover::from),
            })
        })
        .collect()
}

/// One row of the record across sessions: a member, the sessions they
/// came to, and how many they have missed in a row, up to the last.
#[derive(Serialize)]
pub(super) struct Record {
    member: String,
    name: String,
    /// The characters they played, by name, in the order first played.
    characters: Vec<String>,
    /// The sessions said of them, each with whether they came.
    sessions: Vec<RecordSession>,
    came: usize,
    missed_in_a_row: usize,
    /// Whether this is a GM, whose row says the sessions they ran, asked for
    /// with `gms=true` (new in
    /// 1.287.0), which the GM alone is sent.
    gm: bool,
}

/// A session in a member's record.
#[derive(Serialize)]
pub(super) struct RecordSession {
    session: u64,
    started: u64,
    here: Here,
}

/// What the record is asked for.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct RecordQuery {
    /// Also a row for each GM, of the sessions they ran: the GM's alone.
    #[serde(default)]
    gms: bool,
}

/// Who came to each session, across them all: every player, for the GM;
/// for a player, their own alone (see Attendance in docs/engine/seats.md).
pub(super) async fn attendance(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<RecordQuery>,
) -> Answer<Vec<Record>> {
    let me = bearer(&headers).and_then(|t| worlds.session(t));
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let members = blocking(move || Ok(w.members(&id)?)).await?;
    on_world(worlds, world, move |g| {
        let mut rows: BTreeMap<String, Record> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for a in g.attendance().iter().filter(|a| !a.people.is_empty()) {
            for p in &a.people {
                let row = rows.entry(p.member.clone()).or_insert_with(|| {
                    order.push(p.member.clone());
                    let m = members.iter().find(|m| m.id == p.member);
                    Record {
                        member: p.member.clone(),
                        name: m.map_or_else(|| "Someone no longer here".to_string(), name_of),
                        characters: Vec::new(),
                        sessions: Vec::new(),
                        came: 0,
                        missed_in_a_row: 0,
                        gm: false,
                    }
                });
                if let Some(seat) = p.seat {
                    let name = g.name(seat);
                    if !row.characters.contains(&name) {
                        row.characters.push(name);
                    }
                }
                let came = p.here != Here::Away;
                row.came += usize::from(came);
                row.missed_in_a_row = if came { 0 } else { row.missed_in_a_row + 1 };
                row.sessions.push(RecordSession {
                    session: a.session,
                    started: a.started,
                    here: p.here,
                });
            }
        }
        // The GMs, for the GM alone, by the sessions they ran
        let with_gms = query.gms && role == Role::Gm;
        for a in g
            .attendance()
            .iter()
            .filter(|a| with_gms && !a.ran.is_empty())
        {
            for id in &a.ran {
                let row = rows.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    let m = members.iter().find(|m| m.id == *id);
                    Record {
                        member: id.clone(),
                        name: m.map_or_else(|| "Someone no longer here".to_string(), name_of),
                        characters: Vec::new(),
                        sessions: Vec::new(),
                        came: 0,
                        missed_in_a_row: 0,
                        gm: true,
                    }
                });
                row.came += 1;
                row.sessions.push(RecordSession {
                    session: a.session,
                    started: a.started,
                    here: Here::Present,
                });
            }
        }
        let mine = me.as_ref().map(|u| u.id.clone());
        Ok(Json(
            order
                .into_iter()
                .filter_map(|m| rows.remove(&m))
                .filter(|r| {
                    role == Role::Gm || (!r.gm && mine.as_deref() == Some(r.member.as_str()))
                })
                .collect(),
        ))
    })
    .await
}

/// The GM starts the next session, or ends the one being played. Every
/// other member of the world is told on the stream of their own, so they
/// are told on whatever page they have open, and the players' channel on
/// Discord reads it in the Event Log (see Sessions in docs/API.md).
pub(super) async fn change_session(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<SessionRequest>,
) -> Answer<Outcome> {
    let started = matches!(request, SessionRequest::Start { .. });
    let changed = matches!(
        request,
        SessionRequest::Attendance { .. } | SessionRequest::Away { .. }
    );
    let now = worlds.now();
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let members = blocking(move || Ok(w.members(&id)?)).await?;
    let asked_by = bearer(&headers)
        .and_then(|t| worlds.session(t))
        .map(|u| u.id);
    let (outcome, told) = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        let outcome = match request {
            SessionRequest::Start { attendance } => {
                let people = attending(g, &members, attendance)?;
                // The GM who starts it runs it, if the server knows them
                let ran = (gms(&members).filter(|m| asked_by.as_deref() == Some(m.id.as_str())))
                    .map(|m| m.id.clone())
                    .collect();
                g.start_session_run_by(people, ran)?
            }
            SessionRequest::Attendance {
                session,
                attendance,
                ran,
            } => {
                let people = attending(g, &members, attendance)?;
                if let Some(bad) = ran
                    .iter()
                    .flatten()
                    .find(|id| !gms(&members).any(|m| m.id == **id))
                {
                    return Err(ApiError::bad_request(format!(
                        "`{bad}` is no GM of this world"
                    )));
                }
                g.edit(
                    Edit::Attendance {
                        session,
                        people,
                        ran,
                    },
                    None,
                )?
            }
            SessionRequest::Away {
                started,
                attendance,
                ran,
                played,
            } => {
                // A day ahead allows for where the GM is
                if started > now.saturating_add(86_400_000) {
                    return Err(ApiError::bad_request(
                        "a session played away has happened already: its date is not in the future",
                    ));
                }
                let people = attending(g, &members, attendance)?;
                let ran = ran.unwrap_or_else(|| {
                    (gms(&members).filter(|m| asked_by.as_deref() == Some(m.id.as_str())))
                        .map(|m| m.id.clone())
                        .collect()
                });
                if let Some(bad) = ran.iter().find(|id| !gms(&members).any(|m| m.id == **id)) {
                    return Err(ApiError::bad_request(format!(
                        "`{bad}` is no GM of this world"
                    )));
                }
                let played = played
                    .into_iter()
                    .map(|named| found(g, named))
                    .collect::<Result<Vec<_>, _>>()?;
                let edit = Edit::AwaySession {
                    started,
                    people,
                    ran,
                    played,
                };
                g.edit(edit, Some("A session played away from Charming".into()))?
            }
            SessionRequest::End { played } => {
                let played = played
                    .into_iter()
                    .map(|named| found(g, named))
                    .collect::<Result<Vec<_>, _>>()?;
                g.end_session(&played)?
            }
        };
        let told = match outcome {
            Outcome::Accepted { .. } if !changed => g.session().map(|s| {
                let name = g.storage().name().ok().flatten();
                (name, g.scenario_name().to_string(), s.number)
            }),
            _ => None,
        };
        Ok((outcome, told))
    })
    .await?;
    if let Some((name, scenario, number)) = told {
        let sender = bearer(&headers).and_then(|t| worlds.session(t));
        let notice = UserNotice::session(&world, name, &scenario, number, started);
        blocking(move || {
            for member in worlds.members(&world)? {
                if sender.as_ref().is_none_or(|u| u.id != member.id) {
                    worlds.tell_user(&member.id, &notice);
                }
            }
            Ok(())
        })
        .await?;
    }
    Ok(Json(outcome))
}
