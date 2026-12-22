//! Every page each seat and the GM may ask for, kept and built afresh, to
//! compare (see Pages kept in docs/engine/ticks.md).

use charming_rpg_dsl::model::PlaceName;
use charming_rpg_engine::storage::Storage;
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{Game, Viewer};

/// Every page each seat and the GM may ask for, by what it is, as text.
pub fn every_page<S: Storage>(game: &Game<S>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut viewers = vec![Viewer::gm(None)];
    for seat in game.seats() {
        viewers.push(Viewer::player(game.world().playing(seat)));
    }
    let sheets = &game.definition().sheets;
    let in_turns: Vec<EntityId> = game
        .world()
        .time
        .turns
        .as_ref()
        .map(|t| t.slots.iter().map(|s| s.rolled_by).collect())
        .unwrap_or_default();
    for viewer in viewers {
        let mut page = |what: String, text: String| out.push((format!("{what} {viewer:?}"), text));
        let looking = viewer.character.into_iter().chain(game.seats());
        for id in looking {
            let Some(entity) = game.world().entity(id) else {
                continue;
            };
            for sheet in sheets {
                if game
                    .definition()
                    .is_a(&entity.entity_type, &sheet.subject_type)
                {
                    let model = game.sheet_for(&sheet.name, id, None, viewer);
                    page(
                        format!("sheet {} of {id:?}", sheet.name),
                        format!("{model:?}"),
                    );
                }
            }
            let place = game.place_of(PlaceName::Token, id, None, None, viewer);
            let form = game.form_of(id, place, viewer);
            page(format!("form of {id:?}"), format!("{form:?}"));
        }
        if let Some(character) = viewer.character {
            page(
                "actions".into(),
                format!("{:?}", game.actions_for(character)),
            );
            let seat = game.seat_actions(character);
            page("seat actions".into(), format!("{seat:?}"));
        }
        for map in game.maps_for(viewer) {
            let model = game.map_for(map.id, viewer);
            page(format!("map {:?}", map.id), format!("{model:?}"));
        }
        page(
            "turn order".into(),
            format!("{:?}", game.turn_forms(viewer)),
        );
        for id in &in_turns {
            let place = game.place_of(PlaceName::Turns, *id, None, None, viewer);
            let form = game.form_of(*id, place, viewer);
            page(format!("turn form of {id:?}"), format!("{form:?}"));
        }
    }
    out
}

/// Asks for every page, which may be kept, then for every page built
/// afresh, and holds them to being the same.
pub fn compare<S: Storage>(game: &Game<S>, step: &str, scenario: &str) {
    let kept = every_page(game);
    game.forget_pages();
    let fresh = every_page(game);
    assert_eq!(kept.len(), fresh.len(), "{scenario}, after {step}");
    for ((what, a), (_, b)) in kept.iter().zip(&fresh) {
        assert!(
            a == b,
            "{scenario}, after {step}: the {what} kept is not the page built afresh\nkept:   {a}\nafresh: {b}"
        );
    }
}
