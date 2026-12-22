//! Sites: places on a map which lead to other maps, going in and coming
//! out, and finding them (see Sites in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, FogChange, NewSite, SiteChange, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, p, read, rejected, world};

/// Why an edit was refused.
fn refused(outcome: Outcome) -> String {
    match outcome {
        Outcome::Halted { reason } | Outcome::Rejected { reason } => reason,
        other => panic!("not refused: {other:?}"),
    }
}

/// A region, the fens, with a town, a cave with no entry and an inn with no
/// positions on it, and a wall which hides the cave's cell from the start.
/// Mara and Bryn play; a wolf stands with them.
fn game(fog: &str, extra: &str) -> Game<MemoryStorage> {
    world(
        &format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
  space {{
    sense "sight" {{
      label = "Sight"
      light = true
    }}
  }}
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{
  attribute "WENT" {{
    type    = string
    default = ""
  }}
  attribute "CAME" {{
    type    = string
    default = ""
  }}
  attribute "GREETED" {{
    type    = number
    default = 0
  }}
  token {{
    sees "sight" {{}}
  }}
}}
rule "went_in" {{
  applies_to = being
  on         = engine.site_entered
  effect "set" {{
    attribute = self.WENT
    value     = "${{trigger.site}} to ${{trigger.to.name}} from ${{trigger.from.name}}"
  }}
}}
rule "came_out" {{
  applies_to = being
  on         = engine.site_left
  effect "set" {{
    attribute = self.CAME
    value     = "${{trigger.site}} to ${{trigger.to.name}}"
  }}
}}
map "fens" {{
  type    = place
  name    = "The Fens"
  grid    = "square"
  columns = 12
  rows    = 6
  scale   = 5
  fog     = "{fog}"
  wall {{
    points = [point(8, 0), point(8, 6)]
  }}
  site "millford" {{
    at    = point(2, 2)
    to    = entity.town
    icon  = "town"
    found = true
  }}
  site "cave" {{
    at = point(10, 2)
    to = entity.cave
  }}
  site "inn" {{
    at    = point(3, 3)
    to    = entity.inn
    label = "The Inn"
    note  = "Warm beds"
  }}
}}
map "town" {{
  type    = place
  name    = "Millford"
  grid    = "square"
  columns = 6
  rows    = 6
  scale   = 5
  entry {{
    from = entity.fens
    at   = point(1, 1)
  }}
  entry {{
    from = entity.cave
    at   = point(5, 5)
  }}
  region "gate" {{
    cells = [point(1, 1)]
  }}
  trigger "gate" {{
    where  = region.gate
    on     = "enter"
    repeat = "each"
    effect "change" {{
      attribute = trigger.entity.GREETED
      by        = 1
    }}
  }}
}}
map "cave" {{
  type    = place
  name    = "The Cave"
  grid    = "square"
  columns = 4
  rows    = 4
  scale   = 5
}}
map "inn" {{
  type = place
  name = "The Inn"
}}
entity "mara" {{
  type     = being
  name     = "Mara"
  location = fens
  at       = point(2, 2)
}}
entity "bryn" {{
  type     = being
  name     = "Bryn"
  location = fens
  at       = point(2, 2)
}}
entity "wolf" {{
  type     = being
  name     = "Wolf"
  location = fens
  at       = point(2, 2)
}}
scenario "t" {{
  name    = "T"
  system  = s
  players = [mara, bryn]
}}
{extra}
"#
        ),
        7,
    )
}

fn map_of(game: &Game<MemoryStorage>, who: EntityId) -> String {
    let map = game.world().map_of(game.definition(), who).unwrap();
    game.name(map)
}

fn site_names(game: &Game<MemoryStorage>, map: EntityId, viewer: Viewer) -> Vec<String> {
    let model = game.map_for(map, viewer).unwrap().unwrap();
    model.sites.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn a_player_goes_in_with_the_party_and_comes_out_on_the_same_cell() {
    let mut game = game("off", "");
    let (fens, mara, bryn, wolf) = (
        id(&game, "fens"),
        id(&game, "mara"),
        id(&game, "bryn"),
        id(&game, "wolf"),
    );
    accepted(
        game.go_in(fens, "millford", Some(mara), Answerer::Player)
            .unwrap(),
    );
    // Mara and Bryn, the characters in seats on her cell, and not the wolf.
    assert_eq!(map_of(&game, mara), "Millford");
    assert_eq!(map_of(&game, bryn), "Millford");
    assert_eq!(map_of(&game, wolf), "The Fens");
    // At the town's entry, or the nearest free cell to it.
    assert_eq!(game.world().position(mara), Some(p(1, 1)));
    assert!(game.world().position(bryn).is_some());
    // Each is sent the event, after the arrival's trigger fired.
    assert_eq!(
        read(&game, "mara", "WENT"),
        Value::String("millford to Millford from The Fens".into())
    );
    assert_eq!(
        read(&game, "bryn", "WENT"),
        Value::String("millford to Millford from The Fens".into())
    );
    assert_eq!(read(&game, "mara", "GREETED"), Value::whole(1));
    // On the Timeline, as one going in, by Mara.
    let timeline = game.timeline().unwrap();
    let went = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::SiteEntered { .. }))
        .unwrap();
    assert_eq!(went.target, Some(mara));
    assert!(
        game.entry_text(went, false)
            .contains("went into Millford by site millford of The Fens, with Bryn"),
        "{}",
        game.entry_text(went, false)
    );
    let log = game.event_log().join("\n");
    assert!(log.contains("Mara went into Millford, with Bryn."), "{log}");

    // Coming out, from the entry, to the site's cell.
    let place = Edit::Place {
        entity: bryn,
        map: None,
        at: p(1, 1),
        facing: None,
    };
    accepted(game.edit(place, None).unwrap());
    accepted(game.come_out(mara, Answerer::Player).unwrap());
    assert_eq!(map_of(&game, mara), "The Fens");
    assert_eq!(map_of(&game, bryn), "The Fens");
    assert_eq!(game.world().position(mara), Some(p(2, 2)));
    assert_eq!(game.world().position(bryn), Some(p(2, 2)));
    assert_eq!(
        read(&game, "mara", "CAME"),
        Value::String("millford to The Fens".into())
    );
}

#[test]
fn a_player_must_stand_on_the_site_and_on_an_entry() {
    let mut game = game("off", "");
    let (fens, mara) = (id(&game, "fens"), id(&game, "mara"));
    let place = Edit::Place {
        entity: mara,
        map: None,
        at: p(5, 5),
        facing: None,
    };
    accepted(game.edit(place, None).unwrap());
    let why = rejected(
        game.go_in(fens, "millford", Some(mara), Answerer::Player)
            .unwrap(),
    );
    assert!(why.contains("Mara is not standing on Millford"), "{why}");
    // The GM's Go in takes everyone on the cell, the wolf too.
    accepted(game.go_in(fens, "millford", None, Answerer::Gm).unwrap());
    assert_eq!(map_of(&game, id(&game, "wolf")), "Millford");
    assert_eq!(map_of(&game, mara), "The Fens");
    // Bryn, away from the entry, cannot come out; the GM can take him.
    let bryn = id(&game, "bryn");
    let place = Edit::Place {
        entity: bryn,
        map: None,
        at: p(4, 4),
        facing: None,
    };
    accepted(game.edit(place, None).unwrap());
    let why = rejected(game.come_out(bryn, Answerer::Player).unwrap());
    assert!(
        why.contains("not standing where Millford is entered"),
        "{why}"
    );
    accepted(game.come_out(bryn, Answerer::Gm).unwrap());
    assert_eq!(game.world().position(bryn), Some(p(2, 2)));
}

#[test]
fn an_entry_from_another_map_is_not_a_way_out() {
    let mut game = game("off", "");
    let (fens, town, bryn) = (id(&game, "fens"), id(&game, "town"), id(&game, "bryn"));
    accepted(game.go_in(fens, "millford", None, Answerer::Gm).unwrap());
    // Millford's entry from the cave is the way in from there, so it is not
    // marked as the way out to the fens, and a player cannot come out on it
    let model = game
        .map_for(town, Viewer::player(Some(bryn)))
        .unwrap()
        .unwrap();
    assert_eq!(model.way_out.as_deref(), Some("The Fens"));
    assert_eq!(model.way_out_at, vec![p(1, 1)]);
    let place = Edit::Place {
        entity: bryn,
        map: None,
        at: p(5, 5),
        facing: None,
    };
    accepted(game.edit(place, None).unwrap());
    let why = rejected(game.come_out(bryn, Answerer::Player).unwrap());
    assert!(
        why.contains("not standing where Millford is entered"),
        "{why}"
    );
}

#[test]
fn a_map_with_no_entry_places_them_in_the_middle_and_one_with_no_positions_holds_them() {
    let mut game = game("off", "");
    let (fens, mara, bryn) = (id(&game, "fens"), id(&game, "mara"), id(&game, "bryn"));
    let place = |game: &mut Game<MemoryStorage>, entity, x, y| {
        let edit = Edit::Place {
            entity,
            map: None,
            at: p(x, y),
            facing: None,
        };
        accepted(game.edit(edit, None).unwrap());
    };
    place(&mut game, mara, 10, 2);
    accepted(game.go_in(fens, "cave", Some(mara), Answerer::Gm).unwrap());
    assert_eq!(map_of(&game, mara), "The Cave");
    // Nothing else stands there, so the middle of the map: the party is placed
    // as Bring everyone here places it (see Placing on a map in docs/engine/maps.md).
    assert_eq!(game.world().position(mara), Some(p(2, 2)));
    // A map with no positions holds them, and is left from anywhere in it.
    place(&mut game, bryn, 3, 3);
    accepted(
        game.go_in(fens, "inn", Some(bryn), Answerer::Player)
            .unwrap(),
    );
    assert_eq!(map_of(&game, bryn), "The Inn");
    accepted(game.come_out(bryn, Answerer::Player).unwrap());
    assert_eq!(game.world().position(bryn), Some(p(3, 3)));
}

#[test]
fn a_site_is_sent_to_a_player_once_found_and_never_where_it_leads() {
    let mut game = game("manual", "");
    let (fens, mara) = (id(&game, "fens"), id(&game, "mara"));
    let player = Viewer::player(Some(mara));
    // Millford is found from the start; the inn and cave are not.
    assert_eq!(site_names(&game, fens, player), vec!["millford"]);
    let model = game.map_for(fens, player).unwrap().unwrap();
    assert_eq!(model.sites[0].to, None);
    assert_eq!(model.sites[0].label, "Millford");
    // The GM sees all, with where each leads.
    let gm = game.map_for(fens, Viewer::gm(None)).unwrap().unwrap();
    assert_eq!(gm.sites.len(), 3);
    assert_eq!(gm.sites[2].label, "The Inn");
    assert_eq!(gm.sites[2].note.as_deref(), Some("Warm beds"));
    assert_eq!(gm.sites[1].to, Some(id(&game, "cave")));
    // Revealing the inn's cell finds it.
    let reveal = Edit::Fog {
        map: fens,
        change: FogChange::Cells {
            cells: vec![p(3, 3)],
            revealed: true,
        },
    };
    accepted(game.edit(reveal, None).unwrap());
    assert_eq!(site_names(&game, fens, player), vec!["millford", "inn"]);
    // Going into one not found is refused as if it were not there.
    let why = rejected(
        game.go_in(fens, "cave", Some(mara), Answerer::Player)
            .unwrap(),
    );
    assert!(why.contains("has no site `cave`"), "{why}");
}

#[test]
fn a_site_is_found_by_sight_and_stays_found() {
    let mut game = game("sight", "");
    let (fens, mara) = (id(&game, "fens"), id(&game, "mara"));
    let player = Viewer::player(Some(mara));
    // The wall hides the cave; the inn is in sight.
    assert_eq!(site_names(&game, fens, player), vec!["millford", "inn"]);
    // The GM is told which the party knows, to draw the rest faint
    let known = |game: &Game<MemoryStorage>| -> Vec<(String, bool)> {
        let map = game.map_for(fens, Viewer::gm(None)).unwrap().unwrap();
        map.sites
            .iter()
            .map(|s| (s.name.clone(), s.known.unwrap()))
            .collect()
    };
    let named = |list: &[(&str, bool)]| -> Vec<(String, bool)> {
        list.iter().map(|(n, k)| ((*n).to_string(), *k)).collect()
    };
    assert_eq!(
        known(&game),
        named(&[("millford", true), ("cave", false), ("inn", true)])
    );
    let step = |game: &mut Game<MemoryStorage>, x, y| {
        let edit = Edit::Place {
            entity: mara,
            map: None,
            at: p(x, y),
            facing: None,
        };
        accepted(game.edit(edit, None).unwrap());
    };
    step(&mut game, 9, 2);
    assert_eq!(
        site_names(&game, fens, player),
        vec!["millford", "cave", "inn"]
    );
    let found: Vec<_> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::SiteFound { site, .. } => Some(site.clone()),
            _ => None,
        })
        .collect();
    // Each seat sees for itself here: both found the inn, and Mara the cave.
    assert_eq!(found, vec!["inn", "inn", "cave"]);
    assert_eq!(
        known(&game),
        named(&[("millford", true), ("cave", true), ("inn", true)])
    );
    // Back behind the wall, it is still found.
    step(&mut game, 2, 2);
    assert_eq!(
        site_names(&game, fens, player),
        vec!["millford", "cave", "inn"]
    );
}

fn new_site(to: EntityId) -> NewSite {
    NewSite {
        at: p(5, 1),
        to,
        icon: Some("ruin".into()),
        label: Some("Old Tower".into()),
        note: None,
        found: false,
        visible: false,
    }
}

/// A map has at most 200 sites: the GM's 201st is refused, and one set in
/// place of another is not counted twice.
#[test]
fn a_map_has_at_most_200_sites() {
    let sites: String = (0..200)
        .map(|i| {
            format!(
                "  site \"s{i}\" {{\n    at = point({}, {})\n    to = entity.town\n  }}\n",
                i % 20,
                i / 20
            )
        })
        .collect();
    let extra = format!(
        "map \"plain\" {{\n  type = place\n  name = \"Plain\"\n  grid = \"square\"\n  columns = 20\n  rows = 12\n  scale = 5\n{sites}}}\n"
    );
    let mut game = game("off", &extra);
    let (plain, town) = (id(&game, "plain"), id(&game, "town"));
    let site = |name: &str, change| Edit::Site {
        map: plain,
        site: name.into(),
        change,
    };
    let mut one = new_site(town);
    one.at = p(5, 11);
    let why = refused(
        game.edit(site("s201", SiteChange::Add(one.clone())), None)
            .unwrap(),
    );
    assert_eq!(why, "a map can have at most 200 sites");
    // Setting one in place is not another
    one.at = p(0, 0);
    accepted(game.edit(site("s0", SiteChange::Set(one)), None).unwrap());
    // Removing one makes room
    accepted(game.edit(site("s1", SiteChange::Remove), None).unwrap());
    let mut again = new_site(town);
    again.at = p(5, 11);
    accepted(
        game.edit(site("s201", SiteChange::Add(again)), None)
            .unwrap(),
    );
}

#[test]
fn the_gm_adds_hides_shows_finds_moves_and_removes_a_site() {
    let mut game = game("manual", "");
    let (fens, cave, mara) = (id(&game, "fens"), id(&game, "cave"), id(&game, "mara"));
    let player = Viewer::player(Some(mara));
    let site = |change| Edit::Site {
        map: fens,
        site: "tower".into(),
        change,
    };
    let version = |game: &Game<MemoryStorage>| game.world().maps[&fens].version;
    let before = version(&game);
    accepted(
        game.edit(site(SiteChange::Add(new_site(cave))), None)
            .unwrap(),
    );
    // Hidden, so the players are told nothing, not even that the map changed.
    assert_eq!(version(&game), before);
    accepted(
        game.edit(site(SiteChange::Found { found: true }), None)
            .unwrap(),
    );
    assert_eq!(site_names(&game, fens, player), vec!["millford"]);
    accepted(
        game.edit(site(SiteChange::Show { visible: true }), None)
            .unwrap(),
    );
    assert!(version(&game) > before);
    assert_eq!(site_names(&game, fens, player), vec!["millford", "tower"]);
    accepted(
        game.edit(site(SiteChange::Move { at: p(6, 1) }), None)
            .unwrap(),
    );
    let model = game.map_for(fens, player).unwrap().unwrap();
    assert_eq!(model.sites[1].at.0, p(6, 1));
    // Not on another's cell, nor to its own map, nor twice.
    let why = refused(
        game.edit(site(SiteChange::Move { at: p(2, 2) }), None)
            .unwrap(),
    );
    assert!(
        why.contains("site `millford` is on that cell already"),
        "{why}"
    );
    let mut own = new_site(fens);
    own.at = p(7, 4);
    let why = refused(
        game.edit(
            Edit::Site {
                map: fens,
                site: "loop".into(),
                change: SiteChange::Add(own),
            },
            None,
        )
        .unwrap(),
    );
    assert!(why.contains("cannot lead to its own map"), "{why}");
    let why = refused(
        game.edit(site(SiteChange::Add(new_site(cave))), None)
            .unwrap(),
    );
    assert!(why.contains("already has a site `tower`"), "{why}");
    // One Undo takes back each.
    accepted(game.edit(site(SiteChange::Remove), None).unwrap());
    assert_eq!(site_names(&game, fens, player), vec!["millford"]);
    let last = game.undoable().unwrap()[0].tick;
    accepted(game.undo(last).unwrap());
    assert_eq!(site_names(&game, fens, player), vec!["millford", "tower"]);
    // The map written back keeps it.
    let hcl = game.map_hcl(fens).unwrap();
    assert!(hcl.contains("site \"tower\""), "{hcl}");
    assert!(hcl.contains("to    = cave"), "{hcl}");
}
