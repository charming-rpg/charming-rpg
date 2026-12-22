//! Notices pushed to clients when a world changes (see Updates in docs/API.md). A notice says that something changed and what kind
//! of thing, not what the views now hold: the client asks for its views
//! again, so the views stay the one source of truth.

use serde::Serialize;

use charming_rpg_engine::storage::Storage;
use charming_rpg_engine::timeline::{Entry, EntryKind, Lifecycle};
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{At, Game, Viewer};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub tick: u64,
    /// The last Timeline entry. A client which reconnects gives it, and is
    /// told what changed after it.
    pub last_entry: u64,
    /// What kinds of thing changed, in the order they first happened, e.g.
    /// `["action", "prompt"]`. Empty when nothing has changed, e.g. in the
    /// first notice after connecting.
    pub changes: Vec<&'static str>,
    /// What moved on a map, for those who may see it (see `for_viewer`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<MapMove>,
    /// What of `moved` each player sees, worked out as it moved, as a stream
    /// may send the notice once more can be seen. Anyone not here, such as a
    /// seat which plays something else by then, is sent none of it.
    #[serde(skip)]
    pub moves_seen: Vec<(Viewer, Vec<MapMove>)>,
    /// How far a stretch of time passing in parts has got, while it does
    /// (see Time passing in docs/engine/time.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passing: Option<charming_rpg_engine::Passing>,
    /// A point flashed for everyone on a map. It is not on the Timeline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ping: Option<Ping>,
    /// The maps edited, to keep from those who do not know of them.
    #[serde(skip)]
    pub edited: Vec<EntityId>,
    /// The map whose drawings changed, which is not on the Timeline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawn: Option<EntityId>,
    /// `tick` and `last_entry`, as anyone but the GM is told them, so nothing
    /// says that something only the GM may know of was recorded.
    #[serde(skip)]
    pub seen: (u64, u64),
    /// Whether all this is news to the GM alone: nobody else hears of it.
    #[serde(skip)]
    pub secret: bool,
    /// The `changes` as anyone but the GM is told them: those of entries
    /// they may know of, and not, say, `command` for a command run secretly.
    #[serde(skip)]
    pub seen_changes: Vec<&'static str>,
}

/// A notice about the user rather than a world, sent on the stream of their
/// own (see `GET /me/events` in docs/API.md): a session starting or ending
/// in a world they belong to. Like a world's, it says what happened, and
/// the client reads what it shows again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserNotice {
    /// What it is: `session_started`, `session_ended` or `offer_sent_back`.
    pub kind: &'static str,
    /// The world, by its id.
    pub world: String,
    /// What its GM calls it, if it has a name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The name of its scenario.
    pub scenario: String,
    /// The session's number, for a session's notice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<u64>,
    /// The character, by its id, whose offer was sent back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    /// What to tell the user, in words, e.g. "Session 12 of The Drowned
    /// Temple has started."
    pub message: String,
}

impl UserNotice {
    /// A session of `scenario` started or ended in `world`.
    pub fn session(
        world: &str,
        name: Option<String>,
        scenario: &str,
        session: u64,
        started: bool,
    ) -> UserNotice {
        let (kind, said) = if started {
            ("session_started", "started")
        } else {
            ("session_ended", "ended")
        };
        UserNotice {
            kind,
            world: world.to_string(),
            name,
            scenario: scenario.to_string(),
            session: Some(session),
            character: None,
            message: format!("Session {session} of {scenario} has {said}."),
        }
    }

    /// The GM of `world` sent back an offer of `character`, by `name`, with
    /// `reason`. Offers are not on the Timeline, so a player with no seat
    /// hears of it here (see Your own notices in docs/API.md).
    pub fn offer_sent_back(
        world: &str,
        world_name: Option<String>,
        scenario: &str,
        character: &str,
        name: &str,
        reason: &str,
    ) -> UserNotice {
        UserNotice {
            kind: "offer_sent_back",
            world: world.to_string(),
            name: world_name,
            scenario: scenario.to_string(),
            session: None,
            character: Some(character.to_string()),
            message: format!("{name} was sent back from {scenario}: {reason}"),
        }
    }
}

/// A point someone flashed (see Drawings and pings in docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ping {
    pub map: EntityId,
    pub at: At,
    /// Whether the GM also moved everyone's view there.
    pub view: bool,
    /// Whether it is for the GM's own windows alone, as Show on map is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gm: bool,
}

/// Something which moved on a map, or came to or left it. A client animates
/// along `steps`, so a walk of 12 steps is one of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapMove {
    pub entity: EntityId,
    pub map: EntityId,
    /// Where it stood on this map before, if it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<At>,
    /// Each point it went to. Empty if it has no position now: it left the
    /// map, or waits in the tray.
    pub steps: Vec<At>,
}

/// The kind of change a Timeline entry is, for a notice, if it is one a
/// client may want to show at once. Entries within a tick (rolls, rules,
/// attribute changes) are covered by the tick's action or time.
fn change(kind: &EntryKind) -> Option<&'static str> {
    Some(match kind {
        EntryKind::Turn { .. } => "turn",
        EntryKind::PlayStarted { .. } | EntryKind::PlayEnded { .. } => "play",
        EntryKind::Edited { secret: true, .. } => "trigger",
        EntryKind::Edited { .. } => "edit",
        EntryKind::LayersChanged { .. } => "layers",
        EntryKind::Undone { .. } => "undo",
        EntryKind::Reminded { .. } => "reminder",
        EntryKind::Action { .. } => "action",
        EntryKind::Command { .. } => "command",
        EntryKind::Asked { .. }
        | EntryKind::AskAnswered { .. }
        | EntryKind::AskWithdrawn { .. }
        | EntryKind::AskRequested { .. }
        | EntryKind::AskRequestAnswered { .. } => "ask",
        EntryKind::RejectedAction { .. } => "rejected",
        EntryKind::Halted { .. } => "halted",
        EntryKind::Error { .. } => "error",
        EntryKind::Prompted { .. } => "prompt",
        EntryKind::Answered { .. } => "answer",
        EntryKind::TimeRequested { .. } => "time_request",
        EntryKind::TimeAnswered { .. } => "time_answer",
        EntryKind::TimePassed { .. } => "time",
        EntryKind::ChapterStarted { .. } | EntryKind::ChapterEvent { .. } => "scenario",
        EntryKind::Lifecycle {
            what: Lifecycle::Restarted,
        } => "restart",
        EntryKind::Lifecycle {
            what: Lifecycle::ScenarioEnded,
        } => "ended",
        _ => return None,
    })
}

/// The map an entry says the GM edited, if it does.
fn edited_map(kind: &EntryKind) -> Option<EntityId> {
    match kind {
        EntryKind::MapChanged { map, .. }
        | EntryKind::WallAdded { map, .. }
        | EntryKind::WallRemoved { map, .. } => Some(*map),
        _ => None,
    }
}

/// The kind of change a move on a map is, `moved` if it stands somewhere and
/// `map` if not.
fn move_kind(step: &MapMove) -> &'static str {
    if step.steps.is_empty() {
        "map"
    } else {
        "moved"
    }
}

/// Adds an entry's moves on maps, if it has any. Steps which follow on from
/// each other are one move.
fn add_moves<S: Storage>(
    game: &Game<S>,
    entry: &Entry,
    moved: &mut Vec<MapMove>,
) -> Vec<&'static str> {
    let (
        EntryKind::Moved {
            from,
            to,
            from_at,
            to_at,
            ..
        },
        Some(entity),
    ) = (&entry.kind, entry.target)
    else {
        return Vec::new();
    };
    let on_map = |map: &Option<EntityId>| map.filter(|m| game.world().maps.contains_key(m));
    let (left, arrived) = (on_map(from), on_map(to));
    let mut kinds = Vec::new();
    if let Some(map) = left.filter(|m| Some(*m) != arrived) {
        let step = MapMove {
            entity,
            map,
            from: from_at.map(At),
            steps: Vec::new(),
        };
        kinds.push(move_kind(&step));
        moved.push(step);
    }
    let Some(map) = arrived else {
        return kinds;
    };
    let from = from_at.filter(|_| left == arrived).map(At);
    let carries_on = moved.last_mut().filter(|last| {
        last.entity == entity
            && last.map == map
            && !last.steps.is_empty()
            && last.steps.last() == from.as_ref()
    });
    match (carries_on, to_at) {
        (Some(last), Some(at)) => last.steps.push(At(*at)),
        _ => {
            let step = MapMove {
                entity,
                map,
                from,
                steps: to_at.iter().copied().map(At).collect(),
            };
            kinds.push(move_kind(&step));
            moved.push(step);
        }
    }
    kinds
}

/// A notice of what changed in a world after Timeline entry `after`, made as
/// it changes, so what each player saw move is as it was. `world` is its
/// name, said if the Timeline cannot be read.
pub fn notice_since<S: Storage>(game: &Game<S>, world: &str, after: u64) -> Notice {
    let mut notice = caught_up_since(game, world, after);
    if !notice.moved.is_empty() {
        notice.moves_seen = players(game)
            .into_iter()
            .map(|viewer| (viewer, moves_seen_by(game, &notice.moved, viewer)))
            .collect();
    }
    notice
}

/// Everyone but the GM who may be listening: each seat as it plays now, and
/// a player with no seat.
fn players<S: Storage>(game: &Game<S>) -> Vec<Viewer> {
    let mut viewers = vec![Viewer::player(None)];
    for seat in game.all_seats() {
        let viewer = match game.playing(seat) {
            Some(entity) => Viewer::player(Some(entity)),
            None => Viewer::watching(Some(seat)),
        };
        if !viewers.contains(&viewer) {
            viewers.push(viewer);
        }
    }
    viewers
}

/// A notice of what changed after Timeline entry `after`, made later, e.g.
/// for a stream which reconnects. A player is told nothing of what moved,
/// as what they could see as it moved is not known now. If the Timeline
/// cannot be read, the failure is logged with the world, and the notice
/// tells of what the world holds and says it is `behind`, so a client reads
/// everything again rather than trust it as whole.
pub fn caught_up_since<S: Storage>(game: &Game<S>, world: &str, after: u64) -> Notice {
    let mut changes = Vec::new();
    let mut seen = Vec::new();
    let mut moved = Vec::new();
    let mut edited = Vec::new();
    // Whether anyone but the GM may know of any of the entries.
    let mut told = false;
    // Read once, from the file for those the world does not hold; if that
    // fails, what it holds is told, and the notice says it is partial
    let mut unread = false;
    let entries = game.timeline_after(after).unwrap_or_else(|e| {
        tracing::error!(
            world,
            "the Timeline could not be read to catch a stream up: {e}"
        );
        unread = true;
        let held = game.held_timeline();
        std::borrow::Cow::Borrowed(&held[held.partition_point(|e| e.id <= after)..])
    });
    for entry in entries.iter() {
        let mut kinds = Vec::new();
        if let Some(map) = edited_map(&entry.kind) {
            edited.push(map);
            kinds.push("map");
        }
        kinds.extend(change(&entry.kind));
        kinds.extend(add_moves(game, entry, &mut moved));
        let secret = game.secret_entry(entry.id);
        told |= !secret;
        for c in kinds {
            if !secret && !seen.contains(&c) {
                seen.push(c);
            }
            if !changes.contains(&c) {
                changes.push(c);
            }
        }
    }
    // What a command run secretly changed is still news, though its kind is
    // not: the GM changed something.
    if told && seen.is_empty() {
        seen.push("edit");
    }
    let summary = game.summary();
    let notice = Notice {
        tick: summary.tick,
        last_entry: summary.last_entry,
        moved,
        moves_seen: Vec::new(),
        ping: None,
        passing: game.passing(),
        edited,
        drawn: None,
        seen: seen_by_players(game),
        secret: !entries.is_empty() && entries.iter().all(|e| game.secret_entry(e.id)),
        seen_changes: seen,
        changes,
    };
    if unread { notice.behind() } else { notice }
}

fn seen_by_players<S: Storage>(game: &Game<S>) -> (u64, u64) {
    let summary = game.summary_as(Viewer::player(None));
    (summary.tick, summary.last_entry)
}

/// A notice of a ping, which changes nothing else. Nothing reaches a player
/// of one for the GM alone.
pub fn ping_notice<S: Storage>(game: &Game<S>, ping: Ping) -> Notice {
    let summary = game.summary();
    Notice {
        tick: summary.tick,
        last_entry: summary.last_entry,
        changes: Vec::new(),
        moved: Vec::new(),
        moves_seen: Vec::new(),
        secret: ping.gm,
        ping: Some(ping),
        passing: game.passing(),
        edited: Vec::new(),
        drawn: None,
        seen: seen_by_players(game),
        seen_changes: Vec::new(),
    }
}

/// A notice to GMs that the list of reminders changed, by one of them
/// clearing a note, which is not on the Timeline.
pub fn reminders_notice<S: Storage>(game: &Game<S>) -> Notice {
    off_timeline_notice(game, "reminder", None, true)
}

/// A notice that a world's links to Discord changed, or a problem posting
/// to one started or ended (see Discord in docs/server/api-server.md). One for the GM alone,
/// e.g. of the GMs' channel, tells nobody else.
pub fn discord_notice<S: Storage>(game: &Game<S>, secret: bool) -> Notice {
    off_timeline_notice(game, "discord", None, secret)
}

/// A notice of the table's safety tools (see Safety tools in docs/server/api-server.md):
/// the lines and veils changed, for everyone; or, for the GM alone, the
/// X-card or the pause was tapped, which says nothing of who tapped it.
pub fn safety_notice<S: Storage>(game: &Game<S>, secret: bool) -> Notice {
    off_timeline_notice(game, "safety", None, secret)
}

/// A notice to GMs that someone came or went: who is online, which is not on
/// the Timeline and tells no one else (see Who is online in docs/server/roles.md).
pub fn presence_notice<S: Storage>(game: &Game<S>) -> Notice {
    off_timeline_notice(game, "presence", None, true)
}

/// A notice that a seat was claimed or freed, which is not on the Timeline: a
/// seat's other windows, the GM's table and People read who holds what again.
pub fn seat_notice<S: Storage>(game: &Game<S>) -> Notice {
    off_timeline_notice(game, "seat", None, false)
}

/// A notice that the world's pictures and sounds changed: for the GM
/// alone, or for everyone, as a picture shown to some seats tells nobody
/// else on the Timeline, and they read what is theirs again (see Assets in a world in docs/server/api-server.md).
pub fn assets_notice<S: Storage>(game: &Game<S>, secret: bool) -> Notice {
    off_timeline_notice(game, "assets", None, secret)
}

/// A notice that what the world's channels play changed, for everyone; or,
/// for the GM alone, who has sound on.
pub fn sound_notice<S: Storage>(game: &Game<S>, secret: bool) -> Notice {
    off_timeline_notice(game, "sound", None, secret)
}

/// A notice that a map's drawings changed. One for the GM alone tells nobody
/// else.
pub fn drawing_notice<S: Storage>(game: &Game<S>, map: EntityId, secret: bool) -> Notice {
    off_timeline_notice(game, "drawing", Some(map), secret)
}

/// A notice of one change which is not on the Timeline.
fn off_timeline_notice<S: Storage>(
    game: &Game<S>,
    change: &'static str,
    drawn: Option<EntityId>,
    secret: bool,
) -> Notice {
    let summary = game.summary();
    Notice {
        tick: summary.tick,
        last_entry: summary.last_entry,
        changes: vec![change],
        moved: Vec::new(),
        moves_seen: Vec::new(),
        ping: None,
        passing: game.passing(),
        edited: Vec::new(),
        drawn,
        seen: seen_by_players(game),
        secret,
        seen_changes: vec![change],
    }
}

/// What of `moved` `viewer` can see of now, as they are told it.
fn moves_seen_by<S: Storage>(game: &Game<S>, moved: &[MapMove], viewer: Viewer) -> Vec<MapMove> {
    let mut seen: Vec<MapMove> = moved
        .iter()
        .filter(|m| game.can_see(m.entity, viewer) && game.knows_map(m.map, viewer))
        .cloned()
        .collect();
    for step in &mut seen {
        let Some(cells) = game.cells_seen_now(step.map, viewer) else {
            continue;
        };
        // Only what can be seen of it: not where it came from, or went by.
        step.from = step.from.filter(|at| cells.contains(&at.0));
        step.steps.retain(|at| cells.contains(&at.0));
    }
    seen.retain(|m| !m.steps.is_empty() || m.from.is_some());
    seen
}

/// The kinds of notice of what is not on the Timeline, each made alone by
/// its own function above.
const OFF_TIMELINE: [&str; 7] = [
    "reminder", "discord", "seat", "assets", "sound", "safety", "presence",
];

impl Notice {
    /// The notice of what was missed, by a stream which reconnected or fell
    /// behind, saying so: what is not on the Timeline, such as a drawing or
    /// a reminder cleared, is not in it, so a client reads everything it
    /// shows again (see Updates in docs/API.md).
    /// It goes to everyone, even where what was missed was the GM's alone,
    /// as what is not on the Timeline may be anyone's.
    pub fn behind(mut self) -> Notice {
        self.secret = false;
        for changes in [&mut self.changes, &mut self.seen_changes] {
            if !changes.contains(&"behind") {
                changes.push("behind");
            }
        }
        self
    }

    /// The notice as one of what was missed, for a subscriber whose view of
    /// it could not be worked out in time: nothing of what is private in it
    /// is sent, and the client reads everything it shows again.
    pub fn unreadable(mut self) -> Notice {
        self.moved.clear();
        self.moves_seen.clear();
        self.edited.clear();
        self.ping = None;
        self.drawn = None;
        for changes in [&mut self.changes, &mut self.seen_changes] {
            changes.retain(|c| !matches!(*c, "moved" | "map"));
        }
        self.behind()
    }

    /// Whether it tells of what is not on the Timeline, which its last entry
    /// cannot say is news or not: a ping, a drawing, or one of `OFF_TIMELINE`
    /// alone.
    pub fn off_timeline(&self) -> bool {
        self.ping.is_some()
            || self.drawn.is_some()
            || matches!(self.changes.as_slice(), [one] if OFF_TIMELINE.contains(one))
    }

    /// The notice for anyone but the GM. This needs nothing from the world.
    pub fn for_players(mut self) -> Notice {
        (self.tick, self.last_entry) = self.seen;
        self.changes = std::mem::take(&mut self.seen_changes);
        self.changes
            .retain(|c| !matches!(*c, "reminder" | "trigger"));
        self
    }

    /// The notice as `viewer` may read it. A stream of notices must not say
    /// that something they cannot see has moved, nor where.
    pub fn for_viewer<S: Storage>(mut self, game: &Game<S>, viewer: Viewer) -> Notice {
        let moved = std::mem::take(&mut self.moved);
        self.moved = if viewer.gm {
            moves_seen_by(game, &moved, viewer)
        } else {
            let seen = self.moves_seen.iter().find(|(v, _)| *v == viewer);
            seen.map(|(_, moves)| moves.clone()).unwrap_or_default()
        };
        // A change under fog can be anywhere, so it says nothing of the map.
        // `edit` still tells them to read it again.
        self.edited
            .retain(|m| game.knows_map(*m, viewer) && game.knowledge(*m, viewer).is_none());
        let mut kept: Vec<&'static str> = self.moved.iter().map(move_kind).collect();
        if !self.edited.is_empty() {
            kept.push("map");
        }
        self.changes
            .retain(|c| !matches!(*c, "moved" | "map") || kept.contains(c));
        self.ping = self.ping.filter(|p| game.knows_map(p.map, viewer));
        self.drawn = self.drawn.filter(|m| game.knows_map(*m, viewer));
        self
    }
}
