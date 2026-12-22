//! A world of a game written out in a test, over the API, with a player, the
//! GM and a stream of notices: what `maps.rs` and `fog.rs` share.

#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

use super::answer;

pub struct Server {
    pub router: Router,
    pub worlds: Arc<Worlds>,
    pub _dir: tempfile::TempDir,
    pub player: String,
    pub gm: String,
}

/// A world, `w`, of the game system `skirmish` and scenario `pit` written
/// out as these say.
pub async fn server(system_text: &str, scenario_text: &str) -> Server {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let system = content.join("systems/skirmish");
    let scenario = content.join("scenarios/pit");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(system.join("system.charmrpg"), system_text).unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), scenario_text).unwrap();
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
    let worlds = Arc::new(worlds);
    let mut server = Server {
        router: router(Arc::clone(&worlds)),
        worlds,
        _dir: dir,
        player: String::new(),
        gm: String::new(),
    };
    let body = json!({ "id": "w", "system": "skirmish", "scenario": "pit", "seed": 1 });
    let (status, made) = server.send("", "POST", "/worlds", Some(body), None).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.player = made["tokens"]["player"].as_str().unwrap().to_string();
    server.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    server
}

impl Server {
    pub async fn send(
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
        let json = answer(&bytes);
        (status, json)
    }

    /// As Red's player.
    pub async fn red(&self, path: &str) -> (StatusCode, Value) {
        let path = format!("/worlds/w{path}");
        self.send(&self.player, "GET", &path, None, Some("red"))
            .await
    }

    pub async fn gm_get(&self, path: &str) -> Value {
        let path = format!("/worlds/w{path}");
        let (status, body) = self.send(&self.gm, "GET", &path, None, None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    pub async fn entries(&self) -> Vec<Value> {
        let page = self.gm_get("/timeline?limit=1000").await;
        page["entries"].as_array().unwrap().clone()
    }

    pub async fn edit(&self, body: Value) -> Value {
        let (status, answer) = self
            .send(&self.gm, "POST", "/worlds/w/edits", Some(body), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        answer
    }

    pub async fn id(&self, name: &str) -> u64 {
        let list = self.gm_get("/entities").await;
        let found = list["entities"].as_array().unwrap().iter();
        found
            .clone()
            .find(|e| e["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"))["id"]
            .as_u64()
            .unwrap()
    }

    pub async fn stream(&self, token: &str, seat: Option<&str>) -> Stream {
        let mut stream = self.stream_after(token, seat, None).await;
        // The first notice says where the world is now.
        stream.next().await;
        stream
    }

    /// A stream which reconnects after entry `after`, whose first notice is
    /// of what it missed.
    pub async fn stream_after(
        &self,
        token: &str,
        seat: Option<&str>,
        after: Option<u64>,
    ) -> Stream {
        let query = after.map_or(String::new(), |a| format!("?after={a}"));
        let mut request = Request::builder()
            .uri(format!("/api/v1/worlds/w/events{query}"))
            .header("authorization", format!("Bearer {token}"));
        if let Some(seat) = seat {
            request = request.header("charming-character", seat);
        }
        let response = self
            .router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        Stream {
            body: response.into_body(),
            text: String::new(),
        }
    }
}

pub struct Stream {
    body: Body,
    text: String,
}

impl Stream {
    pub async fn next(&mut self) -> Value {
        loop {
            if let Some(end) = self.text.find("\n\n") {
                let block: String = self.text.drain(..end + 2).collect();
                let data = block.lines().find_map(|l| l.strip_prefix("data: "));
                if let Some(data) = data {
                    return serde_json::from_str(data).unwrap();
                }
                continue;
            }
            let frame = tokio::time::timeout(Duration::from_secs(5), self.body.frame())
                .await
                .expect("no notice came")
                .unwrap()
                .unwrap();
            if let Ok(bytes) = frame.into_data() {
                self.text.push_str(std::str::from_utf8(&bytes).unwrap());
            }
        }
    }
}

pub fn names(list: &Value) -> Vec<String> {
    let items = list.as_array().unwrap();
    let name = |v: &Value| v["name"].as_str().unwrap().to_string();
    items.iter().map(name).collect()
}
