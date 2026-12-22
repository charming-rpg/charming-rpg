//! Turns and Encounters: what the current turn may do, who is taking part, and ending an Encounter (see Turns and Encounters in docs/engine/turns.md).

use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Player, Queried, WorldRole};
use super::play::{Named, found, messages_of};
use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use charming_rpg_engine::Outcome;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{EntityId, Inputs};
use charming_rpg_storage::Role;

use super::{Answer, ApiError, Sent, acting, as_seat, on_world, viewer_of};
use crate::worlds::Worlds;

/// What to do with the current turn (see Turns and Encounters in docs/engine/turns.md).
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum TurnRequest {
    /// The turn is over: its player, or the GM; handed on to `next`, in a
    /// game whose turns are handed on (see MVP36.md).
    End {
        #[serde(default)]
        next: Option<Named>,
    },
    /// The rules take it: the GM.
    Rules,
    /// The GM moves a slot, by who rolled it, to after or before another,
    /// or first with neither (see The GM in docs/engine/gm.md).
    Move {
        slot: Named,
        #[serde(default)]
        after: Option<Named>,
        #[serde(default)]
        before: Option<Named>,
    },
    /// The current slot goes after a later one: its player, or the GM.
    Delay { after: Named },
    /// The GM brings a slot up now; whoever was up comes straight after.
    Now { slot: Named },
    /// The GM gives someone an action, whoever's turn it is.
    Give { to: Named },
    /// The GM takes back an action given and not taken.
    TakeBack { from: Named },
    /// The GM allows an action refused for being out of turn.
    Allow { entry: u64 },
    /// The GM refuses an action asked out of turn.
    Refuse { entry: u64 },
    /// Whoever's turn it is holds an action, with its inputs, for a `ready`
    /// block: its player, or the GM (see Readied actions in docs/engine/turns.md).
    Ready {
        action: String,
        #[serde(default)]
        inputs: Inputs,
        ready: String,
    },
    /// The GM has a held action taken now.
    Fire { who: Named },
}

pub(super) async fn turn_help(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<charming_rpg_engine::TurnHelp> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        Ok(Json(g.turn_help_as(viewer_of(seat, role))?))
    })
    .await
}

pub(super) async fn turn(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(request): Sent<TurnRequest>,
) -> Answer<Outcome> {
    if role != Role::Gm {
        let refused = match request {
            TurnRequest::Rules => Some("only the GM can have the rules take a turn"),
            TurnRequest::Move { .. } | TurnRequest::Now { .. } => {
                Some("only the GM can move a slot")
            }
            TurnRequest::Give { .. }
            | TurnRequest::TakeBack { .. }
            | TurnRequest::Allow { .. }
            | TurnRequest::Refuse { .. } => Some("only the GM can give, allow or refuse an action"),
            TurnRequest::Fire { .. } => Some("only the GM can have a held action taken"),
            TurnRequest::End { .. } | TurnRequest::Delay { .. } | TurnRequest::Ready { .. } => None,
        };
        if let Some(refused) = refused {
            return Err(ApiError::forbidden(refused));
        }
    }
    as_seat(worlds, world, &headers, role, move |g, seat| {
        // A player with no seat is nobody in the order; only the GM acts
        // with no seat, and is then the GM, with no turn of its own to keep to
        if (role == Role::Player || seat.is_some())
            && matches!(
                request,
                TurnRequest::End { .. } | TurnRequest::Delay { .. } | TurnRequest::Ready { .. }
            )
        {
            acting(seat)?;
        }
        let by = seat.map_or(Answerer::Gm, |s| s.by);
        let outcome = match request {
            TurnRequest::End { next: None } => g.end_turn(seat.map(|s| s.character), by)?,
            TurnRequest::End { next: Some(next) } => {
                let next = found(g, next)?;
                g.hand_on_turn(seat.map(|s| s.character), by, next)?
            }
            TurnRequest::Rules => g.rules_take_turn()?,
            TurnRequest::Move {
                slot,
                after,
                before,
            } => {
                let slot = found(g, slot)?;
                let after = match (after, before) {
                    (Some(after), None) => Some(found(g, after)?),
                    (None, Some(before)) => {
                        let before = found(g, before)?;
                        g.slot_before(slot, before).ok_or_else(|| {
                            ApiError::bad_request(format!(
                                "{} has no slot in the order",
                                g.name(before)
                            ))
                        })?
                    }
                    (None, None) => None,
                    (Some(_), Some(_)) => {
                        return Err(ApiError::bad_request("give `after` or `before`, not both"));
                    }
                };
                g.move_slot(slot, after)?
            }
            TurnRequest::Delay { after } => {
                let after = found(g, after)?;
                g.delay_turn(seat.map(|s| s.character), by, after)?
            }
            TurnRequest::Now { slot } => g.turn_now(found(g, slot)?)?,
            TurnRequest::Give { to } => g.give_action(found(g, to)?)?,
            TurnRequest::TakeBack { from } => g.take_back_action(found(g, from)?)?,
            TurnRequest::Allow { entry } => g.allow(entry)?,
            TurnRequest::Refuse { entry } => g.refuse(entry)?,
            TurnRequest::Ready {
                action,
                inputs,
                ready,
            } => g.ready_action(seat.map(|s| s.character), by, &action, &inputs, &ready)?,
            TurnRequest::Fire { who } => g.fire_held(found(g, who)?)?,
        };
        Ok(Json(g.outcome_as(outcome, viewer_of(seat, role))))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EncounterRequest {
    #[serde(default)]
    start: Option<bool>,
    /// Who takes part in one which starts (see The GM in docs/engine/gm.md).
    #[serde(default)]
    with: Option<Vec<Named>>,
    #[serde(default)]
    join: Option<Named>,
    #[serde(default)]
    leave: Option<Named>,
    /// A prepared encounter to start, its creatures made and placed first
    /// (see The `encounter` block in MVP44.md).
    #[serde(default)]
    prepared: Option<String>,
    /// Its creatures, by name, the GM leaves out.
    #[serde(default)]
    leave_out: Vec<String>,
    /// How many of its creatures, by name, the GM chose, in place of their
    /// `count` or points.
    #[serde(default)]
    counts: std::collections::BTreeMap<String, u32>,
}

/// Who could take part in an Encounter the GM starts now, and who is
/// ticked to, unless the GM says otherwise.
#[derive(Serialize)]
pub(super) struct TakingPart {
    could: Vec<EntityId>,
    ticked: Vec<EntityId>,
    /// How hard an Encounter with `with`, or those ticked, would be, if the
    /// game system says (see Turns and Encounters in docs/engine/turns.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    difficulty: Option<String>,
    /// What a prepared encounter's creatures are worth, and the budget of
    /// those beside them, if the game system declares `worth` (see What a
    /// creature is worth in MVP44.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    worth: Option<charming_rpg_engine::Worth>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TakingPartQuery {
    /// Ids or keys, separated by commas.
    #[serde(default)]
    with: Option<String>,
    /// A prepared encounter, whose difficulty is then with its creatures.
    #[serde(default)]
    prepared: Option<String>,
    /// Its creatures, by name, separated by commas, left out.
    #[serde(default)]
    leave_out: Option<String>,
    /// How many of its creatures the GM chose, each `name:number`,
    /// separated by commas, e.g. `goblins:3`.
    #[serde(default)]
    counts: Option<String>,
}

pub(super) async fn taking_part(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Queried(query): Queried<TakingPartQuery>,
) -> Answer<TakingPart> {
    on_world(worlds, world, move |g| {
        // Beside a prepared encounter's own creatures, only the party
        let (could, ticked) = if query.prepared.is_some() {
            g.could_take_part_prepared()
        } else {
            g.could_take_part()
        };
        let with = match &query.with {
            Some(with) => with
                .split(',')
                .filter(|n| !n.is_empty())
                .map(|n| {
                    let named = n
                        .parse()
                        .map_or_else(|_| Named::Key(n.to_string()), Named::Id);
                    found(g, named)
                })
                .collect::<Result<Vec<_>, _>>()?,
            None => ticked.clone(),
        };
        let mut worth = None;
        let difficulty = match &query.prepared {
            Some(name) => {
                if g.definition().encounter(name).is_none() {
                    return Err(ApiError::not_found(format!(
                        "there is no prepared encounter `{name}`"
                    )));
                }
                let leave_out: Vec<String> = query
                    .leave_out
                    .as_deref()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|n| !n.is_empty())
                    .map(str::to_string)
                    .collect();
                let mut counts = std::collections::BTreeMap::new();
                for pair in query
                    .counts
                    .as_deref()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|p| !p.is_empty())
                {
                    let n = pair
                        .split_once(':')
                        .and_then(|(c, n)| Some((c.to_string(), n.parse::<u32>().ok()?)));
                    let Some((creature, n)) = n else {
                        return Err(ApiError::bad_request(format!(
                            "`counts` is each creature's name and a number, e.g. `goblins:3`, not `{pair}`"
                        )));
                    };
                    counts.insert(creature, n);
                }
                if let Some(reason) = g.refuse_counts(name, &counts) {
                    return Err(ApiError::bad_request(reason));
                }
                worth = g.prepared_worth(name, &with, &leave_out, &counts);
                g.prepared_difficulty(name, &with, &leave_out, &counts)
            }
            None => g.difficulty(&with),
        };
        Ok(Json(TakingPart {
            could,
            ticked,
            difficulty,
            worth,
        }))
    })
    .await
}

/// The scenario's prepared encounters, for the GM (see The `encounter`
/// block in MVP44.md).
pub(super) async fn prepared(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, |g| {
        Ok(Json(serde_json::json!({ "encounters": g.prepared() })))
    })
    .await
}

/// The GM gives the treasure of a prepared encounter, through the game's
/// rules (see Encounters in DSL.md).
pub(super) async fn treasure(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, name),
        ..
    }: WorldRole<Gm, (String, String)>,
) -> Answer<TreasureAnswer> {
    on_world(worlds, world, move |g| {
        let outcome = g.give_treasure(&name)?;
        let said = messages_of(g, &outcome);
        Ok(Json(TreasureAnswer { outcome, said }))
    })
    .await
}

/// What giving a treasure did, and what it said, every line of its tick's
/// messages, in order, as a command's answer says them.
#[derive(Serialize)]
pub(super) struct TreasureAnswer {
    #[serde(flatten)]
    outcome: Outcome,
    said: Vec<String>,
}

/// The scenario's endings, each with whether the world points to it, and
/// the one it ended with, for the GM (see Endings in docs/dsl/scenarios.md).
pub(super) async fn endings(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, |g| {
        Ok(Json(super::no_nulls(serde_json::json!({
            "endings": g.endings(),
            "ended": g.ending().map(|e| e.name),
        }))))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EndRequest {
    /// The ending, by name, or none for a story abandoned.
    #[serde(default)]
    ending: Option<String>,
}

/// The GM ends the scenario, with one of its endings or none, its rewards
/// given as it ends (see Endings in docs/dsl/scenarios.md).
pub(super) async fn end(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<EndRequest>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        if let Some(name) = &request.ending
            && !g.endings().iter().any(|e| &e.name == name)
        {
            return Err(ApiError::bad_request(format!(
                "This scenario has no ending `{name}`."
            )));
        }
        Ok(Json(g.end_scenario(request.ending.as_deref())?))
    })
    .await
}

/// The GM starts or ends an Encounter (see Turns and Encounters in docs/engine/turns.md).
pub(super) async fn encounter(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<EncounterRequest>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        let EncounterRequest {
            start,
            with,
            join,
            leave,
            prepared,
            leave_out,
            counts,
        } = request;
        if let Some(name) = prepared {
            if start != Some(true) || join.is_some() || leave.is_some() {
                return Err(ApiError::bad_request(
                    "`prepared` is for starting an Encounter: give `start: true` with it",
                ));
            }
            let with = match with {
                Some(with) => Some(
                    with.into_iter()
                        .map(|n| found(g, n))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
                None => None,
            };
            return Ok(Json(g.start_prepared(&name, with, leave_out, counts)?));
        }
        if !leave_out.is_empty() || !counts.is_empty() {
            return Err(ApiError::bad_request(
                "`leave_out` and `counts` are for a `prepared` encounter",
            ));
        }
        let outcome = match (start, join, leave) {
            (Some(start), None, None) => {
                if with.is_some() && !start {
                    return Err(ApiError::bad_request("`with` is for starting an Encounter"));
                }
                let with = match with {
                    Some(with) => Some(
                        with.into_iter()
                            .map(|n| found(g, n))
                            .collect::<Result<Vec<_>, _>>()?,
                    ),
                    None => None,
                };
                g.set_encounter(start, with)?
            }
            (None, Some(join), None) if with.is_none() => g.join_encounter(found(g, join)?)?,
            (None, None, Some(leave)) if with.is_none() => g.leave_encounter(found(g, leave)?)?,
            _ => {
                return Err(ApiError::bad_request(
                    "give one of `start`, `join` and `leave`, and `with` only to start",
                ));
            }
        };
        Ok(Json(outcome))
    })
    .await
}
