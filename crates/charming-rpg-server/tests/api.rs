//! The HTTP API (see Charming API in docs/API.md), through the router, without
//! opening a port.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_server::{Config, NOTICE_BUFFER, Worlds, entry_json, router};

mod support;
use support::content;

// Its tests, by what they are of; what several use is below
#[path = "api/access.rs"]
mod access;
#[path = "api/content.rs"]
mod content;
#[path = "api/forms.rs"]
mod forms;
#[path = "api/gm.rs"]
mod gm;
#[path = "api/notices.rs"]
mod notices;
#[path = "api/page.rs"]
mod page;
#[path = "api/playing.rs"]
mod playing;
#[path = "api/table.rs"]
mod table;
#[path = "api/worlds.rs"]
mod worlds;

struct Server {
    router: Router,
    dir: tempfile::TempDir,
    server_token: Option<String>,
    /// Each world's player and GM tokens, from when it was created.
    tokens: Mutex<BTreeMap<String, (String, String)>>,
}

/// A server's token, long enough to be one.
const SERVER_TOKEN: &str = "the server's token, long enough to keep";

fn server_with(content: PathBuf, dir: tempfile::TempDir) -> Server {
    server_with_token(content, dir, None)
}

fn server_with_token(content: PathBuf, dir: tempfile::TempDir, token: Option<&str>) -> Server {
    let worlds = Worlds::new(Config {
        content,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: token.map(String::from),
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    Server {
        router: router(Arc::new(worlds)),
        dir,
        server_token: token.map(String::from),
        tokens: Mutex::new(BTreeMap::new()),
    }
}

fn server() -> Server {
    server_with(content(), tempfile::tempdir().unwrap())
}

/// A content directory with "Uugh!" and a copy of Morning Bonk whose GM
/// answers requests for time by hand.
fn manual_server() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy(&content().join("systems/uugh"), &root.join("systems/uugh"));
    for (from, to) in [
        ("morning_bonk", "manual_bonk"),
        ("next_morning", "manual_morning"),
    ] {
        let scenario = root.join("scenarios").join(to);
        copy(&content().join("scenarios").join(from), &scenario);
        let file = scenario.join("scenario.charmrpg");
        let text = std::fs::read_to_string(&file).unwrap().replacen(
            "\n  player",
            "\n  gm = \"manual\"\n  player",
            1,
        );
        assert!(text.contains("gm = \"manual\""), "no player line to follow");
        std::fs::write(&file, text).unwrap();
    }
    server_with(root, dir)
}

/// Copies content, folders and all, as a game system's `text` is one.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap() {
        let f = f.unwrap();
        if f.path().is_dir() {
            copy(&f.path(), &to.join(f.file_name()));
        } else {
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }
}

/// A content directory with a copy of "Uugh!" whose `HIT_BONK` reads what
/// is in Uugh's hand, so a sheet fails to show it while the hand is empty.
fn failing_server() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy(&content().join("systems/uugh"), &root.join("systems/uugh"));
    copy(
        &content().join("scenarios/morning_bonk"),
        &root.join("scenarios/morning_bonk"),
    );
    let file = root.join("systems/uugh/types.charmrpg");
    let old = r#"value = self.STR + bonk_of(self.hand, "weapon")"#;
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(old), "no HIT_BONK to break");
    std::fs::write(
        &file,
        text.replacen(old, "value = self.STR + self.hand.BONK", 1),
    )
    .unwrap();
    server_with(root, dir)
}

/// The paths under a world which only the GM may use.
const GM_ONLY: [&str; 8] = [
    "dice",
    "chances",
    "time",
    "restart",
    "timeline",
    "entities",
    "chapters",
    "scenarios",
];

impl Server {
    /// Sends a request with the token it needs: the server's for paths not
    /// under a world, and otherwise the world's GM token for the GM's
    /// commands and its player token for the rest.
    async fn send(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let path: Vec<&str> = uri.split('?').next().unwrap().split('/').collect();
        let token = match path.get(4) {
            // Replacing a world's tokens is for the server's operator.
            Some(_) if path.get(5) == Some(&"tokens") => self.server_token.clone(),
            Some(world) => {
                let gm = path.get(5).is_some_and(|p| GM_ONLY.contains(p))
                    || (method == "DELETE" && path.get(5) == Some(&"prompt"));
                self.token(world, gm)
            }
            None => self.server_token.clone(),
        };
        self.send_with(token.as_deref(), method, uri, body).await
    }

    fn token(&self, world: &str, gm: bool) -> Option<String> {
        let tokens = self.tokens.lock().unwrap();
        tokens
            .get(world)
            .map(|(player, gm_token)| if gm { gm_token.clone() } else { player.clone() })
    }

    async fn send_with(
        &self,
        token: Option<&str>,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value: Value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(&bytes)));
        support::holds_the_rules(&value);
        (status, value)
    }

    /// What a request with no token comes to, for what is not JSON.
    async fn status_of(&self, uri: &str) -> StatusCode {
        let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        response.status()
    }

    async fn get(&self, uri: &str) -> Value {
        let (status, value) = self.send("GET", uri, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {value}");
        value
    }

    async fn post(&self, uri: &str, body: Value) -> Value {
        let (status, value) = self.send("POST", uri, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {value}");
        value
    }

    async fn create(&self, id: &str, scenario: &str, seed: u64) {
        let body =
            json!({ "id": id, "system": "uugh", "scenario": scenario, "seed": seed.to_string() });
        let (status, value) = self.send("POST", "/api/v1/worlds", Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{value}");
        self.remember(&value);
    }

    fn remember(&self, created: &Value) {
        let tokens = &created["tokens"];
        self.tokens.lock().unwrap().insert(
            created["id"].as_str().unwrap().to_string(),
            (
                tokens["player"].as_str().unwrap().to_string(),
                tokens["gm"].as_str().unwrap().to_string(),
            ),
        );
    }

    /// Takes the action with this label, or this label followed by a chance.
    async fn take(&self, world: &str, label: &str) -> Value {
        let uri = format!("/api/v1/worlds/{world}/actions");
        let actions = self.get(&uri).await;
        let option = actions["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| {
                let l = o["label"].as_str().unwrap();
                l == label || l.starts_with(&format!("{label} ("))
            })
            .unwrap_or_else(|| panic!("no action {label:?}: {actions}"))
            .clone();
        assert_eq!(option["unavailable"], Value::Null, "{label}");
        self.post(
            &uri,
            json!({ "action": option["action"], "inputs": option["inputs"] }),
        )
        .await
    }

    /// The whole Timeline, page by page.
    async fn timeline(&self, world: &str) -> Vec<Value> {
        let mut entries = Vec::new();
        let mut after = 0;
        loop {
            let page = self
                .get(&format!(
                    "/api/v1/worlds/{world}/timeline?after={after}&limit=7"
                ))
                .await;
            entries.extend(page["entries"].as_array().unwrap().iter().cloned());
            match page["next"].as_u64() {
                Some(next) => after = next,
                None => return entries,
            }
        }
    }
}

/// The Timeline of a game played directly through the engine, as the API
/// sends it.
fn timeline_json(game: &Game<MemoryStorage>) -> Vec<Value> {
    game.timeline()
        .unwrap()
        .iter()
        .map(|e| {
            let mut entry = entry_json(e).unwrap();
            entry["text"] = json!(game.entry_text(e, false));
            match game.entry_words(e) {
                Some(words) => entry["words"] = json!(words),
                None => entry["quiet"] = json!(true),
            }
            entry
        })
        .collect()
}

fn direct(scenario: &str, seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content().join("systems/uugh"),
        &content().join("scenarios").join(scenario),
    )
    .unwrap();
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

/// Takes the action with this label directly, answering every Prompt.
fn take_direct(game: &mut Game<MemoryStorage>, label: &str, yes: bool) {
    let option = game
        .actions()
        .into_iter()
        .find(|o| o.label == label || o.label.starts_with(&format!("{label} (")))
        .unwrap();
    let mut outcome = game.submit(&option.action, &option.inputs).unwrap();
    while let Outcome::Waiting { .. } = outcome {
        outcome = game.answer(yes, Answerer::Player).unwrap();
    }
}

/// A GET with the server's token, which the graph needs.
async fn ask(server: &Server, uri: &str) -> Value {
    let (status, value) = server.send_with(Some(SERVER_TOKEN), "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {value}");
    value
}

/// A game with secrets (see Visibility in docs/engine/visibility.md): only the GM can see the Vault, or
/// Hero's PIN.
const SECRETS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "PIN" {
    type    = number
    default = 1234
    visible = false
  }
  attribute "LUCK" {
    type    = number
    default = 7
  }
}
entity_type "vault" {
  visible = false
}
panel "sheet" {
  kind = "attributes"
}
panel "here" {
  kind = "entity_list"
  list "Here" {
    select {
      in = subject.location
    }
  }
}
panel "gm_notes" {
  kind    = "summary"
  title   = "GM notes"
  text    = "The PIN is ${subject.PIN}."
  visible = false
}
view "play" {
  subject = viewer
  panels  = [sheet, here, gm_notes]
}
view "plans" {
  label   = "GM's plans"
  subject = viewer
  panels  = [gm_notes]
  visible = false
}
view "vault" {
  subject_type = vault
  panels       = [sheet]
}
"#;

const SECRET_SCENARIO: &str = r#"
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "room" {
  type = place
}
entity "hero" {
  type     = being
  location = room
}
entity "safe" {
  type     = vault
  name     = "The Vault"
  location = room
}
"#;

const IN_TURNS: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  turns {
    mode    = "encounter"
    from    = being
    actions = 0
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {}
entity_type "being" {}
action "poke" {
  label = "Poke"
  actor = being
}
"#;

const IN_TURNS_SCENARIO: &str = r#"
scenario "sc" {
  name   = "Sc"
  system = s
  gm     = "manual"
  player = hero
}
entity "room" {
  type = place
}
entity "hero" {
  type     = being
  location = room
}
entity "rat" {
  type     = being
  location = room
}
"#;

/// A stream of Server Sent Events from the API.
struct Events {
    body: Body,
    buffer: String,
}

/// One event: its id, its name, and its data.
#[derive(Debug)]
struct Sent {
    id: u64,
    event: String,
    data: Value,
}

impl Events {
    /// The next event, or `None` if none comes within `wait`.
    async fn next_within(&mut self, wait: Duration) -> Option<Sent> {
        loop {
            if let Some(end) = self.buffer.find("\n\n") {
                let block: String = self.buffer.drain(..end + 2).collect();
                let (mut id, mut event, mut data) = (None, None, None);
                for line in block.lines() {
                    if let Some(v) = line.strip_prefix("id: ") {
                        id = Some(v.parse().unwrap());
                    } else if let Some(v) = line.strip_prefix("event: ") {
                        event = Some(v.to_string());
                    } else if let Some(v) = line.strip_prefix("data: ") {
                        data = Some(serde_json::from_str(v).unwrap());
                    }
                }
                // A block of comments only, e.g. to keep the connection open.
                let Some(data) = data else { continue };
                support::holds_the_rules(&data);
                return Some(Sent {
                    id: id.unwrap(),
                    event: event.unwrap(),
                    data,
                });
            }
            let frame = tokio::time::timeout(wait, self.body.frame())
                .await
                .ok()??
                .unwrap();
            if let Ok(bytes) = frame.into_data() {
                self.buffer.push_str(std::str::from_utf8(&bytes).unwrap());
            }
        }
    }

    async fn next(&mut self) -> Sent {
        self.next_within(Duration::from_secs(5))
            .await
            .expect("no event came")
    }

    /// Checks no event comes for a short while.
    async fn quiet(&mut self) {
        if let Some(sent) = self.next_within(Duration::from_millis(100)).await {
            panic!("an event came: {sent:?}");
        }
    }
}

impl Server {
    async fn subscribe(&self, world: &str, last_event_id: Option<u64>) -> Events {
        let mut request = Request::builder()
            .uri(format!("/api/v1/worlds/{world}/events"))
            .header(
                "authorization",
                format!("Bearer {}", self.token(world, false).unwrap()),
            );
        if let Some(id) = last_event_id {
            request = request.header("last-event-id", id.to_string());
        }
        let response = self
            .router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["content-type"].to_str().unwrap(),
            "text/event-stream"
        );
        Events {
            body: response.into_body(),
            buffer: String::new(),
        }
    }

    async fn last_entry(&self, world: &str) -> u64 {
        self.get(&format!("/api/v1/worlds/{world}")).await["last_entry"]
            .as_u64()
            .unwrap()
    }
}

/// A command the GM ran secretly is news to players only for what it
/// changed (see Secret rolls in docs/engine/visibility.md).
/// A world's storage which stops reading entries when told to.
struct Flaky(MemoryStorage, std::rc::Rc<std::cell::Cell<bool>>);

impl charming_rpg_engine::storage::Storage for Flaky {
    fn create(
        &mut self,
        game: &charming_rpg_dsl::model::GameDefinition,
        world: &charming_rpg_engine::world::World,
        entries: &[charming_rpg_engine::timeline::Entry],
    ) -> Result<(), charming_rpg_engine::storage::StorageError> {
        self.0.create(game, world, entries)
    }
    fn commit_tick(
        &mut self,
        world: &charming_rpg_engine::world::World,
        entries: &[charming_rpg_engine::timeline::Entry],
        undo: charming_rpg_engine::storage::Undo<'_>,
    ) -> Result<(), charming_rpg_engine::storage::StorageError> {
        self.0.commit_tick(world, entries, undo)
    }
    fn append(
        &mut self,
        entries: &[charming_rpg_engine::timeline::Entry],
    ) -> Result<(), charming_rpg_engine::storage::StorageError> {
        self.0.append(entries)
    }
    fn load_world(
        &mut self,
    ) -> Result<
        (
            charming_rpg_dsl::model::GameDefinition,
            charming_rpg_engine::world::World,
        ),
        charming_rpg_engine::storage::StorageError,
    > {
        self.0.load_world()
    }
    fn each_entry(
        &self,
        each: &mut dyn FnMut(charming_rpg_engine::timeline::Entry),
    ) -> Result<(), charming_rpg_engine::storage::StorageError> {
        self.0.each_entry(each)
    }
    fn entries(
        &self,
        from: u64,
        to: u64,
    ) -> Result<Vec<charming_rpg_engine::timeline::Entry>, charming_rpg_engine::storage::StorageError>
    {
        if self.1.get() {
            return Err(charming_rpg_engine::storage::StorageError(
                "unreadable".into(),
            ));
        }
        self.0.entries(from, to)
    }
    fn entries_of(
        &self,
        targets: Option<&[charming_rpg_engine::world::EntityId]>,
        kind: Option<&str>,
        before: u64,
        limit: usize,
    ) -> Result<Vec<charming_rpg_engine::timeline::Entry>, charming_rpg_engine::storage::StorageError>
    {
        self.0.entries_of(targets, kind, before, limit)
    }
    fn start_chapter(
        &mut self,
        game: &charming_rpg_dsl::model::GameDefinition,
        world: &charming_rpg_engine::world::World,
        entries: &[charming_rpg_engine::timeline::Entry],
    ) -> Result<(), charming_rpg_engine::storage::StorageError> {
        self.0.start_chapter(game, world, entries)
    }
    fn change_definitions(
        &mut self,
        game: &charming_rpg_dsl::model::GameDefinition,
        world: &charming_rpg_engine::world::World,
        start: Option<&charming_rpg_engine::world::World>,
        entries: &[charming_rpg_engine::timeline::Entry],
    ) -> Result<(), charming_rpg_engine::storage::StorageError> {
        self.0.change_definitions(game, world, start, entries)
    }
    fn chapter_start(
        &mut self,
    ) -> Result<Option<charming_rpg_engine::world::World>, charming_rpg_engine::storage::StorageError>
    {
        self.0.chapter_start()
    }
    fn chapter_definitions(
        &mut self,
        chapter: u64,
    ) -> Result<
        Option<charming_rpg_dsl::model::GameDefinition>,
        charming_rpg_engine::storage::StorageError,
    > {
        self.0.chapter_definitions(chapter)
    }
    fn kept_ticks(&mut self) -> Result<Vec<u64>, charming_rpg_engine::storage::StorageError> {
        self.0.kept_ticks()
    }
    fn kept_before(
        &mut self,
        tick: u64,
    ) -> Result<Option<charming_rpg_engine::world::World>, charming_rpg_engine::storage::StorageError>
    {
        self.0.kept_before(tick)
    }
}
