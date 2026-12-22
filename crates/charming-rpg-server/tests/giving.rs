//! The GM giving a character something in play, over the API (see The GM at
//! the table in docs/page/gm-screen.md): the commands for one entity, what can be made and
//! where it can go, and something made in a slot or container.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{API_VERSION, Config, Worlds, router};

mod support;

const SYSTEM: &str = r#"
system "packs" {
  name    = "Packs"
  version = "0.1.0"
}
entity_type "place" {}
entity_type "thing" {}
entity_type "potion" {
  extends = thing
}
entity_type "being" {
  attribute "GOLD" {
    type    = number
    default = 0
  }
  slot "main_hand" {
    holds = thing
  }
  container "pack" {
    holds = thing
  }
}
entity_type "hero" {
  extends = being
}
definition "healing" {
  type = potion
  name = "Potion of Healing"
}
definition "acid" {
  type = potion
  name = "Acid"
}
definition "rope" {
  type = thing
}
command "give_item" {
  label = "Give an item"
  for   = being
  param "item" {
    type  = definition(thing)
    label = "Item"
  }
  effect "create" {
    definition = param.item
    to         = self.pack
  }
}
command "pay" {
  label = "Pay"
  for   = being
  param "amount" {
    type  = number
    label = "Gold pieces"
  }
  require {
    condition = self.GOLD >= param.amount
    reason    = "${self.name} has ${self.GOLD} gp."
  }
  message = "${self.name} pays ${param.amount} gp."
  effect "change" {
    attribute = self.GOLD
    by        = 0 - param.amount
  }
}
command "tidy" {
  label = "Tidy"
  for   = place
}
"#;

const SCENARIO: &str = r#"
scenario "camp" {
  name   = "Camp"
  system = packs
  player = brannoc
}
entity "camp" {
  type = place
  name = "Camp"
}
entity "brannoc" {
  type     = hero
  name     = "Brannoc"
  location = camp
}
"#;

async fn send(
    router: &axum::Router,
    token: &str,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"));
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
    let response = router
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, support::answer(&bytes))
}

#[tokio::test]
async fn the_gm_gives_a_character_an_item_where_its_sheet_lists_it() {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let system = content.join("systems/packs");
    let scenario = content.join("scenarios/camp");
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
    let router = router(Arc::new(worlds));
    let body = json!({ "id": "w", "system": "packs", "scenario": "camp", "seed": 1 });
    let (status, made) = send(&router, "", "POST", "/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap().to_string();
    let gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    let (_, all) = send(&router, &gm, "GET", "/worlds/w/entities", None).await;
    let id_of = |name: &str| {
        all["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .unwrap()["id"]
            .as_u64()
            .unwrap()
    };
    let (brannoc, camp) = (id_of("Brannoc"), id_of("Camp"));

    // The commands for Brannoc, a hero, which is a being, and not the
    // place's; all of them without `for`
    let names = |answer: &Value| -> Vec<String> {
        answer["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["command"].as_str().unwrap().to_string())
            .collect()
    };
    let path = format!("/worlds/w/commands?for={brannoc}");
    let (status, offered) = send(&router, &gm, "GET", &path, None).await;
    assert_eq!(status, StatusCode::OK, "{offered}");
    assert_eq!(names(&offered), ["give_item", "pay"]);
    let path = format!("/worlds/w/commands?for={camp}");
    let (_, offered) = send(&router, &gm, "GET", &path, None).await;
    assert_eq!(names(&offered), ["tidy"]);
    let (_, offered) = send(&router, &gm, "GET", "/worlds/w/commands", None).await;
    assert_eq!(names(&offered), ["give_item", "pay", "tidy"]);
    let (status, _) = send(&router, &gm, "GET", "/worlds/w/commands?for=999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // What can be made, by name, and where things go, for the GM alone
    let (status, _) = send(&router, &player, "GET", "/worlds/w/catalogue", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, catalogue) = send(&router, &gm, "GET", "/worlds/w/catalogue", None).await;
    assert_eq!(status, StatusCode::OK, "{catalogue}");
    assert_eq!(
        catalogue["definitions"],
        json!([
            {"name": "acid", "label": "Acid", "type": "potion"},
            {"name": "healing", "label": "Potion of Healing", "type": "potion"},
            {"name": "rope", "label": "rope", "type": "thing"},
        ])
    );
    assert_eq!(
        catalogue["holders"]["hero"],
        json!([
            {"name": "main_hand", "label": "Main hand", "holds": "thing", "slot": true},
            {"name": "pack", "label": "Pack", "holds": "thing", "slot": false},
        ])
    );
    assert!(catalogue["holders"].get("place").is_none(), "{catalogue}");
    assert_eq!(catalogue["types"]["potion"], json!(["potion", "thing"]));

    // Made in his pack, it is in it, as the sheet lists it
    let create = json!({"kind": "create", "name": "Potion of Healing", "definition": "healing",
                        "location": brannoc, "holder": "pack"});
    let (status, done) = send(&router, &gm, "POST", "/worlds/w/edits", Some(create)).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["kind"], "accepted", "{done}");
    let (_, all) = send(&router, &gm, "GET", "/worlds/w/entities", None).await;
    let potion = all["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Potion of Healing")
        .unwrap()
        .clone();
    assert_eq!(potion["parent"], brannoc, "{potion}");
    assert_eq!(potion["holder"]["label"], "Pack", "{potion}");

    // One made with a holder and nowhere is refused, saying why, as other
    // edits which cannot be made are halted, and nothing is made
    let create = json!({"kind": "create", "name": "Rope", "definition": "rope", "holder": "pack"});
    let (_, done) = send(&router, &gm, "POST", "/worlds/w/edits", Some(create)).await;
    assert_eq!(done["kind"], "halted", "{done}");
    assert!(
        done["reason"]
            .as_str()
            .unwrap()
            .contains("needs `location`"),
        "{done}"
    );

    // A command its requirement skips says so, and why, in its answer
    let pay = json!({"command": "pay", "on": ["brannoc"], "values": {"amount": {"kind": "number", "value": "5"}}});
    let (status, ran) = send(&router, &gm, "POST", "/worlds/w/commands", Some(pay)).await;
    assert_eq!(status, StatusCode::OK, "{ran}");
    assert_eq!(ran["kind"], "accepted", "{ran}");
    assert_eq!(
        ran["skipped"],
        json!([{"entity": id_of("Brannoc"), "reason": "Brannoc has 0 gp."}])
    );
    assert_eq!(ran["said"], json!([]), "{ran}");
    // What a command which ran said is in its answer, a line for each
    let nothing = json!({"command": "pay", "on": ["brannoc"], "values": {"amount": {"kind": "number", "value": "0"}}});
    let (_, ran) = send(&router, &gm, "POST", "/worlds/w/commands", Some(nothing)).await;
    assert_eq!(ran["said"], json!(["Brannoc pays 0 gp."]), "{ran}");
    let tidy = json!({"command": "tidy", "on": ["camp"]});
    let (_, ran) = send(&router, &gm, "POST", "/worlds/w/commands", Some(tidy)).await;
    assert_eq!(ran["skipped"], json!([]), "{ran}");
    let minor: u32 = API_VERSION.split('.').nth(1).unwrap().parse().unwrap();
    assert!(minor >= 149, "{API_VERSION}");
}
