//! Fog over the API (see Who sees what in docs/engine/maps.md). A player is asked for
//! everything they can ask for, on a map with a secret of each kind, and the
//! answers are searched for those secrets, as they are easy to leak.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use axum::http::StatusCode;
use serde_json::{Value, json};

use charming_rpg_server::{NOTICE_BUFFER, Notice};

mod support;
use support::skirmish::{self, Server, names};

const SYSTEM: &str = r##"
system "skirmish" {
  name    = "Skirmish"
  version = "0.1.0"
  space {
    unit      = "foot"
    units     = "feet"
    free_move = true
    sense "sight" {
      label = "Sight"
      light = true
    }
    sense "dark" {
      label = "Darkvision"
    }
    sense "heat" {
      label = "Heat vision"
    }
  }
}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 5
  }
  attribute "DARK" {
    type    = number
    default = 0
  }
  attribute "HOT" {
    type    = bool
    default = false
  }
  attribute "WATCHES" {
    type    = bool
    default = false
  }
  attribute "GLANCES_AT" {
    type    = number
    default = 0
  }
  token {
    color = "#b5482c"
    bar "life" {
      value = self.LIF
      max   = 5
    }
    sees "sight" {
    }
    sees "dark" {
      range = self.DARK
      when  = self.DARK > 0
    }
    sees "heat" {
      when = self.HOT
    }
  }
}

entity_type "door" {
  attribute "OPEN" {
    type    = bool
    default = false
  }
  barrier {
    stops = self.OPEN ? [] : ["move", "senses"]
  }
}

entity_type "lurker" {
  token {
    blocks = true
    appears "sight" {
      when = false
    }
  }
}

event "walked" {}

reaction "watch" {
  actor = being
  on    = engine.moved
  when  = self.WATCHES && self != trigger.target && trigger.step == 4
  label = "Watch?"
  unseen = true
}

reaction "glance" {
  actor = being
  on    = engine.moved
  when  = self != trigger.target && trigger.step == self.GLANCES_AT
  label = "Glance?"
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = 40
    }
  }
  message = "${self.name} walks."
  effect "walk" {
    entity = self
    path   = input.route
  }
}

action "sneak" {
  label = "Sneak"
  actor = being
  when  = distance(entity.imp, self) >= 40
}

action "hail" {
  label = "Hail"
  actor = being
  require {
    condition = false
    reason    = "${entity.imp.name} watches you."
  }
}

action "blink" {
  label = "Blink"
  actor = being
  when  = self.position != null
  input "there" {
    point {
      range = 100
    }
  }
  effect "move" {
    entity = self
    at     = input.there
  }
}

action "blast" {
  label = "Blast"
  actor = being
  when  = self.position != null
  input "where" {
    area {
      shape = circle(each, 40)
      range = 100
    }
  }
  message = "A blast."
}

action "open" {
  label = "Open"
  actor = being
  input "target" {
    select {
      from       = door
      visible_to = self
      where      = !each.OPEN
    }
  }
  message = "${self.name} opens ${input.target.name}."
  effect "set" {
    attribute = input.target.OPEN
    value     = true
  }
}

panel "scene" {
  kind = "map"
  map  = subject.map
}

panel "actions" {
  kind  = "actions"
  actor = subject
}

panel "around" {
  kind = "entity_list"
  list "Here" {
    items = contents(subject.map)
  }
}

panel "log" {
  kind = "log"
}

view "play" {
  subject = viewer
  panels  = [scene, actions, around, log]
}

view "sheet" {
  subject_type = being
  panels       = [log]
}
"##;

const SCENARIO: &str = r##"
scenario "pit" {
  name               = "Pit"
  version            = "0.1.0"
  system             = skirmish
  min_system_version = "0.1.0"
  players            = [red, blue]
  gm                 = "manual"
}

map "hall" {
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 14
  rows    = 6
  scale   = 5
  ambient = 1
  fog     = "sight"

  layer "plan" {
    label = "Sandplan"

    mark {
      at   = point(1, 1)
      text = "Nearnote"
    }
    mark {
      at   = point(9, 2)
      text = "Farnote"
    }
  }

  layer "thermal" {
    label = "Thermalsight"
    sense = "heat"
    tint  = "#ff5a1f"

    mark {
      at   = point(2, 4)
      text = "Hotspot"
    }
  }

  layer "secrets" {
    label   = "Whispers"
    visible = false
    above   = true

    mark {
      at   = point(1, 1)
      text = "Pittrap"
      icon = "danger"
    }
  }

  wall {
    points = [point(7, 0), point(7, 2)]
  }
  wall {
    points = [point(7, 3), point(7, 6)]
  }
  wall {
    points = [point(11, 0), point(11, 6)]
  }
  terrain "lava" {
    label = "Lavafield"
    cells = [point(10, 3), point(10, 4)]
  }
  terrain "dust" {
    label = "Dustbowl"
    area  = circle(point(6, 4), 25)
  }
  region "crypt" {
    label = "Cryptspace"
    cells = [point(9, 1), point(10, 1)]
  }
  region "porch" {
    label = "Porchway"
    cells = [point(1, 1), point(9, 5)]
  }
}

entity "gate" {
  type     = door
  name     = "Gate"
  location = hall
  at       = [point(7, 2), point(7, 3)]
}

entity "vault" {
  type     = door
  name     = "Vaultdoor"
  location = hall
  at       = [point(12, 2), point(12, 3)]
}

entity "red" {
  type     = being
  name     = "Red"
  location = hall
  at       = point(1, 1)
}

entity "blue" {
  type     = being
  name     = "Blue"
  location = hall
  at       = point(2, 4)
  HOT      = true
}

entity "imp" {
  type     = being
  name     = "Impling"
  location = hall
  at       = point(9, 2)
}

entity "shade" {
  type     = lurker
  name     = "Shadeling"
  location = hall
  at       = point(4, 1)
}
"##;

/// What is past the wall, which no answer to Red may hold. `porch` is half
/// known, and its far half is tested by cell.
const SECRETS: [&str; 12] = [
    "Impling",
    "Shadeling",
    "Lavafield",
    "Cryptspace",
    "Vaultdoor",
    "lava",
    "Thermalsight",
    "thermal",
    "Hotspot",
    "Whispers",
    "Pittrap",
    "Farnote",
];

async fn server() -> Server {
    skirmish::server(SYSTEM, SCENARIO).await
}

fn names_of(list: &Value) -> Vec<String> {
    names(list)
}

async fn the_map(server: &Server) -> u64 {
    let maps = server.gm_get("/maps").await;
    maps["maps"][0]["id"].as_u64().unwrap()
}

/// Everything Red can ask, and what comes back, as text.
async fn all_red_can_ask(server: &Server, map: u64, red: u64) -> String {
    let mut text = String::new();
    let imp = server.id("Impling").await;
    for path in [
        String::new(),
        "/views/play".to_string(),
        "/actions".to_string(),
        "/nearby".to_string(),
        "/log".to_string(),
        "/maps".to_string(),
        format!("/maps/{map}"),
        format!("/maps/{map}/reach?entity={red}&action=walk"),
        format!("/maps/{map}/choices?entity={red}&action=blink"),
        format!("/maps/{map}/choices?entity={red}&action=blast"),
        format!("/maps/{map}/measure?from={red}&to={imp}"),
        format!("/maps/{map}/measure?from={red}&to=2,2&via={imp}"),
        format!("/look/{imp}"),
        format!("/entities/{imp}"),
    ] {
        let (_, answer) = server.red(&path).await;
        text.push_str(&answer.to_string());
        text.push('\n');
    }
    let path = format!("/worlds/w/maps/{map}/area");
    for at in [json!({"x": "2", "y": "2"}), json!({"x": "9", "y": "2"})] {
        let body = json!({"entity": red, "action": "blast", "at": at});
        let (_, answer) = server
            .send(&server.player, "POST", &path, Some(body), Some("red"))
            .await;
        text.push_str(&answer.to_string());
    }
    let path = format!("/worlds/w/maps/{map}/free-move");
    for at in [
        json!({"x": "9", "y": "2"}),
        json!({"x": "10", "y": "3"}),
        json!({"x": "12", "y": "2"}),
        json!({"x": "6", "y": "2"}),
    ] {
        let body = json!({"entity": red, "at": at, "check": true});
        let (_, answer) = server
            .send(&server.player, "POST", &path, Some(body), Some("red"))
            .await;
        text.push_str(&answer.to_string());
    }
    text
}

#[tokio::test]
async fn nothing_past_the_wall_is_in_any_answer_to_a_player() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let text = all_red_can_ask(&server, map, red).await;
    // Answers, not refusals: what Red may know of is there.
    for known in ["Blue", "Porchway", "Dustbowl", "Gate", "cost", "feet"] {
        assert!(text.contains(known), "{known} not in {text}");
    }
    for secret in SECRETS {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    // The GM sees it all.
    let gm = server.gm_get(&format!("/maps/{map}")).await.to_string();
    for secret in SECRETS {
        assert!(gm.contains(secret), "{secret} not in {gm}");
    }
}

#[tokio::test]
async fn a_ruler_turns_only_so_many_corners() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let via = |n: usize| vec!["3,3"; n].join(";");
    let (status, _) = server
        .red(&format!(
            "/maps/{map}/measure?from={red}&to=2,2&via={}",
            via(32)
        ))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, said) = server
        .red(&format!(
            "/maps/{map}/measure?from={red}&to=2,2&via={}",
            via(33)
        ))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("at most 32 corners")
    );
}

#[tokio::test]
async fn a_view_says_the_same_of_something_unseen_as_of_nothing() {
    let server = server().await;
    // Not a `being`, so the list would say what type it is.
    let shade = server.id("Shadeling").await;
    let (_, none) = server.red("/views?subject=999999").await;
    let (_, unseen) = server.red(&format!("/views?subject={shade}")).await;
    assert_eq!(unseen, none);
    assert_eq!(none, server.red("/views").await.1);
    // What can be seen still says.
    let map = the_map(&server).await;
    let (_, shown) = server.red(&format!("/views?subject={map}")).await;
    assert_ne!(shown, none);
    let (status_none, none) = server.red("/views/sheet?subject=999999").await;
    let (status_unseen, unseen) = server.red(&format!("/views/sheet?subject={shade}")).await;
    assert_eq!(status_unseen, status_none);
    assert_eq!(
        unseen.to_string().replace(&shade.to_string(), "N"),
        none.to_string().replace("999999", "N")
    );
}

#[tokio::test]
async fn a_map_sends_only_what_borders_what_is_known() {
    let server = server().await;
    let map = the_map(&server).await;
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    // The near wall, and none of the far one.
    let x: Vec<&str> = seen["walls"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|w| w["points"].as_array().unwrap())
        .map(|p| p["x"].as_str().unwrap())
        .collect();
    assert!(x.iter().all(|x| *x == "7"), "{x:?}");
    // Half of what crosses the wall, and as cells, so its shape does not say.
    let dust = &seen["terrain"][0];
    assert_eq!(dust["name"], "dust");
    assert!(dust.get("area").is_none(), "{dust}");
    let in_cells = dust["cells"].to_string();
    assert!(in_cells.contains("{\"x\":\"6\",\"y\":\"4\"}"), "{in_cells}");
    assert!(!in_cells.contains("{\"x\":\"8\","), "{in_cells}");
    let porch = &seen["regions"][0];
    assert_eq!(porch["cells"], json!([{"x": "1", "y": "1"}]));
    assert_eq!(names(&seen["barriers"]), ["Gate"]);
    // Sight by sense, and only those it has.
    assert_eq!(names(&seen["sight"]["senses"]), ["sight"]);
    assert!(!seen.to_string().contains("heat"));
    assert!(seen["sight"]["visible"]["sight"].is_array());
    assert_eq!(seen["version"], 0);
}

#[tokio::test]
async fn a_player_is_refused_what_is_the_gms() {
    let server = server().await;
    let map = the_map(&server).await;
    let (status, _) = server.red(&format!("/maps/{map}/overlay")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server.red(&format!("/maps/{map}?as=blue")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let overlay = server.gm_get(&format!("/maps/{map}/overlay")).await;
    assert!(overlay.to_string().contains("Cryptspace"));
    assert_eq!(overlay["unseen"].as_array().unwrap().len(), 1);
    assert_eq!(overlay["groups"].as_array().unwrap().len(), 2);
    assert!(overlay["light"]["1"].is_array(), "{overlay}");
    assert!(overlay.get("senses").is_none());
    let blue = server.id("Blue").await;
    let overlay = server
        .gm_get(&format!("/maps/{map}/overlay?senses={blue}"))
        .await;
    assert!(overlay["senses"]["heat"].is_array(), "{overlay}");
}

/// The GM's Fit frames what the party knows, which the overlay sends as runs:
/// every cell any seat's character sees, remembers or stands on, and a
/// cell none of them knows is not in it.
#[tokio::test]
async fn the_overlay_says_which_cells_the_party_knows() {
    let server = server().await;
    let map = the_map(&server).await;
    let cells = |runs: &Value| -> std::collections::BTreeSet<u64> {
        runs.as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| {
                let (start, length) = (r[0].as_u64().unwrap(), r[1].as_u64().unwrap());
                start..start + length
            })
            .collect()
    };
    let overlay = server.gm_get(&format!("/maps/{map}/overlay")).await;
    let known = cells(&overlay["known"]);
    assert!(!known.is_empty(), "{overlay}");
    let mut each = std::collections::BTreeSet::new();
    for who in ["red", "blue"] {
        let seen = server.gm_get(&format!("/maps/{map}?as={who}")).await;
        let sight = &seen["sight"];
        for part in ["visible", "remembered"] {
            for runs in sight[part].as_object().unwrap().values() {
                each.extend(cells(runs));
            }
        }
        each.extend(cells(&sight["own"]));
    }
    assert_eq!(known, each, "{overlay}");
}

#[tokio::test]
async fn the_gm_looks_as_a_character_and_sees_what_it_sees() {
    let server = server().await;
    let map = the_map(&server).await;
    let seen = server.gm_get(&format!("/maps/{map}?as=red")).await;
    assert!(!seen.to_string().contains("Impling"));
    assert!(seen["sight"]["visible"]["sight"].is_array());
    assert_eq!(seen["tray"], json!([]));
}

/// The GM's map tells a character whose seat a player has taken (`seated`), so
/// it can be told from the free seats; a player is never sent it.
#[tokio::test]
async fn the_gms_map_says_which_seats_are_played_and_a_players_does_not() {
    let server = server().await;
    let map = the_map(&server).await;
    // Red's player takes the seat as it first reads
    let (_, own) = server.red(&format!("/maps/{map}")).await;
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    let red = gm["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "Red")
        .unwrap();
    assert_eq!(red["seated"], json!(true), "{red}");
    assert!(
        own["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t.get("seated").is_none()),
        "{own}"
    );
}

/// What the GM is sent seeing as a character is what the character's player
/// is sent, fog and all: the terrain, the walls and what is in view, kept
/// and unknown, so the page can draw the same (see See as in PAGE.md).
#[tokio::test]
async fn seeing_as_a_character_sends_what_the_player_is_sent() {
    let server = server().await;
    let map = the_map(&server).await;
    let (_, own) = server.red(&format!("/maps/{map}")).await;
    let as_red = server.gm_get(&format!("/maps/{map}?as=red")).await;
    // But for the marks' ids, which the GM is given as they are, to edit, and
    // which seats are played, which only the GM is told (`seated`)
    let plain = |mut map: Value| {
        for token in map["tokens"].as_array_mut().into_iter().flatten() {
            token.as_object_mut().map(|t| t.remove("seated"));
        }
        for layer in map["layers"].as_array_mut().into_iter().flatten() {
            for mark in layer["marks"].as_array_mut().into_iter().flatten() {
                mark["id"] = json!(0);
            }
        }
        map
    };
    let (as_red, own) = (plain(as_red), plain(own));
    for part in ["terrain", "barriers", "sight", "tokens", "layers", "grid"] {
        assert_eq!(as_red[part], own[part], "{part}");
    }
    // Both say what is in view now, and what is only kept
    assert!(own["sight"].is_object(), "{own}");
}

#[tokio::test]
async fn a_layer_goes_only_to_those_who_may_see_it_and_marks_only_where_they_know() {
    let server = server().await;
    let map = the_map(&server).await;
    let (_, red) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(names_of(&red["layers"]), ["plan"]);
    assert_eq!(red["layers"][0]["marks"].as_array().unwrap().len(), 1);
    assert_eq!(red["layers"][0]["marks"][0]["text"], "Nearnote");
    assert!(red["layers"][0].get("secret").is_none());

    // Blue has heat vision, so that layer is named to Blue and not to Red.
    let (_, blue) = server
        .send(
            &server.player,
            "GET",
            &format!("/worlds/w/maps/{map}"),
            None,
            Some("blue"),
        )
        .await;
    assert_eq!(names_of(&blue["layers"]), ["plan", "thermal"]);
    assert_eq!(blue["layers"][1]["marks"][0]["text"], "Hotspot");

    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(names_of(&gm["layers"]), ["plan", "thermal", "secrets"]);
    assert_eq!(gm["layers"][2]["secret"], true);
    assert_eq!(gm["layers"][2]["above"], true);

    // Seeing as Red is seeing what Red's player is sent.
    let as_red = server.gm_get(&format!("/maps/{map}?as=red")).await;
    assert_eq!(names_of(&as_red["layers"]), ["plan"]);

    // The GM shows their layer, with an edit, and then it is hidden again.
    let mark = json!({"kind": "mark", "map": map, "layer": "secrets",
        "add": {"at": {"x": "2", "y": "2"}, "text": "Tripwire", "icon": "note"}});
    server.edit(mark).await;
    assert!(
        !server
            .red(&format!("/maps/{map}"))
            .await
            .1
            .to_string()
            .contains("Tripwire")
    );
    let show = json!({"kind": "layer", "map": map, "name": "secrets", "set": {"visible": true}});
    server.edit(show).await;
    let (_, shown) = server.red(&format!("/maps/{map}")).await;
    assert!(shown.to_string().contains("Tripwire"), "{shown}");
    assert!(shown.to_string().contains("Whispers"), "{shown}");
    let timeline = server.gm_get("/timeline").await.to_string();
    assert!(timeline.contains("layer shown"), "{timeline}");
    let hide = json!({"kind": "layer", "map": map, "name": "secrets", "set": {"visible": false}});
    server.edit(hide).await;
    assert!(
        !server
            .red(&format!("/maps/{map}"))
            .await
            .1
            .to_string()
            .contains("Whispers")
    );
}

#[tokio::test]
async fn layers_and_marks_are_edited_by_the_gm_alone() {
    let server = server().await;
    let map = the_map(&server).await;
    let add = json!({"kind": "layer", "map": map, "name": "new",
        "add": {"label": "New", "tint": "#112233", "opacity": "0.5", "before": "plan"}});
    server.edit(add.clone()).await;
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(
        names_of(&gm["layers"]),
        ["new", "plan", "thermal", "secrets"]
    );
    assert_eq!(gm["layers"][0]["opacity"], "0.5");
    for wrong in [
        add.clone(),
        json!({"kind": "layer", "map": map, "name": "x", "add": {"sense": "smell"}}),
        json!({"kind": "layer", "map": map, "name": "x", "add": {"opacity": "2"}}),
        json!({"kind": "layer", "map": map, "name": "x", "add": {"tint": "red"}}),
        json!({"kind": "layer", "map": map, "name": "nothing", "remove": true}),
        json!({"kind": "mark", "map": map, "layer": "nothing",
            "add": {"at": {"x": "1", "y": "1"}, "text": "x"}}),
        json!({"kind": "mark", "map": map, "layer": "plan",
            "add": {"at": {"x": "99", "y": "1"}, "text": "x"}}),
        json!({"kind": "mark", "map": map, "layer": "plan",
            "add": {"at": {"x": "1", "y": "1"}, "text": "x", "icon": "skull"}}),
    ] {
        let (status, answer) = server
            .send(&server.gm, "POST", "/worlds/w/edits", Some(wrong), None)
            .await;
        assert!(
            status != StatusCode::OK || answer["kind"] != "accepted",
            "{answer}"
        );
    }
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/edits",
            Some(add),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let remove = json!({"kind": "layer", "map": map, "name": "new", "remove": true});
    server.edit(remove).await;
    let mark = gm["layers"][1]["marks"][0]["id"].as_u64().unwrap();
    let gone = json!({"kind": "mark", "map": map, "layer": "plan", "remove": mark});
    server.edit(gone).await;
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(gm["layers"][0]["marks"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_free_move_says_the_same_of_everything_unseen() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let path = format!("/worlds/w/maps/{map}/free-move");
    let mut answers = Vec::new();
    // On a creature, on land, beside a door and on nothing.
    for at in [
        json!({"x": "9", "y": "2"}),
        json!({"x": "10", "y": "3"}),
        json!({"x": "12", "y": "2"}),
        json!({"x": "13", "y": "5"}),
    ] {
        let body = json!({"entity": red, "at": at, "check": true});
        let (_, answer) = server
            .send(&server.player, "POST", &path, Some(body), Some("red"))
            .await;
        answers.push(answer);
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    assert_eq!(answers[0]["refused"], "There is nothing there to aim at.");
    let body = json!({"entity": red, "at": {"x": "9", "y": "2"}});
    let (_, moved) = server
        .send(&server.player, "POST", &path, Some(body), Some("red"))
        .await;
    assert_eq!(moved["kind"], "rejected", "{moved}");
}

#[tokio::test]
async fn a_door_opened_shows_what_is_past_it_for_that_player_alone() {
    let server = server().await;
    let map = the_map(&server).await;
    let blue = server.id("Blue").await;
    let gate = server.id("Gate").await;
    let seen = |s: Value| names(&s["tokens"]).contains(&"Impling".to_string());
    assert!(!seen(server.red(&format!("/maps/{map}")).await.1));
    // Blue opens it, and stands where it can see through. Red does not.
    let at = json!({"kind": "place", "entity": blue, "at": {"x": "5", "y": "2"}});
    server.edit(at).await;
    let red = server.id("Red").await;
    let out_of_line = json!({"kind": "place", "entity": red, "at": {"x": "1", "y": "0"}});
    server.edit(out_of_line).await;
    let body = json!({"action": "open", "inputs": {"target": {"kind": "entity", "value": gate}}});
    let (_, taken) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("blue"),
        )
        .await;
    assert_eq!(taken["kind"], "accepted", "{taken}");
    let (_, as_blue) = server
        .send(
            &server.player,
            "GET",
            &format!("/worlds/w/maps/{map}"),
            None,
            Some("blue"),
        )
        .await;
    assert!(seen(as_blue), "Blue sees it now");
    assert!(!seen(server.red(&format!("/maps/{map}")).await.1));
}

/// Where a viewer is told the Timeline has got to, by each way of asking.
async fn numbers(server: &Server, token: &str, seat: Option<&str>) -> (u64, u64) {
    let (_, summary) = server.send(token, "GET", "/worlds/w", None, seat).await;
    let (_, log) = server.send(token, "GET", "/worlds/w/log", None, seat).await;
    assert_eq!(log["last_entry"], summary["last_entry"], "{summary}");
    (
        summary["last_entry"].as_u64().unwrap(),
        summary["tick"].as_u64().unwrap(),
    )
}

#[tokio::test]
async fn nothing_a_player_is_told_rises_for_an_entry_only_the_gm_can_see() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let path = format!("/worlds/w/maps/{map}/free-move");
    let step = |at: Value| {
        let (body, path) = (json!({"entity": red, "at": at}), path.clone());
        let server = &server;
        async move {
            let (_, moved) = server
                .send(&server.player, "POST", &path, Some(body), Some("red"))
                .await;
            assert_eq!(moved["kind"], "accepted", "{moved}");
        }
    };
    let wall = json!({"kind": "wall", "map": map, "add": {"points": [{"x": "3", "y": "0"}, {"x": "3", "y": "6"}]}});
    server.edit(wall).await;
    let mut stream = server.stream(&server.player, Some("red")).await;

    // A move the rules allow, which leaves no note.
    let player = numbers(&server, &server.player, Some("red")).await;
    let gm = numbers(&server, &server.gm, None).await;
    step(json!({"x": "2", "y": "1"})).await;
    let (player_plain, gm_plain) = (
        numbers(&server, &server.player, Some("red")).await,
        numbers(&server, &server.gm, None).await,
    );
    let told = stream.next().await;
    assert_eq!(told["last_entry"].as_u64(), Some(player_plain.0), "{told}");

    // One through a wall, which leaves the GM a note.
    step(json!({"x": "1", "y": "1"})).await;
    step(json!({"x": "5", "y": "1"})).await;
    let player_after = numbers(&server, &server.player, Some("red")).await;
    let gm_after = numbers(&server, &server.gm, None).await;
    stream.next().await;
    let told = stream.next().await;
    assert_eq!(told["last_entry"].as_u64(), Some(player_after.0), "{told}");
    assert_eq!(told["tick"].as_u64(), Some(player_after.1), "{told}");

    // The note took a number the GM can see, and the player was told nothing.
    let steps = player_plain.0 - player.0;
    assert_eq!(
        player_after.0 - player_plain.0,
        2 * steps,
        "{player_after:?}"
    );
    assert!(
        gm_after.0 - gm_plain.0 > 2 * (gm_plain.0 - gm.0),
        "{gm_after:?}"
    );
    assert_eq!(gm.0 - player.0 + 1, gm_after.0 - player_after.0);

    // Asking for what came after the number given leaves nothing out, and
    // says nothing.
    let after = format!("/worlds/w/log?after={}", player_after.0);
    let (_, log) = server
        .send(&server.player, "GET", &after, None, Some("red"))
        .await;
    assert_eq!(log["lines"], json!([]), "{log}");
    assert_eq!(log["last_entry"].as_u64(), Some(player_after.0), "{log}");
}

#[tokio::test]
async fn a_remembered_door_is_as_it_was_last_seen() {
    let server = server().await;
    let map = the_map(&server).await;
    let gate = server.id("Gate").await;
    let stops = |s: &Value| {
        let doors = s["barriers"].as_array().unwrap();
        let door = doors.iter().find(|b| b["id"] == gate);
        door.map(|d| d["stops"].clone())
    };
    let shut = json!(["move", "senses"]);
    let seen = server.red(&format!("/maps/{map}")).await.1;
    assert_eq!(stops(&seen), Some(shut.clone()), "Red sees it shut");

    // Red can no longer see it, and it is opened and renamed behind the wall.
    let wall = json!({"kind": "wall", "map": map, "add": {"points": [{"x": "3", "y": "0"}, {"x": "3", "y": "6"}]}});
    let added = server.edit(wall).await;
    assert_eq!(added["kind"], "accepted");
    let open = json!({"kind": "set", "entity": gate, "attribute": "OPEN", "value": {"kind": "bool", "value": true}});
    server.edit(open).await;
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(stops(&gm), Some(json!([])), "the GM sees it as it is");
    let seen = server.red(&format!("/maps/{map}")).await.1;
    assert_eq!(stops(&seen), Some(shut), "Red remembers it shut: {seen}");

    // The wall goes, and Red sees it as it is.
    let id = gm["walls"].as_array().unwrap().last().unwrap()["id"].clone();
    server
        .edit(json!({"kind": "wall", "map": map, "remove": id}))
        .await;
    let seen = server.red(&format!("/maps/{map}")).await.1;
    assert_eq!(stops(&seen), Some(json!([])), "{seen}");
}

#[tokio::test]
async fn a_walk_stopped_at_something_unseen_shows_nothing_of_it() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let shade = server.id("Shadeling").await;
    let mut player = server.stream(&server.player, Some("red")).await;
    let before = all_red_can_ask(&server, map, red).await;

    // It stands on (4, 1), on Red's way, and Red's sight does not find it.
    let route = json!([{"x": "2", "y": "1"}, {"x": "3", "y": "1"}, {"x": "4", "y": "1"}, {"x": "5", "y": "1"}]);
    let body = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": route}}});
    let (_, walked) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("red"),
        )
        .await;
    assert_eq!(walked["kind"], "accepted", "not refused: {walked}");
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    let tokens = seen["tokens"].as_array().unwrap();
    let mine = tokens.iter().find(|t| t["id"] == red).unwrap();
    assert_eq!(mine["at"], json!({"x": "3", "y": "1"}), "it stopped short");
    let told = player.next().await;
    assert_eq!(
        told["moved"][0]["steps"].as_array().unwrap().len(),
        2,
        "{told}"
    );

    let after = all_red_can_ask(&server, map, red).await;
    for text in [&before, &after, &told.to_string()] {
        assert!(!text.contains("Shadeling"), "{text}");
        for end in [',', '}'] {
            assert!(!text.contains(&format!("\"id\":{shade}{end}")), "{text}");
        }
    }
    let (_, log) = server.red("/log").await;
    assert_eq!(log["lines"], json!(["Red walks."]), "{log}");
}

#[tokio::test]
async fn a_walk_waiting_part_way_is_not_shown_past_what_is_seen() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, blue, gate) = (
        server.id("Red").await,
        server.id("Blue").await,
        server.id("Gate").await,
    );
    let open = json!({"kind": "set", "entity": gate, "attribute": "OPEN",
        "value": {"kind": "bool", "value": true}});
    server.edit(open).await;
    let watch = json!({"kind": "set", "entity": red, "attribute": "WATCHES",
        "value": {"kind": "bool", "value": true}});
    server.edit(watch).await;
    for (who, at) in [
        (red, json!({"x": "1", "y": "5"})),
        (blue, json!({"x": "6", "y": "2"})),
    ] {
        server
            .edit(json!({"kind": "place", "entity": who, "at": at}))
            .await;
    }
    let body = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points":
        [{"x": "7", "y": "2"}, {"x": "8", "y": "3"}, {"x": "8", "y": "4"}, {"x": "8", "y": "5"}]}}});
    let (_, walked) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("blue"),
        )
        .await;
    assert_eq!(walked["kind"], "waiting", "{walked}");

    // Behind the wall from Red, who still sees where the world has Blue.
    let at_blue = |seen: &Value| {
        let tokens = seen["tokens"].as_array().unwrap();
        tokens.iter().find(|t| t["id"] == blue).unwrap()["at"].clone()
    };
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(at_blue(&seen), json!({"x": "6", "y": "2"}), "{seen}");
    let (_, measured) = server
        .red(&format!("/maps/{map}/measure?from={red}&to={blue}"))
        .await;
    let (_, view) = server.red("/views/play").await;
    assert!(
        !view.to_string().contains(r#"{"x": "8", "y": "5"}"#),
        "{view}"
    );
    assert!(
        !measured.to_string().contains(r#"{"x": "8", "y": "5"}"#),
        "{measured}"
    );

    // The GM sees how far it has got.
    let shown = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(at_blue(&shown), json!({"x": "8", "y": "5"}), "{shown}");
}

/// Blue walks out of what Red can find, on a map where Red has `watch` at step
/// `at` of a walk ending behind the wall.
async fn walk_from_sight(server: &Server, glance_at: u64) -> Value {
    let (red, blue, gate) = (
        server.id("Red").await,
        server.id("Blue").await,
        server.id("Gate").await,
    );
    let open = json!({"kind": "set", "entity": gate, "attribute": "OPEN",
        "value": {"kind": "bool", "value": true}});
    server.edit(open).await;
    let glance = json!({"kind": "set", "entity": red, "attribute": "GLANCES_AT",
        "value": {"kind": "number", "value": glance_at.to_string()}});
    server.edit(glance).await;
    for (who, at) in [
        (red, json!({"x": "1", "y": "5"})),
        (blue, json!({"x": "6", "y": "2"})),
    ] {
        server
            .edit(json!({"kind": "place", "entity": who, "at": at}))
            .await;
    }
    let body = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points":
        [{"x": "7", "y": "2"}, {"x": "8", "y": "3"}, {"x": "8", "y": "4"}, {"x": "8", "y": "5"}]}}});
    let (_, walked) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("blue"),
        )
        .await;
    walked
}

#[tokio::test]
async fn a_reaction_to_a_walk_is_offered_only_for_what_its_actor_finds() {
    let server = server().await;
    let seen = walk_from_sight(&server, 1).await;
    assert_eq!(seen["kind"], "waiting", "Red finds Blue here: {seen}");

    let server = self::server().await;
    let unseen = walk_from_sight(&server, 4).await;
    assert_eq!(unseen["kind"], "accepted", "behind the wall: {unseen}");
    let (_, summary) = server.red("").await;
    assert!(summary["prompt"].is_null(), "{summary}");
}

#[tokio::test]
async fn the_actions_listed_read_the_world_as_it_is() {
    // An action is listed as it would be taken, so a `when` reading what Red
    // cannot see reads it as it is (see Conditions read the world as it is
    // in docs/engine/visibility.md). Keeping that secret is the game's to do.
    let server = server().await;
    let imp = server.id("Impling").await;
    let listed = |actions: &Value| -> Vec<String> {
        actions["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["action"].as_str().unwrap().to_string())
            .collect()
    };
    let far = listed(&server.red("/actions").await.1);
    assert!(far.contains(&"sneak".to_string()), "{far:?}");
    // 40 feet from Red and then 35, both past the shut gate.
    server
        .edit(json!({"kind": "place", "entity": imp, "at": {"x": "8", "y": "2"}}))
        .await;
    let near = listed(&server.red("/actions").await.1);
    assert!(!near.contains(&"sneak".to_string()), "{near:?}");
}

#[tokio::test]
async fn notices_say_nothing_of_what_is_unseen() {
    let server = server().await;
    let map = the_map(&server).await;
    let (imp, red) = (server.id("Impling").await, server.id("Red").await);
    let mut player = server.stream(&server.player, Some("red")).await;
    let mut gm = server.stream(&server.gm, None).await;

    // Something unseen moves.
    server
        .edit(json!({"kind": "place", "entity": imp, "at": {"x": "10", "y": "2"}}))
        .await;
    let told = player.next().await;
    assert_eq!(told["changes"], json!(["edit"]), "{told}");
    assert!(told.get("moved").is_none(), "{told}");
    let told = gm.next().await;
    assert_eq!(told["moved"][0]["entity"], imp);

    // The GM changes something past the wall: the map is not named.
    let far = json!({"kind": "wall", "map": map, "add": {"points": [{"x": "12", "y": "0"}, {"x": "12", "y": "2"}]}});
    server.edit(far).await;
    let told = player.next().await;
    assert_eq!(told["changes"], json!(["edit"]), "{told}");
    let told = gm.next().await;
    assert!(told["changes"].to_string().contains("map"), "{told}");

    // Red's own step is told, as far as it can be seen.
    let body = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": [{"x": "2", "y": "1"}]}}});
    let (_, walked) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("red"),
        )
        .await;
    assert_eq!(walked["kind"], "accepted", "{walked}");
    let told = player.next().await;
    assert_eq!(told["moved"][0]["entity"], red, "{told}");
}

#[tokio::test]
async fn a_stream_is_not_ended_when_the_world_is_too_busy_to_work_out_a_notice() {
    // A burst of changes has many readers waiting on the world, and one which
    // does not answer in time ended the stream, so the page said "offline"
    // and listened again. It is sent a notice of what it missed instead.
    let server = server().await;
    let map = the_map(&server).await;
    let mut gm = server.stream(&server.gm, None).await;
    server
        .worlds
        .set_world_time(std::time::Duration::from_millis(100));
    let (hold, held) = std::sync::mpsc::channel::<()>();
    let _busy = server
        .worlds
        .call_async("w", move |_| {
            let _ = held.recv();
        })
        .unwrap();
    let edit = |entry: u64| Notice {
        tick: 1,
        last_entry: entry,
        changes: vec!["edit", "map"],
        moved: vec![],
        moves_seen: vec![],
        passing: None,
        ping: None,
        edited: vec![charming_rpg_engine::world::EntityId(map)],
        drawn: None,
        seen: (1, entry),
        secret: false,
        seen_changes: vec!["edit", "map"],
    };
    server.worlds.tell("w", edit(1_000_000));
    let told = gm.next().await;
    assert!(told["changes"].to_string().contains("behind"), "{told}");
    assert!(!told["changes"].to_string().contains("map"), "{told}");
    // Still listening, and the next is read as it should be
    server
        .worlds
        .set_world_time(std::time::Duration::from_secs(30));
    hold.send(()).unwrap();
    server.worlds.tell("w", edit(1_000_001));
    let told = gm.next().await;
    assert!(told["changes"].to_string().contains("map"), "{told}");
    assert!(!told["changes"].to_string().contains("behind"), "{told}");
}

#[tokio::test]
async fn the_gm_paints_fog_and_resets_it() {
    let server = server().await;
    let map = the_map(&server).await;
    let manual = json!({"kind": "map", "map": map, "set": {"fog": "manual"}});
    server.edit(manual).await;
    let imp_seen = |s: Value| names(&s["tokens"]).contains(&"Impling".to_string());
    assert!(!imp_seen(server.red(&format!("/maps/{map}")).await.1));
    let show =
        json!({"kind": "fog", "map": map, "cells": [{"x": "9", "y": "2"}], "revealed": true});
    server.edit(show).await;
    assert!(imp_seen(server.red(&format!("/maps/{map}")).await.1));
    let all = json!({"kind": "fog", "map": map, "all": true, "revealed": false});
    server.edit(all).await;
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert!(!imp_seen(seen.clone()));
    assert_eq!(names(&seen["tokens"]), ["Red"]);
    let reset = json!({"kind": "fog", "map": map, "reset": true});
    server.edit(reset).await;
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/edits",
            Some(json!({"kind": "fog", "map": map, "reset": true})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        server
            .gm_get("/timeline")
            .await
            .to_string()
            .contains("fog reset")
    );
}

#[tokio::test]
async fn a_player_hears_nothing_of_a_trigger_set_or_fired_and_gms_share_the_list() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let mut player = server.stream(&server.player, Some("red")).await;
    let mut gm = server.stream(&server.gm, None).await;
    let before = numbers(&server, &server.player, Some("red")).await;

    // Remind me, on a cell Red will walk onto.
    let add = json!({"kind": "trigger", "map": map, "add": {
        "cells": [{"x": "2", "y": "1"}], "on": "enter", "who": {"kind": "seats"},
        "remind": "Boomnote", "stop": false, "label": "Spotword",
    }});
    let answer = server.edit(add).await;
    assert_eq!(answer["kind"], "accepted", "{answer}");
    let told = gm.next().await;
    assert_eq!(told["changes"], json!(["trigger"]), "{told}");

    let path = format!("/worlds/w/maps/{map}/triggers");
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    assert_eq!(list["triggers"][0]["note"], "Boomnote", "{list}");
    assert_eq!(
        list["triggers"][0]["cells"],
        json!([{"x": "2", "y": "1"}]),
        "{list}"
    );
    let (status, _) = server
        .send(&server.player, "GET", &path, None, Some("red"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server
        .send(
            &server.player,
            "GET",
            "/worlds/w/reminders",
            None,
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let wrong = json!({"kind": "trigger", "map": map, "id": 1, "rearm": true});
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/edits",
            Some(wrong),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        numbers(&server, &server.player, Some("red")).await,
        before,
        "setting one raises nothing"
    );

    // It fires. The player is told of the walk alone.
    let body = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": [{"x": "2", "y": "1"}]}}});
    let (_, walked) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("red"),
        )
        .await;
    assert_eq!(walked["kind"], "accepted", "{walked}");
    let told = player.next().await;
    assert_eq!(
        told["changes"],
        json!(["action", "moved"]),
        "the first it hears: {told}"
    );
    let told_gm = gm.next().await;
    assert!(
        told_gm["changes"].to_string().contains("reminder"),
        "{told_gm}"
    );
    let answers = all_red_can_ask(&server, map, red).await;
    for secret in ["Boomnote", "Spotword", "reminder", "trigger"] {
        assert!(!answers.contains(secret), "{secret} in {answers}");
    }

    // Two GMs share the list, and the first to clear it clears it for all.
    let list = server.gm_get("/reminders").await;
    let note = &list["reminders"][0];
    assert_eq!(note["note"], "Boomnote", "{list}");
    assert_eq!(note["title"], "Red reached Spotword.", "{list}");
    let id = note["id"].as_u64().unwrap();
    let mut second = server.stream(&server.gm, None).await;
    let path = format!("/worlds/w/reminders/{id}");
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            &path,
            Some(json!({"kind": "done"})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, done) = server
        .send(
            &server.gm,
            "POST",
            &path,
            Some(json!({"kind": "again"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["kind"], "accepted", "{done}");
    let told = second.next().await;
    assert!(told["changes"].to_string().contains("trigger"), "{told}");
    let told = second.next().await;
    assert_eq!(told["changes"], json!(["reminder"]), "{told}");
    assert_eq!(server.gm_get("/reminders").await["reminders"], json!([]));
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    assert_eq!(list["triggers"][0]["spent"], false, "set again: {list}");

    // Nothing came to the player: a move by the GM is the next they hear.
    let imp = server.id("Impling").await;
    server
        .edit(json!({"kind": "place", "entity": imp, "at": {"x": "10", "y": "2"}}))
        .await;
    let told = player.next().await;
    assert_eq!(told["changes"], json!(["edit"]), "{told}");
}

/// A stream which falls behind on drawings alone, which are not on the
/// Timeline, is still told it missed something, and to read again (see
/// Updates in docs/API.md).
#[tokio::test]
async fn a_stream_which_falls_behind_on_drawings_is_told_to_read_again() {
    let server = server().await;
    let map = the_map(&server).await;
    let path = format!("/worlds/w/maps/{map}/drawings");
    let mut stream = server.stream(&server.player, Some("red")).await;
    let line = json!({"kind": "arrow", "points": [{"x": "1", "y": "1"}, {"x": "2", "y": "2"}], "color": "#112233"});
    for _ in 0..NOTICE_BUFFER + 10 {
        let (status, made) = server
            .send(&server.gm, "POST", &path, Some(line.clone()), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{made}");
    }
    let told = stream.next().await;
    assert_eq!(told["changes"], json!(["behind"]), "{told}");
}

#[tokio::test]
async fn drawings_are_table_talk_for_those_who_may_see_them() {
    let server = server().await;
    let map = the_map(&server).await;
    let path = format!("/worlds/w/maps/{map}/drawings");
    let mut stream = server.stream(&server.player, Some("red")).await;
    let before = numbers(&server, &server.player, Some("red")).await;
    let timeline = |_: ()| server.gm_get("/timeline");
    let entries = timeline(()).await["entries"].as_array().unwrap().len();

    let line = json!({"kind": "arrow", "points": [{"x": "1", "y": "1"}, {"x": "2", "y": "2"}], "color": "#112233"});
    let (status, made) = server
        .send(&server.player, "POST", &path, Some(line), Some("red"))
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let id = made["id"].as_u64().unwrap();
    let told = stream.next().await;
    assert_eq!(told["changes"], json!(["drawing"]), "{told}");

    // The GM's own, for the GM alone, tells no player anything.
    let secret = json!({"kind": "text", "points": [{"x": "3", "y": "3"}], "text": "Plotword", "secret": true});
    let (status, made) = server
        .send(&server.gm, "POST", &path, Some(secret.clone()), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let (status, _) = server
        .send(&server.player, "POST", &path, Some(secret), Some("red"))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let secret_id = made["id"].as_u64().unwrap();
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(seen["drawings"].as_array().unwrap().len(), 1, "{seen}");
    assert!(!seen.to_string().contains("Plotword"));
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(gm["drawings"].as_array().unwrap().len(), 2, "{gm}");

    // It is not on the Timeline, and nothing rises.
    assert_eq!(
        timeline(()).await["entries"].as_array().unwrap().len(),
        entries
    );
    assert_eq!(numbers(&server, &server.player, Some("red")).await, before);

    // Only its author or the GM removes it.
    let (status, _) = server
        .send(
            &server.player,
            "DELETE",
            &format!("{path}/{id}"),
            None,
            Some("blue"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server
        .send(
            &server.player,
            "DELETE",
            &format!("{path}/{secret_id}"),
            None,
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "as if it were not there");
    let (status, _) = server
        .send(
            &server.player,
            "DELETE",
            &format!("{path}/{id}"),
            None,
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let told = stream.next().await;
    assert_eq!(told["changes"], json!(["drawing"]), "{told}");
    let (status, _) = server
        .send(
            &server.gm,
            "DELETE",
            &format!("{path}/{secret_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    // None left, so left out (see Missing in docs/API.md)
    assert!(gm.get("drawings").is_none(), "{gm}");

    // The GM removes a player's, which the player is told of; once gone, it
    // is not there to remove again.
    let box_ = json!({"kind": "box", "points": [{"x": "1", "y": "1"}, {"x": "2", "y": "2"}]});
    let (status, made) = server
        .send(&server.player, "POST", &path, Some(box_), Some("red"))
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let theirs = format!("{path}/{}", made["id"].as_u64().unwrap());
    assert_eq!(stream.next().await["changes"], json!(["drawing"]));
    let (status, _) = server.send(&server.gm, "DELETE", &theirs, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stream.next().await["changes"], json!(["drawing"]));
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert!(seen.get("drawings").is_none(), "{seen}");
    let (status, _) = server.send(&server.gm, "DELETE", &theirs, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let bad = json!({"kind": "scribble", "points": [{"x": "1", "y": "1"}]});
    let (status, _) = server
        .send(&server.gm, "POST", &path, Some(bad), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let off = json!({"kind": "line", "points": [{"x": "99", "y": "1"}]});
    let (status, _) = server
        .send(&server.gm, "POST", &path, Some(off), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_gm_brings_everyone_to_a_map() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, blue) = (server.id("Red").await, server.id("Blue").await);
    server
        .edit(json!({"kind": "move", "entity": red, "to": "off_map"}))
        .await;
    let answer = server.edit(json!({"kind": "bring", "map": map})).await;
    assert_eq!(answer["kind"], "accepted", "{answer}");
    let seen = server.gm_get(&format!("/maps/{map}")).await;
    // The hall has no entry, so Red is placed near what stands there (see
    // Placing on a map in docs/engine/maps.md), not left in the tray
    let tray = seen["tray"].as_array().unwrap();
    assert!(!tray.iter().any(|t| t["id"] == red), "{seen}");
    let tokens = seen["tokens"].as_array().unwrap();
    assert!(tokens.iter().any(|t| t["id"] == red), "{seen}");
    assert!(tokens.iter().any(|t| t["id"] == blue), "already there");
}

/// A notice is made for each viewer as their stream sends it, which may be
/// after the world has moved on. What moved unseen must not be told because
/// it can be seen by then (see What a review of the event stream found in
/// BACKLOG.md).
#[tokio::test]
async fn a_walk_unseen_is_not_told_once_it_can_be_seen() {
    let server = server().await;
    let map = the_map(&server).await;
    let (imp, gate) = (server.id("Impling").await, server.id("Gate").await);
    // Neither stream is read until both changes are made.
    let mut player = server.stream(&server.player, Some("red")).await;
    let before = server.red("").await.1["last_entry"].as_u64().unwrap();
    let mut gm = server.stream(&server.gm, None).await;

    // The Impling walks behind the shut gate.
    let route = json!([{"x": "8", "y": "2"}, {"x": "8", "y": "3"}, {"x": "9", "y": "3"}]);
    let body = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": route}}});
    let (_, walked) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/actions",
            Some(body),
            Some("imp"),
        )
        .await;
    assert_eq!(walked["kind"], "accepted", "{walked}");

    // Then the gate opens, and Red sees it where it stopped.
    let open = json!({"kind": "set", "entity": gate, "attribute": "OPEN", "value": {"kind": "bool", "value": true}});
    server.edit(open).await;
    let seen = server.red(&format!("/maps/{map}")).await.1;
    let tokens = seen["tokens"].as_array().unwrap();
    let there = tokens.iter().find(|t| t["name"] == "Impling");
    assert_eq!(there.unwrap()["at"], json!({"x": "9", "y": "3"}), "{seen}");

    // Red is told nothing of the walk, which it did not see.
    for _ in 0..2 {
        let told = player.next().await;
        let moved = told["moved"].as_array().cloned().unwrap_or_default();
        assert!(!moved.iter().any(|m| m["entity"] == imp), "{told}");
    }
    let told = gm.next().await;
    assert_eq!(told["moved"][0]["entity"], imp, "{told}");
    assert_eq!(
        told["moved"][0]["from"],
        json!({"x": "9", "y": "2"}),
        "{told}"
    );

    // Nor once Red reconnects, and is told at once of all it missed.
    let mut again = server
        .stream_after(&server.player, Some("red"), Some(before))
        .await;
    let told = again.next().await;
    assert_eq!(
        told["changes"],
        json!(["action", "edit", "behind"]),
        "{told}"
    );
    assert!(told.get("moved").is_none(), "{told}");
}

#[tokio::test]
async fn the_seat_list_names_what_a_seat_plays_only_if_the_asker_can_see_it() {
    let server = server().await;
    // Blue's seat plays the imp, past the wall, which Red cannot see
    let played = server
        .edit(json!({"kind": "play", "seat": "blue", "entity": "imp"}))
        .await;
    assert_eq!(played["kind"], "accepted", "{played}");
    let (status, seats) = server.red("/seats").await;
    assert_eq!(status, StatusCode::OK, "{seats}");
    let text = seats.to_string();
    assert!(text.contains("Blue"), "{text}");
    assert!(!text.contains("Impling"), "{text}");
    // The GM is told
    let gm = server.gm_get("/seats").await.to_string();
    assert!(gm.contains("Impling"), "{gm}");
}
