//! Library characters in seats (see Bringing a library character into a seat
//! in docs/engine/characters.md). A character is offered, the GM accepts or refuses it, and it
//! is in one world at a time. The world file never says whose it is.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{Keeper, PathOf, Player, Session, WorldRole};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use charming_rpg_dsl::model::{GameDefinition, GmMode};
use charming_rpg_engine::draft::{self, HeldItem};
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{CharacterFit, Game, Outcome, ReturnedCharacter, Viewer};
use charming_rpg_storage::{
    Character, Placement, PortraitBack, SqliteStorage, TakenBack, UserStore,
};
use serde::Serialize;
use serde_json::json;

use super::Sent;
use super::library::{check_character_name, check_library_value};
use super::members::tell_seats;
use super::{
    Answer, ApiError, authorise_keeper, bearer, blocking, no_sign_in, on_world, seat_keys,
    seat_named,
};
use crate::notices::UserNotice;
use crate::signin::User;
use crate::worlds::Worlds;

fn conflict(message: impl Into<String>) -> ApiError {
    ApiError::conflict(message.into())
}

/// Why a character cannot be changed or brought in, as it is somewhere.
pub(super) fn already_placed(name: &str, place: &Placement) -> ApiError {
    conflict(format!(
        "{name} is in world `{}`; take it back first",
        place.world
    ))
}

/// Why the store refused to change or remove a character in the library: it
/// was placed in a world after it was looked at, as the store checks in the
/// write itself, or else `otherwise`.
pub(super) fn placed_since(
    store: &dyn UserStore,
    id: &str,
    name: &str,
    otherwise: ApiError,
) -> ApiError {
    match store.placement(id) {
        Ok(Some(place)) => already_placed(name, &place),
        Ok(None) => otherwise,
        Err(e) => e.into(),
    }
}

/// The character this user has in a seat of this world, if any.
pub(super) fn seated_here(
    worlds: &Worlds,
    world: &str,
    user: &str,
) -> Result<Option<Placement>, ApiError> {
    let Some(sign_in) = worlds.sign_in() else {
        return Ok(None);
    };
    let placed = sign_in.users().placements(world)?;
    Ok(placed.into_iter().find(|p| p.seated && p.owner == user))
}

/// What the world says of a seat, for a character.
struct SeatFit {
    system: String,
    manual: bool,
    chapter: u64,
    seat: EntityId,
    fit: CharacterFit,
}

async fn seat_fit(
    worlds: &Arc<Worlds>,
    world: &str,
    seat: &str,
    attributes: BTreeMap<String, Value>,
    items: Vec<HeldItem>,
) -> Result<SeatFit, ApiError> {
    let key = seat.to_string();
    on_world(Arc::clone(worlds), world.to_string(), move |g| {
        let seat = seat_named(g, &key)?;
        Ok(SeatFit {
            system: g.definition().system.id.clone(),
            manual: charming_rpg_engine::gm_mode(g.definition(), g.world()) == GmMode::Manual,
            chapter: g.world().chapter,
            seat,
            fit: g.fit_character(seat, &attributes, &items),
        })
    })
    .await
}

/// Puts an offered character in its seat: the membership, the world, then
/// the placement, undoing the first if the second is refused or fails. If
/// the last fails, the world has it, and `settle` seats the placement too.
async fn seat_offer(
    worlds: &Arc<Worlds>,
    place: &Placement,
    character: &Character,
    by_gm: bool,
) -> Result<(), ApiError> {
    let found = seat_fit(
        worlds,
        &place.world,
        &place.seat,
        BTreeMap::new(),
        Vec::new(),
    )
    .await?;
    let (w, p) = (Arc::clone(worlds), place.clone());
    blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        if w.changing_members(|| users.claim_seat(&p.world, &p.owner, &p.seat))? {
            Ok(())
        } else {
            Err(conflict(format!("someone else holds seat `{}`", p.seat)))
        }
    })
    .await?;
    let (name, attributes) = (character.name.clone(), character.attributes.clone());
    let items = character.items.clone();
    let made_from = character.made_from.clone();
    let portrait = character.portrait.clone();
    let system = character.system.clone();
    let (own, now, w) = (place.owner.clone(), worlds.now(), Arc::clone(worlds));
    let library = place.character.clone();
    // The Timeline says who did it: the GM who accepted it, or its player
    let actor = if by_gm {
        "GM".to_string()
    } else {
        place.seat.clone()
    };
    let edited: Vec<String> = character
        .edits_since_played()
        .iter()
        .map(|e| e.change.summary())
        .collect();
    let filled = on_world(Arc::clone(worlds), place.world.clone(), move |g| {
        // Where it goes against what the scenario asks, for the Timeline to
        // say: a GM who accepts it has seen it
        let fit = draft::fit_of_library(g.definition(), &name, made_from.as_ref());
        let against: Vec<String> = fit.needs.into_iter().chain(fit.against).collect();
        // Its own portrait, as a picture of the world's
        let portrait = portrait
            .and_then(|id| super::assets::portrait_into_world(g, &w, &own, &system, &id, now));
        let outcome = g.seat_library_character(
            found.seat,
            &actor,
            &library,
            &name,
            &attributes,
            &items,
            made_from.as_ref(),
            portrait.as_ref().map(|(n, label)| (*n, label.as_str())),
            &edited,
            &against,
        )?;
        // Said as the GM who accepted it reads it, or its player
        let viewer = if by_gm {
            Viewer::gm(None)
        } else {
            Viewer::player(Some(found.seat))
        };
        Ok(g.outcome_as(outcome, viewer))
    })
    .await;
    let (w, p) = (Arc::clone(worlds), place.clone());
    let refused = match filled {
        Ok(Outcome::Accepted { .. } | Outcome::Passing { .. }) => None,
        Ok(refused @ (Outcome::Rejected { .. } | Outcome::Halted { .. })) => {
            Some(ApiError::refused(refused))
        }
        Ok(Outcome::Waiting { question }) => Some(conflict(question)),
        Err(failed) => Some(failed),
    };
    blocking(move || {
        if let Some(why) = refused {
            w.free_seat(&p.world, &p.seat)?;
            return Err(why);
        }
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        if users.seat_placement(&p.character, found.chapter)? {
            Ok(())
        } else {
            Err(conflict(format!("someone else holds seat `{}`", p.seat)))
        }
    })
    .await?;
    tell_seats(worlds, &place.world).await
}

/// A player offers a library character to a seat. With an automatic GM it
/// is accepted at once.
pub(super) async fn offer(
    worlds: &Arc<Worlds>,
    world: String,
    seat: String,
    user: User,
    library: String,
) -> Answer<serde_json::Value> {
    let (w, id, owner) = (Arc::clone(worlds), library.clone(), user.id.clone());
    let character = blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        users
            .character(&owner, &id)?
            .ok_or_else(|| super::library::no_such_character(&id))
    })
    .await?;
    let found = seat_fit(
        worlds,
        &world,
        &seat,
        character.attributes.clone(),
        character.items.clone(),
    )
    .await?;
    if character.system != found.system {
        return Err(conflict(format!(
            "{} is for {}, and this world plays {}",
            character.name, character.system, found.system
        )));
    }
    // What the scenario asks of its characters: a requirement is the table's
    // to waive when there is a GM, and refuses when there is none
    let (asked_name, asked_from) = (character.name.clone(), character.made_from.clone());
    let asked = on_world(Arc::clone(worlds), world.clone(), move |g| {
        Ok(draft::fit_of_library(
            g.definition(),
            &asked_name,
            asked_from.as_ref(),
        ))
    })
    .await?;
    if !found.manual && !asked.needs.is_empty() {
        return Err(conflict(format!(
            "{} does not fit this scenario: {}",
            character.name,
            asked.needs.join("; ")
        )));
    }
    let place = Placement {
        character: library,
        owner: user.id.clone(),
        world: world.clone(),
        seat: seat.clone(),
        seated: false,
        chapter: found.chapter,
    };
    let (w, p, name) = (Arc::clone(worlds), place.clone(), character.name.clone());
    blocking(move || {
        if seated_here(&w, &p.world, &p.owner)?.is_some() {
            return Err(conflict(
                "you already have a library character in this world; take it back first",
            ));
        }
        if w.seat_holders(&p.world)?
            .get(&p.seat)
            .is_some_and(|h| h.id != p.owner)
        {
            return Err(conflict(format!("someone else holds seat `{}`", p.seat)));
        }
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        if users.place_character(&p)? {
            return Ok(());
        }
        if let Some(there) = users.placement(&p.character)? {
            return Err(already_placed(&name, &there));
        }
        if users.member_role(&p.world, &p.owner)?.is_none() {
            return Err(ApiError::forbidden(format!(
                "you are no longer a member of world `{}`",
                p.world
            )));
        }
        Err(conflict("try again"))
    })
    .await?;
    if !found.manual
        && let Err(e) = seat_offer(worlds, &place, &character, false).await
    {
        let (w, p) = (Arc::clone(worlds), place.clone());
        blocking(move || {
            w.sign_in()
                .ok_or_else(no_sign_in)?
                .users()
                .withdraw_offer(&p.world, &p.character)?;
            Ok(())
        })
        .await?;
        return Err(e);
    }
    // An offer waiting is told to the GM, whose list of offers grows
    if found.manual {
        tell_seats(worlds, &world).await?;
    }
    // What differs of its house rules, said to its player too, as a world
    // the rules run seats it at once
    let made_with = super::library::layers_of(&character);
    let (w, ids) = (Arc::clone(worlds), made_with.clone());
    let names = blocking(move || Ok(layer_names(&w, &ids))).await?;
    let differ = on_world(Arc::clone(worlds), world.clone(), move |g| {
        Ok(layers_differ(&made_with, &names, g.definition()))
    })
    .await?;
    let mut said = json!({
        "world": world,
        "character": seat,
        "offered": found.manual,
        "left_out": found.fit.left_out,
    });
    // What of the seat's own character it replaces (see Bringing a library
    // character into a seat in docs/engine/characters.md)
    if !found.fit.replaced.is_empty() {
        said["replaced"] = json!(found.fit.replaced);
    }
    if let Some(differ) = differ {
        said["layers_differ"] = json!(differ);
    }
    // What the scenario asks of its characters, and this one is not
    if !asked.needs.is_empty() {
        said["not_fit"] = json!(asked.needs);
    }
    if !asked.against.is_empty() {
        said["against"] = json!(asked.against);
    }
    Ok(Json(said))
}

/// An offer, as the GM reads it. Offering is what lets them see it.
#[derive(Serialize)]
pub(super) struct Offer {
    id: String,
    name: String,
    seat: String,
    system_version: String,
    attributes: BTreeMap<String, Value>,
    used: BTreeMap<String, Value>,
    left_out: Vec<String>,
    /// What of the seat's own character goes as it is replaced, in words,
    /// left out when nothing does.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    replaced: Vec<String>,
    from: String,
    /// The version of the game system it was made by, if it was and has not
    /// been changed by hand since.
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<String>,
    items: Vec<HeldItem>,
    /// The edits made in the library since it last played, or since it was
    /// made (see Edits on an offer in docs/engine/characters.md).
    edits: Vec<charming_rpg_storage::AppliedEdit>,
    /// The Content Layers it was made with, by id, and, if they are not the
    /// world's under its scenario, what differs, in words (see Content
    /// Layers in docs/dsl/content-layers.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    layers: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layers_differ: Option<String>,
    /// What the world's scenario requires of its characters, which this one
    /// does not meet, in words: the GM may accept it all the same (see
    /// Characters fitting a scenario in docs/dsl/scenarios.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    not_fit: Vec<String>,
    /// Where it goes against what the scenario prefers, in words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    against: Vec<String>,
    /// Its sheet's one line about it, as the library's card has, if its sheet
    /// has one, e.g. "High elf · Rogue 1 · Criminal".
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
}

/// What differs between the layers a character was made with and a
/// world's, under its scenario, in words, or none.
pub(super) fn layers_differ(
    made_with: &[String],
    names: &BTreeMap<String, String>,
    game: &charming_rpg_dsl::model::GameDefinition,
) -> Option<String> {
    let world: Vec<&charming_rpg_dsl::model::ContentLayerDef> =
        game.layers.iter().filter(|l| !l.over).collect();
    let name = |id: &str| {
        game.layer(id)
            .map(|l| l.name.clone())
            .or_else(|| names.get(id).cloned())
            .unwrap_or_else(|| id.to_string())
    };
    let missing: Vec<String> = made_with
        .iter()
        .filter(|id| !world.iter().any(|l| l.id == **id))
        .map(|id| name(id))
        .collect();
    let lacking: Vec<String> = world
        .iter()
        .filter(|l| !made_with.contains(&l.id))
        .map(|l| l.name.clone())
        .collect();
    let mut said = Vec::new();
    if !missing.is_empty() {
        said.push(format!(
            "made with {}, which this world does not have",
            missing.join(", ")
        ));
    }
    if !lacking.is_empty() {
        said.push(format!(
            "made without {}, which this world has",
            lacking.join(", ")
        ));
    }
    (!said.is_empty()).then(|| said.join("; "))
}

/// The names of these layers, by id, as the server has them, its own or a
/// GM's kept, for a world which has not got them to name them by.
pub(super) fn layer_names<'a>(
    worlds: &Worlds,
    ids: impl IntoIterator<Item = &'a String>,
) -> BTreeMap<String, String> {
    ids.into_iter()
        .filter_map(|id| Some((id.clone(), worlds.layer_header(id)?.name?)))
        .collect()
}

/// The store held to the world, as `settle` does, before reading it.
async fn settled(worlds: &Arc<Worlds>, world: &str) -> Result<(), ApiError> {
    let (w, id) = (Arc::clone(worlds), world.to_string());
    on_world(Arc::clone(worlds), world.to_string(), move |g| {
        settle(g, &w, &id)
    })
    .await
}

/// What is waiting in a world, each with its owner's record of it.
async fn waiting(
    worlds: &Arc<Worlds>,
    world: &str,
) -> Result<Vec<(Placement, Character)>, ApiError> {
    settled(worlds, world).await?;
    let (w, id) = (Arc::clone(worlds), world.to_string());
    blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        let mut found = users.placed_characters(&id)?;
        found.retain(|(place, _)| !place.seated);
        Ok(found)
    })
    .await
}

pub(super) async fn offers(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Keeper>,
) -> Answer<Vec<Offer>> {
    offers_read(worlds, world, None).await
}

/// One offer, as the list gives it, or `404`.
pub(super) async fn one_offer(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
) -> Answer<Offer> {
    let Json(found) = offers_read(worlds, world, Some(id.clone())).await?;
    found
        .into_iter()
        .next()
        .map(Json)
        .ok_or_else(|| no_such_offer(&id))
}

/// The offers waiting, or the one `only` names, as the GM reads them.
async fn offers_read(
    worlds: Arc<Worlds>,
    world: String,
    only: Option<String>,
) -> Answer<Vec<Offer>> {
    let mut found = waiting(&worlds, &world).await?;
    found.retain(|(_, c)| only.as_ref().is_none_or(|id| *id == c.id));
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let ids: Vec<String> = found
        .iter()
        .flat_map(|(_, c)| c.made_from.iter().flat_map(|d| d.layers.clone()))
        .collect();
    let sheets = found.clone();
    let w2 = Arc::clone(&worlds);
    let (holders, names) = blocking(move || {
        let members = w.sign_in().ok_or_else(no_sign_in)?.users().members(&id)?;
        Ok((members, layer_names(&w, &ids)))
    })
    .await?;
    // Each character's line from its sheet, its game loaded once for all
    let mut summaries = blocking(move || {
        let mut games = super::library::Games::new();
        Ok(sheets
            .iter()
            .map(|(_, c)| {
                (
                    c.id.clone(),
                    super::library::describe(&w2, &mut games, c).summary,
                )
            })
            .collect::<BTreeMap<String, Option<String>>>())
    })
    .await?;
    on_world(worlds, world, move |g| {
        let seats = seat_keys(g);
        let offers = found.into_iter().map(|(place, character)| {
            let edits = character.edits_since_played().to_vec();
            let seat = seats.iter().find(|(key, _)| *key == place.seat);
            let fit =
                seat.map(|(_, id)| g.fit_character(*id, &character.attributes, &character.items));
            let fit = fit.unwrap_or_default();
            let from = holders.iter().find(|m| m.id == place.owner);
            let layers = character
                .made_from
                .as_ref()
                .map(|d| d.layers.clone())
                .unwrap_or_default();
            let differ = layers_differ(&layers, &names, g.definition());
            let asked = draft::fit_of_library(
                g.definition(),
                &character.name,
                character.made_from.as_ref(),
            );
            Offer {
                summary: summaries.remove(&character.id).flatten(),
                id: character.id,
                name: character.name,
                seat: place.seat,
                system_version: character.system_version,
                attributes: character.attributes,
                used: fit.used,
                left_out: fit.left_out,
                replaced: fit.replaced,
                from: from.and_then(|m| m.email.clone()).unwrap_or(place.owner),
                checked: character.checked,
                edits,
                items: character.items,
                layers,
                layers_differ: differ,
                not_fit: asked.needs,
                against: asked.against,
            }
        });
        Ok(Json(offers.collect()))
    })
    .await
}

/// An offered character on its game's sheet, to read, at `page` or its
/// first for `-`: offering is what lets the world's GM see it, though its
/// owner has not shown it. Nothing on it can be changed.
pub(super) async fn offer_sheet(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id, page),
        ..
    }: WorldRole<Keeper, (String, String, String)>,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    let found = waiting(&worlds, &world).await?;
    let Some((_, character)) = found.into_iter().find(|(_, c)| c.id == id) else {
        return Err(no_such_offer(&id));
    };
    blocking(move || super::drafts::library_sheet(&worlds, character, &page).map(Json)).await
}

fn no_such_offer(id: &str) -> ApiError {
    ApiError::not_found(format!("there is no offer `{id}` in this world"))
}

pub(super) async fn accept_offer(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
) -> Answer<serde_json::Value> {
    let found = waiting(&worlds, &world).await?;
    let Some((place, character)) = found.into_iter().find(|(p, _)| p.character == id) else {
        return Err(no_such_offer(&id));
    };
    seat_offer(&worlds, &place, &character, true).await?;
    Ok(Json(json!({ "world": world, "accepted": id })))
}

/// Refused by the GM, or taken back by the player who made it.
pub(super) async fn refuse_offer(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Player, (String, String)>,
) -> Answer<serde_json::Value> {
    // Who asks first, so nobody outside the world learns what is offered.
    let me = bearer(&headers).and_then(|t| worlds.session(t));
    settled(&worlds, &world).await?;
    let (w, wanted) = (Arc::clone(&worlds), id.clone());
    let place = blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        Ok(users.placement(&wanted)?)
    })
    .await?;
    let place = place.filter(|p| p.world == world);
    let own = place
        .as_ref()
        .is_some_and(|p| me.as_ref().is_some_and(|m| m.id == p.owner));
    if !own {
        authorise_keeper(&worlds, &world, &headers).await?;
    }
    if place.is_none_or(|p| p.seated) {
        return Err(no_such_offer(&id));
    }
    let answer = super::no_nulls(json!({ "world": world, "refused": id }));
    let (w, told) = (Arc::clone(&worlds), world.clone());
    blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        // Only while it waits: once the GM has seated it, it comes out by
        // being taken back.
        if users.withdraw_offer(&world, &id)? {
            Ok(())
        } else {
            Err(no_such_offer(&id))
        }
    })
    .await?;
    // The GM's offers and the player's page are read again
    tell_seats(&worlds, &told).await?;
    Ok(Json(answer))
}

/// The GM sends back an offer, with a reason its player sees on their
/// character (see Sending back what a player brings in docs/engine/characters.md).
pub(super) async fn send_back_offer(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
    Sent(body): Sent<super::edits::SendBack>,
) -> Answer<serde_json::Value> {
    let reason = super::edits::check_reason(body.reason())?;
    let found = waiting(&worlds, &world).await?;
    let Some((place, stored)) = found.into_iter().find(|(p, _)| p.character == id) else {
        return Err(no_such_offer(&id));
    };
    let (world_name, scenario) = on_world(Arc::clone(&worlds), world.clone(), |g| {
        let name = g.storage().name().ok().flatten();
        Ok((name, g.scenario_name().to_string()))
    })
    .await?;
    let (w, told) = (Arc::clone(&worlds), world.clone());
    let answer = blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        let back = charming_rpg_storage::SentBack {
            world: world.clone(),
            seat: place.seat,
            reason: reason.clone(),
        };
        if !users.send_back(&id, &back)? {
            return Err(no_such_offer(&id));
        }
        // Its owner, who may hold no seat in the world and so follow nothing
        // of it, is told on the stream of their own
        let notice =
            UserNotice::offer_sent_back(&world, world_name, &scenario, &id, &stored.name, &reason);
        w.tell_user(&place.owner, &notice);
        Ok(Json(
            json!({ "world": world, "sent_back": id, "reason": reason }),
        ))
    })
    .await?;
    // The player's page and the GM's offers are read again
    tell_seats(&worlds, &told).await?;
    Ok(answer)
}

/// What taking a character back would do, or did.
#[derive(Serialize)]
pub(super) struct TakeBack {
    name: String,
    attributes: BTreeMap<String, Value>,
    system_version: String,
    /// What stays in the world, in words.
    left_behind: Vec<String>,
    /// The statuses on it, which end first, in words.
    ending: Vec<String>,
    /// What the world's rules now let it choose which it was not made with,
    /// what it was never asked and what it chose which they no longer allow,
    /// each a line (see Characters made before the rules changed in
    /// docs/engine/characters.md). Only a check says it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    house_rules: Vec<String>,
    /// The steps of its making those lines are of, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    house_rules_steps: Vec<String>,
    items: Vec<HeldItem>,
    /// The world's copy of its choices, and the edits applied in the world
    /// (see Editing a character in play in docs/engine/characters.md). Not sent.
    #[serde(skip)]
    choices: Option<charming_rpg_engine::edit::SeatChoices>,
    /// Its portrait in the world, by the number of the world's picture.
    #[serde(skip)]
    portrait: Option<u64>,
}

/// What goes back, of what the seat holds, kept with what the library had
/// and the seat could not use. Only what a library can hold goes.
fn returning(back: ReturnedCharacter, stored: &Character, system: &GameDefinition) -> TakeBack {
    let mut attributes = stored.attributes.clone();
    let mut left_behind = back.left_behind;
    let ending = back.ending;
    let choices = back.choices;
    let portrait = back.portrait;
    let mut items = Vec::new();
    for item in back.items {
        items.extend(known_items(item, system, None, &mut left_behind));
    }
    for (name, value) in back.attributes {
        if check_library_value(&name, &value).is_ok() {
            attributes.insert(name, value);
        } else {
            left_behind.push(name);
        }
    }
    TakeBack {
        name: if check_character_name(&back.name).is_ok() {
            back.name
        } else {
            stored.name.clone()
        },
        attributes,
        system_version: back.system_version,
        left_behind,
        ending,
        house_rules: Vec::new(),
        house_rules_steps: Vec::new(),
        items,
        choices,
        portrait,
    }
}

/// An item, and what is inside it, if the game system has its definition.
/// What it has not, which means nothing in a library, is left behind in
/// words, with whatever was inside it.
fn known_items(
    mut item: HeldItem,
    system: &GameDefinition,
    bag: Option<&str>,
    left_behind: &mut Vec<String>,
) -> Option<HeldItem> {
    let named = |item: &HeldItem| match bag {
        Some(bag) => format!("{}, in {bag}", item.definition),
        None => item.definition.clone(),
    };
    if system.definition(&item.definition).is_none() {
        left_behind.push(named(&item));
        for inner in item.inside.iter().flat_map(HeldItem::with_inside) {
            left_behind.push(format!("{}, in {}", inner.definition, item.definition));
        }
        return None;
    }
    let name = item.definition.clone();
    item.inside = std::mem::take(&mut item.inside)
        .into_iter()
        .filter_map(|inner| known_items(inner, system, Some(&name), left_behind))
        .collect();
    Some(item)
}

/// The user's character in this seat, or why there is none.
async fn held(
    worlds: &Arc<Worlds>,
    world: &str,
    seat: &str,
    user: User,
) -> Result<(Placement, Character), ApiError> {
    let (w, id, key) = (Arc::clone(worlds), world.to_string(), seat.to_string());
    blocking(move || {
        let users = w.sign_in().ok_or_else(no_sign_in)?.users();
        let place = users
            .placements(&id)?
            .into_iter()
            .find(|p| p.seated && p.seat == key && p.owner == user.id);
        let none = || ApiError::not_found(format!("you have no library character in `{key}`"));
        let place = place.ok_or_else(none)?;
        let stored = users.character(&place.owner, &place.character)?;
        Ok((place, stored.ok_or_else(none)?))
    })
    .await
}

/// The seat a placement says its character is in, once the store is held
/// to the world, if the world has it there: otherwise taking it back would
/// give its library whatever the seat holds.
pub(super) fn in_its_seat(
    g: &mut Game<SqliteStorage>,
    worlds: &Worlds,
    world: &str,
    place: &Placement,
    stored: &Character,
) -> Result<EntityId, ApiError> {
    settle(g, worlds, world)?;
    let id = seat_named(g, &place.seat)?;
    if g.library_seats().get(&id) == Some(&place.character) {
        Ok(id)
    } else {
        Err(conflict(format!(
            "{} is not in seat `{}` yet: answer what the world waits for, then take it back",
            stored.name, place.seat
        )))
    }
}

/// A game system's definitions, read and checked off the async threads, as
/// they come from files.
async fn definitions_of(
    worlds: &Arc<Worlds>,
    system: &str,
) -> Result<Arc<GameDefinition>, ApiError> {
    let worlds = Arc::clone(worlds);
    let system = system.to_string();
    blocking(move || Ok(worlds.system_definitions(&system)?)).await
}

/// What taking the character back would do. Nothing changes.
pub(super) async fn check_take_back(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, seat)): PathOf<(String, String)>,
    Session(user): Session,
) -> Answer<TakeBack> {
    let (place, stored) = held(&worlds, &world, &seat, user).await?;
    let system = definitions_of(&worlds, &stored.system).await?;
    let w = Arc::clone(&worlds);
    on_world(worlds, world.clone(), move |g| {
        let id = in_its_seat(g, &w, &world, &place, &stored)?;
        let mut back = returning(g.returned_character(id), &stored, &system);
        // What the world's rules now offer it, set beside the game it was
        // made by: left out if that game cannot be loaded now
        let made_with = w.draft_definitions(&stored.system, &super::library::layers_of(&stored));
        if let Ok(made_with) = made_with
            && let Some(Ok(reach)) = g.reach_of(id, &made_with)
        {
            back.house_rules = reach.lines;
            back.house_rules_steps = reach.steps;
        }
        // A game system which was updated since the character was made: what
        // changed is not kept, only that it did, so no step is named
        let now = &system.system.version;
        if !stored.system_version.is_empty() && stored.system_version != *now {
            back.house_rules.insert(
                0,
                format!(
                    "The game's rules changed, from version {} to {now}.",
                    stored.system_version
                ),
            );
        }
        Ok(Json(back))
    })
    .await
}

/// The holder takes their character back. The entity stays in the world,
/// and its seat is free.
pub(super) async fn take_back(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, seat)): PathOf<(String, String)>,
    Session(user): Session,
) -> Answer<TakeBack> {
    let (place, stored) = held(&worlds, &world, &seat, user).await?;
    let system = definitions_of(&worlds, &stored.system).await?;
    let w = Arc::clone(&worlds);
    let id = world.clone();
    let back = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        let back = bring_back(g, &w, &world, &place, &stored, &system)?;
        Ok(Json(back))
    })
    .await?;
    tell_seats(&worlds, &id).await?;
    Ok(back)
}

/// Takes a seated library character back to its library with what it
/// gained, on the world's own thread, so nothing it does can fall between
/// reading it and storing it: its statuses end, the library is given what
/// goes back, and the world says it has gone. Should the library not take
/// it, the statuses ending is undone, so nothing has changed.
fn bring_back(
    g: &mut Game<SqliteStorage>,
    worlds: &Worlds,
    world: &str,
    place: &Placement,
    stored: &Character,
    system: &GameDefinition,
) -> Result<TakeBack, ApiError> {
    if let Some(why) = g.prompt_refusal() {
        return Err(conflict(why));
    }
    let id = in_its_seat(g, worlds, world, place, stored)?;
    let ended = match g.end_statuses_of(id)? {
        None => None,
        Some(Outcome::Accepted { tick }) => Some(tick),
        Some(refused @ (Outcome::Rejected { .. } | Outcome::Halted { .. })) => {
            return Err(ApiError::refused(
                g.outcome_as(refused, Viewer::player(Some(id))),
            ));
        }
        Some(Outcome::Waiting { question }) => {
            return Err(conflict(format!(
                "A status is ending, and asks: {question} Answer it, then take the character back."
            )));
        }
        Some(Outcome::Passing { text, .. }) => {
            return Err(conflict(format!(
                "Time is passing as a status ends: {text}. Take the character back once it has passed."
            )));
        }
    };
    let back = returning(g.returned_character(id), stored, system);
    let changed = TakenBack {
        name: back.name.clone(),
        attributes: back.attributes.clone(),
        system_version: back.system_version.clone(),
        items: back.items.clone(),
        made_from: back.choices.as_ref().map(|c| c.made_from.clone()),
        edits: back
            .choices
            .as_ref()
            .map(|c| c.edits.clone())
            .unwrap_or_default(),
        portrait: PortraitBack::Unchanged,
    };
    let users = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    // Its portrait goes back with it, as a picture of the library's
    let changed = TakenBack {
        portrait: super::assets::portrait_back(
            g,
            users,
            &place.owner,
            back.portrait,
            worlds.now(),
        )?,
        ..changed
    };
    let failed = match worlds.changing_members(|| users.take_back(place, &changed, worlds.now())) {
        Ok(Some(_)) => {
            // Its edits are of a seat its player no longer holds
            worlds.clear_edits(&place.world, Some(&place.owner));
            None
        }
        Ok(None) => Some(ApiError::not_found(
            "that character is no longer in the seat",
        )),
        Err(e) => Some(e.into()),
    };
    if let Some(failed) = failed {
        // Its statuses back on it, as it is still in the seat. Should that
        // fail too, taking it back again ends nothing more.
        if let Some(Err(e)) = ended.map(|tick| g.undo(tick)) {
            tracing::warn!("a character taken back could not have its statuses restored: {e}");
        }
        return Err(failed);
    }
    // The library has it now. Should the world fail to say so, `settle`
    // says it the next time.
    let reason = format!("{} goes back to its library", back.name);
    if let Err(e) = g.release_library_seat(id, &reason) {
        tracing::warn!("a character taken back left its seat unreleased in the world: {e}");
    }
    Ok(back)
}

/// Takes back, with what they gained, the library characters seated in
/// `world` which `which` picks, before their seats are freed, or their
/// players taken out, so nothing a world did is lost (see Leaving a world
/// in docs/engine/statuses.md). One the world cannot give back yet, as a Prompt waits,
/// stops it, saying why.
pub(super) async fn take_back_where(
    worlds: &Arc<Worlds>,
    world: &str,
    which: impl Fn(&Placement) -> bool + Send + 'static,
) -> Result<(), ApiError> {
    let (w, id) = (Arc::clone(worlds), world.to_string());
    let seated = blocking(move || {
        let Some(sign_in) = w.sign_in() else {
            return Ok(Vec::new());
        };
        let users = sign_in.users();
        let mut found = users.placed_characters(&id)?;
        found.retain(|(place, _)| place.seated && which(place));
        Ok(found)
    })
    .await?;
    for (place, stored) in seated {
        let system = definitions_of(worlds, &stored.system).await?;
        let (w, id, name) = (Arc::clone(worlds), world.to_string(), stored.name.clone());
        on_world(Arc::clone(worlds), world.to_string(), move |g| {
            bring_back(g, &w, &id, &place, &stored, &system)
        })
        .await
        .map_err(|why| {
            // The game refusing to end its statuses stops this too, as the
            // character cannot go back yet
            let status = if why.refused.is_some() {
                StatusCode::CONFLICT
            } else {
                why.status
            };
            ApiError::new(
                status,
                format!(
                    "{name} is a library character, and goes back to its library with what it gained first: {}",
                    why.reason()
                ),
            )
        })?;
    }
    Ok(())
}

/// Holds the users' store to what the world says of the library
/// characters in its seats, where the two disagree (see Leaving a world in
/// docs/engine/statuses.md): an offer the world seated is seated in the store too, as when
/// a request was cut short; a character seated which the world has not is
/// seated again, as after a restart or an undo; and a seat whose character
/// the library has back keeps the entity, as the world's own. Runs on the
/// world's thread, so nothing comes between reading the two and mending
/// them.
pub(super) fn settle(
    g: &mut Game<SqliteStorage>,
    worlds: &Worlds,
    world: &str,
) -> Result<(), ApiError> {
    let Some(sign_in) = worlds.sign_in() else {
        return Ok(());
    };
    let users = sign_in.users();
    let placed = users.placements(world)?;
    let chapter = g.world().chapter;
    let kept = g.library_seats().clone();
    // Read once, with their characters, if any is to be seated again
    let mut stored: Option<Vec<(Placement, Character)>> = None;
    for (key, seat) in seat_keys(g) {
        let here = kept.get(&seat);
        let seated = placed.iter().find(|p| p.seated && p.seat == key);
        let offered = |id: &String| {
            placed
                .iter()
                .any(|p| !p.seated && p.character == *id && p.seat == key)
        };
        match (here, seated) {
            (Some(id), Some(place)) if *id == place.character => {}
            (_, Some(place)) => {
                if stored.is_none() {
                    stored = Some(users.placed_characters(world)?);
                }
                let character = stored
                    .iter()
                    .flatten()
                    .find(|(p, _)| p.character == place.character)
                    .map(|(_, c)| c);
                seat_again(g, worlds, character, place, seat)?
            }
            (Some(id), None) if offered(id) => {
                users.seat_placement(id, chapter)?;
            }
            (Some(_), None) => {
                let name = g.current_character(seat).name;
                let reason = format!("{name} stays, as the world's own: its library has it back");
                g.release_library_seat(seat, &reason)?;
            }
            (None, None) => {}
        }
    }
    Ok(())
}

/// Seats a character the store has in a seat again, as the library has it,
/// which has not changed, as it cannot while it is in a seat.
fn seat_again(
    g: &mut Game<SqliteStorage>,
    worlds: &Worlds,
    character: Option<&Character>,
    place: &Placement,
    seat: EntityId,
) -> Result<(), ApiError> {
    if let Some(character) = character {
        let portrait = character.portrait.as_ref().and_then(|id| {
            super::assets::portrait_into_world(
                g,
                worlds,
                &place.owner,
                &character.system,
                id,
                worlds.now(),
            )
        });
        g.seat_library_character(
            seat,
            "GM",
            &place.character,
            &character.name,
            &character.attributes,
            &character.items,
            character.made_from.as_ref(),
            portrait.as_ref().map(|(n, label)| (*n, label.as_str())),
            &[],
            &[],
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)
mod tests {
    use super::*;

    fn item(definition: &str, inside: Vec<HeldItem>) -> HeldItem {
        HeldItem {
            definition: definition.into(),
            holder: "pack".into(),
            inside,
            ..HeldItem::default()
        }
    }

    /// What a library cannot hold of a bag is said, with what was in it.
    #[test]
    fn what_a_game_system_has_no_definition_for_is_left_behind_inside_a_bag_too() {
        let system = charming_rpg_dsl::load_sources(
            &[(
                "s.charmrpg",
                "system \"s\" {\n name = \"S\"\n version = \"1\"\n}\n\
                 entity_type \"item\" {}\n\
                 definition \"rope\" {\n type = item\n name = \"Rope\"\n}\n\
                 definition \"pack\" {\n type = item\n name = \"Pack\"\n}\n\
                 entity_type \"place\" {}\n\
                 scenario \"t\" {\n name = \"T\"\n system = s\n player = cave\n}\n\
                 entity \"cave\" {\n type = place\n name = \"Cave\"\n}\n",
            )],
            true,
        )
        .unwrap_or_else(|f| panic!("{}", f.render()));
        let mut said = Vec::new();
        let bag = item("pack", vec![item("rope", vec![]), item("ghost", vec![])]);
        let kept = known_items(bag, &system, None, &mut said).unwrap();
        assert_eq!(kept.inside.len(), 1);
        assert_eq!(said, ["ghost, in pack"]);

        let mut said = Vec::new();
        let gone = item("ghost", vec![item("rope", vec![])]);
        assert!(known_items(gone, &system, None, &mut said).is_none());
        assert_eq!(said, ["ghost", "rope, in ghost"]);
    }
}
