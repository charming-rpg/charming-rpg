//! Changing an action as it is chosen, over the API (see Action modifiers in
//! DSL.md): the list says which modifiers can be chosen, lists the actions
//! as they change them, and takes one with them.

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
system "knacks" {
  name    = "Knacks"
  version = "0.1.0"
}
entity_type "place" {}
entity_type "being" {
  attribute "POINTS" {
    type    = number
    default = 3
  }
  attribute "FAR" {
    type    = number
    default = 0
  }
  attribute "MARK" {
    type    = number
    default = 0
  }
}
action "bolt" {
  label = "Bolt at ${input.target.name}"
  actor = being
  settings {
    range = 100
  }
  input "target" {
    options = [for e in contents(self.location) : e if e != self && e.FAR <= setting.range]
  }
  effect "set" {
    attribute = self.MARK
    value     = setting.range
  }
}
action_modifier "far" {
  label = "Far"
  actor = being
  group = "Knacks"
  costs {
    POINTS = 1
  }
  settings {
    range = setting.range * 2
  }
}
"#;

const SCENARIO: &str = r#"
scenario "field" {
  name   = "Field"
  system = knacks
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
entity "far" {
  type     = being
  name     = "Far one"
  location = field
  FAR      = 150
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
async fn actions_are_listed_and_taken_with_a_modifier() {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let system = content.join("systems/knacks");
    let scenario = content.join("scenarios/field");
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
    let body = json!({ "id": "w", "system": "knacks", "scenario": "field", "seed": 1 });
    let (status, made) = send(&router, "", "POST", "/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap().to_string();
    let gm = made["tokens"]["gm"].as_str().unwrap().to_string();

    // As written, the far one is out of range; the modifier is offered
    let (_, plain) = send(&router, &player, "GET", "/worlds/w/actions", None).await;
    assert_eq!(plain["actions"].as_array().unwrap().len(), 0, "{plain}");
    assert_eq!(
        plain["modifiers"],
        json!([{ "name": "far", "label": "Far", "group": "Knacks" }])
    );

    // With it, the far one is in reach, and taking it changes the range
    let (_, far) = send(&router, &player, "GET", "/worlds/w/actions?with=far", None).await;
    let option = &far["actions"][0];
    assert_eq!(option["label"], "Bolt at Far one, Far", "{far}");
    let take = json!({ "action": option["action"], "inputs": option["inputs"] });
    let (status, taken) = send(&router, &player, "POST", "/worlds/w/actions", Some(take)).await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["kind"], "accepted", "{taken}");
    let (_, hero) = send(&router, &gm, "GET", "/worlds/w/entities/hero", None).await;
    let text = hero.to_string();
    assert!(text.contains("\"MARK\""), "{text}");
    assert!(text.contains("200"), "{text}");
}
