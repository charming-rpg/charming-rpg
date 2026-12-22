//! Maps over the API (see Maps in docs/API.md). A player is asked for
//! everything a GM is, on a map with something hidden, as a secret is easy to
//! leak through a reach, a measure or a notice.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

mod support;
use support::skirmish::{self, Server, names};

const SYSTEM: &str = r##"
system "skirmish" {
  name    = "Skirmish"
  version = "0.1.0"
  space {
    unit      = "foot"
    units     = "feet"
    diagonals = [1, 2]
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
  attribute "STRUCK" {
    type    = number
    default = 0
  }
  token {
    color = "#b5482c"
    bar "life" {
      value   = self.LIF
      max     = 5
      visible = viewer == self
    }
    badge "tough" {
      text = "T"
      when = self.LIF > 3
    }
  }
}

entity_type "lurker" {
  extends = being
  visible = false
}

entity_type "thing" {
  token {
    scenery = true
    label   = "Xy"
  }
}

event "bump" {}

event "snared" {
  label = "A snare"

  param "name" {
    type  = string
    label = "What it is"
  }
  param "bite" {
    type    = number
    label   = "Bite"
    options = [1, 2]
    default = 1
  }
}

rule "snare_it" {
  on         = snared
  applies_to = being
  effect "change" {
    attribute = self.LIF
    by        = -trigger.bite
  }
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

action "blink" {
  label = "Blink"
  actor = being
  when  = self.position != null
  input "there" {
    point {
      range = 50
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
      shape = circle(each, 5)
      range = 100
    }
  }
  message = "Boom."
}

reaction "strike" {
  on       = engine.moved
  actor    = being
  label    = "Strike?"
  when     = trigger.target != self && trigger.step == 2
  effect "change" {
    attribute = self.STRUCK
    by        = 1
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

view "play" {
  subject = viewer
  panels  = [scene, actions]
}

view "character_sheet" {
  subject = viewer
  panels  = [actions]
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

map "pit" {
  type    = place
  name    = "Pit"
  grid    = "square"
  columns = 10
  rows    = 8
  scale   = 5
  wall {
    points = [point(3, 0), point(3, 4)]
  }
}

map "far" {
  type    = place
  name    = "Far hall"
  grid    = "hex"
  columns = 6
  rows    = 6
  scale   = 10
  orientation = "flat"
}

entity "attic" {
  type = place
  name = "Attic"
}

entity "red" {
  type     = being
  name     = "Red"
  location = pit
  at       = point(1, 1)
}

entity "blue" {
  type     = being
  name     = "Blue"
  location = pit
  at       = point(1, 3)
}

entity "ghost" {
  type     = lurker
  name     = "Hidden Ghost"
  location = pit
  at       = point(2, 2)
}

entity "crate" {
  type     = thing
  name     = "Crate"
  location = pit
}

entity "lost" {
  type = thing
  name = "Lost Crown"
}

entity "far_one" {
  type     = thing
  name     = "Statue"
  location = far
  at       = point(1, 1)
}

entity "up_there" {
  type     = thing
  name     = "Trunk"
  location = attic
}
"##;

async fn server() -> Server {
    skirmish::server(SYSTEM, SCENARIO).await
}

/// Something's id, by name, as the GM.
async fn id(server: &Server, name: &str) -> u64 {
    let list = server.gm_get("/entities").await;
    let list = list["entities"].as_array().unwrap();
    let found = list.iter().find(|e| e["name"] == name).unwrap();
    found["id"].as_u64().unwrap()
}

async fn the_map(server: &Server) -> u64 {
    let (_, list) = server.red("/maps").await;
    list["maps"][0]["id"].as_u64().unwrap()
}

#[tokio::test]
async fn a_player_is_told_of_their_own_map_and_the_gm_of_all_of_them() {
    let server = server().await;
    let (status, list) = server.red("/maps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(names(&list["maps"]), ["Pit"]);
    assert_eq!(list["maps"][0]["grid"], "square");
    assert_eq!(list["maps"][0]["here"], true);
    assert_eq!(list["maps"][0]["at"], json!({"x": "1", "y": "1"}));

    let all = server.gm_get("/maps").await;
    assert_eq!(names(&all["maps"]), ["Pit", "Far hall", "Attic"]);
    assert_eq!(all["maps"][2]["grid"], "none");

    // Another map is as if it were not there.
    let far = all["maps"][1]["id"].as_u64().unwrap();
    let (known, one) = server.red(&format!("/maps/{far}")).await;
    let (unknown, other) = server.red("/maps/9999").await;
    assert_eq!(
        (known, unknown),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    assert_eq!(
        one["error"]
            .as_str()
            .unwrap()
            .replace(&far.to_string(), "9999"),
        other["error"]
    );
    let looked = server.gm_get(&format!("/maps/{far}")).await;
    assert_eq!(looked["grid"]["kind"], "hex");
    assert_eq!(looked["grid"]["orientation"], "flat");
}

#[tokio::test]
async fn a_map_has_its_geometry_walls_and_tokens() {
    let server = server().await;
    let map = the_map(&server).await;
    let (status, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(
        seen["grid"],
        json!({"kind": "square", "columns": 10, "rows": 8, "scale": "5"})
    );
    assert_eq!(seen["unit"], "foot");
    assert_eq!(seen["units"], "feet");
    assert_eq!(
        seen["walls"][0]["points"],
        json!([{"x": "3", "y": "0"}, {"x": "3", "y": "4"}])
    );
    let red = &seen["tokens"][0];
    assert_eq!(red["name"], "Red");
    assert_eq!(red["label"], "Re");
    assert_eq!(red["kind"], "character");
    assert_eq!(red["color"], "#b5482c");
    assert_eq!(red["yours"], true);
    assert_eq!(red["cells"], json!([{"x": "1", "y": "1"}]));
    assert_eq!(
        red["bars"][0],
        json!({"name": "life", "value": "5", "max": "5"})
    );
    assert_eq!(red["badges"][0], json!({"name": "tough", "text": "T"}));
    // A bar for its own player alone.
    assert_eq!(seen["tokens"][1]["bars"], json!([]));
    assert_eq!(seen["tokens"][1]["badges"][0]["text"], "T");
    assert_eq!(seen["tokens"][1]["yours"], false);
}

#[tokio::test]
async fn nothing_hidden_is_in_any_answer_to_a_player() {
    let server = server().await;
    let map = the_map(&server).await;
    let (ghost, red) = (server.id("Hidden Ghost").await, server.id("Red").await);
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(names(&gm["tokens"]), ["Red", "Blue", "Hidden Ghost"]);
    assert_eq!(gm["tokens"][2]["hidden"], true);
    assert_eq!(gm["tokens"][0]["hidden"], false);
    assert_eq!(names(&gm["tray"]), ["Crate", "Lost Crown"]);
    assert_eq!(gm["tray"][1]["place"], "off_map");
    assert_eq!(gm["tray"][0]["place"], "map");
    // Scenery by `token`, with its own label.
    assert_eq!(gm["tray"][0]["kind"], "scenery");
    assert_eq!(gm["tray"][0]["label"], "Xy");

    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(names(&seen["tokens"]), ["Red", "Blue"]);
    assert_eq!(seen["tray"], json!([]));
    let text = seen.to_string();
    assert!(!text.contains("Ghost") && !text.contains("Crown"), "{text}");

    // A route goes through what the player does not know of.
    let path = format!("/maps/{map}/reach?entity={red}&action=walk");
    let (_, reach) = server.red(&path).await;
    let cells = reach["cells"].as_array().unwrap();
    assert!(cells.iter().any(|c| c["at"] == json!({"x": "2", "y": "2"})));
    assert!(!reach.to_string().contains("Ghost"));

    // Measuring to it is just like measuring to nothing.
    let (hidden, one) = server
        .red(&format!("/maps/{map}/measure?from={red}&to={ghost}"))
        .await;
    let (nothing, other) = server
        .red(&format!("/maps/{map}/measure?from={red}&to=9999"))
        .await;
    assert_eq!(
        (hidden, nothing),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    assert_eq!(one, other);

    // An area leaves it out.
    let body = json!({"entity": red, "action": "blast", "at": {"x": "2", "y": "2"}});
    let path = format!("/worlds/w/maps/{map}/area");
    let (_, covers) = server
        .send(
            &server.player,
            "POST",
            &path,
            Some(body.clone()),
            Some("red"),
        )
        .await;
    assert!(!covers.to_string().contains("Ghost"), "{covers}");
    let (_, all) = server
        .send(&server.gm, "POST", &path, Some(body), None)
        .await;
    assert!(
        names(&all["entities"]).contains(&"Hidden Ghost".to_string()),
        "{all}"
    );

    // A map the player is not on, and looking as someone else.
    let (status, _) = server.red(&format!("/maps/{map}?as=blue")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let as_blue = server.gm_get(&format!("/maps/{map}?as=blue")).await;
    assert_eq!(names(&as_blue["tokens"]), ["Red", "Blue"]);
    assert_eq!(as_blue["tray"], json!([]));
}

#[tokio::test]
async fn reach_is_for_its_controller_and_gives_all_a_client_needs() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, blue) = (server.id("Red").await, server.id("Blue").await);
    let (status, reach) = server
        .red(&format!("/maps/{map}/reach?entity={red}&action=walk"))
        .await;
    assert_eq!(status, StatusCode::OK, "{reach}");
    assert_eq!(reach["limit"], "40");
    assert_eq!(reach["start"], json!({"x": "1", "y": "1"}));
    let at = |p: Value| {
        let cells = reach["cells"].as_array().unwrap();
        cells.iter().find(|c| c["at"] == p).cloned()
    };
    let cell = at(json!({"x": "2", "y": "1"})).unwrap();
    assert_eq!(cell["cost"], "5");
    assert_eq!(cell["steps"], 1);
    assert_eq!(cell["previous"], json!({"x": "1", "y": "1"}));
    assert_eq!(cell["can_stop"], true);
    // The far side of the wall takes the way round.
    assert_eq!(at(json!({"x": "3", "y": "1"})).unwrap()["cost"], "35");

    let other = format!("/maps/{map}/reach?entity={blue}&action=walk");
    assert_eq!(server.red(&other).await.0, StatusCode::FORBIDDEN);
    assert!(server.gm_get(&other).await["cells"].is_array());
    let wrong = format!("/maps/{map}/reach?entity={red}&action=blink");
    assert_eq!(server.red(&wrong).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn measuring_goes_by_the_games_rules() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, blue) = (server.id("Red").await, server.id("Blue").await);
    let (_, by_points) = server
        .red(&format!("/maps/{map}/measure?from=1,1&to=3,3"))
        .await;
    // Two diagonals, at one then two.
    assert_eq!(by_points, json!({"distance": "15", "text": "15 feet"}));
    let (_, tokens) = server
        .red(&format!("/maps/{map}/measure?from={red}&to={blue}"))
        .await;
    assert_eq!(tokens["distance"], "10");
    let (_, one) = server
        .red(&format!("/maps/{map}/measure?from=1,1&to=1,1"))
        .await;
    assert_eq!(one["text"], "0 feet");
    let (status, _) = server
        .red(&format!("/maps/{map}/measure?from=x&to=1,1"))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = server
        .red(&format!("/maps/{map}/measure?from=99,1&to=1,1"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_area_says_what_it_would_cover_and_changes_nothing() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let before = server.gm_get("").await["last_entry"].clone();
    let path = format!("/worlds/w/maps/{map}/area");
    let body = json!({"entity": red, "action": "blast", "at": {"x": "1", "y": "2"}});
    let (status, covers) = server
        .send(&server.player, "POST", &path, Some(body), Some("red"))
        .await;
    assert_eq!(status, StatusCode::OK, "{covers}");
    assert_eq!(covers["refused"], Value::Null);
    assert!(
        covers["cells"]
            .as_array()
            .unwrap()
            .contains(&json!({"x": "1", "y": "2"}))
    );
    assert_eq!(names(&covers["entities"]), ["Red", "Blue"]);
    assert_eq!(server.gm_get("").await["last_entry"], before);

    let body = json!({"entity": red, "action": "blast", "at": {"x": "99", "y": "2"}});
    let (_, far) = server
        .send(&server.player, "POST", &path, Some(body), Some("red"))
        .await;
    assert!(far["refused"].is_string(), "{far}");
    let body = json!({"entity": red, "action": "walk", "at": {"x": "1", "y": "2"}});
    let (status, _) = server
        .send(&server.player, "POST", &path, Some(body), Some("red"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn take(server: &Server, action: Value) -> Value {
    let (status, outcome) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/actions",
            Some(action),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    outcome
}

#[tokio::test]
async fn actions_ask_for_routes_points_and_areas_and_take_them() {
    let server = server().await;
    let map = the_map(&server).await;
    let (_, list) = server.red("/actions").await;
    let listed = list["actions"].as_array().unwrap();
    assert_eq!(listed[0]["wants"]["route"]["kind"], "path");
    assert_eq!(listed[1]["wants"]["there"]["kind"], "point");
    assert_eq!(listed[2]["wants"]["where"]["kind"], "area");

    let walked = take(
        &server,
        json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": [{"x": "2", "y": "1"}]}}}),
    )
    .await;
    assert_eq!(walked["kind"], "accepted", "{walked}");
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(seen["tokens"][0]["at"], json!({"x": "2", "y": "1"}));

    let blinked = take(
        &server,
        json!({"action": "blink", "inputs": {"there": {"kind": "point", "at": {"x": "5", "y": "5"}}}}),
    )
    .await;
    assert_eq!(blinked["kind"], "accepted", "{blinked}");
    let blasted = take(
        &server,
        json!({"action": "blast", "inputs": {"where": {"kind": "area", "at": {"x": "5", "y": "5"}}}}),
    )
    .await;
    assert_eq!(blasted["kind"], "accepted", "{blasted}");

    let refused = take(
        &server,
        json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": [{"x": "8", "y": "7"}]}}}),
    )
    .await;
    assert_eq!(refused["kind"], "rejected", "{refused}");
    assert!(
        refused["reason"].as_str().unwrap().contains("not next to"),
        "{refused}"
    );
}

#[tokio::test]
async fn while_a_prompt_waits_a_walk_shows_how_far_it_has_got() {
    let server = server().await;
    let map = the_map(&server).await;
    let walk = json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": [{"x": "2", "y": "1"}, {"x": "2", "y": "2"}, {"x": "2", "y": "3"}]}}});
    let stopped = take(&server, walk).await;
    assert_eq!(stopped["kind"], "waiting", "{stopped}");
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(seen["tokens"][0]["at"], json!({"x": "2", "y": "2"}));
    let (_, list) = server.red("/maps").await;
    assert_eq!(list["maps"][0]["at"], json!({"x": "2", "y": "2"}));
    let (_, view) = server.red("/views/play").await;
    assert_eq!(
        view["panels"][0]["tokens"][0]["at"],
        json!({"x": "2", "y": "2"})
    );
}

#[tokio::test]
async fn nothing_in_the_tray_is_told_to_a_player_with_no_fog() {
    let server = server().await;
    let crate_id = server.id("Crate").await;
    let (_, near) = server.red("/nearby").await;
    assert!(!near.to_string().contains("Crate"), "{near}");
    assert_eq!(
        server.red(&format!("/look/{crate_id}")).await.0,
        StatusCode::NOT_FOUND
    );

    server
        .edit(json!({"kind": "place", "entity": crate_id, "at": {"x": "5", "y": "5"}}))
        .await;
    let (_, near) = server.red("/nearby").await;
    assert!(near.to_string().contains("Crate"), "{near}");
}

/// A point a client sends is an object, and only so, as every answer
/// gives one (see Requests in docs/API.md); a pair is refused, saying where.
#[tokio::test]
async fn a_point_sent_as_a_pair_is_refused() {
    let server = server().await;
    let red = server.id("Red").await;
    let map = the_map(&server).await;
    let (status, said) = server
        .send(
            &server.player,
            "POST",
            &format!("/worlds/w/maps/{map}/free-move"),
            Some(json!({"entity": red, "at": ["5", "5"], "check": true})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let error = said["error"].as_str().unwrap();
    assert!(error.contains("`at`"), "{error}");
    assert!(error.contains("expected a point"), "{error}");
}

#[tokio::test]
async fn the_gm_places_takes_up_and_sends_off_the_map() {
    let server = server().await;
    let map = the_map(&server).await;
    let crate_id = server.id("Crate").await;
    let lost = server.id("Lost Crown").await;
    let tick = server.gm_get("").await["tick"].clone();
    let placed = server
        .edit(
            json!({"kind": "place", "entity": crate_id, "at": {"x": "5", "y": "5"}, "facing": "90"}),
        )
        .await;
    assert_eq!(placed["kind"], "accepted", "{placed}");
    let seen = server.gm_get(&format!("/maps/{map}")).await;
    let token = |seen: &Value, name: &str| {
        let all = seen["tokens"].as_array().unwrap();
        all.iter().find(|t| t["name"] == name).cloned()
    };
    let standing = token(&seen, "Crate").unwrap();
    assert_eq!(standing["at"], json!({"x": "5", "y": "5"}));
    assert_eq!(standing["facing"], "90");
    assert_ne!(server.gm_get("").await["tick"], tick);

    // From the Off Map, naming the map.
    let onto = server
        .edit(json!({"kind": "place", "entity": lost, "map": map, "at": {"x": "6", "y": "5"}}))
        .await;
    assert_eq!(onto["kind"], "accepted", "{onto}");
    let needs = server
        .edit(json!({"kind": "move", "entity": lost, "to": "off_map"}))
        .await;
    assert_eq!(needs["kind"], "accepted");
    let no_map = server
        .edit(json!({"kind": "place", "entity": lost, "at": {"x": "6", "y": "5"}}))
        .await;
    assert_eq!(no_map["kind"], "halted");
    assert!(
        no_map["reason"].as_str().unwrap().contains("say which map"),
        "{no_map}"
    );

    let up = server
        .edit(json!({"kind": "unplace", "entity": crate_id}))
        .await;
    assert_eq!(up["kind"], "accepted", "{up}");
    let seen = server.gm_get(&format!("/maps/{map}")).await;
    assert!(token(&seen, "Crate").is_none());
    assert!(names(&seen["tray"]).contains(&"Crate".to_string()));
    assert_eq!(seen["tray"][0]["place"], "map");
    let twice = server
        .edit(json!({"kind": "unplace", "entity": crate_id}))
        .await;
    assert_eq!(twice["kind"], "halted");

    // A map itself stays where it is.
    let moved = server
        .edit(json!({"kind": "move", "entity": map, "to": "off_map"}))
        .await;
    assert_eq!(moved["kind"], "halted");
}

#[tokio::test]
async fn a_batch_is_one_tick_and_one_entry_and_all_or_nothing() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, blue) = (server.id("Red").await, server.id("Blue").await);
    let before = server.entries().await;
    let tick = server.gm_get("").await["tick"].as_u64().unwrap();
    let done = server
        .edit(
            json!({"kind": "batch", "reason": "Everyone shuffles", "edits": [
                {"kind": "place", "entity": red, "at": {"x": "4", "y": "1"}},
                {"kind": "place", "entity": blue, "at": {"x": "4", "y": "2"}},
            ]}),
        )
        .await;
    assert_eq!(done["kind"], "accepted", "{done}");
    assert_eq!(server.gm_get("").await["tick"], tick + 1);
    let after = server.entries().await;
    let new = &after[before.len()..];
    let edited = new.iter().filter(|e| e["kind"] == "edited");
    assert_eq!(edited.count(), 1);
    assert_eq!(new.iter().filter(|e| e["kind"] == "moved").count(), 2);

    let refused = server
        .edit(json!({"kind": "batch", "edits": [
            {"kind": "place", "entity": red, "at": {"x": "8", "y": "1"}},
            {"kind": "place", "entity": blue, "at": {"x": "99", "y": "2"}},
        ]}))
        .await;
    assert_eq!(refused["kind"], "halted", "{refused}");
    let seen = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(seen["tokens"][0]["at"], json!({"x": "4", "y": "1"}));

    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/edits",
            Some(json!({"kind": "batch", "edits": [
                {"kind": "unplace", "entity": red, "reason": "No"},
            ]})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn every_edit_is_refused_to_a_player() {
    let server = server().await;
    let red = server.id("Red").await;
    for body in [
        json!({"kind": "place", "entity": red, "at": {"x": "4", "y": "1"}}),
        json!({"kind": "unplace", "entity": red}),
        json!({"kind": "move", "entity": red, "to": "off_map"}),
        json!({"kind": "batch", "edits": []}),
    ] {
        let (status, _) = server
            .send(
                &server.player,
                "POST",
                "/worlds/w/edits",
                Some(body),
                Some("red"),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn notices_give_the_steps_of_what_a_viewer_can_see_move() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, ghost) = (server.id("Red").await, server.id("Hidden Ghost").await);
    let mut player = server.stream(&server.player, Some("blue")).await;
    let mut gm = server.stream(&server.gm, None).await;

    // Something hidden moves.
    server
        .edit(json!({"kind": "place", "entity": ghost, "at": {"x": "6", "y": "6"}}))
        .await;
    let told = player.next().await;
    assert_eq!(told["changes"], json!(["edit"]), "{told}");
    assert!(told.get("moved").is_none(), "{told}");
    let told = gm.next().await;
    assert_eq!(told["changes"], json!(["edit", "moved"]));
    assert_eq!(
        told["moved"],
        json!([{"entity": ghost, "map": map, "from": {"x": "2", "y": "2"}, "steps": [{"x": "6", "y": "6"}]}])
    );

    // A walk of several steps is one move. Blue's reaction is cancelled by
    // the GM, so the whole of it is done.
    server
        .send(
            &server.player,
            "POST",
            "/worlds/w/actions",
            Some(json!({"action": "walk", "inputs": {"route": {"kind": "path", "points": [{"x": "2", "y": "1"}, {"x": "2", "y": "2"}, {"x": "2", "y": "3"}]}}})),
            Some("red"),
        )
        .await;
    let (_, summary) = server.red("").await;
    let prompt = summary["prompt"]["id"].as_u64().unwrap();
    let path = format!("/worlds/w/prompt?prompt={prompt}");
    let (status, answer) = server.send(&server.gm, "DELETE", &path, None, None).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let mut heard = Value::Null;
    for _ in 0..4 {
        heard = player.next().await;
        if heard.get("moved").is_some() {
            break;
        }
    }
    assert_eq!(
        heard["moved"],
        json!([{"entity": red, "map": map, "from": {"x": "1", "y": "1"}, "steps": [{"x": "2", "y": "1"}, {"x": "2", "y": "2"}, {"x": "2", "y": "3"}]}]),
    );
    assert!(
        heard["changes"]
            .as_array()
            .unwrap()
            .contains(&json!("moved"))
    );

    // Off the map, a thing with no position says `map`.
    server
        .edit(json!({"kind": "move", "entity": red, "to": "off_map"}))
        .await;
    let told = player.next().await;
    assert!(
        told["changes"].as_array().unwrap().contains(&json!("map")),
        "{told}"
    );
    assert_eq!(told["moved"][0]["steps"], json!([]));
}

#[tokio::test]
async fn a_player_is_told_the_gm_edited_a_map_with_no_fog() {
    let server = server().await;
    let map = the_map(&server).await;
    let mut player = server.stream(&server.player, Some("blue")).await;
    let wall = json!({"points": [{"x": "4", "y": "2"}, {"x": "9", "y": "2"}], "stops": ["move"]});
    server
        .edit(json!({"kind": "wall", "map": map, "add": wall}))
        .await;
    let told = player.next().await;
    assert_eq!(told["changes"], json!(["edit", "map"]), "{told}");
}

#[tokio::test]
async fn a_map_panel_shows_where_it_can_and_nothing_where_it_cannot() {
    let server = server().await;
    let map = the_map(&server).await;
    let (_, view) = server.red("/views/play").await;
    let panel = &view["panels"][0];
    assert_eq!(panel["kind"], "map");
    assert_eq!(panel["map"], map);
    assert_eq!(panel["grid"], "square");
    assert_eq!(panel["name"], "Pit");
    assert_eq!(names(&panel["tokens"]), ["Red", "Blue"]);

    // On a map with no positions the panel shows nothing.
    let attic = server.id("Attic").await;
    server
        .edit(json!({"kind": "move", "entity": "red", "to": attic}))
        .await;
    let (_, view) = server.red("/views/play").await;
    assert_eq!(view["panels"][0]["kind"], "actions");
}

/// Show on map, pressed in a window with no map, asks the GM's other windows
/// in whatever browser: the server tells the GM's streams, and no player.
#[tokio::test]
async fn a_ping_for_the_gms_windows_reaches_them_and_no_player() {
    let server = server().await;
    let map = the_map(&server).await;
    let path = format!("/worlds/w/maps/{map}/pings");
    let mut player = server.stream(&server.player, Some("red")).await;
    let mut gm = server.stream(&server.gm, None).await;
    let ours = json!({"at": {"x": "3", "y": "3"}, "view": true, "gm": true});
    let (status, _) = server
        .send(&server.gm, "POST", &path, Some(ours), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        gm.next().await["ping"],
        json!({"map": map, "at": {"x": "3", "y": "3"}, "view": true, "gm": true})
    );
    // The player's next notice is the one after it, for everyone
    let all = json!({"at": {"x": "4", "y": "3"}});
    let (status, _) = server
        .send(&server.gm, "POST", &path, Some(all), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        player.next().await["ping"],
        json!({"map": map, "at": {"x": "4", "y": "3"}, "view": false})
    );
    // Nor may a player send one
    let theirs = json!({"at": {"x": "3", "y": "3"}, "gm": true});
    let (status, _) = server
        .send(&server.player, "POST", &path, Some(theirs), Some("red"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_ping_is_for_everyone_who_knows_the_map_and_is_not_on_the_timeline() {
    let server = server().await;
    let map = the_map(&server).await;
    let path = format!("/worlds/w/maps/{map}/pings");
    let mut player = server.stream(&server.player, Some("red")).await;
    let before = server.entries().await.len();
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            &format!("/worlds/w/maps/{map}/pings"),
            Some(json!({"at": {"x": "3", "y": "3"}, "view": true})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(server.entries().await.len(), before);
    let heard = player.next().await;
    assert_eq!(heard["changes"], json!([]));
    assert_eq!(
        heard["ping"],
        json!({"map": map, "at": {"x": "3", "y": "3"}, "view": true})
    );

    // Only the GM can move views.
    let body = json!({"at": {"x": "3", "y": "3"}, "view": true});
    let (status, _) = server
        .send(&server.player, "POST", &path, Some(body), Some("red"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Off the map, and past the limit.
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            &path,
            Some(json!({"at": {"x": "99", "y": "3"}})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body = || Some(json!({"at": {"x": "3", "y": "3"}}));
    let (status, _) = server
        .send(&server.player, "POST", &path, body(), Some("red"))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = server
        .send(&server.player, "POST", &path, body(), Some("red"))
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // Blue has pings of their own, though both play with one token.
    let (status, _) = server
        .send(&server.player, "POST", &path, body(), Some("blue"))
        .await;
    assert_eq!(status, StatusCode::OK);

    // A map they do not know of is as if it were not there.
    let far = server.gm_get("/maps").await;
    let far = far["maps"].as_array().unwrap();
    let far = far.iter().find(|m| m["name"] == "Far hall").unwrap();
    let other = format!("/worlds/w/maps/{}/pings", far["id"]);
    let (status, _) = server.send(&server.gm, "POST", &other, body(), None).await;
    assert_eq!(status, StatusCode::OK);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let (status, _) = server.send(&server.gm, "POST", &path, body(), None).await;
    assert_eq!(status, StatusCode::OK);
    // The stream skips the one on the map they do not know of.
    let heard = player.next().await;
    assert_eq!(heard["ping"]["map"], json!(map));
    let (status, _) = server
        .send(&server.player, "POST", &other, body(), Some("red"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_free_move_is_for_a_player_where_it_is_on_and_only_the_gm_hears_of_it() {
    let server = server().await;
    let map = the_map(&server).await;
    let (red, blue) = (id(&server, "Red").await, id(&server, "Blue").await);
    let path = format!("/worlds/w/maps/{map}/free-move");
    let red_says = |body: Value| {
        let path = path.clone();
        let server = &server;
        async move {
            server
                .send(&server.player, "POST", &path, Some(body), Some("red"))
                .await
        }
    };
    let summary = server.gm_get("").await;
    assert_eq!(
        summary["free_move"],
        json!({"on": false, "set_by": "system"})
    );
    let (status, _) = red_says(json!({"entity": red, "at": {"x": "2", "y": "1"}})).await;
    assert_eq!(status, StatusCode::CONFLICT);

    server.edit(json!({"kind": "free_move", "on": true})).await;
    let summary = server.gm_get("").await;
    assert_eq!(summary["free_move"], json!({"on": true, "set_by": "gm"}));
    // Not another's character, nor the GM's.
    let (status, _) = red_says(json!({"entity": blue, "at": {"x": "2", "y": "1"}})).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let body = json!({"entity": red, "at": {"x": "2", "y": "1"}});
    let (status, _) = server
        .send(&server.gm, "POST", &path, Some(body), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Asking moves nothing, and says nothing of what is hidden. A player's
    // words for going past the far wall are about the wall alone.
    let (status, said) =
        red_says(json!({"entity": red, "at": {"x": "9", "y": "7"}, "check": true})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(said["refused"], Value::Null);
    let warned = said["warnings"].to_string();
    assert!(
        warned.contains("That is 55 feet, and Red has 40 left."),
        "{warned}"
    );
    assert!(!warned.contains("Ghost"), "{warned}");
    let (_, unseen) =
        red_says(json!({"entity": red, "at": {"x": "99", "y": "7"}, "check": true})).await;
    assert_eq!(unseen["refused"], "There is nothing there to aim at.");

    let mut gm = server.stream(&server.gm, None).await;
    let mut player = server.stream(&server.player, Some("red")).await;
    let (status, outcome) = red_says(json!({"entity": red, "at": {"x": "9", "y": "7"}})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let heard = gm.next().await;
    assert!(heard["changes"].to_string().contains("reminder"), "{heard}");
    let heard = player.next().await;
    assert!(heard["changes"].to_string().contains("moved"), "{heard}");
    assert!(!heard.to_string().contains("reminder"), "{heard}");

    // The note is for the GM.
    let (status, _) = server.red("/reminders").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let notes = server.gm_get("/reminders").await;
    let note = notes["reminders"][0].clone();
    assert_eq!(note["entity"], json!(red));
    assert_eq!(note["at"], json!({"x": "9", "y": "7"}));
    assert!(
        note["note"].as_str().unwrap().contains("free move"),
        "{note}"
    );
    let (_, views) = server.red("/views/play").await;
    assert!(!views.to_string().contains("free move"), "{views}");
    let done = format!("/worlds/w/reminders/{}", note["id"]);
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            &done,
            Some(json!({"kind": "done"})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            &done,
            Some(json!({"kind": "done"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(server.gm_get("/reminders").await["reminders"], json!([]));
    assert_eq!(server.gm_get("").await["free_move"]["on"], true);
    server.edit(json!({"kind": "free_move", "on": null})).await;
    assert_eq!(server.gm_get("").await["free_move"]["on"], false);
}

#[tokio::test]
async fn the_page_is_given_the_map_script_and_may_show_this_servers_images() {
    let server = server().await;
    let response = server
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/map.js")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let policy = response.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    assert!(policy.contains("img-src 'self' data:"), "{policy}");
}

/// The GM takes a map as a `map` block, as text; a player cannot.
#[tokio::test]
async fn the_gm_takes_a_map_as_hcl() {
    let server = server().await;
    let map = the_map(&server).await;
    let get = |token: &str| {
        Request::builder()
            .method("GET")
            .uri(format!("/api/v1/worlds/w/maps/{map}/hcl"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    };
    let response = server
        .router
        .clone()
        .oneshot(get(&server.gm))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.starts_with("map \""), "{text}");
    assert!(text.contains("grid    = \"square\""), "{text}");
    let player = server
        .router
        .clone()
        .oneshot(get(&server.player))
        .await
        .unwrap();
    assert_eq!(player.status(), StatusCode::FORBIDDEN);
}

/// Add a trigger is offered what the game has: the events it gives a
/// label, anyone of each kind on a map, the places with a map, and the
/// prepared encounters. What a trigger does is said in words, and its
/// choices given back for Edit (see Triggers in docs/API.md).
#[tokio::test]
async fn add_a_trigger_is_offered_what_the_game_has_and_says_what_it_does() {
    let server = server().await;
    let map = the_map(&server).await;
    let far = server.id("Far hall").await;
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    let offers = &list["offers"];
    assert_eq!(offers["events"][0]["name"], "snared", "{offers}");
    assert_eq!(offers["events"][0]["label"], "A snare", "{offers}");
    let bite = &offers["events"][0]["params"][1];
    assert_eq!(bite["label"], "Bite", "{offers}");
    assert_eq!(bite["kind"], "number", "{offers}");
    assert_eq!(
        bite["default"],
        json!({"kind": "number", "value": "1"}),
        "{offers}"
    );
    assert_eq!(
        bite["options"],
        json!([{"kind": "number", "value": "1"}, {"kind": "number", "value": "2"}]),
        "{offers}"
    );
    assert_eq!(
        offers["events"].as_array().unwrap().len(),
        1,
        "bump is not offered"
    );
    assert_eq!(
        offers["kinds"],
        json!([
            {"entity_type": "being", "label": "Any being"},
            {"entity_type": "lurker", "label": "Any lurker"},
            {"entity_type": "thing", "label": "Any thing"},
        ]),
        "the attic's trunk is on no map"
    );
    assert_eq!(
        offers["places"],
        json!([{"id": map, "name": "Pit"}, {"id": far, "name": "Far hall"}])
    );
    assert_eq!(offers["encounters"], json!([]));

    let snare = json!({"kind": "event", "event": "snared", "args": {
        "name": {"kind": "string", "value": "A noose"}, "bite": {"kind": "number", "value": "2"}
    }});
    let add = json!({"kind": "trigger", "map": map, "add": {
        "cells": [{"x": "2", "y": "1"}], "on": "enter", "who": {"kind": "entity_type", "entity_type": "being"},
        "does": snare, "label": "The noose",
    }});
    let answer = server.edit(add).await;
    assert_eq!(answer["kind"], "accepted", "{answer}");
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    let made = &list["triggers"][0];
    assert_eq!(made["who"], "Any being", "{made}");
    assert_eq!(made["does"], "A snare: A noose (Bite 2)", "{made}");
    assert_eq!(made["written"], false, "{made}");
    assert_eq!(
        made["chosen"],
        json!({"who": {"kind": "entity_type", "entity_type": "being"}, "does": snare}),
        "{made}"
    );

    let wrong = json!({"kind": "trigger", "map": map, "add": {
        "cells": [{"x": "3", "y": "1"}], "on": "enter",
        "does": {"kind": "event", "event": "snared", "args": {"name": {"kind": "string", "value": "x"}, "bite": {"kind": "number", "value": "5"}}},
    }});
    let answer = server.edit(wrong).await;
    assert_eq!(answer["kind"], "halted", "{answer}");
    assert!(
        answer.to_string().contains("Bite must be one of 1, 2"),
        "{answer}"
    );

    let set = json!({"kind": "trigger", "map": map, "id": 1, "set": {
        "who": {"kind": "seats"}, "on": "stop", "repeat": "each", "does": {"kind": "move", "to": far},
    }});
    let answer = server.edit(set).await;
    assert_eq!(answer["kind"], "accepted", "{answer}");
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    let made = &list["triggers"][0];
    assert_eq!(made["who"], "Any character", "{made}");
    assert_eq!(made["on"], "stop", "{made}");
    assert_eq!(made["repeat"], "each", "{made}");
    assert_eq!(made["does"], "Moves them to Far hall", "{made}");
    assert_eq!(
        made["chosen"],
        json!({"who": {"kind": "seats"}, "does": {"kind": "move", "to": far}}),
        "{made}"
    );
    // With nothing to do, no note and no stop, it would be nothing
    let nothing =
        json!({"kind": "trigger", "map": map, "id": 1, "set": {"does": {"kind": "nothing"}}});
    let answer = server.edit(nothing).await;
    assert_eq!(answer["kind"], "halted", "{answer}");
    let note = json!({"kind": "trigger", "map": map, "id": 1, "set": {
        "does": {"kind": "nothing"}, "remind": "A door, once"
    }});
    let answer = server.edit(note).await;
    assert_eq!(answer["kind"], "accepted", "{answer}");
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    assert!(list["triggers"][0].get("does").is_none(), "{list}");
    // `null` is a field left out, which changes nothing, and who and what
    // are each tagged by `kind`, so the forms before it are refused
    let left =
        json!({"kind": "trigger", "map": map, "id": 1, "set": {"does": null, "label": "Still"}});
    assert_eq!(server.edit(left).await["kind"], "accepted");
    let list = server.gm_get(&format!("/maps/{map}/triggers")).await;
    assert!(list["triggers"][0].get("does").is_none(), "{list}");
    for set in [json!({"who": "seats"}), json!({"does": {"move": far}})] {
        let body = json!({"kind": "trigger", "map": map, "id": 1, "set": set});
        let (status, answer) = server
            .send(&server.gm, "POST", "/worlds/w/edits", Some(body), None)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    }
}

/// Tile sets are listed and their pictures served with no sign-in, each
/// picture by the stamp of its bytes, kept for good, with its small copy
/// where it has one, and an edit naming a set, a ground or a wall's look is
/// held to the sets the server has and the map names (see Tile sets in
/// DSL.md).
#[tokio::test]
async fn tile_sets_are_served_and_edits_held_to_them() {
    let server = server().await;
    let town = server._dir.path().join("content/tilesets/town");
    std::fs::create_dir_all(&town).unwrap();
    std::fs::write(
        town.join("tileset.charmrpg"),
        r#"tileset "town" {
  licence = "CC0-1.0"
  ground "grass" {
    image = ["grass.webp"]
  }
  ground "cobbles" {
    label = "Cobbles"
    image = ["cobbles.webp"]
    span  = 3
  }
  order = ["grass", "cobbles"]
  wall "stone" {
    image = "stone_wall.webp"
    width = 0.25
  }
}
"#,
    )
    .unwrap();
    for picture in [
        "grass.webp",
        "cobbles.webp",
        "stone_wall.webp",
        "unnamed.webp",
    ] {
        std::fs::write(town.join(picture), b"RIFF0000WEBP").unwrap();
    }
    // The grass has a small copy, the cobbles none
    std::fs::create_dir_all(town.join("small")).unwrap();
    std::fs::write(town.join("small/grass.webp"), b"RIFF0000WEBPsmall").unwrap();
    std::fs::write(town.join("small/unnamed.webp"), b"RIFF0000WEBPsmall").unwrap();

    let (status, listing) = server.send("", "GET", "/tilesets", None, None).await;
    assert_eq!(status, StatusCode::OK, "{listing}");
    let set = &listing["tilesets"][0];
    assert_eq!(set["name"], "town");
    assert_eq!(set["grounds"][1]["label"], "Cobbles");
    assert_eq!(set["grounds"][1]["span"], 3);
    let grass = set["grounds"][0]["images"][0].as_str().unwrap().to_string();
    assert!(
        grass.starts_with("api/v1/tilesets/town/grass.webp?v="),
        "{grass}"
    );
    let small = set["grounds"][0]["small"][0].as_str().unwrap().to_string();
    assert!(
        small.starts_with("api/v1/tilesets/town/small/grass.webp?v="),
        "{small}"
    );
    assert_ne!(grass[grass.len() - 16..], small[small.len() - 16..]);
    assert!(set["grounds"][1].get("small").is_none(), "no small cobbles");
    assert_eq!(set["walls"][0]["width"], "0.25");
    let picture = |path: &str| {
        let request = Request::get(format!("/api/v1/tilesets/{path}"))
            .body(Body::empty())
            .unwrap();
        let router = server.router.clone();
        async move { router.oneshot(request).await.unwrap() }
    };
    let keeping = |answer: &axum::response::Response| {
        answer.headers()["cache-control"]
            .to_str()
            .unwrap()
            .to_string()
    };
    // By its stamp, kept for good; by none, or an old one, checked each time
    let answer = picture(grass.trim_start_matches("api/v1/tilesets/")).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(answer.headers()["content-type"], "image/webp");
    assert_eq!(keeping(&answer), "public, max-age=31536000, immutable");
    let answer = picture("town/grass.webp").await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(keeping(&answer), "no-cache");
    let answer = picture("town/grass.webp?v=0123456789abcdef").await;
    assert_eq!(keeping(&answer), "no-cache");
    // The small copy, its own bytes, kept the same way
    let answer = picture(small.trim_start_matches("api/v1/tilesets/")).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(keeping(&answer), "public, max-age=31536000, immutable");
    let bytes = axum::body::to_bytes(answer.into_body(), 1000)
        .await
        .unwrap();
    assert_eq!(&bytes[..], b"RIFF0000WEBPsmall");
    for path in [
        "town/unnamed.webp",
        "town/tileset.charmrpg",
        "town/..%2Fgrass.webp",
        "Town/grass.webp",
        "village/grass.webp",
        // A small copy only of a picture the set names, and which has one
        "town/small/unnamed.webp",
        "town/small/cobbles.webp",
        "town/small/tileset.charmrpg",
    ] {
        let status = picture(path).await.status();
        assert!(status.is_client_error(), "{path}: {status}");
    }

    let map = the_map(&server).await;
    let refused = |body: Value| {
        let server = &server;
        async move {
            let (status, answer) = server
                .send(&server.gm, "POST", "/worlds/w/edits", Some(body), None)
                .await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
            answer["error"].as_str().unwrap_or_default().to_string()
        }
    };
    let cobbles =
        json!({"kind": "ground", "map": map, "ground": "cobbles", "cells": [{"x": "1", "y": "1"}]});
    let said = refused(cobbles.clone()).await;
    assert!(said.contains("choose this map's tile sets first"), "{said}");
    let said = refused(json!({"kind": "map", "map": map, "set": {"tilesets": ["city"]}})).await;
    assert!(said.contains("there is no tile set `city`"), "{said}");
    let said =
        refused(json!({"kind": "map", "map": map, "set": {"tilesets": ["town"], "base": "sand"}}))
            .await;
    assert!(
        said.contains("no tile set of this map has a ground `sand`"),
        "{said}"
    );

    let set = json!({"kind": "map", "map": map, "set": {"tilesets": ["town"], "base": "grass", "wall_look": "stone"}});
    assert_eq!(server.edit(set).await["kind"], "accepted");
    let said = refused(
        json!({"kind": "ground", "map": map, "ground": "lava", "cells": [{"x": "1", "y": "1"}]}),
    )
    .await;
    assert!(
        said.contains("no tile set of this map has a ground `lava`"),
        "{said}"
    );
    assert_eq!(server.edit(cobbles).await["kind"], "accepted");
    let wall = |look: &str| json!({"kind": "wall", "map": map, "add": {"points": [{"x": "0", "y": "0"}, {"x": "2", "y": "0"}], "look": look}});
    let said = refused(wall("timber")).await;
    assert!(
        said.contains("no tile set of this map has a wall `timber`"),
        "{said}"
    );
    assert_eq!(server.edit(wall("stone")).await["kind"], "accepted");

    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(seen["tilesets"], json!(["town"]));
    assert_eq!(seen["base"], "grass");
    assert_eq!(seen["grounds"][0]["name"], "cobbles");
    assert_eq!(seen["grounds"][0]["cells"], json!([{"x": "1", "y": "1"}]));
    let looks: Vec<&Value> = seen["walls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| &w["look"])
        .collect();
    assert!(looks.contains(&&json!("stone")), "{seen}");
}

/// An entity is named by its id or its key wherever one is asked for (see
/// Names in docs/API.md): a map in its path, what takes an action, and whose
/// senses the GM's overlay adds. A key of what the asker cannot see is not
/// found, as its id would not be, and the refusal names the key.
#[tokio::test]
async fn an_entity_is_named_by_its_id_or_its_key() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let (status, by_id) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(status, StatusCode::OK, "{by_id}");
    let (status, by_key) = server.red("/maps/pit").await;
    assert_eq!(status, StatusCode::OK, "{by_key}");
    assert_eq!(by_key, by_id);

    let walk = |entity: String| format!("/maps/pit/reach?entity={entity}&action=walk");
    let (status, by_id) = server.red(&walk(red.to_string())).await;
    assert_eq!(status, StatusCode::OK, "{by_id}");
    let (status, by_key) = server.red(&walk("red".into())).await;
    assert_eq!(status, StatusCode::OK, "{by_key}");
    assert_eq!(by_key, by_id);
    // Blue is seen, and not Red's to move; the ghost is not seen at all
    assert_eq!(
        server.red(&walk("blue".into())).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, said) = server.red(&walk("ghost".into())).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("`ghost`"),
        "{said}"
    );

    // A map Red does not know of is not found by its key either
    let (status, said) = server.red("/maps/far").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    assert!(said["error"].as_str().unwrap().contains("`far`"), "{said}");
    assert!(server.gm_get("/maps/far").await["name"].is_string());
    let overlay = server.gm_get("/maps/pit/overlay?senses=red").await;
    assert_eq!(
        overlay,
        server
            .gm_get(&format!("/maps/{map}/overlay?senses={red}"))
            .await
    );
}

/// What a user writes is plain text and held to a limit (see What players
/// send in BACKLOG.md): a drawing's words, and the GM's reason and notes.
#[tokio::test]
async fn text_which_users_send_is_plain_and_has_a_limit() {
    let server = server().await;
    let map = the_map(&server).await;
    let red = server.id("Red").await;
    let path = format!("/worlds/w/maps/{map}/drawings");
    let drawn =
        |text: &str| json!({"kind": "text", "points": [{"x": "3", "y": "3"}], "text": text});
    for bad in [
        "<b>hi</b>",
        "<script>x</script>",
        "a\u{7}b",
        &"x".repeat(501),
    ] {
        let (status, said) = server
            .send(&server.gm, "POST", &path, Some(drawn(bad)), None)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {said}");
    }
    let (status, said) = server
        .send(&server.gm, "POST", &path, Some(drawn("HP < 5")), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    // A GM's reason: the same, on any edit
    let at = json!({"x": "4", "y": "1"});
    for bad in ["<img src=x onerror=1>", &"r".repeat(501)] {
        let (status, said) = server
            .send(
                &server.gm,
                "POST",
                "/worlds/w/edits",
                Some(json!({"kind": "place", "entity": red, "at": at, "reason": bad})),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    }
    let done = server
        .edit(json!({"kind": "place", "entity": red, "at": at, "reason": "To the door"}))
        .await;
    assert_eq!(done["kind"], "accepted", "{done}");

    // A mark's words, and its icon
    let (status, said) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/edits",
            Some(json!({"kind": "mark", "map": map, "layer": "notes",
                "add": {"at": {"x": "1", "y": "1"}, "text": "<b>x"}})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(said.to_string().contains("a mark's text"), "{said}");
}

/// The pit with two sites: a door to the far hall, where Red stands, and a
/// hidden stair to the attic.
async fn with_sites() -> Server {
    let scenario = SCENARIO
        .replace(
            "  wall {\n    points = [point(3, 0), point(3, 4)]\n  }\n}",
            r#"  wall {
    points = [point(3, 0), point(3, 4)]
  }
  site "door" {
    at   = point(1, 1)
    to   = entity.far
    icon = "dungeon"
    note = "Mind the step"
  }
  site "stair" {
    at      = point(5, 5)
    to      = entity.attic
    visible = false
  }
}"#,
        )
        .replace(
            "  orientation = \"flat\"\n}",
            "  orientation = \"flat\"\n  entry {\n    from = entity.pit\n    at   = point(2, 2)\n  }\n}",
        );
    assert_ne!(scenario, SCENARIO);
    skirmish::server(SYSTEM, &scenario).await
}

#[tokio::test]
async fn a_player_is_sent_the_sites_they_know_and_goes_in_and_out_of_one() {
    let server = with_sites().await;
    let map = the_map(&server).await;
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(
        seen["sites"],
        json!([{"name": "door", "at": {"x": "1", "y": "1"}, "icon": "dungeon", "label": "Far hall", "note": "Mind the step"}])
    );
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    let far = server.id("Far hall").await;
    assert_eq!(gm["sites"][0]["to"], far);
    assert_eq!(gm["sites"][1]["visible"], false);
    assert_eq!(gm["sites"][1]["found"], false);
    // The pit has no fog, so the GM is told every site is known
    assert_eq!(gm["sites"][1]["known"], true);

    // Blue, away from the door, is refused, as a game refuses.
    let enter = format!("/worlds/w/maps/{map}/sites/door/enter");
    let (status, refused) = server
        .send(
            &server.player,
            "POST",
            &enter,
            Some(json!({})),
            Some("blue"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{refused}");
    assert!(
        refused["reason"]
            .as_str()
            .unwrap()
            .contains("Blue is not standing on Far hall"),
        "{refused}"
    );
    // The hidden stair is as if it were not there.
    let stair = format!("/worlds/w/maps/{map}/sites/stair/enter");
    let (_, hidden) = server
        .send(&server.player, "POST", &stair, Some(json!({})), Some("red"))
        .await;
    assert!(
        hidden["reason"]
            .as_str()
            .unwrap()
            .contains("no site `stair`"),
        "{hidden}"
    );
    // Red goes in, onto the far hall's entry, and comes out on the door.
    let (status, went) = server
        .send(&server.player, "POST", &enter, Some(json!({})), Some("red"))
        .await;
    assert_eq!(status, StatusCode::OK, "{went}");
    assert!(went["tick"].is_number(), "{went}");
    let (_, there) = server.red(&format!("/maps/{far}")).await;
    assert_eq!(there["way_out"], "Pit");
    // Where a player comes out from: the far hall's entry, where Red is
    assert_eq!(there["way_out_at"], json!([{"x": "2", "y": "2"}]));
    assert_eq!(there["tokens"][0]["at"], json!({"x": "2", "y": "2"}));
    let leave = format!("/worlds/w/maps/{far}/leave");
    let (status, out) = server
        .send(&server.player, "POST", &leave, Some(json!({})), Some("red"))
        .await;
    assert_eq!(status, StatusCode::OK, "{out}");
    let (_, back) = server.red(&format!("/maps/{map}")).await;
    let red = back["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "Red")
        .unwrap();
    assert_eq!(red["at"], json!({"x": "1", "y": "1"}));
    // The GM names who comes out, and may take anyone in.
    let (status, _) = server
        .send(&server.gm, "POST", &leave, Some(json!({})), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_gm_adds_finds_and_removes_a_site() {
    let server = with_sites().await;
    let map = the_map(&server).await;
    let far = server.id("Far hall").await;
    server
        .edit(json!({"kind": "site", "map": map, "site": "well", "add": {"at": {"x": "7", "y": "6"}, "to": far, "icon": "ruin", "label": "Old well"}}))
        .await;
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(names_of_sites(&seen), ["door", "well"]);
    // Shown to players at once, as there is no fog; hidden, it is gone.
    server
        .edit(json!({"kind": "site", "map": map, "site": "well", "visible": false}))
        .await;
    let (_, seen) = server.red(&format!("/maps/{map}")).await;
    assert_eq!(names_of_sites(&seen), ["door"]);
    let refused = server
        .edit(json!({"kind": "site", "map": map, "site": "well", "at": {"x": "1", "y": "1"}}))
        .await;
    assert!(
        refused["reason"].as_str().unwrap().contains("site `door`"),
        "{refused}"
    );
    server
        .edit(json!({"kind": "site", "map": map, "site": "well", "remove": true}))
        .await;
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(names_of_sites(&gm), ["door", "stair"]);
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/edits",
            Some(
                json!({"kind": "site", "map": map, "site": "door", "found": true, "remove": true}),
            ),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// A site's key, label and note are plain text, as a mark's and a trigger's
/// are, and not too long (see Text users send in docs/server/api-server.md).
#[tokio::test]
async fn a_sites_text_is_plain_and_not_too_long() {
    let server = with_sites().await;
    let map = the_map(&server).await;
    let far = server.id("Far hall").await;
    let at = json!({"x": "7", "y": "6"});
    for (site, add, said) in [
        (
            "well",
            json!({"at": at, "to": far, "label": "<b>Old</b> well"}),
            "a site's label is plain text",
        ),
        (
            "well",
            json!({"at": at, "to": far, "note": "<script>x</script>"}),
            "a site's note is plain text",
        ),
        (
            "well",
            json!({"at": at, "to": far, "label": "x".repeat(501)}),
            "a site's label can be at most 500 characters",
        ),
        (
            "<i>well",
            json!({"at": at, "to": far}),
            "a site's key is plain text",
        ),
        (
            &"w".repeat(101),
            json!({"at": at, "to": far}),
            "a site's key can be at most 100 characters",
        ),
    ] {
        let (status, out) = server
            .send(
                &server.gm,
                "POST",
                "/worlds/w/edits",
                Some(json!({"kind": "site", "map": map, "site": site, "add": add})),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{out}");
        assert!(out["error"].as_str().unwrap().contains(said), "{out}");
    }
    // Plain words, and a line with a "<" in it, are kept
    server
        .edit(json!({"kind": "site", "map": map, "site": "well", "add": {"at": at, "to": far, "label": "Old well", "note": "Deep, HP < 5 below.\nCold."}}))
        .await;
    let gm = server.gm_get(&format!("/maps/{map}")).await;
    assert_eq!(names_of_sites(&gm), ["door", "stair", "well"]);
}

fn names_of_sites(map: &Value) -> Vec<String> {
    map["sites"]
        .as_array()
        .map(|s| {
            s.iter()
                .map(|s| s["name"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}
