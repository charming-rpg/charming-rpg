//! Sheets and their themes (see Sheets in docs/API.md).

use std::sync::Arc;

use super::Json;
use super::extract::{PathOf, Player, Queried, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use charming_rpg_dsl::model::PlaceName;
use charming_rpg_engine::Outcome;
use charming_rpg_engine::explain::{Explanation, NotExplained};
use charming_rpg_engine::sheet::{FormModel, PartModel, SheetModel};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Viewer};
use charming_rpg_storage::{Role, SqliteStorage};
use serde::{Deserialize, Serialize};

use super::play::{Named, found, seen_entity};
use super::{Answer, ApiError, NO_NAME, Sent, as_seat, blocking, viewer_of};
use crate::worlds::Worlds;

/// A page of a sheet of an entity, as the asker may see it: the first they
/// may open, for `GET .../sheet/{sheet}`.
pub(super) async fn first_page(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity, sheet),
        role,
        ..
    }: WorldRole<Player, (String, String, String)>,
) -> Answer<SheetModel> {
    page_of(worlds, headers, role, world, entity, sheet, None).await
}

pub(super) async fn page(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity, sheet, page),
        role,
        ..
    }: WorldRole<Player, (String, String, String, String)>,
) -> Answer<SheetModel> {
    page_of(worlds, headers, role, world, entity, sheet, Some(page)).await
}

async fn page_of(
    worlds: Arc<Worlds>,
    headers: HeaderMap,
    role: Role,
    world: String,
    entity: String,
    sheet: String,
    page: Option<String>,
) -> Answer<SheetModel> {
    let members = {
        let (w, id) = (Arc::clone(&worlds), world.clone());
        // A sheet is still worth showing without its players' names.
        blocking(move || {
            Ok(w.members(&id).unwrap_or_else(|e| {
                tracing::warn!("the members of world {id} could not be read: {e}");
                Vec::new()
            }))
        })
        .await?
    };
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let id = seen_entity(g, &entity, viewer)
            .ok_or_else(|| ApiError::not_found(format!("there is no `{entity}` you can see")))?;
        let mut model = g
            .sheet_for(&sheet, id, page.as_deref(), viewer)
            .map_err(ApiError::not_found)?;
        name_players(&mut model, &members);
        Ok(Json(model))
    })
    .await
}

/// Who plays each seat a sheet lists, as the server knows its members.
/// A member as everyone in the world reads them: by their name, and with
/// none, not by their provider's id, nor their email.
fn shown_name(member: &charming_rpg_storage::Member) -> String {
    member.name.clone().unwrap_or_else(|| NO_NAME.to_string())
}

fn name_players(model: &mut SheetModel, members: &[charming_rpg_storage::Member]) {
    fn walk(parts: &mut [PartModel], members: &[charming_rpg_storage::Member]) {
        for part in parts {
            match part {
                PartModel::Card { parts, .. } => walk(parts, members),
                PartModel::Seats { seats, .. } => {
                    for seat in seats {
                        seat.player = members
                            .iter()
                            .find(|m| m.character.is_some() && m.character == seat.key)
                            .map(shown_name);
                    }
                }
                _ => {}
            }
        }
    }
    for group in model.columns.iter_mut().flat_map(|c| &mut c.groups) {
        walk(&mut group.parts, members);
    }
}

/// How a value of a sheet was worked out, by its path. A form's value is
/// worked out in the place given, as it was drawn there.
pub(super) async fn explain(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity, sheet, at),
        role,
        ..
    }: WorldRole<Player, (String, String, String, String)>,
    Queried(query): Queried<PlaceQuery>,
) -> Answer<Explanation> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let none = || {
            ApiError::not_found(format!(
                "there is no value at `{at}` of sheet `{sheet}` you can see"
            ))
        };
        let id = seen_entity(g, &entity, viewer).ok_or_else(none)?;
        let place = match &query.place {
            Some(name) => Some(query.place_of(g, place_named(name)?, id, viewer)?),
            None => None,
        };
        g.explain_sheet_at(&sheet, id, &at, place.as_ref(), viewer)
            .map(Json)
            .map_err(|e| match e {
                NotExplained::NotFound => none(),
                NotExplained::Failed(m) => ApiError::unprocessable(m),
            })
    })
    .await
}

/// The most entities one request asks forms of.
pub const MAX_FORMS: usize = 200;

/// Who acts and what is done, for a place which asks (see Forms in
/// DSL.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlaceQuery {
    place: Option<String>,
    actor: Option<String>,
    action: Option<String>,
}

impl PlaceQuery {
    fn place_of(
        &self,
        g: &Game<SqliteStorage>,
        name: PlaceName,
        subject: charming_rpg_engine::world::EntityId,
        viewer: Viewer,
    ) -> Result<charming_rpg_engine::sheet::Place, ApiError> {
        let actor = match &self.actor {
            Some(a) => Some(seen_entity(g, a, viewer).ok_or_else(|| {
                ApiError::bad_request(format!("there is no `{a}` you can see to act"))
            })?),
            None => None,
        };
        if let Some(action) = &self.action {
            let game = g.definition();
            if game.action(action).is_none()
                && game.command(action).is_none()
                && !game.reactions.iter().any(|r| r.name == *action)
            {
                return Err(ApiError::bad_request(format!(
                    "there is no action, command or reaction `{action}`"
                )));
            }
        }
        Ok(g.place_of(name, subject, actor, self.action.clone(), viewer))
    }
}

/// A place of a world's entities: `option` is the character maker's, of
/// definitions, which a world does not draw.
fn place_named(name: &str) -> Result<PlaceName, ApiError> {
    let drawn = |p: &PlaceName| *p != PlaceName::Option;
    PlaceName::named(name).filter(drawn).ok_or_else(|| {
        let names: Vec<&str> = PlaceName::ALL
            .iter()
            .filter(|p| drawn(p))
            .map(|p| p.noun())
            .collect();
        ApiError::not_found(format!(
            "there is no place `{name}`; the places are {}",
            names.join(", ")
        ))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FormsQuery {
    /// The entities, by number or key, separated by commas. The turn order
    /// takes none: its forms are its slots'.
    entities: Option<String>,
    actor: Option<String>,
    action: Option<String>,
    /// The GM, seeing as this character's player does, as a table display
    /// does (see Windows in docs/page/gm-screen.md).
    #[serde(rename = "as")]
    looking_as: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Forms {
    forms: Vec<FormModel>,
}

/// The forms of entities in a place, as the asker may see them, for
/// `GET .../forms/{place}` (see Forms and Forms in docs/dsl/sheets.md). An entity
/// they cannot see is left out.
pub(super) async fn forms(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, place),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Queried(query): Queried<FormsQuery>,
) -> Answer<Forms> {
    let name = place_named(&place)?;
    let asked: Vec<String> = query
        .entities
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(String::from)
        .collect();
    if asked.len() > MAX_FORMS {
        return Err(ApiError::bad_request(format!(
            "ask for at most {MAX_FORMS} entities' forms at once, not {}",
            asked.len()
        )));
    }
    if name == PlaceName::Turns && !asked.is_empty() {
        return Err(ApiError::bad_request(
            "the turn order's forms are its slots'; leave out `entities`",
        ));
    }
    if query.looking_as.is_some() && role != Role::Gm {
        return Err(ApiError::forbidden("only the GM can look as a character"));
    }
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = match query.looking_as {
            Some(character) => {
                let named = match character.parse() {
                    Ok(id) => Named::Id(id),
                    Err(_) => Named::Key(character),
                };
                Viewer::gm_as(Some(found(g, named)?))
            }
            None => viewer_of(seat, role),
        };
        if name == PlaceName::Turns {
            return Ok(Json(Forms {
                forms: g.turn_forms(viewer),
            }));
        }
        let at = PlaceQuery {
            place: None,
            actor: query.actor,
            action: query.action,
        };
        let mut forms = Vec::new();
        for entity in &asked {
            let Some(id) = seen_entity(g, entity, viewer) else {
                continue;
            };
            let place = at.place_of(g, name, id, viewer)?;
            forms.extend(g.form_of(id, place, viewer).ok());
        }
        Ok(Json(Forms { forms }))
    })
    .await
}

/// A file of a shared theme, from the content folder, as art is: a picture
/// checked again, or a stylesheet kept to the sheets which use it (see
/// Themes in docs/dsl/sheets.md).
pub(super) async fn shared_theme_file(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    PathOf((theme, file)): PathOf<(String, String)>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    serve(worlds, headers, None, theme, file).await
}

/// A file of a game system's own theme.
pub(super) async fn system_theme_file(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    PathOf((system, file)): PathOf<(String, String)>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    serve(worlds, headers, Some(system), String::new(), file).await
}

/// A theme's file, checked each time by its stamp, as an author may change
/// it under the same name (see `web::checked`).
async fn serve(
    worlds: Arc<Worlds>,
    headers: HeaderMap,
    system: Option<String>,
    theme: String,
    file: String,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let (kind, text) =
        blocking(move || Ok(worlds.theme_file(system.as_deref(), &theme, &file)?)).await?;
    Ok(crate::web::checked(kind, text.into_bytes(), &headers))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Writing {
    value: String,
}

/// Writes what a character's player may write of it, e.g. its notes, as
/// its player or the GM (see Notes in docs/engine/sheets.md).
pub(super) async fn write(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity, attribute),
        role,
        ..
    }: WorldRole<Player, (String, String, String)>,
    Sent(writing): Sent<Writing>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let id = seen_entity(g, &entity, viewer)
            .ok_or_else(|| ApiError::not_found(format!("there is no `{entity}` you can see")))?;
        // Text which is not plain, or too long, is the writer's to put
        // right, not a right they lack.
        if let Some(Err(why)) = g.written_as(id, &attribute, &writing.value) {
            return Err(ApiError::bad_request(why));
        }
        // Refused by the game, it is answered as an action's refusal is
        let outcome = g.write_as_player(id, &attribute, Value::String(writing.value), viewer)?;
        Ok(Json(g.outcome_as(outcome, viewer)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Naming {
    name: String,
}

/// Renames a character, as the player of its seat or the GM: a scenario's
/// own character made its player's (see Rename an entity in ENGINE.md).
pub(super) async fn rename(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, entity),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(naming): Sent<Naming>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let id = seen_entity(g, &entity, viewer)
            .ok_or_else(|| ApiError::not_found(format!("there is no `{entity}` you can see")))?;
        let outcome = g.rename_as_player(id, &naming.name, viewer)?;
        Ok(Json(g.outcome_as(outcome, viewer)))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_with_no_name_is_not_named_by_their_id() {
        let mut member = charming_rpg_storage::Member {
            id: "CiQwOGE4Njg0Yi1kYjg4".into(),
            email: Some("ann@example.org".into()),
            name: None,
            role: charming_rpg_storage::Role::Player,
            creator: false,
            character: Some("uugh".into()),
        };
        assert_eq!(shown_name(&member), NO_NAME);
        member.name = Some("Ann".into());
        assert_eq!(shown_name(&member), "Ann");
    }
}
