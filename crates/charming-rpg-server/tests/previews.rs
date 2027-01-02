//! The module in the browser and the server must say the same of a map (see
//! Map previews in docs/page/maps.md). This asks both the same things, on a map of each
//! kind, as a player, and compares what comes back. The module is the crate
//! `scripts/build-module.sh` builds, run here as ordinary Rust; the page's own
//! tests run it in a browser.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::MapModel;
use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

mod support;

const SYSTEM: &str = r##"
system "previews" {
  name    = "Previews"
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
  attribute "MOVE" {
    type    = number
    default = 40
  }
  attribute "SECRET_STRIDE" {
    type    = number
    default = 15
    visible = false
  }
  attribute "BIG" {
    type    = number
    default = 1
  }
  derived "RUN" {
    value = self.MOVE * 2
  }
  derived "HIDDEN_RUN" {
    value = self.SECRET_STRIDE * 2
  }
  token {
    size   = self.BIG
    blocks = self.BIG > 1
    crowds = self.BIG == 1
  }
}

entity_type "lurker" {
  extends = being
  visible = false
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

entity_type "secret_door" {
  extends = door
  visible = false
}

entity_type "pillar" {
  token {
    stops = ["sight"]
  }
}

function "terrain_cost" {
  param "names" {}
  value = contains(param.names, "mud") ? 3 : 1
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = self.RUN
      cost  = terrain_cost(each.terrain) * each.distance
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

action "sneak" {
  label = "Sneak"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = self.HIDDEN_RUN
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

action "blast" {
  label = "Blast"
  actor = being
  when  = self.position != null
  input "where" {
    area {
      shape = circle(each, 10)
      range = 40
      needs = "sight"
    }
  }
  message = "Boom."
}

# A blast which walls stop
action "burst" {
  label = "Burst"
  actor = being
  when  = self.position != null
  input "where" {
    area {
      shape      = circle(each, 10)
      range      = 40
      blocked_by = ["move", "sight"]
    }
  }
  message = "Boom."
}

# A square which starts from who makes it, so walls cut off what is past them
# from there, and not from its middle
action "wave" {
  label = "Wave"
  actor = being
  when  = self.position != null
  input "where" {
    area {
      shape      = square(each, 25, self)
      range      = 40
      blocked_by = ["move", "sight"]
    }
  }
  message = "Whoosh."
}

action "peer" {
  label = "Peer"
  actor = being
  when  = self.position != null
  input "where" {
    area {
      shape = cone(self, each, 15, 1)
      range = 20
    }
  }
  message = "Hm."
}

action "blink" {
  label = "Blink"
  actor = being
  when  = self.position != null
  input "there" {
    point {
      range = 30
      where = each == null
    }
  }
  effect "move" {
    entity = self
    at     = input.there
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
  system             = previews
  min_system_version = "0.1.0"
  players            = [red]
  gm                 = "manual"
}

map "square_map" {
  type    = place
  name    = "Square"
  grid    = "square"
  columns = 12
  rows    = 9
  scale   = 5
  wall {
    points = [point(4, 0), point(4, 6)]
  }
  wall {
    points = [point(7, 3), point(7, 9)]
    stops  = ["sight"]
  }
  terrain "mud" {
    cells = [point(2, 2), point(3, 2), point(2, 3), point(3, 3)]
  }
  region "secret_room" {
    cells   = [point(9, 1)]
    visible = false
  }
}

map "hex_map" {
  type        = place
  name        = "Hex"
  grid        = "hex"
  columns     = 10
  rows        = 8
  scale       = 5
  orientation = "pointy"
  wall {
    points = [[3, 1, 0], [3, 2, 0], [3, 3, 0]]
  }
  terrain "mud" {
    cells = [point(1, 2), point(2, 2)]
  }
}

map "open_map" {
  type   = place
  name   = "Open"
  grid   = "measured"
  width  = 60
  height = 40
  step   = 5
  wall {
    points = [point(20, 0), point(20, 25)]
  }
  terrain "mud" {
    area = circle(point(10, 10), 6)
  }
}

entity "gate" {
  type     = door
  name     = "Gate"
  location = square_map
  at       = [point(4, 6), point(4, 9)]
}

entity "secret" {
  type     = secret_door
  name     = "Secret"
  location = square_map
  at       = [point(0, 2), point(4, 2)]
}

entity "hex_gate" {
  type     = door
  name     = "Hex Gate"
  location = hex_map
  at       = [[1, 1, 1], [2, 1, 1]]
}

entity "open_gate" {
  type     = door
  name     = "Open Gate"
  location = open_map
  at       = [point(20, 25), point(20, 40)]
}

entity "column" {
  type     = pillar
  name     = "Column"
  location = square_map
  at       = point(1, 2)
}

entity "hex_column" {
  type     = pillar
  name     = "Hex Column"
  location = hex_map
  at       = point(2, 3)
}

entity "open_column" {
  type     = pillar
  name     = "Open Column"
  location = open_map
  at       = point(15, 15)
}

entity "red" {
  type     = being
  name     = "Red"
  location = square_map
  at       = point(1, 1)
}

entity "friend" {
  type     = being
  name     = "Friend"
  location = square_map
  at       = point(3, 3)
}

entity "giant" {
  type     = being
  name     = "Giant"
  BIG      = 2
  location = square_map
  at       = point(1, 4)
}

entity "ghost" {
  type     = lurker
  name     = "Ghost"
  BIG      = 2
  location = square_map
  at       = point(2, 0)
}
"##;

struct Server {
    router: Router,
    _dir: tempfile::TempDir,
    player: String,
    gm: String,
}

impl Server {
    async fn new() -> Server {
        let dir = tempfile::tempdir().unwrap();
        let content = dir.path().join("content");
        let system = content.join("systems/previews");
        let scenario = content.join("scenarios/pit");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::create_dir_all(&scenario).unwrap();
        std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
        std::fs::write(scenario.join("scenario.charmrpg"), SCENARIO).unwrap();
        let worlds = Worlds::new(Config {
            content,
            worlds: dir.path().join("worlds"),
            idle: None,
            clock: Arc::new(|| Box::new(FixedClock(0))),
            server_token: None,
            oidc: None,
            tls: None,
            discord: charming_rpg_server::DiscordPosting::Off,
            files: charming_rpg_server::FilesConfig::default(),
            limits: Default::default(),
        })
        .unwrap();
        let mut server = Server {
            router: router(Arc::new(worlds)),
            _dir: dir,
            player: String::new(),
            gm: String::new(),
        };
        let body = json!({ "id": "w", "system": "previews", "scenario": "pit", "seed": 1 });
        let (status, made) = server.send("", "POST", "/worlds", Some(body), None).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        server.player = made["tokens"]["player"].as_str().unwrap().to_string();
        server.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
        server
    }

    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
        seat: Option<&str>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header("content-type", "application/json");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if let Some(seat) = seat {
            request = request.header("charming-character", seat);
        }
        let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let json = support::answer(&bytes);
        (status, json)
    }

    async fn red(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let path = format!("/worlds/w{path}");
        self.send(&self.player, method, &path, body, Some("red"))
            .await
    }

    async fn ok(&self, path: &str) -> Value {
        let (status, body) = self.red("GET", path, None).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    async fn entity(&self, name: &str) -> u64 {
        let (_, list) = self
            .send(&self.gm, "GET", "/worlds/w/entities", None, None)
            .await;
        let list = list["entities"].as_array().unwrap();
        let found = list.iter().find(|e| e["name"] == name).unwrap();
        found["id"].as_u64().unwrap()
    }

    /// Stands something on a map, as the GM.
    async fn place(&self, entity: u64, map: u64, at: Value) {
        let body = json!({ "kind": "place", "entity": entity, "map": map, "at": at });
        let (status, answer) = self
            .send(&self.gm, "POST", "/worlds/w/edits", Some(body), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }

    /// A map's id, by name, as the GM.
    async fn map(&self, name: &str) -> u64 {
        let (_, list) = self
            .send(&self.gm, "GET", "/worlds/w/maps", None, None)
            .await;
        let list = list["maps"].as_array().unwrap();
        let found = list.iter().find(|m| m["name"] == name).unwrap();
        found["id"].as_u64().unwrap()
    }

    /// What Red's actions want, by action.
    async fn wants(&self, action: &str) -> Value {
        let list = self.ok("/actions").await;
        let list = list["actions"].as_array().unwrap();
        let option = list.iter().find(|o| o["action"] == action).unwrap();
        option["wants"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap()
            .clone()
    }
}

/// The module's answer, in the API's form, as the module writes it.
fn module<R: serde::Serialize>(answer: Result<Option<R>, String>) -> Value {
    charming_rpg_dsl::wire::to_value(answer.unwrap().expect("the module has an answer")).unwrap()
}

/// What `action` covers at a point, as the server says: its cells, and who.
async fn covers(server: &Server, map: u64, red: u64, action: &str, at: &Value) -> [Value; 2] {
    let body = json!({ "entity": red, "action": action, "at": at });
    let (status, said) = server
        .red("POST", &format!("/maps/{map}/area"), Some(body))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    ["cells", "entities"].map(|k| said[k].clone())
}

/// Compares module and server on the map Red is on, at some cells.
async fn compare(
    server: &Server,
    map_id: u64,
    red: u64,
    aims: &[Value],
    rulers: &[(Value, Value)],
) {
    let model = server.ok(&format!("/maps/{map_id}")).await;
    let map: MapModel = charming_rpg_dsl::wire::wire(|| serde_json::from_value(model)).unwrap();

    let walk = server.wants("walk").await;
    assert_eq!(walk["server"], Value::Null, "{walk}");
    let asked = json!({ "entity": red, "action": "walk", "plan": walk["plan"] }).to_string();
    let here = module(charming_rpg_dsl::wire::wire(|| {
        charming_rpg_wasm::maps::reach_on(&map, &asked)
    }));
    let there = server
        .ok(&format!("/maps/{map_id}/reach?entity={red}&action=walk"))
        .await;
    assert_eq!(here, there, "reach");

    for action in ["blast", "burst", "wave", "peer"] {
        let wanted = server.wants(action).await;
        assert_eq!(wanted["server"], Value::Null, "{wanted}");
        for at in aims {
            let asked =
                json!({ "entity": red, "action": action, "plan": wanted["plan"], "at": at })
                    .to_string();
            let here = module(charming_rpg_dsl::wire::wire(|| {
                charming_rpg_wasm::maps::area_on(&map, &asked)
            }));
            let body = json!({ "entity": red, "action": action, "at": at });
            let (status, there) = server
                .red("POST", &format!("/maps/{map_id}/area"), Some(body))
                .await;
            assert_eq!(status, StatusCode::OK, "{there}");
            assert_eq!(here, there, "{action} at {at}");
        }
        let asked = json!({ "entity": red, "action": action, "plan": wanted["plan"] }).to_string();
        let here = module(charming_rpg_dsl::wire::wire(|| {
            charming_rpg_wasm::maps::choices_on(&map, &asked)
        }));
        let there = server
            .ok(&format!(
                "/maps/{map_id}/choices?entity={red}&action={action}"
            ))
            .await;
        assert_eq!(here, there, "{action} choices");
        assert!(!here["cells"].as_array().unwrap().is_empty());
    }

    let wanted = server.wants("blink").await;
    let asked = json!({ "entity": red, "action": "blink", "plan": wanted["plan"] }).to_string();
    let here = module(charming_rpg_dsl::wire::wire(|| {
        charming_rpg_wasm::maps::choices_on(&map, &asked)
    }));
    let there = server
        .ok(&format!("/maps/{map_id}/choices?entity={red}&action=blink"))
        .await;
    assert_eq!(here, there, "blink choices");

    // What a free move is warned of, with free move on.
    let body = json!({"kind": "free_move", "on": true});
    let (status, answer) = server
        .send(&server.gm, "POST", "/worlds/w/edits", Some(body), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    for at in aims {
        let asked = json!({ "entity": red, "action": "walk", "plan": walk["plan"], "at": at });
        let here = module(charming_rpg_dsl::wire::wire(|| {
            charming_rpg_wasm::maps::warnings_on(&map, &asked.to_string())
        }));
        let body = json!({ "entity": red, "at": at, "check": true });
        let path = format!("/maps/{map_id}/free-move");
        let (status, there) = server.red("POST", &path, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{there}");
        assert_eq!(here, there["warnings"], "warnings at {at}");
    }

    for (from, to) in rulers {
        let asked = json!([from, to]).to_string();
        let here = module(charming_rpg_dsl::wire::wire(|| {
            charming_rpg_wasm::maps::measure_on(&map, &asked)
        }));
        let text = |v: &Value| match v {
            Value::Object(p) => {
                format!("{},{}", p["x"].as_str().unwrap(), p["y"].as_str().unwrap())
            }
            other => other.to_string(),
        };
        let there = server
            .ok(&format!(
                "/maps/{map_id}/measure?from={}&to={}",
                text(from),
                text(to)
            ))
            .await;
        assert_eq!(here, there, "measure {from} to {to}");
    }
}

#[tokio::test]
async fn the_module_and_the_server_agree_on_a_square_map() {
    let server = Server::new().await;
    let map = server.map("Square").await;
    let red = server.entity("Red").await;
    let friend = server.entity("Friend").await;
    let giant = server.entity("Giant").await;
    let aims = [
        json!({"x": "2", "y": "1"}),
        json!({"x": "6", "y": "1"}),
        json!({"x": "3", "y": "5"}),
    ];
    let rulers = [
        (json!({"x": "0", "y": "0"}), json!({"x": "3", "y": "2"})),
        (json!(red), json!(friend)),
        (json!(giant), json!({"x": "8", "y": "8"})),
    ];
    compare(&server, map, red, &aims, &rulers).await;
    // From beside the wall, what it stops covers no cell past it
    let at = json!({"x": "3", "y": "1"});
    let past = |cells: &Value| {
        let cells = cells.as_array().unwrap().iter();
        let x = cells.map(|c| c["x"].as_str().unwrap().parse::<i64>().unwrap());
        x.filter(|x| *x >= 4).count()
    };
    let [blast, _] = covers(&server, map, red, "blast", &at).await;
    let [burst, _] = covers(&server, map, red, "burst", &at).await;
    assert!(past(&blast) > 0, "{blast}");
    assert_eq!(past(&burst), 0, "{burst}");
    assert!(!burst.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn the_module_and_the_server_agree_on_a_hex_map() {
    let server = Server::new().await;
    let map = server.map("Hex").await;
    let red = server.entity("Red").await;
    let friend = server.entity("Friend").await;
    server.place(red, map, json!({"x": "1", "y": "1"})).await;
    server.place(friend, map, json!({"x": "2", "y": "2"})).await;
    let aims = [json!({"x": "2", "y": "1"}), json!({"x": "5", "y": "2"})];
    let rulers = [
        (json!({"x": "0", "y": "0"}), json!({"x": "3", "y": "2"})),
        (json!(red), json!(friend)),
    ];
    compare(&server, map, red, &aims, &rulers).await;
}

#[tokio::test]
async fn the_module_and_the_server_agree_on_a_measured_map() {
    let server = Server::new().await;
    let map = server.map("Open").await;
    let red = server.entity("Red").await;
    let friend = server.entity("Friend").await;
    server
        .place(red, map, json!({"x": "7.5", "y": "12.5"}))
        .await;
    server
        .place(friend, map, json!({"x": "12", "y": "14.25"}))
        .await;
    let aims = [
        json!({"x": "11.5", "y": "14"}),
        json!({"x": "30", "y": "9"}),
    ];
    let rulers = [
        (
            json!({"x": "0", "y": "0"}),
            json!({"x": "3.5", "y": "2.125"}),
        ),
        (json!(red), json!(friend)),
    ];
    compare(&server, map, red, &aims, &rulers).await;
    // A wall stops it on a map with no cells too, and a shut gate, until it
    // is opened
    let near = json!({"x": "19", "y": "14"});
    let [_, open] = covers(&server, map, red, "burst", &near).await;
    assert!(open.to_string().contains("Friend"), "{open}");
    let past = json!({"x": "21", "y": "14"});
    let [_, walled] = covers(&server, map, red, "burst", &past).await;
    assert!(!walled.to_string().contains("Friend"), "{walled}");
    server
        .place(friend, map, json!({"x": "12", "y": "30.25"}))
        .await;
    let beyond = json!({"x": "21", "y": "30"});
    let [_, shut] = covers(&server, map, red, "burst", &beyond).await;
    assert!(!shut.to_string().contains("Friend"), "{shut}");
    let gate = server.entity("Open Gate").await;
    let body = json!({"kind": "set", "entity": gate, "attribute": "OPEN", "value": {"kind": "bool", "value": true}});
    let (status, answer) = server
        .send(&server.gm, "POST", "/worlds/w/edits", Some(body), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let [_, open] = covers(&server, map, red, "burst", &beyond).await;
    assert!(open.to_string().contains("Friend"), "{open}");
}

#[tokio::test]
async fn what_reads_a_secret_is_marked_and_not_sent() {
    let server = Server::new().await;
    let sneak = server.wants("sneak").await;
    assert_eq!(sneak["server"], true, "{sneak}");
    assert_eq!(sneak["plan"], Value::Null);
    let everything = server.ok("/actions").await.to_string();
    assert!(!everything.contains("SECRET_STRIDE"), "{everything}");
    let map = server.map("Square").await;
    let red = server.entity("Red").await;
    // The server still gives the result, and only that.
    let reach = server
        .ok(&format!("/maps/{map}/reach?entity={red}&action=sneak"))
        .await;
    assert_eq!(reach["limit"], "30");
}

#[tokio::test]
async fn a_player_is_told_yes_or_no_for_what_they_can_see_and_nothing_else() {
    let server = Server::new().await;
    let map = server.map("Square").await;
    let red = server.entity("Red").await;
    let giant = server.entity("Giant").await;
    let friend = server.entity("Friend").await;
    let model = server.ok(&format!("/maps/{map}")).await;
    let token = |id: u64| {
        let tokens = model["tokens"].as_array().unwrap();
        tokens.iter().find(|t| t["id"] == id).unwrap().clone()
    };
    let key = red.to_string();
    assert_eq!(token(giant)["blocks"][&key], true);
    assert_eq!(token(friend)["blocks"][&key], false);
    assert_eq!(token(friend)["crowds"][&key], true);
    assert_eq!(token(red)["blocks"], json!({}));
    let text = model.to_string();
    assert!(!text.contains("Ghost"), "{text}");
    assert!(!text.contains("secret_room"), "{text}");
    assert!(
        !text.contains("Secret"),
        "a hidden door is not sent: {text}"
    );
    assert!(text.contains("Gate"), "{text}");
    // What cannot be seen does not stop a route, though the walk may.
    let reach = server
        .ok(&format!("/maps/{map}/reach?entity={red}&action=walk"))
        .await;
    let cells = reach["cells"].as_array().unwrap();
    assert!(cells.iter().any(|c| c["at"] == json!({"x": "2", "y": "0"})));
    // Past the secret door, which is not known of, as if it were not there.
    assert!(cells.iter().any(|c| c["at"] == json!({"x": "1", "y": "3"})));
    assert!(!cells.iter().any(|c| c["at"] == json!({"x": "1", "y": "4"})));
}
