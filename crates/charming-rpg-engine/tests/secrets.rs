//! What a player is told in words and numbers, on a map with fog: nothing it
//! says may hold what they cannot see (see Who sees what in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::maps::Drawing;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, Input};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{id, p, world};

const GAME: &str = r##"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }

  turns {
    mode = "encounter"
    from = being
    roll "initiative" {
      dice = "1d20"
    }
  }

  space {
    unit  = "foot"
    units = "feet"
    sense "sight" {
      label = "Sight"
    }
    sense "heat" {
      label = "Heat vision"
    }
  }
}

event "round_passes" {}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "FOE" {
    type    = entity_type.being
    default = null
  }
  attribute "LOUD" {
    type    = bool
    default = false
  }
  attribute "PURSE" {
    type    = number
    default = 100
  }
  attribute "HOT" {
    type    = bool
    default = false
  }
  token {
    sees "sight" {
    }
    sees "heat" {
      when = self.HOT
    }
  }
}

action "hail" {
  label = "Hail ${entity.imp.name}"
  actor = being
  free  = true
  require {
    condition = self == entity.imp
    reason    = "${entity.imp.name} watches you."
  }
}

action "rest" {
  label = "Rest"
  actor = being
  free  = true
  effect "request_time" {
    amount = 1
    reason = "${entity.imp.name} waits"
  }
}

function "dear" {
  param "cell" {}
  value = contains(regions_at(param.cell), region.vaultzone) ? 3 : 1
}

action "sneak" {
  label = "Sneak"
  actor = being
  input "route" {
    path {
      cost = contains(regions_at(each.to), region.vaultzone) ? 2 * each.distance : each.distance
    }
  }
}

action "slink" {
  label = "Slink"
  actor = being
  input "route" {
    path {
      cost = dear(each.to) * each.distance
    }
  }
}

action "wade" {
  label = "Wade"
  actor = being
  input "route" {
    path {
      cost = contains(each.terrain, "lava") ? 100 : each.distance
    }
  }
}

action "seek" {
  label = "Seek"
  actor = being
  input "route" {
    path {
      cost = distance(each.to, point(10, 2)) > 20 ? 2 : 1
    }
  }
}

action "trudge" {
  label = "Trudge"
  actor = being
  input "route" {
    path {
      cost = contains(each.terrain, "mud") ? 2 * each.distance : each.distance
    }
  }
}

action "amble" {
  label = "Amble"
  actor = being
  input "route" {
    path {
      cost = distance(each.to, point(2, 2)) > 20 ? 2 : 1
    }
  }
}

entity_type "post" {
  token {
    blocks = default(distance(self, entity.imp), 99) < 12
  }
}

action "lob" {
  label = "Lob"
  actor = being
  when  = self.position != null
  input "where" {
    area {
      shape = circle(entity.imp, 10)
      range = 100
    }
  }
}

action "toss" {
  label = "Toss"
  actor = being
  when  = self.position != null
  input "where" {
    point {
      from  = entity.imp
      range = distance(self, entity.imp)
    }
  }
}

action "fight" {
  label = "Fight"
  actor = being
  free  = true
  effect "start_encounter" {}
}

action "stride" {
  label = "Stride"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      cost = default(distance(each.to, self.FOE), 0) > 20 ? 2 * each.distance : each.distance
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
    spends = self.PURSE
  }
}

action "creep" {
  label = "Creep"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = distance(self, entity.imp)
      cost  = distance(each.to, entity.imp) + length(contents(self.map))
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

action "beckon" {
  label = "Beckon"
  actor = being
  free  = true
  effect "set" {
    attribute = self.LOUD
    value     = true
  }
  effect "walk" {
    entity = self
    path   = [point(2, 1)]
  }
}

reaction "spring" {
  actor = being
  on    = engine.moved
  when  = self != trigger.target && trigger.target.LOUD
  label = "Will ${self.name} spring?"
  unseen = true
}

status "ember" {
  applies_to = being
  label      = "Ember"
}

action "muddle" {
  label = "Muddle"
  actor = being
  free  = true
  effect "set" {
    attribute = self.PURSE
    value     = self.FOE.FOE.PURSE + 1
  }
}

panel "log" {
  kind = "log"
}

view "play" {
  subject = viewer
  panels  = [log]
}

scenario "t" {
  name    = "T"
  system  = s
  players = [red, imp]
  gm      = "manual"
}

map "hall" {
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 14
  rows    = 6
  scale   = 5
  fog     = "sight"
  wall {
    points = [point(7, 0), point(7, 6)]
  }
  wall {
    points = [point(3, 0), point(3, 1)]
    stops  = ["heat"]
  }
  wall {
    points = [point(1, 4), point(2, 4)]
  }
  wall {
    points = [point(5, 1), point(9, 4)]
  }
  layer "plan" {
    mark {
      at   = point(2, 2)
      text = "Nearnote"
    }
  }
  terrain "mud" {
    cells = [point(3, 3)]
  }
  terrain "lava" {
    cells = [point(10, 3)]
  }
  region "vaultzone" {
    cells   = [point(2, 2)]
    visible = false
  }
}

entity "red" {
  type     = being
  name     = "Red"
  location = hall
  at       = point(1, 1)
  FOE      = entity.imp
}

entity "post" {
  type     = post
  name     = "Post"
  location = hall
  at       = point(6, 1)
}

entity "imp" {
  type     = being
  name     = "Impling"
  location = hall
  at       = point(10, 2)
  HOT      = true
}
"##;

fn red(game: &Game<MemoryStorage>) -> Viewer {
    Viewer::player(Some(id(game, "red")))
}

fn submit(game: &mut Game<MemoryStorage>, who: &str, action: &str) -> Outcome {
    let character = Some(id(game, who));
    let inputs = Default::default();
    game.submit_as(character, action, &inputs, Answerer::Player)
        .unwrap()
}

/// Whatever Red is told of the world, as text.
fn all_red_is_told(game: &Game<MemoryStorage>) -> String {
    let viewer = red(game);
    let summary = serde_json::to_string(&game.summary_as(viewer)).unwrap();
    let actions = serde_json::to_string(&game.actions_for(id(game, "red"))).unwrap();
    format!("{summary}\n{actions}")
}

#[test]
fn an_action_names_only_what_its_character_sees() {
    let game = world(GAME, 1);
    let actions = game.actions_for(id(&game, "red"));
    let hail = actions.iter().find(|a| a.action == "hail").unwrap();
    assert_eq!(hail.label, "Hail Something");
    assert_eq!(
        hail.unavailable.as_deref(),
        Some("Something unseen watches you.")
    );
    let text = all_red_is_told(&game);
    assert!(!text.contains("Impling"), "{text}");
}

#[test]
fn an_action_refused_names_only_what_its_character_sees() {
    let mut game = world(GAME, 1);
    let outcome = submit(&mut game, "red", "hail");
    let Outcome::Rejected { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(reason, "Something unseen watches you.");
    // The Timeline keeps what it always kept.
    assert_eq!(
        game.render(game.timeline().unwrap().last().map(rejected).unwrap()),
        "Impling watches you."
    );
    // The GM acting for Red is told all of it.
    let by = Some(id(&game, "red"));
    let as_gm = game
        .submit_as(by, "hail", &Default::default(), Answerer::Gm)
        .unwrap();
    assert!(format!("{as_gm:?}").contains("Impling watches you."));
}

fn rejected(
    entry: &charming_rpg_engine::timeline::Entry,
) -> &Vec<charming_rpg_engine::timeline::Segment> {
    match &entry.kind {
        charming_rpg_engine::timeline::EntryKind::RejectedAction { reason, .. } => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_prompt_is_read_by_each_viewer_as_they_may_read_it() {
    let mut game = world(GAME, 1);
    let outcome = submit(&mut game, "red", "beckon");
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let viewer = red(&game);
    let told = game.outcome_as(outcome.clone(), viewer);
    let Outcome::Waiting { question } = &told else {
        panic!("{told:?}");
    };
    assert_eq!(question, "Waiting for Something: Will Something spring?");
    let summary = game.summary_as(viewer);
    let prompt = summary.prompt.as_ref().unwrap();
    assert_eq!(prompt.question, "Will Something spring?");
    assert_eq!(
        prompt.waiting,
        "Waiting for Something: Will Something spring?"
    );
    // An entry named "Something" carries nothing else to know it by.
    assert_eq!(prompt.actor, None);
    assert_eq!(prompt.reaction, "");
    let text = all_red_is_told(&game);
    assert!(!text.contains("Impling"), "{text}");
    assert!(!text.contains("spring\""), "{text}");
    // A refusal while it waits says the same.
    let refused = submit(&mut game, "red", "rest");
    assert!(!format!("{refused:?}").contains("Impling"), "{refused:?}");
    // So does a chapter's event refused as it waits, told to a keeper who is
    // a player, though the engine refuses it in the GM's words
    let refused = game.run_chapter_event().unwrap();
    assert!(format!("{refused:?}").contains("Impling"), "{refused:?}");
    let told = game.outcome_as(refused, viewer);
    assert_eq!(
        told,
        Outcome::Rejected {
            reason: "Waiting for Something: Will Something spring?".into()
        }
    );

    // Who it is for, and the GM, read it all.
    let imp = id(&game, "imp");
    for viewer in [Viewer::player(Some(imp)), Viewer::gm(None)] {
        let summary = game.summary_as(viewer);
        let prompt = summary.prompt.as_ref().unwrap();
        assert_eq!(prompt.question, "Will Impling spring?");
        assert_eq!(prompt.actor, Some(imp));
        assert_eq!(prompt.reaction, "spring");
    }
    let told = game.outcome_as(outcome, Viewer::gm(None));
    assert!(!format!("{told:?}").contains("Something"), "{told:?}");
}

#[test]
fn the_gm_answering_for_something_unseen_is_logged_as_something() {
    let mut game = world(GAME, 1);
    submit(&mut game, "red", "beckon");
    game.answer(true, Answerer::Gm).unwrap();
    let log = game.event_log_since_restart_for(red(&game)).join("\n");
    assert!(
        log.contains("(GM answered yes for Something: a reaction)"),
        "{log}"
    );
    assert!(!log.contains("spring"), "{log}");
    let log = game
        .event_log_since_restart_for(Viewer::gm(None))
        .join("\n");
    assert!(
        log.contains("(GM answered yes for Impling: Will Impling spring)"),
        "{log}"
    );
}

#[test]
fn a_request_for_time_names_only_what_the_viewer_sees() {
    let mut game = world(GAME, 1);
    submit(&mut game, "red", "rest");
    let request = game.summary_as(red(&game)).time_request.unwrap();
    assert_eq!(request.reasons, ["Something unseen waits", "Rest"]);
    let request = game.summary_as(Viewer::gm(None)).time_request.unwrap();
    assert_eq!(request.reasons, ["Impling waits", "Rest"]);
}

#[test]
fn a_request_for_time_names_who_asked_only_as_the_viewer_sees() {
    let mut game = world(GAME, 1);
    submit(&mut game, "red", "rest");
    submit(&mut game, "imp", "rest");
    // Red asked, and was told so; Red cannot see who else did
    let request = game.summary_as(red(&game)).time_request.unwrap();
    assert_eq!(request.asked_by, ["Red"]);
    assert!(request.yours);
    // The GM is told every one who asked, in turn, and is none of them
    let request = game.summary_as(Viewer::gm(None)).time_request.unwrap();
    assert_eq!(request.asked_by, ["Red", "Impling"]);
    assert!(!request.yours);
    // Nothing of the one unseen is in what Red is told
    let told = format!("{:?}", game.summary_as(red(&game)).time_request);
    assert!(!told.contains("Impling"), "{told}");
}

#[test]
fn turn_order_shows_an_unseen_creature_with_nothing_to_know_it_by() {
    let (mut hidden_first, mut red_first) = (false, false);
    for seed in 1..20 {
        let mut game = world(GAME, seed);
        submit(&mut game, "red", "fight");
        let (red_id, imp) = (id(&game, "red"), id(&game, "imp"));
        let turns = game.summary_as(red(&game)).turns.unwrap();
        // A slot is shown, in plain words, not "Something", the word the
        // Event Log has for it
        assert_eq!(turns.order.len(), 2);
        assert!(turns.order.contains(&"An unseen creature".to_string()));
        assert!(!turns.order.contains(&"Something".to_string()));
        assert!(!turns.order.contains(&"Impling".to_string()));
        assert!(!turns.who.contains(&imp));
        // Who can see it is told who it is.
        let all = game.summary_as(Viewer::gm(None)).turns.unwrap();
        assert!(all.order.contains(&"Impling".to_string()));
        if game.turn_of() == [imp] {
            hidden_first = true;
            assert!(turns.who.is_empty());
            assert_eq!(all.who, [imp]);
            let refused = submit(&mut game, "red", "beckon");
            let Outcome::Rejected { reason } = refused else {
                panic!("{refused:?}");
            };
            // The GM answers by hand, so is asked to allow it
            assert_eq!(
                reason,
                "It is not your turn. It is an unseen creature's. The GM is asked to allow it."
            );
        } else {
            red_first = true;
            assert_eq!(turns.who, [red_id]);
        }
    }
    assert!(hidden_first && red_first);
}

/// What Red is told of going anywhere, and of going to a cell, as text.
fn routes_red_is_told(game: &Game<MemoryStorage>) -> String {
    let (mover, viewer) = (id(game, "red"), red(game));
    let mut out = String::new();
    for action in ["stride", "creep"] {
        let reach = game.reach_for(mover, action, viewer).unwrap().unwrap();
        out.push_str(&serde_json::to_string(&reach).unwrap());
    }
    for action in ["lob", "toss"] {
        let cells = game
            .choices(mover, action, viewer, &Default::default())
            .unwrap();
        out.push_str(&format!("{cells:?}"));
    }
    let area = game
        .area_for(mover, "lob", p(2, 2), viewer, &Default::default())
        .unwrap();
    let map = game.map_for(id(game, "hall"), viewer).unwrap().unwrap();
    let tokens = serde_json::to_string(&map.tokens).unwrap();
    let warned = game.free_move_warnings(mover, p(6, 5), viewer).unwrap();
    format!("{out}{area:?}{tokens}{warned:?}")
}

fn gm_moves(game: &mut Game<MemoryStorage>, key: &str, at: Point) {
    let edit = Edit::Place {
        entity: id(game, key),
        map: None,
        at,
        facing: None,
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

#[test]
fn a_route_says_nothing_of_where_something_unseen_stands() {
    let mut game = world(GAME, 1);
    let before = routes_red_is_told(&game);
    assert!(before.contains("\"cost\""), "{before}");
    gm_moves(&mut game, "imp", p(8, 1));
    assert_eq!(routes_red_is_told(&game), before);
    gm_moves(&mut game, "imp", p(13, 5));
    assert_eq!(routes_red_is_told(&game), before);
    // Nor whether it is on the map at all.
    let off = Edit::Unplace {
        entity: id(&game, "imp"),
    };
    let outcome = game.edit(off, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(routes_red_is_told(&game), before);
    // The GM is told it all.
    let gm = Viewer::gm(Some(id(&game, "red")));
    assert!(game.reach(id(&game, "red"), "stride", gm).is_ok());
}

#[test]
fn a_walk_costs_what_it_costs_and_says_no_more_of_why() {
    let mut game = world(GAME, 1);
    let red_id = id(&game, "red");
    let route = |to: Vec<Point>| {
        std::collections::BTreeMap::from([(
            "route".to_string(),
            Input::Path {
                path: to,
                version: None,
            },
        )])
    };
    let reach = game.reach(red_id, "stride", red(&game)).unwrap().unwrap();
    assert_eq!(reach.cells[&p(2, 1)].cost.to_string(), "5");
    // The real walk pays double, as the Impling is far off.
    let inputs = route(vec![p(2, 1)]);
    let outcome = game
        .submit_as(Some(red_id), "stride", &inputs, Answerer::Player)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().position(red_id), Some(p(2, 1)));
    let purse = game.attribute(red_id, "PURSE").unwrap();
    assert_eq!(purse, charming_rpg_engine::world::Value::whole(90));
    let told = format!("{outcome:?}{}", all_red_is_told(&game));
    assert!(!told.contains("Impling"), "{told}");
}

#[test]
fn a_plan_names_nothing_the_viewer_cannot_know() {
    let game = world(GAME, 1);
    let actions = game.actions_for(id(&game, "red"));
    let wants = |name: &str| {
        let action = actions.iter().find(|a| a.action == name).unwrap();
        action.wants.values().next().unwrap().clone()
    };
    for hidden in ["sneak", "slink", "wade", "seek"] {
        let wanted = wants(hidden);
        assert!(wanted.server && wanted.plan.is_none(), "{hidden}");
    }
    // What names only what is known goes to the browser.
    for known in ["trudge", "amble"] {
        let wanted = wants(known);
        assert!(!wanted.server && wanted.plan.is_some(), "{known}");
    }
    let text = serde_json::to_string(&actions).unwrap();
    for secret in ["vaultzone", "lava"] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    // The server still answers for them, with no more than a result.
    let reach = game
        .reach_for(id(&game, "red"), "sneak", red(&game))
        .unwrap()
        .unwrap();
    assert!(!serde_json::to_string(&reach).unwrap().contains("vaultzone"));
}

fn map_for_red(game: &Game<MemoryStorage>) -> charming_rpg_engine::MapModel {
    game.map_for(id(game, "hall"), red(game)).unwrap().unwrap()
}

#[test]
fn a_map_names_no_sense_the_viewer_does_not_have() {
    let game = world(GAME, 1);
    let text = serde_json::to_string(&map_for_red(&game).walls).unwrap();
    assert!(text.contains("\"stops\":[]"), "{text}");
    assert!(!text.contains("heat"), "{text}");
    // The GM is told.
    let hall = id(&game, "hall");
    let gm = game.map_for(hall, Viewer::gm(None)).unwrap().unwrap();
    assert!(serde_json::to_string(&gm.walls).unwrap().contains("heat"));
}

/// The game with more behind the wall, and on a layer nobody may see.
fn with_more_hidden() -> String {
    let more = r#"  wall {
    points = [point(12, 0), point(12, 6)]
  }
  layer "secrets" {
    visible = false
    mark {
      at   = point(3, 3)
      text = "Pittrap"
    }
    mark {
      at   = point(4, 3)
      text = "Pittrap"
    }
  }
  wall {"#;
    GAME.replacen("  wall {", more, 1)
}

#[test]
fn numbers_on_a_map_do_not_count_what_is_hidden() {
    let (plain, more) = (world(GAME, 1), world(&with_more_hidden(), 1));
    let (plain, more) = (map_for_red(&plain), map_for_red(&more));
    let ids = |walls: &[charming_rpg_engine::WallModel]| {
        let mut ids: Vec<u64> = walls.iter().map(|w| w.id).collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&plain.walls), ids(&more.walls));
    assert!(plain.walls.len() >= 2);
    let marks = |m: &charming_rpg_engine::MapModel| m.layers[0].marks[0].id;
    assert_eq!(marks(&plain), marks(&more));
    // A number too big for a browser to read exactly would be no use.
    assert!(plain.walls.iter().all(|w| w.id < (1 << 53)));
}

fn drawing(kind: &str, secret: bool) -> Drawing {
    let at = charming_rpg_engine::At(p(1, 1));
    Drawing {
        id: 0,
        author: None,
        kind: kind.to_string(),
        points: vec![at, charming_rpg_engine::At(p(2, 2))],
        text: None,
        color: None,
        secret,
    }
}

#[test]
fn a_drawing_number_counts_nothing_and_still_removes_it() {
    let mut plain = world(GAME, 1);
    let mut more = world(GAME, 1);
    let hall = id(&plain, "hall");
    let gm = Viewer::gm(None);
    more.draw(hall, drawing("box", true), gm).unwrap().unwrap();
    let viewer = red(&plain);
    let one = plain.draw(hall, drawing("line", false), viewer);
    let two = more.draw(hall, drawing("line", false), viewer);
    let (one, two) = (one.unwrap().unwrap(), two.unwrap().unwrap());
    assert_eq!(one, two);
    let shown = map_for_red(&more).drawings;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].id, two);
    // Its author takes it away by that number.
    assert_eq!(more.rub_out(hall, two, viewer).unwrap(), Some(true));
    assert!(map_for_red(&more).drawings.is_empty());
    // The GM's is the GM's, by the number the GM is sent.
    let secret = more.map_for(hall, gm).unwrap().unwrap().drawings[0].id;
    assert_eq!(more.rub_out(hall, secret, viewer).unwrap(), None);
    assert_eq!(more.rub_out(hall, secret, gm).unwrap(), Some(true));
}

#[test]
fn the_gm_edits_by_the_numbers_it_is_sent_also_looking_as_someone() {
    let mut game = world(GAME, 1);
    let hall = id(&game, "hall");
    let red_id = id(&game, "red");
    let shown = game
        .map_for(hall, Viewer::gm_as(Some(red_id)))
        .unwrap()
        .unwrap();
    assert!(shown.walls.iter().all(|w| w.id < 100), "{:?}", shown.walls);
    assert!(
        !serde_json::to_string(&shown.walls)
            .unwrap()
            .contains("heat")
    );
    let edit = Edit::Wall {
        map: hall,
        add: None,
        remove: Some(shown.walls[0].id),
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

#[test]
fn a_wall_at_a_slant_is_sent_only_as_far_as_is_known() {
    let game = world(GAME, 1);
    let shown = map_for_red(&game);
    let points: Vec<Point> = shown
        .walls
        .iter()
        .flat_map(|w| &w.points)
        .map(|a| a.0)
        .collect();
    let furthest = points.iter().map(|at| at.x).max().unwrap();
    // It runs on to (9, 4), past where Red can know of.
    assert!(
        furthest.to_string() == "8" || furthest.to_int().is_none(),
        "{furthest}"
    );
    assert!(!points.contains(&p(9, 4)), "{points:?}");
    assert!(points.contains(&p(5, 1)), "{points:?}");
}

#[test]
fn a_wall_on_a_hex_map_is_sent_only_as_far_as_is_known() {
    let (head, tail) = GAME.split_once("map \"hall\" {").unwrap();
    let (_, entities) = tail.split_once("entity \"red\" {").unwrap();
    let text = format!(
        r#"{head}map "hall" {{
  type        = place
  name        = "Hall"
  grid        = "hex"
  orientation = "flat"
  columns     = 14
  rows        = 6
  scale       = 5
  fog         = "sight"
  wall {{
    points = [[2, 1, 0], [10, -3, 0], [11, -3, 0]]
  }}
  wall {{
    points = [[12, -3, 0]]
  }}
}}

entity "red" {{{entities}"#
    )
    .replacen(
        "sees \"sight\" {\n",
        "sees \"sight\" {\n      range = 20\n",
        1,
    )
    .replace("point(5, 1), point(9, 4)", "")
    .replace("at       = point(10, 2)", "at       = point(11, -3)");
    let game = world(&text, 1);
    let shown = map_for_red(&game);
    let edges: Vec<_> = shown
        .walls
        .iter()
        .flat_map(|w| &w.edges)
        .map(|e| (e.0.q, e.0.r, e.0.side))
        .collect();
    assert_eq!(edges, [(2, 1, 0)], "{:?}", shown.walls);
    // A number says nothing of the rest of it, or of the wall after it.
    let gm = game
        .map_for(id(&game, "hall"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    assert_eq!(gm.walls.len(), 2);
    assert_ne!(shown.walls[0].id, gm.walls[0].id);
}

#[test]
fn an_edit_of_a_hidden_layer_raises_no_number() {
    let text = with_more_hidden().replace("fog     = \"sight\"", "fog     = \"off\"");
    let mut game = world(&text, 1);
    let hall = id(&game, "hall");
    let numbers = |game: &Game<MemoryStorage>| {
        let summary = game.summary_as(red(game));
        (summary.tick, summary.last_entry, map_for_red(game).version)
    };
    let before = numbers(&game);
    let mark = |layer: &str| Edit::Mark {
        map: hall,
        layer: layer.to_string(),
        add: Some(charming_rpg_engine::world::NewMark {
            at: p(5, 5),
            text: "Noted".to_string(),
            icon: None,
        }),
        remove: None,
    };
    let edits = [
        mark("secrets"),
        Edit::Batch {
            edits: vec![mark("secrets"), mark("secrets")],
        },
        Edit::Layer {
            map: hall,
            name: "secrets".to_string(),
            change: charming_rpg_engine::world::LayerChange::Remove,
        },
    ];
    for edit in edits {
        let outcome = game.edit(edit, None).unwrap();
        assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
        assert_eq!(numbers(&game), before);
    }
    // It is on the Timeline, and the GM's own numbers rise.
    assert!(game.summary_as(Viewer::gm(None)).tick > before.0);
    // What a player can see still does.
    game.edit(mark("plan"), None).unwrap();
    let after = numbers(&game);
    assert!(after.0 > before.0 && after.1 > before.1 && after.2 > before.2);
}

#[test]
fn a_halted_tick_tells_a_player_only_that_the_rules_hit_a_problem() {
    let mut game = world(GAME, 1);
    // Red's foe is Impling, who is out of sight, and has no foe of its own.
    let outcome = submit(&mut game, "red", "muddle");
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    let player = game.event_log_after_for(0, red(&game)).join("\n");
    assert!(!player.contains("Impling"), "{player}");
    assert!(
        player.contains("Error: the game's rules hit a problem, so that did not happen"),
        "{player}"
    );
    // The GM reads what it was.
    let gm = game.event_log_after_for(0, Viewer::gm(None)).join("\n");
    assert!(gm.contains("Impling"), "{gm}");
    // And so with the answer to the action itself: the player who sent it
    // is told no more than the log tells them.
    let Outcome::Halted { reason } = game.outcome_as(outcome.clone(), red(&game)) else {
        panic!("{outcome:?}");
    };
    assert!(!reason.contains("Impling"), "{reason}");
    assert!(
        reason.contains("the game's rules hit a problem"),
        "{reason}"
    );
    let Outcome::Halted { reason } = game.outcome_as(outcome, Viewer::gm(None)) else {
        panic!("the GM's answer is halted too");
    };
    assert!(reason.contains("Impling"), "{reason}");
}

#[test]
fn a_status_on_something_unseen_is_unseen_too() {
    let mut game = world(GAME, 1);
    let (red_id, imp) = (id(&game, "red"), id(&game, "imp"));
    for entity in [imp, red_id] {
        let start = Edit::StartStatus {
            until: None,
            entity,
            status: "ember".into(),
            lasts: None,
            anyway: false,
            source: None,
        };
        game.edit(start, None).unwrap();
    }
    let on = |target| {
        game.world()
            .instances
            .iter()
            .find(|i| i.target == target)
            .unwrap()
            .id
    };
    let viewer = red(&game);
    assert!(!game.can_see(imp, viewer), "Impling is unseen");
    assert!(!game.can_see(on(imp), viewer), "so is what is on it");
    assert!(game.can_see(on(red_id), viewer), "Red sees what is on Red");
    assert!(game.can_see(on(imp), Viewer::gm(None)));
}

#[test]
fn explaining_a_change_names_only_an_editor_the_viewer_can_see() {
    let mut game = world(GAME, 1);
    let (red_id, imp) = (id(&game, "red"), id(&game, "imp"));
    let set = Edit::Set {
        entity: red_id,
        attribute: "PURSE".into(),
        value: charming_rpg_engine::world::Value::whole(7),
    };
    game.edit(set, None).unwrap();
    // The change is put down to a player of Impling, whom Red cannot see.
    let mut storage = game.storage().clone();
    for e in &mut storage.entries {
        if let charming_rpg_engine::timeline::EntryKind::Edited { by, .. } = &mut e.kind {
            *by = Some(imp);
        }
    }
    let game = Game::resume(
        storage,
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
    )
    .unwrap();
    let history = game.history(red_id, "PURSE", red(&game), None).unwrap();
    let said = format!("{history:?}");
    assert!(said.contains("written by"), "{said}");
    assert!(!said.contains("Impling"), "{said}");
    let gm = game
        .history(red_id, "PURSE", Viewer::gm(None), None)
        .unwrap();
    assert!(format!("{gm:?}").contains("written by Impling's player"));
}
