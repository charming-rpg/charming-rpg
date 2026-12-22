//! The table's safety tools (see Safety tools in docs/server/api-server.md): a world's lines
//! and veils, its scenario's content notes beside them, and the X-card and
//! the pause, heard by the GM with no name. Who added what, as a member
//! signed in, is tested in `signin.rs`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, DiscordPosting, Worlds, router};

mod support;

const SYSTEM: &str = r##"
system "quiet" {
  name    = "Quiet"
  version = "0.1.0"
}

entity_type "place" {
}

entity_type "being" {
}

action "wait" {
  label   = "Wait"
  actor   = being
  message = "${self.name} waits."
}

panel "log" {
  kind = "log"
}

view "play" {
  subject = viewer
  panels  = [log]
}
"##;

const SCENARIO: &str = r##"
scenario "cellar" {
  name          = "The Cellar"
  system        = quiet
  content_notes = ["giant spiders", "Drowning", "the dark"]
  min_age       = 16
  gm            = "manual"
  player        = red
}

entity "cellar" {
  type = place
  name = "Cellar"
}

entity "red" {
  type     = being
  name     = "Red"
  location = cellar
}
"##;

const AUTO_SCENARIO: &str = r##"
scenario "cellar_auto" {
  name          = "The Cellar, Alone"
  system        = quiet
  gm            = "auto"
  player        = red
}

entity "cellar" {
  type = place
  name = "Cellar"
}

entity "red" {
  type     = being
  name     = "Red"
  location = cellar
}
"##;

struct Server {
    router: Router,
    dir: PathBuf,
    player: String,
    gm: String,
    _temp: tempfile::TempDir,
}

fn write_content(dir: &Path) {
    let system = dir.join("content/systems/quiet");
    let scenario = dir.join("content/scenarios/cellar");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), SCENARIO).unwrap();
    let auto = dir.join("content/scenarios/cellar_auto");
    std::fs::create_dir_all(&auto).unwrap();
    std::fs::write(auto.join("scenario.charmrpg"), AUTO_SCENARIO).unwrap();
}

fn router_of(dir: &Path) -> Router {
    router(Arc::new(worlds_in(dir)))
}

fn worlds_in(dir: &Path) -> Worlds {
    Worlds::new(Config {
        content: dir.join("content"),
        worlds: dir.join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(5_000))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap()
}

/// A server with world `w` made, of The Cellar.
async fn server() -> Server {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    write_content(&dir);
    let mut server = Server {
        router: router_of(&dir),
        dir,
        player: String::new(),
        gm: String::new(),
        _temp: temp,
    };
    let body = json!({ "id": "w", "system": "quiet", "scenario": "cellar", "seed": 1 });
    let (status, made) = server.send("", "POST", "/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.player = made["tokens"]["player"].as_str().unwrap().to_string();
    server.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    server
}

impl Server {
    /// The server stopped, and started again on the same worlds.
    fn restarted(self) -> Server {
        let Server {
            router,
            dir,
            player,
            gm,
            _temp,
        } = self;
        drop(router);
        Server {
            router: router_of(&dir),
            dir,
            player,
            gm,
            _temp,
        }
    }

    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header("content-type", "application/json");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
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
        (status, support::answer(&bytes))
    }

    async fn add(&self, token: &str, kind: &str, text: &str) -> (StatusCode, Value) {
        let body = json!({ "kind": kind, "text": text });
        self.send(token, "POST", "/worlds/w/safety/items", Some(body))
            .await
    }

    async fn read(&self, token: &str) -> Value {
        let (status, told) = self.send(token, "GET", "/worlds/w/safety", None).await;
        assert_eq!(status, StatusCode::OK, "{told}");
        told
    }

    async fn tap(&self, token: &str, kind: &str) -> (StatusCode, Value) {
        let body = json!({ "kind": kind });
        self.send(token, "POST", "/worlds/w/safety/signals", Some(body))
            .await
    }

    /// Opens the world's event stream, and reads its first notice.
    async fn stream(&self, token: &str) -> Body {
        let request = Request::builder()
            .uri("/api/v1/worlds/w/events")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut body = response.into_body();
        // The comment a stream begins with, then what it tells at once
        body.frame().await.unwrap().unwrap();
        body.frame().await.unwrap().unwrap();
        body
    }
}

/// The next notice on a stream, as text.
async fn next(stream: &mut Body) -> String {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(5), stream.frame())
            .await
            .expect("no notice came")
            .unwrap()
            .unwrap();
        let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
        // The comment a stream begins with is no notice
        if !text.starts_with(':') {
            return text;
        }
    }
}

#[tokio::test]
async fn lines_and_veils_are_the_tables_and_name_nobody() {
    let server = server().await;
    let told = server.read(&server.player).await;
    assert_eq!(told["items"], json!([]));
    assert!(told.get("signals").is_none(), "{told}");

    let (status, told) = server.add(&server.gm, "veil", "  torture ").await;
    assert_eq!(status, StatusCode::OK, "{told}");
    let (status, told) = server.add(&server.player, "line", "spiders").await;
    assert_eq!(status, StatusCode::OK, "{told}");
    // Lines first, then veils, as the table reads them; a token names
    // nobody, so nothing is anyone's
    let told = server.read(&server.gm).await;
    let items = told["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["kind"], "line");
    assert_eq!(items[0]["text"], "spiders");
    assert_eq!(items[1]["text"], "torture", "trimmed");
    for item in items {
        assert!(
            item.get("by").is_none() && item.get("yours").is_none(),
            "{item}"
        );
    }

    // The scenario's content notes, each with what it meets
    assert_eq!(
        told["notes"],
        json!([
            { "text": "giant spiders", "meets": "line" },
            { "text": "Drowning" },
            { "text": "the dark" },
        ])
    );

    // Listed with the scenario, where a GM chooses it in New world
    let (status, listed) = server.send("", "GET", "/content", None).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(
        listed["scenarios"][0]["content_notes"],
        json!(["giant spiders", "Drowning", "the dark"])
    );

    // Refused, and why
    let (status, said) = server.add(&server.player, "line", "Spiders").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"].as_str().unwrap().contains("already a line"),
        "{said}"
    );
    let (status, said) = server.add(&server.player, "veil", " ").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("say what the veil is"),
        "{said}"
    );
    let (status, said) = server.add(&server.player, "veil", &"a".repeat(201)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, said) = server.add(&server.player, "fence", "spiders").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // A player's token cannot take one away, as it says nothing of whose
    // it is; the GM can take any
    let id = items[0]["id"].as_u64().unwrap();
    let path = format!("/worlds/w/safety/items/{id}");
    let (status, _) = server.send(&server.player, "DELETE", &path, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, told) = server.send(&server.gm, "DELETE", &path, None).await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["items"].as_array().unwrap().len(), 1);
    assert_eq!(told["notes"][0], json!({ "text": "giant spiders" }));
    let (status, _) = server.send(&server.gm, "DELETE", &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Nothing on the Timeline: a boundary could never be taken back there
    let (_, log) = server
        .send(&server.gm, "GET", "/worlds/w/timeline", None)
        .await;
    assert!(!log.to_string().contains("torture"), "{log}");
    assert!(!log.to_string().contains("spiders"), "{log}");
}

#[tokio::test]
async fn the_gm_hears_the_x_card_and_the_pause_and_nobody_else_does() {
    let server = server().await;
    let mut gm = server.stream(&server.gm).await;
    let mut player = server.stream(&server.player).await;

    let (status, said) = server.tap(&server.player, "x-card").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said, json!({ "heard": "x-card" }));
    assert!(next(&mut gm).await.contains("\"safety\""));
    server.tap(&server.player, "x-card").await;
    server.tap(&server.player, "pause").await;
    let told = server.read(&server.gm).await;
    assert_eq!(
        told["signals"],
        json!([
            { "kind": "x-card", "count": 2, "first": 5_000, "last": 5_000 },
            { "kind": "pause", "count": 1, "first": 5_000, "last": 5_000 },
        ])
    );
    // A player is told nothing of it, not by the stream nor by asking
    assert!(server.read(&server.player).await.get("signals").is_none());
    let (status, _) = server
        .send(&server.player, "DELETE", "/worlds/w/safety/signals", None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let body = json!({ "action": "wait" });
    let (status, _) = server
        .send(&server.player, "POST", "/worlds/w/actions", Some(body))
        .await;
    assert_eq!(status, StatusCode::OK);
    let heard = next(&mut player).await;
    assert!(
        heard.contains("action") && !heard.contains("safety"),
        "{heard}"
    );

    // Seen, and forgotten
    let (status, told) = server
        .send(&server.gm, "DELETE", "/worlds/w/safety/signals", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["signals"], json!([]));
    let (status, said) = server.tap(&server.player, "a scream").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // Not in the world's own files, nor the links to Discord: what was
    // tapped is kept only in the world's safety file, with no one named
    let worlds = server.dir.join("worlds");
    for file in std::fs::read_dir(&worlds).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                !text.contains("x-card") || path.to_string_lossy().ends_with(".safety.json"),
                "{}",
                path.display()
            );
        }
    }
}

#[tokio::test]
async fn what_was_tapped_is_kept_through_a_restart_until_the_gm_has_seen_it() {
    let server = server().await;
    server.tap(&server.player, "x-card").await;
    server.tap(&server.player, "x-card").await;
    server.tap(&server.player, "pause").await;
    let kept = std::fs::read_to_string(server.dir.join("worlds/w.safety.json")).unwrap();
    // How many times, and when, and nothing of who
    assert!(kept.contains("x-card") && kept.contains("5000"), "{kept}");
    assert!(!kept.contains(&server.player), "{kept}");

    // The server stops, and starts again on the same worlds
    let again = server.restarted();
    let told = again.read(&again.gm).await;
    assert_eq!(
        told["signals"],
        json!([
            { "kind": "x-card", "count": 2, "first": 5_000, "last": 5_000 },
            { "kind": "pause", "count": 1, "first": 5_000, "last": 5_000 },
        ])
    );
    let (status, told) = again
        .send(&again.gm, "DELETE", "/worlds/w/safety/signals", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["signals"], json!([]));
    // Seen, so not heard again after another restart
    let third = again.restarted();
    assert_eq!(third.read(&third.gm).await["signals"], json!([]));
}

#[tokio::test]
async fn with_an_automatic_gm_the_whole_table_hears_the_x_card_and_may_clear_it() {
    let server = server().await;
    let body = json!({ "id": "a", "system": "quiet", "scenario": "cellar_auto", "seed": 1 });
    let (status, made) = server.send("", "POST", "/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap().to_string();
    let request = |token: &str, uri: &str| {
        Request::builder()
            .uri(uri.to_string())
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    };
    let response = server
        .router
        .clone()
        .oneshot(request(&player, "/api/v1/worlds/a/events"))
        .await
        .unwrap();
    let mut stream = response.into_body();
    // The comment a stream begins with, then what it tells at once
    stream.frame().await.unwrap().unwrap();
    stream.frame().await.unwrap().unwrap();

    // Nothing yet to hear
    let (_, told) = server.send(&player, "GET", "/worlds/a/safety", None).await;
    assert_eq!(told["signals"], json!([]));

    let body = json!({ "kind": "x-card" });
    let (status, said) = server
        .send(&player, "POST", "/worlds/a/safety/signals", Some(body))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    // Told to a player, as there is no GM to tell, and to the GM's token
    let heard = next(&mut stream).await;
    assert!(heard.contains("safety"), "{heard}");
    let (_, told) = server.send(&player, "GET", "/worlds/a/safety", None).await;
    assert_eq!(
        told["signals"],
        json!([{ "kind": "x-card", "count": 1, "first": 5_000, "last": 5_000 }])
    );
    assert!(!told.to_string().contains(&player));

    // Any of the table clears it, for all of them
    let (status, told) = server
        .send(&player, "DELETE", "/worlds/a/safety/signals", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["signals"], json!([]));

    // A world with a GM is as it was: a player is told nothing and may
    // not clear it
    let (status, _) = server
        .send(&server.player, "DELETE", "/worlds/w/safety/signals", None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn lines_and_veils_go_with_the_world() {
    let server = server().await;
    server.add(&server.player, "line", "spiders").await;
    let kept = server.dir.join("worlds/w.safety.json");
    assert!(kept.exists());
    let (status, _) = server.send(&server.gm, "DELETE", "/worlds/w", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!kept.exists());
}

#[tokio::test]
async fn the_scenarios_a_next_chapter_may_be_are_marked_by_the_same_matching() {
    let server = server().await;
    server.add(&server.player, "line", "spiders").await;
    let (status, listed) = server
        .send(&server.gm, "GET", "/worlds/w/scenarios", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let cellar = listed["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "cellar")
        .unwrap();
    // As the Safety setting marks them
    let told = server.read(&server.gm).await;
    assert_eq!(cellar["notes"], told["notes"]);
    assert_eq!(
        cellar["notes"][0],
        json!({ "text": "giant spiders", "meets": "line" })
    );
}

/// A line or veil is plain text, in a few words (see What players send in
/// BACKLOG.md).
#[tokio::test]
async fn a_line_is_plain_text_with_no_markup() {
    let server = server().await;
    for bad in ["<b>spiders</b>", "spi\nders", "a>b", "bell\u{7}"] {
        let (status, told) = server.add(&server.player, "line", bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {told}");
    }
    let (status, told) = server.add(&server.player, "line", "spiders").await;
    assert_eq!(status, StatusCode::OK, "{told}");
}

/// A world's least age starts as its scenario's, which its GM may change,
/// and is told to everyone in it (see Age in MVP62.md). The server's least
/// age, which a GM may not go below, is tested in `signin.rs`.
#[tokio::test]
async fn a_worlds_least_age_is_its_scenarios_until_its_gm_sets_it() {
    let server = server().await;
    let (status, listed) = server.send(&server.gm, "GET", "/content", None).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let cellar = listed["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "cellar")
        .unwrap();
    assert_eq!(cellar["min_age"], 16);
    assert_eq!(
        server.read(&server.player).await["age"],
        json!({ "counts": 16, "world": 16, "scenario": 16 })
    );

    let age = |n: Value| Some(json!({ "min_age": n }));
    let (status, _) = server
        .send(
            &server.player,
            "PUT",
            "/worlds/w/safety/age",
            age(json!(18)),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Any number out of range is refused in the same words, however large
    for wrong in [
        json!(0),
        json!(100),
        json!(255),
        json!(256),
        json!(100_000),
        json!(u64::MAX),
        json!(-1),
        json!(1e30),
    ] {
        let (status, said) = server
            .send(
                &server.gm,
                "PUT",
                "/worlds/w/safety/age",
                age(wrong.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{wrong}: {said}");
        assert!(
            said["error"].as_str().unwrap().contains("from 1 to 99"),
            "{wrong}: {said}"
        );
    }
    let mut stream = server.stream(&server.player).await;
    let (status, told) = server
        .send(&server.gm, "PUT", "/worlds/w/safety/age", age(json!(18)))
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    let set = json!({ "counts": 18, "world": 18, "set": true, "scenario": 16 });
    assert_eq!(told["age"], set);
    // Everyone is told, and a restart keeps it
    assert!(next(&mut stream).await.contains("safety"));
    drop(stream);
    let server = server.restarted();
    assert_eq!(server.read(&server.player).await["age"], set);
    // Lower than the scenario's, as the GM knows how they run it
    let (_, told) = server
        .send(&server.gm, "PUT", "/worlds/w/safety/age", age(json!(12)))
        .await;
    assert_eq!(told["age"]["counts"], 12);
    // None gives it back to the scenario's
    let (_, told) = server
        .send(&server.gm, "PUT", "/worlds/w/safety/age", Some(json!({})))
        .await;
    assert_eq!(
        told["age"],
        json!({ "counts": 16, "world": 16, "scenario": 16 })
    );
}
