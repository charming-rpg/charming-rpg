//! What an item gives, over the API (see What a definition gives in
//! DSL.md): an item's grants as each asker may know them, the GM's Reveal of
//! a hidden one, and Explain naming the item which gives a bonus.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

mod support;

const SYSTEM: &str = r#"
system "rings" {
  name    = "Rings"
  version = "0.1.0"
}
entity_type "place" {}
entity_type "ring" {
  attribute "ATTUNED" {
    type    = bool
    default = false
  }
}
entity_type "being" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "AC" {
    type    = number
    default = 15
    label   = "Armour class"
  }
  slot "finger" {
    holds = ring
  }
}
entity_type "knack" {
  ability {
    holder = being
    label  = "Knacks"
  }
}
definition "radiance" {
  type = knack
  name = "Radiance"
}
status "everbright_ward" {
  applies_to = being
  label      = "Everbright ward"
  bonus {
    AC = 2
  }
}
definition "everbright_ring" {
  type = ring
  name = "Ring of the Everbright Warder"
  grant "ward" {
    status = everbright_ward
    label  = "While attuned: +2 AC"
    when   = self.ATTUNED
  }
  grant "radiance" {
    ability = radiance
    label   = "From 12th level: Radiance"
    when    = self.ATTUNED && bearer.LEVEL >= 12
    hidden  = true
  }
}
"#;

const SCENARIO: &str = r#"
scenario "finger" {
  name   = "Finger"
  system = rings
  player = hero
}
entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = field
}
entity "ring" {
  definition = everbright_ring
  location   = hero
  holder     = "finger"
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
async fn an_items_grants_are_told_as_each_may_know_them_and_the_gm_reveals_one() {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let system = content.join("systems/rings");
    let scenario = content.join("scenarios/finger");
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
    let body = json!({ "id": "w", "system": "rings", "scenario": "finger", "seed": 1 });
    let (status, made) = send(&router, "", "POST", "/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap().to_string();
    let gm = made["tokens"]["gm"].as_str().unwrap().to_string();

    let labels = |answer: &Value| -> Vec<String> {
        answer["gives"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["label"].as_str().unwrap().to_string())
            .collect()
    };
    // The GM is told both, the hidden one marked; the player, the ward
    let (status, told) = send(&router, &gm, "GET", "/worlds/w/entities/ring/gives", None).await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(
        labels(&told),
        ["While attuned: +2 AC", "From 12th level: Radiance"]
    );
    assert_eq!(told["gives"][1]["hidden"], true, "{told}");
    assert_eq!(told["gives"][0]["holds"], false, "{told}");
    let (_, state) = send(&router, &gm, "GET", "/worlds/w/entities/ring", None).await;
    assert_eq!(state["gives"].as_array().unwrap().len(), 2, "{state}");
    let (_, told) = send(
        &router,
        &player,
        "GET",
        "/worlds/w/entities/ring/gives",
        None,
    )
    .await;
    assert_eq!(labels(&told), ["While attuned: +2 AC"]);
    assert!(told["gives"][0].get("hidden").is_none(), "{told}");

    // Attuned, the ward is given, and Explain names the ring
    let attune = json!({"kind": "set", "entity": "ring", "attribute": "ATTUNED", "value": {"kind": "bool", "value": true}});
    let (status, done) = send(&router, &gm, "POST", "/worlds/w/edits", Some(attune)).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    let (_, e) = send(
        &router,
        &player,
        "GET",
        "/worlds/w/entities/hero/explain/AC",
        None,
    )
    .await;
    assert_eq!(e["value"], "17", "{e}");
    assert_eq!(
        e["parts"][0]["given_by"], "Ring of the Everbright Warder",
        "{e}"
    );
    assert_eq!(e["parts"][0]["given_as"], "While attuned: +2 AC", "{e}");

    // The GM reveals the radiance; the player is told of it from then on
    let reveal = json!({"kind": "reveal", "entity": "ring", "grant": "radiance"});
    let (status, done) = send(&router, &gm, "POST", "/worlds/w/edits", Some(reveal)).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    let (_, told) = send(
        &router,
        &player,
        "GET",
        "/worlds/w/entities/ring/gives",
        None,
    )
    .await;
    assert_eq!(
        labels(&told),
        ["While attuned: +2 AC", "From 12th level: Radiance"]
    );
    // A player may not reveal
    let reveal = json!({"kind": "reveal", "entity": "ring", "grant": "radiance"});
    let (status, _) = send(&router, &player, "POST", "/worlds/w/edits", Some(reveal)).await;
    assert!(status.is_client_error(), "{status}");
}
