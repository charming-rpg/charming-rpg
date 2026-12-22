//! The GM's edits of a world, as a request makes them: entities, maps, walls, marks and triggers (see Editing the world in docs/API.md).

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{Gm, WorldRole};
use super::maps::{MAX_EDIT_TEXT, MAX_LABEL, plain, plain_lines, plain_lines_of};
use super::play::{Mode, Named, found};
use axum::extract::State;
use serde::Deserialize;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::WallLine;
use charming_rpg_dsl::geometry::api::Sent as SentPoint;
use charming_rpg_dsl::model::GmMode;
use charming_rpg_engine::world::{
    Edit, EntityId, FogChange, LayerChange, LayerSettings, MapSettings, NewBarrier, NewMark,
    NewSite, NewTrigger, NewWall, SiteChange, TriggerChange, TriggerDoes, TriggerWho, Value,
};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::SqliteStorage;

use super::{Answer, ApiError, Sent, on_world};
use crate::notices::assets_notice;
use crate::worlds::Worlds;

/// A trigger made on the page (see Triggers in docs/engine/maps.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TriggerAdd {
    on: String,
    cells: Option<Vec<SentPoint>>,
    region: Option<String>,
    around: Option<Named>,
    range: Option<Decimal>,
    action: Option<String>,
    target: Option<Named>,
    who: Option<WhoRequest>,
    remind: Option<String>,
    #[serde(default)]
    stop: bool,
    repeat: Option<String>,
    label: Option<String>,
    does: Option<DoesRequest>,
}

/// Who sets a trigger off: `{"kind": "seats"}`, `{"kind": "entity",
/// "entity": 12}`, or `{"kind": "entity_type", "entity_type": "creature"}`,
/// anyone of that type.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum WhoRequest {
    Seats,
    Entity { entity: Named },
    EntityType { entity_type: String },
}

/// What a trigger does: `{"kind": "event", "event": "trap_sprung", "args":
/// {...}}`, `{"kind": "move", "to": 12}`, `{"kind": "encounter",
/// "encounter": "far_hall"}`, `{"kind": "end_scenario", "ending": "escaped"}`, or `{"kind": "nothing"}`, beside its note
/// and stop.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum DoesRequest {
    Nothing,
    Event {
        event: String,
        #[serde(default)]
        args: BTreeMap<String, Value>,
    },
    Move {
        to: Named,
    },
    Encounter {
        encounter: String,
    },
    EndScenario {
        ending: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TriggerSet {
    enabled: Option<bool>,
    remind: Option<String>,
    stop: Option<bool>,
    label: Option<String>,
    who: Option<WhoRequest>,
    on: Option<String>,
    repeat: Option<String>,
    /// `{"kind": "nothing"}` leaves it a note, or a stop, alone.
    does: Option<DoesRequest>,
}

fn trigger_who(g: &Game<SqliteStorage>, who: Option<WhoRequest>) -> Result<TriggerWho, ApiError> {
    Ok(match who {
        None | Some(WhoRequest::Seats) => TriggerWho::Seats,
        Some(WhoRequest::Entity { entity }) => TriggerWho::One(found(g, entity)?),
        Some(WhoRequest::EntityType { entity_type }) => TriggerWho::Type(entity_type),
    })
}

/// What a trigger is to do, or `None` for nothing.
fn trigger_does(
    g: &Game<SqliteStorage>,
    does: DoesRequest,
) -> Result<Option<TriggerDoes>, ApiError> {
    Ok(Some(match does {
        DoesRequest::Nothing => return Ok(None),
        DoesRequest::Event { event, args } => TriggerDoes::Event { event, args },
        DoesRequest::Move { to } => TriggerDoes::Move(found(g, to)?),
        DoesRequest::Encounter { encounter } => TriggerDoes::Encounter(encounter),
        DoesRequest::EndScenario { ending } => TriggerDoes::EndScenario(ending),
    }))
}

fn new_trigger(g: &Game<SqliteStorage>, new: TriggerAdd) -> Result<NewTrigger, ApiError> {
    let who = trigger_who(g, new.who)?;
    Ok(NewTrigger {
        on: new.on,
        cells: new.cells.map(|c| c.iter().map(|a| a.0).collect()),
        region: new.region,
        around: new.around.map(|e| found(g, e)).transpose()?,
        range: new.range,
        action: new.action,
        target: new.target.map(|e| found(g, e)).transpose()?,
        who,
        remind: plain_lines_of(new.remind, "a trigger's note", MAX_EDIT_TEXT)?,
        stop: new.stop,
        repeat: new.repeat,
        label: plain_lines_of(new.label, "a trigger's label", MAX_EDIT_TEXT)?,
        does: match new.does {
            Some(does) => trigger_does(g, does)?,
            None => None,
        },
    })
}

/// A change to the world, as a request (see GM edits in docs/engine/gm.md).
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum EditRequest {
    Set {
        entity: Named,
        attribute: String,
        value: Value,
        reason: Option<String>,
    },
    /// A clock's segments filled (see Clocks in MVP36.md).
    Clock {
        clock: String,
        value: charming_rpg_dsl::decimal::Decimal,
        reason: Option<String>,
    },
    Move {
        entity: Named,
        to: Named,
        holder: Option<String>,
        /// Moves it though a status holds it in place, as a curse holds an
        /// item (see Held in place in docs/dsl/statuses.md).
        #[serde(default)]
        anyway: bool,
        reason: Option<String>,
    },
    StartStatus {
        entity: Named,
        status: String,
        lasts: Option<u64>,
        /// Starts it though its target would refuse it (see Immunity in
        /// DSL.md).
        #[serde(default)]
        anyway: bool,
        /// Ends with a turn of its target: `turn_start`, `turn_end` or
        /// `next_turn_end` (see How one ends in docs/dsl/statuses.md).
        until: Option<charming_rpg_engine::world::Until>,
        /// Who it came from (see The GM starting a status in
        /// docs/engine/statuses.md).
        source: Option<Named>,
        reason: Option<String>,
    },
    EndStatus {
        entity: Named,
        status: String,
        reason: Option<String>,
    },
    /// Its source stops keeping up the use of this instance.
    EndSustain {
        instance: Named,
        reason: Option<String>,
    },
    Play {
        seat: Named,
        /// What it plays. None is nothing.
        entity: Option<Named>,
        lasts: Option<u64>,
        reason: Option<String>,
    },
    EndPlay {
        seat: Named,
        reason: Option<String>,
    },
    Create {
        key: Option<String>,
        name: String,
        /// What is seen there, in words.
        description: Option<String>,
        entity_type: Option<String>,
        definition: Option<String>,
        location: Option<Named>,
        /// The slot or container of `location` it is made in.
        holder: Option<String>,
        #[serde(default)]
        values: BTreeMap<String, Value>,
        reason: Option<String>,
    },
    Remove {
        entity: Named,
        reason: Option<String>,
    },
    /// A name of the GM's, in place of its own and any number.
    Rename {
        entity: Named,
        name: String,
        reason: Option<String>,
    },
    /// Shows one of the world's pictures to these seats, or to everyone
    /// (see Assets in a world in docs/server/api-server.md).
    Show {
        asset: u64,
        to: Option<Vec<Named>>,
        reason: Option<String>,
    },
    /// Takes one back from these seats, or from everyone.
    Hide {
        asset: u64,
        from: Option<Vec<Named>>,
        reason: Option<String>,
    },
    /// Tells a hidden grant of an item to its bearer's player (see Hidden
    /// until it is given in docs/dsl/abilities.md).
    Reveal {
        entity: Named,
        grant: String,
        reason: Option<String>,
    },
    /// Makes one of the world's pictures an entity's portrait; `0` takes it
    /// off (see Assets in a world in docs/server/api-server.md).
    Portrait {
        entity: Named,
        asset: u64,
        reason: Option<String>,
    },
    Place {
        entity: Named,
        /// The map, for something not on the one it is to stand on.
        map: Option<Named>,
        at: SentPoint,
        facing: Option<Decimal>,
        reason: Option<String>,
    },
    Unplace {
        entity: Named,
        reason: Option<String>,
    },
    /// Stands a barrier along a line: `entity`, or one made as `new` says,
    /// on `map` (see Doors are entities in docs/engine/maps.md).
    Barrier {
        entity: Option<Named>,
        new: Option<NewBarrier>,
        map: Option<Named>,
        #[serde(default)]
        points: Vec<SentPoint>,
        #[serde(default)]
        edges: Vec<charming_rpg_dsl::geometry::api::SentEdge>,
        #[serde(default)]
        clear_walls: bool,
        reason: Option<String>,
    },
    Wall {
        map: Named,
        add: Option<WallRequest>,
        remove: Option<u64>,
        reason: Option<String>,
    },
    Paint {
        map: Named,
        terrain: String,
        label: Option<String>,
        color: Option<String>,
        cells: Vec<SentPoint>,
        #[serde(default = "yes")]
        on: bool,
        reason: Option<String>,
    },
    Ground {
        map: Named,
        ground: String,
        cells: Vec<SentPoint>,
        #[serde(default = "yes")]
        on: bool,
        reason: Option<String>,
    },
    Region {
        map: Named,
        name: String,
        label: Option<String>,
        visible: Option<bool>,
        cells: Option<Vec<SentPoint>>,
        #[serde(default)]
        remove: bool,
        reason: Option<String>,
    },
    Fog {
        map: Named,
        cells: Option<Vec<SentPoint>>,
        revealed: Option<bool>,
        /// All of the map, with `revealed`.
        #[serde(default)]
        all: bool,
        /// Starts memory again: for `group`, or for everyone.
        #[serde(default)]
        reset: bool,
        group: Option<String>,
        reason: Option<String>,
    },
    Layer {
        map: Named,
        name: String,
        add: Option<LayerSettings>,
        set: Option<LayerSettings>,
        #[serde(default)]
        remove: bool,
        reason: Option<String>,
    },
    Mark {
        map: Named,
        layer: String,
        add: Option<MarkRequest>,
        remove: Option<u64>,
        reason: Option<String>,
    },
    Map {
        map: Named,
        set: MapSettings,
        reason: Option<String>,
    },
    Bring {
        map: Named,
        #[serde(default)]
        leave_out: Vec<Named>,
        reason: Option<String>,
    },
    Trigger {
        map: Named,
        add: Option<TriggerAdd>,
        id: Option<u64>,
        set: Option<TriggerSet>,
        #[serde(default)]
        rearm: bool,
        #[serde(default)]
        remove: bool,
        reason: Option<String>,
    },
    /// A site on a map: `add` or `set` says all of it, or one of `at`,
    /// `found`, `visible` and `remove` changes one thing (see Sites in
    /// DSL.md).
    Site {
        map: Named,
        site: String,
        add: Option<SiteRequest>,
        set: Option<SiteRequest>,
        at: Option<SentPoint>,
        found: Option<bool>,
        visible: Option<bool>,
        #[serde(default)]
        remove: bool,
        reason: Option<String>,
    },
    /// `null` for `on` goes back to what the scenario or game system says.
    FreeMove {
        on: Option<bool>,
        reason: Option<String>,
    },
    /// The GM accepts each throw a player enters, or stops (see Own dice in
    /// docs/engine/randomness.md).
    AcceptDice {
        on: bool,
        reason: Option<String>,
    },
    /// Time runs while exploring, or waits for the GM (see The GM's hands
    /// free in docs/engine/gm.md).
    TimeRuns {
        on: bool,
        reason: Option<String>,
    },
    /// The GM switches their mode: `"auto"` or `"manual"` (see The GM's hands free in docs/engine/gm.md).
    Gm {
        mode: Mode,
        reason: Option<String>,
    },
    /// The rules play a character, or stop playing it (see The GM's hands free in docs/engine/gm.md).
    RulesPlay {
        entity: Named,
        on: bool,
        reason: Option<String>,
    },
    /// A seat of the world added, set aside or brought back: `"add"`,
    /// `"aside"` or `"back"` (see Seats in docs/engine/seats.md). `"add"` with `name`
    /// and no `entity` makes a new character of the seats' type.
    Seat {
        entity: Option<Named>,
        name: Option<String>,
        change: charming_rpg_engine::world::SeatChange,
        reason: Option<String>,
    },
    Batch {
        edits: Vec<EditRequest>,
        reason: Option<String>,
    },
}

/// A note for a layer.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MarkRequest {
    at: SentPoint,
    text: String,
    icon: Option<String>,
}

/// What `to` says of the Off Map, which is no entity (see Maps in docs/engine/maps.md).
const OFF_MAP: &str = "off_map";

/// An edit as the engine takes it, and the reason given for it: here those of
/// entities, their statuses, creation and the GM's own settings.
fn the_edit(
    g: &Game<SqliteStorage>,
    request: EditRequest,
) -> Result<(Edit, Option<String>), ApiError> {
    Ok(match request {
        EditRequest::Clock {
            clock,
            value,
            reason,
        } => (Edit::Clock { clock, value }, reason),
        EditRequest::Set {
            entity,
            attribute,
            value,
            reason,
        } => (
            Edit::Set {
                entity: found(g, entity)?,
                attribute,
                value,
            },
            reason,
        ),
        EditRequest::StartStatus {
            entity,
            status,
            lasts,
            anyway,
            until,
            source,
            reason,
        } => (
            Edit::StartStatus {
                entity: found(g, entity)?,
                status,
                lasts,
                anyway,
                until,
                source: source.map(|s| found(g, s)).transpose()?,
            },
            reason,
        ),
        EditRequest::EndSustain { instance, reason } => (
            Edit::EndSustain {
                instance: found(g, instance)?,
            },
            reason,
        ),
        EditRequest::Play {
            seat,
            entity,
            lasts,
            reason,
        } => (
            Edit::Play {
                seat: found(g, seat)?,
                entity: entity.map(|e| found(g, e)).transpose()?,
                lasts,
            },
            reason,
        ),
        EditRequest::EndPlay { seat, reason } => (
            Edit::EndPlay {
                seat: found(g, seat)?,
            },
            reason,
        ),
        EditRequest::EndStatus {
            entity,
            status,
            reason,
        } => (
            Edit::EndStatus {
                entity: found(g, entity)?,
                status,
            },
            reason,
        ),
        EditRequest::Move {
            entity,
            to: Named::Key(to),
            holder: None,
            anyway: false,
            reason,
        } if to == OFF_MAP => (
            Edit::OffMap {
                entity: found(g, entity)?,
            },
            reason,
        ),
        EditRequest::Move {
            entity,
            to,
            holder,
            anyway,
            reason,
        } => {
            let (entity, to) = (found(g, entity)?, found(g, to)?);
            let edit = if anyway {
                Edit::MoveAnyway { entity, to, holder }
            } else {
                Edit::Move { entity, to, holder }
            };
            (edit, reason)
        }
        EditRequest::Create {
            key,
            name,
            description,
            entity_type,
            definition,
            location,
            holder,
            values,
            reason,
        } => (
            Edit::Create {
                key,
                name,
                description,
                entity_type,
                definition,
                location: location.map(|l| found(g, l)).transpose()?,
                holder,
                values,
            },
            reason,
        ),
        EditRequest::Remove { entity, reason } => (
            Edit::Remove {
                entity: found(g, entity)?,
            },
            reason,
        ),
        EditRequest::Rename {
            entity,
            name,
            reason,
        } => (
            Edit::Rename {
                entity: found(g, entity)?,
                name,
            },
            reason,
        ),
        EditRequest::FreeMove { on, reason } => (Edit::FreeMove { on }, reason),
        EditRequest::AcceptDice { on, reason } => (Edit::AcceptDice { on }, reason),
        EditRequest::TimeRuns { on, reason } => (Edit::TimeRuns { on }, reason),
        EditRequest::Gm { mode, reason } => {
            let mode = match mode {
                Mode::Auto => GmMode::Auto,
                Mode::Manual => GmMode::Manual,
            };
            (Edit::Gm { mode }, reason)
        }
        EditRequest::RulesPlay { entity, on, reason } => (
            Edit::RulesPlay {
                entity: found(g, entity)?,
                on,
            },
            reason,
        ),
        EditRequest::Seat {
            entity,
            name,
            change,
            reason,
        } => match (entity, name) {
            (Some(entity), None) => (
                Edit::Seat {
                    entity: found(g, entity)?,
                    change,
                },
                reason,
            ),
            (None, Some(name)) if change == charming_rpg_engine::world::SeatChange::Add => {
                let name = plain(&name, "a seat's name", MAX_LABEL)?;
                if name.trim().is_empty() {
                    return Err(ApiError::bad_request("a new seat needs a name"));
                }
                (
                    Edit::NewSeat {
                        name: name.trim().to_string(),
                        key: None,
                    },
                    reason,
                )
            }
            _ => {
                return Err(ApiError::bad_request(
                    "a seat edit names its `entity`, or, to add a new one, gives its `name` alone",
                ));
            }
        },
        EditRequest::Batch { edits, reason } => {
            let mut all = Vec::new();
            for edit in edits {
                let (edit, own) = the_edit(g, edit)?;
                if own.is_some() || matches!(edit, Edit::Batch { .. }) {
                    return Err(ApiError::bad_request(
                        "a batch gives one `reason`, of its own, and holds no batches",
                    ));
                }
                all.push(edit);
            }
            (Edit::Batch { edits: all }, reason)
        }
        other => the_picture_edit(g, other)?,
    })
}

/// The edits of pictures, and of where things stand on a map.
fn the_picture_edit(
    g: &Game<SqliteStorage>,
    request: EditRequest,
) -> Result<(Edit, Option<String>), ApiError> {
    Ok(match request {
        EditRequest::Show { asset, to, reason } => (
            Edit::Show {
                asset,
                label: picture_label(g, asset)?,
                to: to
                    .map(|seats| seats.into_iter().map(|s| found(g, s)).collect())
                    .transpose()?,
            },
            reason,
        ),
        EditRequest::Hide {
            asset,
            from,
            reason,
        } => (
            Edit::Hide {
                asset,
                from: from
                    .map(|seats| seats.into_iter().map(|s| found(g, s)).collect())
                    .transpose()?,
            },
            reason,
        ),
        EditRequest::Reveal {
            entity,
            grant,
            reason,
        } => (
            Edit::Reveal {
                entity: found(g, entity)?,
                grant,
            },
            reason,
        ),
        EditRequest::Portrait {
            entity,
            asset,
            reason,
        } => {
            let (asset, label) = match asset {
                0 => (None, String::new()),
                n => (Some(n), picture_label(g, n)?),
            };
            (
                Edit::Portrait {
                    entity: found(g, entity)?,
                    asset,
                    label,
                },
                reason,
            )
        }
        EditRequest::Place {
            entity,
            map,
            at,
            facing,
            reason,
        } => (
            Edit::Place {
                entity: found(g, entity)?,
                map: map.map(|m| found(g, m)).transpose()?,
                at: at.0,
                facing,
            },
            reason,
        ),
        EditRequest::Barrier {
            entity,
            new,
            map,
            points,
            edges,
            clear_walls,
            reason,
        } => (
            Edit::Barrier {
                entity: entity.map(|e| found(g, e)).transpose()?,
                new,
                map: map.map(|m| found(g, m)).transpose()?,
                line: wall_line(&points, &edges),
                clear_walls,
            },
            reason,
        ),
        EditRequest::Unplace { entity, reason } => (
            Edit::Unplace {
                entity: found(g, entity)?,
            },
            reason,
        ),
        other => the_map_edit(g, other)?,
    })
}

/// A wall's line: through `points`, or on a hex map along `edges`.
fn wall_line(
    points: &[SentPoint],
    edges: &[charming_rpg_dsl::geometry::api::SentEdge],
) -> WallLine {
    if edges.is_empty() {
        WallLine::Points(points.iter().map(|a| a.0).collect())
    } else {
        WallLine::Edges(edges.iter().map(|e| e.0).collect())
    }
}

/// What a `layer` edit does: it gives one of `add`, `set` and `remove`.
fn layer_change(
    add: Option<LayerSettings>,
    set: Option<LayerSettings>,
    remove: bool,
) -> Result<LayerChange, ApiError> {
    match (add, set, remove) {
        (Some(new), None, false) => Ok(LayerChange::Add(new)),
        (None, Some(set), false) => Ok(LayerChange::Set(set)),
        (None, None, true) => Ok(LayerChange::Remove),
        _ => Err(ApiError::bad_request(
            "give one of `add`, `set` and `remove`",
        )),
    }
}

/// What a `fog` edit does: it gives `cells` and `revealed`, or `all` and
/// `revealed`, or `reset`.
fn fog_change(
    cells: Option<Vec<SentPoint>>,
    revealed: Option<bool>,
    all: bool,
    reset: bool,
    group: Option<String>,
) -> Result<FogChange, ApiError> {
    match (reset, all, cells, revealed) {
        (true, false, None, None) => Ok(FogChange::Reset { group }),
        (false, true, None, Some(revealed)) if group.is_none() => Ok(FogChange::All { revealed }),
        (false, false, Some(cells), Some(revealed)) if group.is_none() => Ok(FogChange::Cells {
            cells: cells.iter().map(|a| a.0).collect(),
            revealed,
        }),
        _ => Err(ApiError::bad_request(
            "give `cells` and `revealed`, or `all` and `revealed`, or `reset`",
        )),
    }
}

/// What a `trigger` edit does: it gives `add`, or `id` and one of `set`,
/// `rearm` and `remove`.
fn trigger_change(
    g: &Game<SqliteStorage>,
    add: Option<TriggerAdd>,
    id: Option<u64>,
    set: Option<TriggerSet>,
    rearm: bool,
    remove: bool,
) -> Result<TriggerChange, ApiError> {
    match (add, id, set, rearm, remove) {
        (Some(new), None, None, false, false) => {
            Ok(TriggerChange::Add(Box::new(new_trigger(g, new)?)))
        }
        (None, Some(id), Some(set), false, false) => Ok(TriggerChange::Set {
            id,
            enabled: set.enabled,
            remind: plain_lines_of(set.remind, "a trigger's note", MAX_EDIT_TEXT)?,
            stop: set.stop,
            label: plain_lines_of(set.label, "a trigger's label", MAX_EDIT_TEXT)?,
            who: set.who.map(|w| trigger_who(g, Some(w))).transpose()?,
            on: set.on,
            repeat: set.repeat,
            does: set.does.map(|d| trigger_does(g, d)).transpose()?,
        }),
        (None, Some(id), None, true, false) => Ok(TriggerChange::Rearm { id }),
        (None, Some(id), None, false, true) => Ok(TriggerChange::Remove { id }),
        _ => Err(ApiError::bad_request(
            "give `add`, or `id` and one of `set`, `rearm` and `remove`",
        )),
    }
}

/// A site as the GM puts it on a map: where, and the map it leads to.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SiteRequest {
    at: SentPoint,
    to: Named,
    icon: Option<String>,
    label: Option<String>,
    note: Option<String>,
    #[serde(default)]
    found: bool,
    visible: Option<bool>,
}

/// What a site request asks for, of the one thing it may.
fn site_change(
    g: &Game<SqliteStorage>,
    add: Option<SiteRequest>,
    set: Option<SiteRequest>,
    at: Option<SentPoint>,
    found_now: Option<bool>,
    visible: Option<bool>,
    remove: bool,
) -> Result<SiteChange, ApiError> {
    let new = |s: SiteRequest| -> Result<NewSite, ApiError> {
        Ok(NewSite {
            at: s.at.0,
            to: found(g, s.to)?,
            icon: s.icon,
            label: plain_lines_of(s.label, "a site's label", MAX_EDIT_TEXT)?,
            note: plain_lines_of(s.note, "a site's note", MAX_EDIT_TEXT)?,
            found: s.found,
            visible: s.visible.unwrap_or(true),
        })
    };
    Ok(match (add, set, at, found_now, visible, remove) {
        (Some(s), None, None, None, None, false) => SiteChange::Add(new(s)?),
        (None, Some(s), None, None, None, false) => SiteChange::Set(new(s)?),
        (None, None, Some(at), None, None, false) => SiteChange::Move { at: at.0 },
        (None, None, None, Some(found), None, false) => SiteChange::Found { found },
        (None, None, None, None, Some(visible), false) => SiteChange::Show { visible },
        (None, None, None, None, None, true) => SiteChange::Remove,
        _ => {
            return Err(ApiError::bad_request(
                "give one of `add`, `set`, `at`, `found`, `visible` and `remove`",
            ));
        }
    })
}

/// The edits of a map: its walls, ground, layers, marks, fog, triggers,
/// regions and sites.
fn the_map_edit(
    g: &Game<SqliteStorage>,
    request: EditRequest,
) -> Result<(Edit, Option<String>), ApiError> {
    Ok(match request {
        EditRequest::Wall {
            map,
            add,
            remove,
            reason,
        } => {
            let add = add.map(|wall| NewWall {
                line: wall_line(&wall.points, &wall.edges),
                stops: wall.stops,
                look: wall.look,
            });
            let map = found(g, map)?;
            (Edit::Wall { map, add, remove }, reason)
        }
        EditRequest::Paint {
            map,
            terrain,
            label,
            color,
            cells,
            on,
            reason,
        } => (
            Edit::Paint {
                map: found(g, map)?,
                terrain,
                label,
                color,
                cells: cells.iter().map(|a| a.0).collect(),
                on,
            },
            reason,
        ),
        EditRequest::Ground {
            map,
            ground,
            cells,
            on,
            reason,
        } => (
            Edit::Ground {
                map: found(g, map)?,
                ground,
                cells: cells.iter().map(|a| a.0).collect(),
                on,
            },
            reason,
        ),
        EditRequest::Layer {
            map,
            name,
            add,
            set,
            remove,
            reason,
        } => {
            let change = layer_change(add, set, remove)?;
            let map = found(g, map)?;
            (Edit::Layer { map, name, change }, reason)
        }
        EditRequest::Mark {
            map,
            layer,
            add,
            remove,
            reason,
        } => (
            Edit::Mark {
                map: found(g, map)?,
                layer,
                add: add
                    .map(|m| {
                        Ok::<_, ApiError>(NewMark {
                            at: m.at.0,
                            text: plain_lines(&m.text, "a mark's text", MAX_EDIT_TEXT)?,
                            icon: m
                                .icon
                                .map(|i| plain(&i, "a mark's icon", 16).map(str::to_string))
                                .transpose()?,
                        })
                    })
                    .transpose()?,
                remove,
            },
            reason,
        ),
        EditRequest::Fog {
            map,
            cells,
            revealed,
            all,
            reset,
            group,
            reason,
        } => {
            let change = fog_change(cells, revealed, all, reset, group)?;
            let map = found(g, map)?;
            (Edit::Fog { map, change }, reason)
        }
        EditRequest::Bring {
            map,
            leave_out,
            reason,
        } => (
            Edit::Bring {
                map: found(g, map)?,
                leave_out: leave_out
                    .into_iter()
                    .map(|who| found(g, who))
                    .collect::<Result<_, _>>()?,
            },
            reason,
        ),
        EditRequest::Trigger {
            map,
            add,
            id,
            set,
            rearm,
            remove,
            reason,
        } => {
            let change = trigger_change(g, add, id, set, rearm, remove)?;
            let map = found(g, map)?;
            (Edit::Trigger { map, change }, reason)
        }
        EditRequest::Region {
            map,
            name,
            label,
            visible,
            cells,
            remove,
            reason,
        } => (
            Edit::Region {
                map: found(g, map)?,
                name,
                label,
                visible,
                cells: cells.map(|c| c.iter().map(|a| a.0).collect()),
                remove,
            },
            reason,
        ),
        EditRequest::Site {
            map,
            site,
            add,
            set,
            at,
            found: found_now,
            visible,
            remove,
            reason,
        } => (
            Edit::Site {
                map: found(g, map)?,
                site: plain(&site, "a site's key", MAX_LABEL)?.to_string(),
                change: site_change(g, add, set, at, found_now, visible, remove)?,
            },
            reason,
        ),
        EditRequest::Map { map, set, reason } => (
            Edit::Map {
                map: found(g, map)?,
                set,
            },
            reason,
        ),
        // `the_edit` and `the_picture_edit` took the rest
        _ => return Err(ApiError::bad_request("that is not an edit of a map")),
    })
}

/// The label of one of the world's pictures, which is all the engine is told
/// of it; a sound, or a number the world has not, is refused.
pub(super) fn picture_label(g: &Game<SqliteStorage>, asset: u64) -> Result<String, ApiError> {
    match g.storage().asset(asset).map_err(ApiError::world_file)? {
        Some(a) if a.kind == "picture" => Ok(a.label),
        Some(_) => Err(ApiError::bad_request(format!(
            "{asset} is a sound, and only a picture can be shown or be a portrait"
        ))),
        None => Err(ApiError::bad_request(format!(
            "this world has no picture {asset}"
        ))),
    }
}

/// A layer can only be given a picture this world has.
fn check_pictures(g: &Game<SqliteStorage>, edit: &Edit) -> Result<(), ApiError> {
    match edit {
        Edit::Batch { edits } => edits.iter().try_for_each(|e| check_pictures(g, e)),
        Edit::Layer {
            change: LayerChange::Add(set) | LayerChange::Set(set),
            ..
        } => match set.image.filter(|image| *image != 0) {
            Some(image)
                if g.storage()
                    .asset(image)
                    .map_err(ApiError::world_file)?
                    .is_none_or(|a| a.kind != "picture") =>
            {
                Err(ApiError::bad_request(format!(
                    "this world has no picture {image}"
                )))
            }
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

/// An edit naming tile sets, a ground or a wall's look, held to the sets
/// the server has and those the map names (see Tile sets in docs/dsl/maps.md). The
/// engine knows no set.
fn check_tilesets(worlds: &Worlds, g: &Game<SqliteStorage>, edit: &Edit) -> Result<(), ApiError> {
    let map_sets = |map: &EntityId| -> Vec<String> {
        g.world()
            .maps
            .get(map)
            .map(|m| m.def.tilesets.clone())
            .unwrap_or_default()
    };
    let problem = match edit {
        Edit::Batch { edits } => {
            return edits.iter().try_for_each(|e| check_tilesets(worlds, g, e));
        }
        Edit::Ground {
            map,
            ground,
            on: true,
            ..
        } => worlds.tileset_problem(&map_sets(map), Some(ground), None),
        Edit::Wall {
            map,
            add: Some(wall),
            ..
        } if wall.look.is_some() => {
            worlds.tileset_problem(&map_sets(map), None, wall.look.as_deref())
        }
        Edit::Map { map, set }
            if set.tilesets.is_some() || set.base.is_some() || set.wall_look.is_some() =>
        {
            let sets = set.tilesets.clone().unwrap_or_else(|| map_sets(map));
            worlds.tileset_problem(&sets, set.base.as_deref(), set.wall_look.as_deref())
        }
        _ => None,
    };
    match problem {
        Some(problem) => Err(ApiError::bad_request(problem)),
        None => Ok(()),
    }
}

/// The GM changes the world.
pub(super) async fn edit(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<EditRequest>,
) -> Answer<Outcome> {
    let (teller, name) = (Arc::clone(&worlds), world.clone());
    let sets = Arc::clone(&worlds);
    let (outcome, notice) = on_world(worlds, world, move |g| {
        let (edit, reason) = the_edit(g, request)?;
        let reason = plain_lines_of(reason, "a reason", MAX_EDIT_TEXT)?;
        check_pictures(g, &edit)?;
        check_tilesets(&sets, g, &edit)?;
        // A picture shown to some seats, or a portrait, is the GM's alone on
        // the Timeline, so everyone is told to read what is theirs again
        let pictures = matches!(
            edit,
            Edit::Show { .. } | Edit::Hide { .. } | Edit::Portrait { .. }
        );
        let outcome = g.edit(edit, reason)?;
        Ok((outcome, pictures.then(|| assets_notice(g, false))))
    })
    .await?;
    if let Some(notice) = notice {
        teller.tell(&name, notice);
    }
    Ok(Json(outcome))
}

/// What the workshop's map tools may do to a design's map: its walls,
/// doors, land, areas and light, the edits a `map` block can say (see
/// Drawing a design's maps in docs/page/gm-screen.md).
pub(super) fn design_edit(
    worlds: &Worlds,
    g: &mut Game<SqliteStorage>,
    request: EditRequest,
) -> Result<Outcome, ApiError> {
    let (edit, _) = the_edit(g, request)?;
    if !matches!(
        edit,
        Edit::Wall { .. }
            | Edit::Paint { .. }
            | Edit::Ground { .. }
            | Edit::Region { .. }
            | Edit::Map { .. }
            | Edit::Barrier { .. }
            | Edit::Unplace { .. }
            | Edit::Trigger { .. }
    ) {
        return Err(ApiError::bad_request(
            "the workshop's map tools make walls, doors, land, areas, light and triggers; anything else is done in a world",
        ));
    }
    // Only a trigger on cells or an area can be written into a `map` block
    // (see Exporting a map in docs/engine/maps.md); one around a token, or on
    // something done to or seen by one, is made in a world
    if let Edit::Trigger {
        change: TriggerChange::Add(new),
        ..
    } = &edit
        && (new.around.is_some() || new.target.is_some() || new.action.is_some())
    {
        return Err(ApiError::bad_request(
            "the workshop's triggers are on cells or an area; one around a token, or on something done to it or seen, is made in a world",
        ));
    }
    check_tilesets(worlds, g, &edit)?;
    Ok(g.edit(edit, None)?)
}

fn yes() -> bool {
    true
}

/// A wall the GM draws: through `points`, or on a hex map along `edges`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WallRequest {
    #[serde(default)]
    points: Vec<SentPoint>,
    #[serde(default)]
    edges: Vec<charming_rpg_dsl::geometry::api::SentEdge>,
    stops: Option<Vec<String>>,
    /// A wall of the map's tile sets to draw it with.
    look: Option<String>,
}
