//! Asks over the API (see Asks in docs/dsl/asks.md): the GM asks, each player answers
//! their own, with the computer's dice or their own, the GM withdraws, and
//! asks and commands run secretly tell a player nothing.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

mod support;

const SYSTEM: &str = r##"
system "asking" {
  name    = "Asking"
  version = "0.1.0"
}

entity_type "place" {}
entity_type "being" {
  attribute "TRIED" {
    type    = string
    default = ""
  }
  attribute "WET" {
    type    = number
    default = 0
  }
}

ask "weather" {
  label    = "Weather it"
  for      = being
  question = "${param.what} comes"

  param "what" {
    type    = string
    default = "The storm"
  }

  input "with" {
    label   = "With what?"
    options = ["Salt", "Heart"]
  }

  roll "weather" {
    dice = "1d20"
  }

  message = "${self.name} weathers it with ${input.with}: ${roll.weather.total}."

  effect "set" {
    attribute = self.TRIED
    value     = input.with
  }

  result {
    with = input.with
  }

  together {
    message = "Everyone has weathered it."
  }
}

ask "spot" {
  label    = "Spot"
  for      = being
  question = "What do you notice?"
  secret   = true

  input "with" {
    options = ["Eyes", "Ears"]
  }

  roll "spot" {
    dice = "1d20"
  }

  message = "${self.name} spots with ${input.with}: ${roll.spot.total}."
}

ask "look" {
  label           = "Look"
  for             = being
  players_may_ask = ["what"]
  question        = "Look at ${param.what}${param.tell ? ", DC ${param.dc}" : ""}"

  param "what" {
    type    = string
    options = ["the door", "the floor"]
  }
  param "dc" {
    type    = number
    default = 10
  }
  param "tell" {
    type    = bool
    default = true
  }

  roll "look" {
    dice     = "1d20"
    succeeds = this.total >= param.dc
  }

  message = "${self.name} looks at ${param.what}: ${roll.look.total} against ${param.dc}."
}

command "soak" {
  label = "Soak"
  for   = being

  roll "soak" {
    dice = "1d20"
  }

  message = "${self.name} is soaked on a ${roll.soak.total}."

  effect "change" {
    attribute = self.WET
    by        = 1
  }
}

entity_type "omen" {}
entity_type "teller" {
  container "deck" {
    holds   = omen
    ordered = true
    discard = self.discard
  }
  container "discard" {
    holds   = omen
    ordered = true
  }
}

definition "the_tower" {
  type        = omen
  name        = "The Tower"
  description = "What stands will fall."
  image       = "the_tower.webp"
}

table "fate" {
  dice  = "1d12"
  key   = "ROLL"
  label = "Fate"
  said  = "${row.WHAT}"
  rows = [
    { ROLL = "1-6", WHAT = "Ill met." },
    { ROLL = "7-12", WHAT = "Well met." },
  ]
  column "ROLL" {
    type = range
  }
  column "WHAT" {
    type = string
  }
}

view "play" {
  subject = viewer
  panels  = []
}
"##;

const SCENARIO: &str = r##"
scenario "deck" {
  name               = "Deck"
  version            = "0.1.0"
  system             = asking
  min_system_version = "0.1.0"
  players            = [red, blue]
  gm                 = "manual"
}

entity "deck" {
  type = place
  name = "Deck"
}

entity "red" {
  type     = being
  name     = "Red"
  location = deck
}

entity "blue" {
  type     = being
  name     = "Blue"
  location = deck
}

entity "goblin" {
  type     = being
  name     = "Goblin"
  location = deck
}

entity "zora" {
  type     = teller
  name     = "Zora"
  location = deck
}

entity "tower" {
  definition = the_tower
  location   = zora
  holder     = "deck"
}
"##;

struct Server {
    router: Router,
    _dir: tempfile::TempDir,
    player: String,
    gm: String,
}

async fn server() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let system = content.join("systems/asking");
    let scenario = content.join("scenarios/deck");
    std::fs::create_dir_all(system.join("art")).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
    // A definition's picture must be in the system's art folder
    std::fs::write(system.join("art/the_tower.webp"), b"RIFF").unwrap();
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
    let body = json!({ "id": "w", "system": "asking", "scenario": "deck", "seed": 1 });
    let (status, made) = server.send("", "POST", "/worlds", Some(body), None).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.player = made["tokens"]["player"].as_str().unwrap().to_string();
    server.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    server
}

impl Server {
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

    /// As the GM, which must succeed.
    async fn gm(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let path = format!("/worlds/w{path}");
        let (status, answer) = self.send(&self.gm, method, &path, body, None).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        answer
    }

    /// As the GM, with the status it gives.
    async fn gm_status(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let path = format!("/worlds/w{path}");
        self.send(&self.gm, method, &path, Some(body), None).await
    }

    /// As the player of `seat`.
    async fn as_seat(
        &self,
        seat: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let path = format!("/worlds/w{path}");
        self.send(&self.player, method, &path, body, Some(seat))
            .await
    }

    /// What `seat`'s player is told: their Event Log and their summary.
    async fn told(&self, seat: &str) -> (Value, Value) {
        let (_, log) = self.as_seat(seat, "GET", "/log?after=0", None).await;
        let (_, summary) = self.as_seat(seat, "GET", "", None).await;
        (log["lines"].clone(), summary)
    }
}

fn with(what: &str) -> Value {
    json!({ "with": { "kind": "value", "value": { "kind": "string", "value": what } } })
}

#[tokio::test]
async fn the_gm_asks_and_each_player_answers_their_own() {
    let server = server().await;
    let commands = server.gm("GET", "/commands", None).await;
    assert_eq!(commands["asks"][0]["ask"], "weather", "{commands}");
    assert_eq!(commands["asks"][1]["secret"], true, "{commands}");

    let asked = server
        .gm(
            "POST",
            "/asks",
            Some(json!({ "ask": "weather", "on": ["red", "blue", "goblin", "deck"] })),
        )
        .await;
    assert_eq!(asked["kind"], "accepted", "{asked}");
    assert_eq!(asked["left_out"].as_array().unwrap().len(), 1, "{asked}");

    // Each player is asked their own; the GM sees both.
    let gm = server.gm("GET", "/asks", None).await;
    assert_eq!(gm["open"].as_array().unwrap().len(), 2, "{gm}");
    // The goblin, whom nobody plays, has answered; the GM is told so.
    assert_eq!(
        gm["open"][0]["together"],
        json!({ "answered": 1, "of": 3 }),
        "{gm}"
    );
    let (_, reds) = server.as_seat("red", "GET", "/asks", None).await;
    let open = &reds["open"][0];
    assert_eq!(reds["open"].as_array().unwrap().len(), 1, "{reds}");
    assert!(open.get("together").is_none(), "{reds}");
    assert_eq!(open["question"], "The storm comes", "{reds}");
    assert_eq!(open["next"]["label"], "With what?", "{reds}");
    let (_, summary) = server.as_seat("red", "GET", "", None).await;
    assert_eq!(summary["asks"], 1, "{summary}");
    let id = open["id"].as_u64().unwrap();

    // What is chosen so far, and the next input.
    let (status, choosing) = server
        .as_seat(
            "red",
            "POST",
            &format!("/asks/{id}/choices"),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{choosing}");
    assert_eq!(choosing["next"]["name"], "with", "{choosing}");

    // Blue's player cannot answer Red's.
    let answer = json!({ "inputs": with("Heart") });
    let path = format!("/asks/{id}/answer");
    let (status, _) = server
        .as_seat("blue", "POST", &path, Some(answer.clone()))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, answered) = server.as_seat("red", "POST", &path, Some(answer)).await;
    assert_eq!(status, StatusCode::OK, "{answered}");
    assert_eq!(answered["kind"], "accepted", "{answered}");
    let (log, summary) = server.told("red").await;
    assert_eq!(summary["asks"], 0, "{summary}");
    assert!(
        log.to_string().contains("Red weathers it with Heart"),
        "{log}"
    );
    let (status, _) = server.as_seat("red", "POST", &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "answered already");
}

#[tokio::test]
async fn a_player_rolls_their_own_dice() {
    let server = server().await;
    server
        .gm(
            "POST",
            "/asks",
            Some(json!({ "ask": "weather", "on": ["red"] })),
        )
        .await;
    let (_, reds) = server.as_seat("red", "GET", "/asks", None).await;
    let id = reds["open"][0]["id"].as_u64().unwrap();
    let body = json!({ "inputs": with("Salt"), "dice": "own" });
    let (_, waiting) = server
        .as_seat("red", "POST", &format!("/asks/{id}/answer"), Some(body))
        .await;
    assert_eq!(waiting["kind"], "waiting", "{waiting}");
    let (_, prompt) = server.as_seat("red", "GET", "/prompt", None).await;
    let prompt = &prompt["prompt"];
    assert_eq!(prompt["reaction"], "engine.dice", "{prompt}");
    assert_eq!(prompt["dice"][0]["die"], "d20", "{prompt}");
    let number = prompt["id"].as_u64().unwrap();

    let wrong = json!({ "prompt": number, "faces": [25] });
    let (_, refused) = server.as_seat("red", "POST", "/prompt", Some(wrong)).await;
    assert_eq!(refused["kind"], "rejected", "{refused}");
    let both = json!({ "prompt": number, "yes": true, "faces": [14] });
    let (status, _) = server.as_seat("red", "POST", "/prompt", Some(both)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let faces = json!({ "prompt": number, "faces": [14] });
    let (_, done) = server.as_seat("red", "POST", "/prompt", Some(faces)).await;
    assert_eq!(done["kind"], "accepted", "{done}");
    let (log, _) = server.told("red").await;
    assert!(
        log.to_string().contains("Red weathers it with Salt: 14."),
        "{log}"
    );
}

#[tokio::test]
async fn a_secret_ask_and_a_secret_command_tell_a_player_nothing() {
    let server = server().await;
    let before = server.told("red").await;

    // Secret by content's default, with the GM's choice for Red.
    let asked = server
        .gm(
            "POST",
            "/asks",
            Some(json!({ "ask": "spot", "on": ["red"], "inputs": { "red": with("Ears") } })),
        )
        .await;
    assert_eq!(asked["kind"], "accepted", "{asked}");
    assert_eq!(server.told("red").await, before);
    let gm = server.gm("GET", "/log?after=0", None).await;
    assert!(gm.to_string().contains("Red spots with Ears"), "{gm}");
    let timeline = server.gm("GET", "/timeline", None).await;
    assert!(
        timeline["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["secret"] == true),
        "{timeline}"
    );

    // Choices for an ask asked openly are the player's.
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/asks",
            Some(json!({ "ask": "weather", "on": ["red"], "secret": false, "inputs": { "red": with("Salt") } })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A secret command shows only what it changed.
    let ran = server
        .gm(
            "POST",
            "/commands",
            Some(json!({ "command": "soak", "on": ["red"], "secret": true })),
        )
        .await;
    assert_eq!(ran["kind"], "accepted", "{ran}");
    let (log, _) = server.told("red").await;
    assert!(!log.to_string().contains("soaked"), "{log}");
    let gm = server.gm("GET", "/log?after=0", None).await;
    assert!(gm.to_string().contains("Red is soaked"), "{gm}");
}

#[tokio::test]
async fn the_gm_chooses_a_secret_asks_inputs_before_asking() {
    let server = server().await;
    let choosing = |entity: &str, inputs: Value| json!({ "ask": "spot", "entity": entity, "values": {}, "inputs": inputs });
    let first = server
        .gm("POST", "/asks/choices", Some(choosing("red", json!({}))))
        .await;
    assert_eq!(first["next"]["name"], "with", "{first}");
    let options = first["next"]["options"].as_array().unwrap();
    assert_eq!(options[1]["label"], "Ears", "{first}");
    let done = server
        .gm("POST", "/asks/choices", Some(choosing("red", with("Ears"))))
        .await;
    assert_eq!(done["next"], Value::Null, "{done}");
    assert!(done.get("refused").is_none(), "{done}");
    let deck = server
        .gm("POST", "/asks/choices", Some(choosing("deck", json!({}))))
        .await;
    assert!(
        deck["refused"]
            .as_str()
            .unwrap()
            .contains("is only for a being"),
        "{deck}"
    );
    // The GM's alone, and it asks nothing.
    let (status, _) = server
        .as_seat(
            "red",
            "POST",
            "/asks/choices",
            Some(choosing("red", json!({}))),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let gm = server.gm("GET", "/asks", None).await;
    assert_eq!(gm["open"], json!([]), "{gm}");
}

#[tokio::test]
async fn the_gm_withdraws_an_ask() {
    let server = server().await;
    server
        .gm(
            "POST",
            "/asks",
            Some(json!({ "ask": "weather", "on": ["red"] })),
        )
        .await;
    let (_, reds) = server.as_seat("red", "GET", "/asks", None).await;
    let path = format!("/asks/{}", reds["open"][0]["id"]);
    let (status, _) = server.as_seat("red", "DELETE", &path, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let gm = server.gm("GET", "/asks", None).await;
    let path = format!("/asks/{}", gm["open"][0]["id"]);
    let withdrawn = server.gm("DELETE", &path, None).await;
    assert_eq!(withdrawn["kind"], "accepted", "{withdrawn}");
    let (log, summary) = server.told("red").await;
    assert_eq!(summary["asks"], 0, "{summary}");
    assert!(
        log.to_string().contains("The GM no longer asks Red."),
        "{log}"
    );
}

/// A seat's own dice over the API (see Own dice in docs/engine/randomness.md): its player
/// turns them on, a command on its character stops for the faces, and the
/// GM accepts each throw when the world says so.
#[tokio::test]
async fn a_seat_with_own_dice_enters_its_throws_and_the_gm_accepts_them() {
    let server = server().await;
    let on = json!({ "on": true });
    // Only Red's player, or the GM, says how Red rolls.
    let (status, refused) = server
        .as_seat("blue", "PUT", "/seats/red/own-dice", Some(on.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{refused}");
    assert_eq!(refused["kind"], "rejected", "{refused}");
    let (status, set) = server
        .as_seat("red", "PUT", "/seats/red/own-dice", Some(on.clone()))
        .await;
    assert_eq!(set["kind"], "accepted", "{status} {set}");
    // The same again changes nothing (see Reading changes nothing in
    // docs/API.md)
    let before = server.gm("GET", "/timeline?limit=1000", None).await;
    let (status, set) = server
        .as_seat("red", "PUT", "/seats/red/own-dice", Some(on))
        .await;
    assert_eq!(set["kind"], "accepted", "{status} {set}");
    let after = server.gm("GET", "/timeline?limit=1000", None).await;
    assert_eq!(after, before);
    let seats = server.gm("GET", "/seats", None).await;
    let red = seats
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["character"] == "red");
    assert_eq!(red.unwrap()["own_dice"], true, "{seats}");

    server
        .gm(
            "POST",
            "/edits",
            Some(json!({ "kind": "accept_dice", "on": true })),
        )
        .await;
    let ran = server
        .gm(
            "POST",
            "/commands",
            Some(json!({ "command": "soak", "on": ["red"] })),
        )
        .await;
    assert_eq!(ran["kind"], "waiting", "{ran}");
    let (_, summary) = server.told("red").await;
    let prompt = &summary["prompt"];
    assert_eq!(prompt["dice"][0]["sides"], 20, "{summary}");
    let faces = json!({ "prompt": prompt["id"], "faces": [17] });
    let (_, entered) = server.as_seat("red", "POST", "/prompt", Some(faces)).await;
    assert_eq!(entered["kind"], "waiting", "{entered}");

    // The GM's to accept, which Red's player cannot.
    let (_, summary) = server.told("red").await;
    assert_eq!(summary["accept_dice"], true, "{summary}");
    let prompt = &summary["prompt"];
    assert_eq!(prompt["gm"], true, "{summary}");
    let yes = json!({ "prompt": prompt["id"], "yes": true });
    let (status, said) = server
        .as_seat("red", "POST", "/prompt", Some(yes.clone()))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    let gm = server.gm("GET", "", None).await;
    let yes = json!({ "prompt": gm["prompt"]["id"], "yes": true });
    let done = server.gm("POST", "/prompt", Some(yes)).await;
    assert_eq!(done["kind"], "accepted", "{done}");
    let (log, _) = server.told("red").await;
    assert!(log.to_string().contains("soaked on a 17"), "{log}");
}

/// The GM's own ask: a die or a roll on a table the GM chooses as they ask,
/// with a reason, which the player answers as any ask; seen by the player
/// and the GM alone, the other players are told nothing of what came of it
/// (see The GM's own asks in docs/engine/gm.md).
#[tokio::test]
async fn the_gm_asks_a_player_for_a_die_or_a_roll_on_a_table() {
    let server = server().await;
    let reason = "Fate: how does the ferryman take you?";
    let body = json!({
        "on": ["red"],
        "what": { "kind": "dice", "dice": "1d12" },
        "reason": reason,
        "seen": "player",
    });
    // The GM's alone
    let (status, _) = server
        .as_seat("red", "POST", "/asks/gm", Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let asked = server.gm("POST", "/asks/gm", Some(body)).await;
    assert_eq!(asked["kind"], "accepted", "{asked}");

    let (_, reds) = server.as_seat("red", "GET", "/asks", None).await;
    let open = &reds["open"][0];
    assert_eq!(open["question"], reason, "{reds}");
    assert_eq!(open["what"], "Roll 1d12", "{reds}");
    assert!(open.get("next").is_none(), "{reds}");
    let path = format!("/asks/{}/answer", open["id"]);
    let (status, answered) = server.as_seat("red", "POST", &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{answered}");
    assert_eq!(answered["kind"], "accepted", "{answered}");

    // Red and the GM read what came of it; Blue does not
    let (reds_log, _) = server.told("red").await;
    assert!(
        reds_log.to_string().contains("Red rolls 1d12: "),
        "{reds_log}"
    );
    let (blues_log, _) = server.told("blue").await;
    assert!(!blues_log.to_string().contains("Red rolls"), "{blues_log}");
    let lately = server.gm("GET", "/asks/lately", None).await;
    let first = &lately["lately"][0];
    assert_eq!(first["who"], "Red", "{lately}");
    assert_eq!(first["asked"], "1d12", "{lately}");
    assert_eq!(
        first["what"],
        json!({ "kind": "dice", "dice": "1d12" }),
        "{lately}"
    );
    assert_eq!(first["seen"], "player", "{lately}");
    assert_eq!(first["by"], "Player", "{lately}");
    assert!(
        first["total"].is_string() || first["total"].is_number(),
        "{lately}"
    );
    let (_, reds) = server.as_seat("red", "GET", "/asks/lately", None).await;
    assert_eq!(reds["lately"].as_array().unwrap().len(), 1, "{reds}");
    let (_, blues) = server.as_seat("blue", "GET", "/asks/lately", None).await;
    assert_eq!(blues["lately"], json!([]), "{blues}");

    // A roll on a table, for everyone, which the goblin's rules answer at
    // once; and what cannot be asked for is refused
    let asked = server
        .gm(
            "POST",
            "/asks/gm",
            Some(json!({ "on": ["goblin"], "what": { "kind": "table", "table": "fate" } })),
        )
        .await;
    assert_eq!(asked["kind"], "accepted", "{asked}");
    let (blues_log, _) = server.told("blue").await;
    assert!(
        blues_log.to_string().contains("Goblin rolls on Fate: "),
        "{blues_log}"
    );
    let lately = server.gm("GET", "/asks/lately?limit=1", None).await;
    assert_eq!(lately["lately"].as_array().unwrap().len(), 1, "{lately}");
    assert_eq!(lately["lately"][0]["asked"], "Fate", "{lately}");
    assert_eq!(lately["lately"][0]["by"], "Rules", "{lately}");
    let refused = server
        .gm(
            "POST",
            "/asks/gm",
            Some(json!({ "on": ["red"], "what": { "kind": "dice", "dice": "1d[luck]" } })),
        )
        .await;
    assert_eq!(refused["kind"], "rejected", "{refused}");
}

/// The GM's ask of a card: the decks offered, and the card a player draws,
/// with its picture and words, in who drew lately.
#[tokio::test]
async fn the_gm_asks_a_player_to_draw_a_card() {
    let server = server().await;
    let decks = server.gm("GET", "/decks", None).await;
    let deck = &decks["decks"][0];
    assert_eq!(deck["label"], "Zora's deck", "{decks}");
    assert_eq!(deck["container"], "deck", "{decks}");
    assert_eq!(deck["cards"], 1, "{decks}");
    let (status, _) = server.as_seat("red", "GET", "/decks", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let what = json!({ "kind": "card", "deck": deck["entity"], "container": "deck" });
    let asked = server
        .gm(
            "POST",
            "/asks/gm",
            Some(json!({ "on": ["red"], "what": what })),
        )
        .await;
    assert_eq!(asked["kind"], "accepted", "{asked}");
    let (_, reds) = server.as_seat("red", "GET", "/asks", None).await;
    let open = &reds["open"][0];
    assert_eq!(open["what"], "Draw a card from Zora's deck", "{reds}");
    assert_eq!(open["draws"], true, "{reds}");
    let path = format!("/asks/{}/answer", open["id"]);
    let (_, answered) = server.as_seat("red", "POST", &path, Some(json!({}))).await;
    assert_eq!(answered["kind"], "accepted", "{answered}");
    let (_, lately) = server.as_seat("red", "GET", "/asks/lately", None).await;
    let card = &lately["lately"][0]["card"];
    assert_eq!(card["name"], "The Tower", "{lately}");
    assert_eq!(card["description"], "What stands will fall.", "{lately}");
    assert_eq!(card["image"], "the_tower.webp", "{lately}");
    let (blues_log, _) = server.told("blue").await;
    assert!(
        blues_log
            .to_string()
            .contains("Red draws The Tower from Zora's deck."),
        "{blues_log}"
    );
}

/// What waits says who answers it (see Who answers in ENGINE.md): a seat a
/// player has played is answered by its player, and one nobody plays, by the
/// GM, who plays it.
#[tokio::test]
async fn what_waits_says_whether_the_gm_or_a_player_answers() {
    let server = server().await;
    let on = json!({ "on": true });
    let (_, set) = server
        .as_seat("red", "PUT", "/seats/red/own-dice", Some(on.clone()))
        .await;
    assert_eq!(set["kind"], "accepted", "{set}");
    let set = server.gm("PUT", "/seats/blue/own-dice", Some(on)).await;
    assert_eq!(set["kind"], "accepted", "{set}");

    let ran = server
        .gm(
            "POST",
            "/commands",
            Some(json!({ "command": "soak", "on": ["red"] })),
        )
        .await;
    assert_eq!(ran["kind"], "waiting", "{ran}");
    let summary = server.gm("GET", "", None).await;
    assert_eq!(summary["prompt"]["answers"], "player", "{summary}");
    let faces = json!({ "prompt": summary["prompt"]["id"], "faces": [9] });
    let (_, entered) = server.as_seat("red", "POST", "/prompt", Some(faces)).await;
    assert_eq!(entered["kind"], "accepted", "{entered}");

    let ran = server
        .gm(
            "POST",
            "/commands",
            Some(json!({ "command": "soak", "on": ["blue"] })),
        )
        .await;
    assert_eq!(ran["kind"], "waiting", "{ran}");
    let summary = server.gm("GET", "", None).await;
    assert_eq!(summary["prompt"]["answers"], "gm", "{summary}");
    // Blue's player is told the same
    let (_, summary) = server.told("red").await;
    assert_eq!(summary["prompt"]["answers"], "gm", "{summary}");
}

#[tokio::test]
async fn a_player_asks_the_gm_for_a_roll_and_the_gm_approves_it_with_a_dc() {
    let server = server().await;
    let door = json!({ "what": { "kind": "string", "value": "the door" } });

    // What a player may ask for, and what they choose of it
    let (status, listed) = server.as_seat("red", "GET", "/asks/requests", None).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["offers"][0]["ask"], "look", "{listed}");
    let names: Vec<_> = listed["offers"][0]["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["what"], "the DC is the GM's: {listed}");

    // A value the GM gives is refused, and so is asking for another's
    let body = json!({ "ask": "look", "values": { "dc": { "kind": "number", "value": "5" } } });
    let (_, refused) = server
        .as_seat("red", "POST", "/asks/requests", Some(body))
        .await;
    assert_eq!(refused["kind"], "rejected", "{refused}");
    let body = json!({ "ask": "look", "on": "blue", "values": door });
    let (status, _) = server
        .as_seat("red", "POST", "/asks/requests", Some(body))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let body = json!({ "ask": "look", "values": door, "note": "to read Hssik" });
    let (status, asked) = server
        .as_seat("red", "POST", "/asks/requests", Some(body))
        .await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    assert_eq!(asked["kind"], "accepted", "{asked}");

    // Waiting: the GM and Red read it, Blue does not, and nobody is asked
    let gm = server.gm("GET", "/asks/requests", None).await;
    let request = &gm["requests"][0];
    assert_eq!(request["text"], "Look (the door)", "{gm}");
    assert_eq!(request["note"], "to read Hssik", "{gm}");
    let (_, reds) = server.as_seat("red", "GET", "/asks/requests", None).await;
    assert_eq!(reds["requests"][0]["yours"], true, "{reds}");
    let (_, blues) = server.as_seat("blue", "GET", "/asks/requests", None).await;
    assert_eq!(blues["requests"].as_array().unwrap().len(), 0, "{blues}");
    let (_, summary) = server.as_seat("red", "GET", "", None).await;
    assert_eq!(summary["ask_requests"], 1, "{summary}");
    let (_, open) = server.as_seat("red", "GET", "/asks", None).await;
    assert_eq!(open["open"].as_array().unwrap().len(), 0, "{open}");
    let (log, _) = server.told("blue").await;
    assert!(
        log.to_string()
            .contains("Red asks the GM for Look (the door): to read Hssik."),
        "{log}"
    );

    // A player cannot answer it
    let id = request["id"].as_u64().unwrap();
    let path = format!("/asks/requests/{id}/approve");
    let (status, _) = server.as_seat("red", "POST", &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The GM approves with a DC the player is not told
    let values = json!({ "dc": { "kind": "number", "value": "17" }, "tell": { "kind": "bool", "value": false } });
    let approved = server
        .gm("POST", &path, Some(json!({ "values": values })))
        .await;
    assert_eq!(approved["kind"], "accepted", "{approved}");
    let (_, reds) = server.as_seat("red", "GET", "/asks", None).await;
    assert_eq!(reds["open"][0]["question"], "Look at the door", "{reds}");
    let (_, summary) = server.as_seat("red", "GET", "", None).await;
    assert!(summary.get("ask_requests").is_none(), "{summary}");
    let (status, _) = server.gm_status("POST", &path, json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "answered already");
}

#[tokio::test]
async fn the_gm_may_refuse_a_request_and_say_why() {
    let server = server().await;
    let door = json!({ "what": { "kind": "string", "value": "the door" } });
    let body = json!({ "ask": "look", "values": door });
    server
        .as_seat("red", "POST", "/asks/requests", Some(body))
        .await;
    let id = server.gm("GET", "/asks/requests", None).await["requests"][0]["id"]
        .as_u64()
        .unwrap();
    let refused = server
        .gm(
            "POST",
            &format!("/asks/requests/{id}/refuse"),
            Some(json!({ "reason": "Not now." })),
        )
        .await;
    assert_eq!(refused["kind"], "accepted", "{refused}");
    let (log, summary) = server.told("red").await;
    assert!(
        log.to_string()
            .contains("(The GM does not ask Red for Look: Not now.)"),
        "{log}"
    );
    assert!(summary.get("ask_requests").is_none(), "{summary}");
    let (_, open) = server.as_seat("red", "GET", "/asks", None).await;
    assert_eq!(open["open"].as_array().unwrap().len(), 0, "{open}");
}
