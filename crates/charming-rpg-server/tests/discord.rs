//! Posting to Discord (see Discord in docs/server/api-server.md), against a stand-in for
//! Discord on this computer. The players' channel is searched for every
//! secret, as a secret posted there cannot be taken back.

#![cfg(feature = "discord")]
#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::{Path as UrlPath, State};
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, DiscordPosting, Finished, Worlds, router};

mod support;

const SYSTEM: &str = r##"
system "chat" {
  name    = "Chat"
  version = "0.1.0"
}

entity_type "place" {
}

entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 5
    logged  = true
  }
}

entity_type "lurker" {
  visible = false
  attribute "LIF" {
    type    = number
    default = 5
    logged  = true
  }
}

action "shout" {
  label   = "Shout"
  actor   = being
  message = "${self.name} shouts."
}

command "poke" {
  label = "Poke"
  for   = being
  param "how" {
    type    = string
    label   = "How"
    default = "gently"
  }
  message = "${self.name} is poked ${param.how}."
  effect "set" {
    attribute = self.LIF
    value     = self.LIF - 1
  }
}

command "prod" {
  label   = "Prod"
  for     = lurker
  message = "${self.name} is prodded."
  effect "set" {
    attribute = self.LIF
    value     = self.LIF - 1
  }
}

ask "nerve" {
  label    = "Nerve"
  for      = being
  question = "Hold against ${param.what}?"
  param "what" {
    type    = string
    label   = "Against what"
    default = "the dark"
  }
  input "how" {
    label   = "How?"
    options = ["Grit", "Wits"]
  }
  message = "${self.name} holds with ${input.how}."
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
scenario "talk" {
  name               = "Talk"
  version            = "0.1.0"
  system             = chat
  min_system_version = "0.1.0"
  players            = [red, blue]
  gm                 = "manual"
}

entity "hall" {
  type = place
  name = "Hall"
}

entity "red" {
  type     = being
  name     = "Red"
  location = hall
}

entity "blue" {
  type     = being
  name     = "@everyone **Bob**"
  location = hall
}

entity "skulker" {
  type     = lurker
  name     = "Skulker"
  location = hall
}
"##;

/// The webhooks the stand-in knows, by id: the channel each posts to.
const PLAYERS_HOOK: u64 = 11;
const GMS_HOOK: u64 = 22;
/// Another webhook of the players' channel.
const PLAYERS_TOO: u64 = 33;
const CHANNEL_PLAYERS: u64 = 100;
const CHANNEL_GMS: u64 = 200;

fn address(hook: u64) -> String {
    format!("https://discord.com/api/webhooks/{hook}/{}", token(hook))
}

fn token(hook: u64) -> String {
    format!("Secret-token_{hook}")
}

/// What the stand-in for Discord was asked, and how it answers.
#[derive(Default)]
struct Discord {
    /// Every path asked for, in order.
    asked: Vec<String>,
    /// Each message posted: the webhook, and the body.
    posted: Vec<(u64, Value)>,
    /// How many posts to answer as Discord's limits do, 429.
    limit: u32,
    /// How many posts to fail, as a Discord which is down does.
    fail: u32,
    /// Whether to leave posts unanswered.
    hang: bool,
    /// Whether to hold each post until this is false again.
    held: bool,
    /// Webhooks deleted in Discord.
    deleted: BTreeSet<u64>,
}

type Shared = Arc<Mutex<Discord>>;

fn channel_of(hook: u64) -> Option<u64> {
    match hook {
        PLAYERS_HOOK | PLAYERS_TOO => Some(CHANNEL_PLAYERS),
        GMS_HOOK => Some(CHANNEL_GMS),
        _ => None,
    }
}

fn unknown() -> Response {
    let body = json!({"message": "Unknown Webhook", "code": 10015});
    (StatusCode::NOT_FOUND, axum::Json(body)).into_response()
}

async fn ask_hook(
    State(discord): State<Shared>,
    UrlPath((hook, given)): UrlPath<(u64, String)>,
) -> Response {
    let mut d = discord.lock().unwrap();
    d.asked.push(format!("GET {hook}"));
    match channel_of(hook) {
        Some(channel) if given == token(hook) && !d.deleted.contains(&hook) => axum::Json(json!({
            "id": hook.to_string(),
            "type": 1,
            "channel_id": channel.to_string(),
            "guild_id": "7",
            "name": format!("Hook {hook}"),
            "avatar": null,
            "application_id": null,
            "token": given,
        }))
        .into_response(),
        _ => unknown(),
    }
}

async fn post_hook(
    State(discord): State<Shared>,
    UrlPath((hook, given)): UrlPath<(u64, String)>,
    body: axum::Json<Value>,
) -> Response {
    let hang = {
        let mut d = discord.lock().unwrap();
        d.asked.push(format!("POST {hook}"));
        d.hang
    };
    if hang {
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
    while discord.lock().unwrap().held {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let mut d = discord.lock().unwrap();
    if channel_of(hook).is_none() || given != token(hook) || d.deleted.contains(&hook) {
        return unknown();
    }
    if d.limit > 0 {
        d.limit -= 1;
        let body =
            json!({"message": "You are being rate limited.", "retry_after": 0.05, "global": false});
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [
                ("retry-after", "0.05"),
                ("x-ratelimit-limit", "5"),
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset-after", "0.05"),
                ("x-ratelimit-bucket", "hook"),
            ],
            axum::Json(body),
        )
            .into_response();
    }
    if d.fail > 0 {
        d.fail -= 1;
        return StatusCode::BAD_GATEWAY.into_response();
    }
    d.posted.push((hook, body.0));
    StatusCode::NO_CONTENT.into_response()
}

/// Starts the stand-in, and gives where it listens.
async fn stand_in() -> (Shared, String) {
    let discord = Shared::default();
    let app = Router::new()
        .route(
            "/api/v10/webhooks/{hook}/{token}",
            get(ask_hook).post(post_hook),
        )
        .with_state(Arc::clone(&discord));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (discord, at)
}

struct Server {
    router: Router,
    discord: Shared,
    dir: PathBuf,
    player: String,
    gm: String,
    _temp: Option<tempfile::TempDir>,
}

fn write_content(dir: &Path) {
    let system = dir.join("content/systems/chat");
    let scenario = dir.join("content/scenarios/talk");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), SCENARIO).unwrap();
}

fn worlds_in(dir: &Path, posting: DiscordPosting) -> Worlds {
    Worlds::new(Config {
        content: dir.join("content"),
        worlds: dir.join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: posting,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap()
}

/// A server posting to a new stand-in, with world `w` made.
async fn server() -> Server {
    let (discord, at) = stand_in().await;
    server_posting(discord, DiscordPosting::StandIn(at)).await
}

async fn server_posting(discord: Shared, posting: DiscordPosting) -> Server {
    server_in(tempfile::tempdir().unwrap(), discord, posting).await
}

/// A folder kept in memory, where the computer has one, so a test which
/// times the server does not time the disk as well.
fn in_memory() -> tempfile::TempDir {
    tempfile::tempdir_in("/dev/shm").unwrap_or_else(|_| tempfile::tempdir().unwrap())
}

async fn server_in(temp: tempfile::TempDir, discord: Shared, posting: DiscordPosting) -> Server {
    let dir = temp.path().to_path_buf();
    write_content(&dir);
    let mut server = Server {
        router: router(Arc::new(worlds_in(&dir, posting))),
        discord,
        dir,
        player: String::new(),
        gm: String::new(),
        _temp: Some(temp),
    };
    let body = json!({ "id": "w", "system": "chat", "scenario": "talk", "seed": 1 });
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
        let (status, text) = self.send_text(token, method, path, body, seat).await;
        (status, support::answer(text.as_bytes()))
    }

    async fn send_text(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
        seat: Option<&str>,
    ) -> (StatusCode, String) {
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
        (status, String::from_utf8_lossy(&bytes).to_string())
    }

    /// Links `channel` to `hook`, as the GM, and gives the answer.
    async fn link(&self, channel: &str, hook: u64) -> (StatusCode, Value) {
        let path = format!("/worlds/w/discord/{channel}");
        let body = json!({ "webhook": address(hook) });
        self.send(&self.gm, "PUT", &path, Some(body), None).await
    }

    async fn linked(&self, channel: &str, hook: u64) {
        let (status, answer) = self.link(channel, hook).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }

    async fn discord_info(&self, token: &str) -> Value {
        let (status, info) = self
            .send(token, "GET", "/worlds/w/discord", None, Some("red"))
            .await;
        assert_eq!(status, StatusCode::OK, "{info}");
        info
    }

    async fn shout(&self, seat: &str) {
        let body = json!({ "action": "shout" });
        let (status, answer) = self
            .send(
                &self.player,
                "POST",
                "/worlds/w/actions",
                Some(body),
                Some(seat),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(answer["kind"], "accepted", "{answer}");
    }

    async fn command(&self, command: &str, on: &str, how: Option<&str>, secret: bool) {
        let values = how.map_or(
            json!({}),
            |h| json!({ "how": { "kind": "string", "value": h } }),
        );
        let body = json!({ "command": command, "on": [on], "values": values, "secret": secret });
        let (status, answer) = self
            .send(&self.gm, "POST", "/worlds/w/commands", Some(body), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(answer["kind"], "accepted", "{answer}");
    }

    async fn poke(&self, how: &str) {
        self.command("poke", "red", Some(how), false).await;
    }

    async fn tick(&self) -> u64 {
        let (_, summary) = self.send(&self.gm, "GET", "/worlds/w", None, None).await;
        summary["tick"].as_u64().unwrap()
    }

    /// The text posted by `hook`, message by message.
    fn posted(&self, hook: u64) -> Vec<String> {
        let d = self.discord.lock().unwrap();
        d.posted
            .iter()
            .filter(|(h, _)| *h == hook)
            .map(|(_, body)| body["content"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    /// Every line posted by `hook`, in order.
    fn lines(&self, hook: u64) -> Vec<String> {
        self.posted(hook)
            .iter()
            .flat_map(|m| m.lines().map(String::from).collect::<Vec<_>>())
            .collect()
    }

    /// Waits until `hook` has posted a line saying `said`.
    async fn until_posted(&self, hook: u64, said: &str) {
        let start = Instant::now();
        while !self.lines(hook).iter().any(|l| l.contains(said)) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{said} was not posted by {hook}: {:?}",
                self.lines(hook)
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The Event Log, as the GM reads it.
    async fn gm_log(&self) -> Vec<String> {
        let (_, log) = self
            .send(&self.gm, "GET", "/worlds/w/log", None, None)
            .await;
        log["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap().to_string())
            .collect()
    }
}

/// A line posted as the game said it: Discord's escapes taken out.
fn unescaped(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn the_players_channel_tells_no_secret_and_the_gms_channel_everything() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    server.linked("gms", GMS_HOOK).await;

    server.shout("red").await;
    server.poke("gently").await;
    // Secrets: a command run secretly, something no player can see, an ask
    // made secretly, and an undo of what was secret.
    server.command("poke", "red", Some("Hushword"), true).await;
    server.command("prod", "skulker", None, false).await;
    let body = json!({ "ask": "nerve", "on": ["red"], "values": { "what": { "kind": "string", "value": "Whisperquery" } }, "secret": true });
    let (status, asked) = server
        .send(&server.gm, "POST", "/worlds/w/asks", Some(body), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    server
        .command("poke", "red", Some("Undoneword"), true)
        .await;
    let tick = server.tick().await;
    let (status, undone) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/undo",
            Some(json!({ "to": tick })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{undone}");
    server.poke("finally").await;

    server.until_posted(PLAYERS_HOOK, "finally").await;
    server.until_posted(GMS_HOOK, "finally").await;
    let players: Vec<String> = server
        .lines(PLAYERS_HOOK)
        .iter()
        .map(|l| unescaped(l))
        .collect();
    let players = players.join("\n");
    for said in [
        "Red shouts.",
        "Red is poked gently.",
        "Red's LIF went from 5 to 4.",
    ] {
        assert!(players.contains(said), "{said} not in {players}");
    }
    for secret in [
        "Hushword",
        "Skulker",
        "Whisperquery",
        "Undoneword",
        "undid",
        "holds with",
    ] {
        assert!(!players.contains(secret), "{secret} in {players}");
    }

    // The GMs' channel is told all the GM's Event Log, in order, once.
    let gms: Vec<String> = server
        .lines(GMS_HOOK)
        .iter()
        .map(|l| unescaped(l))
        .collect();
    assert_eq!(gms, server.gm_log().await);
    let all = gms.join("\n");
    // A secret ask is not put to anyone, so its question is in no log.
    for secret in ["Hushword", "Skulker", "holds with", "undid"] {
        assert!(all.contains(secret), "{secret} not in {all}");
    }
}

/// A session starting or ending is a line of the Event Log, so the players'
/// channel is told as the table's page is (see Sessions in docs/API.md).
#[tokio::test(flavor = "multi_thread")]
async fn a_session_starting_and_ending_is_posted_to_the_players_channel() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    let uri = "/worlds/w/session";
    let (status, said) = server
        .send(
            &server.gm,
            "POST",
            uri,
            Some(json!({"kind": "start"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    server.until_posted(PLAYERS_HOOK, "has started").await;
    let (status, said) = server
        .send(
            &server.gm,
            "POST",
            uri,
            Some(json!({"kind": "end", "played": []})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    server.until_posted(PLAYERS_HOOK, "has ended").await;
    let lines: Vec<String> = server
        .lines(PLAYERS_HOOK)
        .iter()
        .map(|l| unescaped(l))
        .collect();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("(Session 1 of ") && l.ends_with(" has started.)")),
        "{lines:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn lines_come_in_order_once_through_limits_and_outages() {
    let server = server().await;
    server.linked("gms", GMS_HOOK).await;
    server.discord.lock().unwrap().limit = 2;
    server.poke("first").await;
    server.until_posted(GMS_HOOK, "first").await;

    // Discord is down for a while: lines wait, and the GM is told.
    server.discord.lock().unwrap().fail = 3;
    server.poke("second").await;
    server.poke("third").await;
    server.until_posted(GMS_HOOK, "third").await;
    server.poke("fourth").await;
    server.until_posted(GMS_HOOK, "fourth").await;

    {
        let d = server.discord.lock().unwrap();
        assert_eq!((d.limit, d.fail), (0, 0), "each was answered as asked");
    }
    let lines: Vec<String> = server
        .lines(GMS_HOOK)
        .iter()
        .map(|l| unescaped(l))
        .collect();
    assert_eq!(lines, server.gm_log().await);
    let info = server.discord_info(&server.gm).await;
    assert_eq!(info["gms"]["problem"], Value::Null, "{info}");
    assert_eq!(info["gms"]["waiting"], 0, "{info}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_world_never_waits_for_discord() {
    // In memory, as each shout is saved before it is answered, and a save
    // held up by the disk would look like a world waiting for Discord
    let (discord, at) = stand_in().await;
    let server = server_in(in_memory(), discord, DiscordPosting::StandIn(at)).await;
    server.linked("players", PLAYERS_HOOK).await;
    server.discord.lock().unwrap().hang = true;
    // Discord hangs for 30 seconds and the poster gives up on a post after
    // 2 (its stand-in timeout), so a world which waited for Discord would
    // take 2 seconds or more over a single shout. Each shout is held under
    // that, not the 20 together: a loaded machine (the commit hook runs
    // every test program at once) is slow at 20 shouts with no Discord at
    // all, but never 2 seconds over one.
    for n in 1..=20 {
        let start = Instant::now();
        server.shout("red").await;
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "shout {n} took {:?}, so the world waited for Discord",
            start.elapsed()
        );
    }

    // Discord does not answer, so the lines wait, and the GM is told.
    let start = Instant::now();
    loop {
        let info = server.discord_info(&server.gm).await;
        if info["players"]["problem"].is_string() {
            assert_eq!(info["players"]["waiting"], 20, "{info}");
            assert!(info["players"]["since"].is_u64(), "{info}");
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{info}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Lines recorded since the post failed are counted as the GM asks, not
    // only when the next one fails.
    for waiting in 21..=23 {
        server.shout("red").await;
        let info = server.discord_info(&server.gm).await;
        assert_eq!(info["players"]["waiting"], waiting, "{info}");
    }

    // It answers again, and they are posted.
    server.discord.lock().unwrap().hang = false;
    server.shout("blue").await;
    server.until_posted(PLAYERS_HOOK, "Bob").await;
    let lines = server.lines(PLAYERS_HOOK);
    assert_eq!(lines.iter().filter(|l| *l == "Red shouts.").count(), 23);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_discord_webhook_is_asked_about() {
    let server = server().await;
    for address in [
        "https://evil.example/api/webhooks/11/Secret-token_11",
        "http://discord.com/api/webhooks/11/Secret-token_11",
        "https://discord.com:8443/api/webhooks/11/Secret-token_11",
        "https://discord.com/api/users/11/Secret-token_11",
        "https://discord.com/api/webhooks/11/Secret-token_11?wait=true",
        "https://127.0.0.1/api/webhooks/11/Secret-token_11",
    ] {
        let (status, answer) = server
            .send(
                &server.gm,
                "PUT",
                "/worlds/w/discord/players",
                Some(json!({ "webhook": address })),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{address}: {answer}");
        assert!(!answer.to_string().contains("Secret-token"), "{answer}");
    }
    assert!(server.discord.lock().unwrap().asked.is_empty());

    // One Discord does not know is refused.
    let (status, answer) = server.link("players", 99).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .starts_with("Discord does not know that webhook"),
        "{answer}"
    );
    assert_eq!(
        server.discord_info(&server.gm).await["players"],
        Value::Null
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_gms_channel_cannot_be_the_players() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    let (status, answer) = server.link("gms", PLAYERS_TOO).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("posts to the players' channel"),
        "{answer}"
    );
    server
        .send(
            &server.gm,
            "DELETE",
            "/worlds/w/discord/players",
            None,
            None,
        )
        .await;
    server.linked("gms", PLAYERS_TOO).await;
    let (status, _) = server.link("players", PLAYERS_HOOK).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_gm_links_the_gms_channel_and_a_player_is_told_nothing_of_it() {
    let server = server().await;
    let path = "/worlds/w/discord/gms";
    let body = json!({ "webhook": address(GMS_HOOK) });
    let (status, _) = server
        .send(&server.player, "PUT", path, Some(body), Some("red"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    server.linked("players", PLAYERS_HOOK).await;
    server.linked("gms", GMS_HOOK).await;
    let voice = json!({ "link": "https://discordapp.com/channels/7/300" });
    let (status, answer) = server
        .send(
            &server.gm,
            "PUT",
            "/worlds/w/discord/voice",
            Some(voice),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        answer["voice"]["link"],
        "https://discord.com/channels/7/300"
    );

    let info = server.discord_info(&server.gm).await;
    assert_eq!(info["players"]["name"], "Hook 11", "{info}");
    assert_eq!(info["players"]["channel"], "100", "{info}");
    assert_eq!(
        info["gms"]["link"], "https://discord.com/channels/7/200",
        "{info}"
    );
    let told = server.discord_info(&server.player).await;
    assert_eq!(
        told,
        json!({
            "players": { "link": "https://discord.com/channels/7/100" },
            "voice": { "link": "https://discord.com/channels/7/300" },
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_is_never_given_away_nor_in_the_world_file() {
    let server = server().await;
    let (_, text) = server
        .send_text(
            &server.gm,
            "PUT",
            "/worlds/w/discord/players",
            Some(json!({ "webhook": address(PLAYERS_HOOK) })),
            None,
        )
        .await;
    server.linked("gms", GMS_HOOK).await;
    let (_, refused) = server
        .send_text(
            &server.gm,
            "PUT",
            "/worlds/w/discord/gms",
            Some(json!({ "webhook": address(PLAYERS_TOO) })),
            None,
        )
        .await;
    server.shout("red").await;
    server.until_posted(PLAYERS_HOOK, "Red shouts.").await;
    let mut answers = vec![text, refused];
    for path in ["/worlds/w/discord", "/worlds/w/timeline", "/worlds/w/log"] {
        answers.push(
            server
                .send_text(&server.gm, "GET", path, None, None)
                .await
                .1,
        );
        answers.push(
            server
                .send_text(&server.player, "GET", path, None, Some("red"))
                .await
                .1,
        );
    }
    for answer in &answers {
        assert!(!answer.contains("Secret-token"), "{answer}");
    }
    let file = std::fs::read(server.dir.join("worlds/w.db")).unwrap();
    let needle = b"Secret-token";
    assert!(!file.windows(needle.len()).any(|w| w == needle));
    // It is beside the world, and goes with it.
    assert!(server.dir.join("worlds/w.discord.json").exists());
    let (status, _) = server
        .send(&server.gm, "DELETE", "/worlds/w", None, None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!server.dir.join("worlds/w.discord.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_world_plays_the_same_linked_or_not() {
    let linked = server().await;
    linked.linked("players", PLAYERS_HOOK).await;
    let unlinked = server().await;
    for server in [&linked, &unlinked] {
        server.shout("red").await;
        server.poke("gently").await;
        server.shout("blue").await;
    }
    linked.until_posted(PLAYERS_HOOK, "Bob").await;
    let path = "/worlds/w/timeline";
    let (_, one) = linked.send_text(&linked.gm, "GET", path, None, None).await;
    let (_, other) = unlinked
        .send_text(&unlinked.gm, "GET", path, None, None)
        .await;
    assert_eq!(one, other);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_is_called_and_markdown_is_shown_as_written() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    server.shout("blue").await;
    server.until_posted(PLAYERS_HOOK, "Bob").await;
    let d = server.discord.lock().unwrap();
    let (_, body) = &d.posted[0];
    assert_eq!(
        body["content"], "@everyone \\*\\*Bob\\*\\* shouts.",
        "{body}"
    );
    assert_eq!(body["allowed_mentions"], json!({ "parse": [] }), "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_deleted_in_discord_stops_posting_and_one_made_again_carries_on() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    server.shout("red").await;
    server.until_posted(PLAYERS_HOOK, "Red shouts.").await;
    server.discord.lock().unwrap().deleted.insert(PLAYERS_HOOK);
    server.poke("meanwhile").await;
    let start = Instant::now();
    loop {
        let info = server.discord_info(&server.gm).await;
        if let Some(problem) = info["players"]["problem"].as_str() {
            assert_eq!(
                problem,
                "Discord no longer knows the players' webhook. Make another and paste it here."
            );
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{info}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let tries = server.discord.lock().unwrap().asked.len();
    server.shout("red").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        server.discord.lock().unwrap().asked.len(),
        tries,
        "not tried again"
    );

    // A new webhook for the same channel posts what waited.
    server.linked("players", PLAYERS_TOO).await;
    server.shout("blue").await;
    server.until_posted(PLAYERS_TOO, "Bob").await;
    let lines = server.lines(PLAYERS_TOO);
    assert!(lines.iter().any(|l| l.contains("meanwhile")), "{lines:?}");
    let info = server.discord_info(&server.gm).await;
    assert_eq!(info["players"]["problem"], Value::Null, "{info}");
}

/// A line too long for one message is posted as two. Unlinked as the first
/// is posted, the second is not: nothing more goes by a webhook taken away,
/// however far its poster had got. It went on posting what it had read, and
/// a line recorded just after the unlink, by the webhook it read before it
/// waited, which a busy machine made happen now and then.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_more_is_posted_by_a_webhook_unlinked_as_it_posts() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    server.discord.lock().unwrap().held = true;
    let long = "x".repeat(2500);
    server.poke(&long).await;
    let start = Instant::now();
    while !server
        .discord
        .lock()
        .unwrap()
        .asked
        .contains(&format!("POST {PLAYERS_HOOK}"))
    {
        assert!(start.elapsed() < Duration::from_secs(10), "never posted");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let (status, info) = server
        .send(
            &server.gm,
            "DELETE",
            "/worlds/w/discord/players",
            None,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{info}");
    server.discord.lock().unwrap().held = false;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let asked = server.discord.lock().unwrap().asked.clone();
    let posts = asked.iter().filter(|a| a.starts_with("POST")).count();
    assert_eq!(posts, 1, "{asked:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn posting_starts_from_when_it_is_linked_and_stops_when_unlinked() {
    let server = server().await;
    server.poke("before").await;
    server.linked("players", PLAYERS_HOOK).await;
    server.poke("after").await;
    server.until_posted(PLAYERS_HOOK, "after").await;
    assert!(
        !server
            .lines(PLAYERS_HOOK)
            .iter()
            .any(|l| l.contains("before"))
    );

    let (status, info) = server
        .send(
            &server.gm,
            "DELETE",
            "/worlds/w/discord/players",
            None,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{info}");
    assert_eq!(info["players"], Value::Null, "{info}");
    server.poke("unlinked").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        !server
            .lines(PLAYERS_HOOK)
            .iter()
            .any(|l| l.contains("unlinked"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_started_again_posts_from_where_it_was() {
    let (discord, at) = stand_in().await;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    write_content(&dir);
    let worlds = Arc::new(worlds_in(&dir, DiscordPosting::StandIn(at.clone())));
    let first = Server {
        router: router(Arc::clone(&worlds)),
        discord: Arc::clone(&discord),
        dir: dir.clone(),
        player: String::new(),
        gm: String::new(),
        _temp: None,
    };
    let body = json!({ "id": "w", "system": "chat", "scenario": "talk", "seed": 1 });
    let (_, made) = first.send("", "POST", "/worlds", Some(body), None).await;
    let gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    let first = Server { gm, ..first };
    first.linked("gms", GMS_HOOK).await;
    first.poke("one").await;
    first.until_posted(GMS_HOOK, "one").await;
    let gm = first.gm.clone();
    // Stopped as a server stops, closing its worlds.
    assert_ne!(worlds.finish_posting(STOPPING).await, Finished::CutOff);
    worlds.shut_down();
    drop(first);

    let again = Server {
        router: router(Arc::new(worlds_in(&dir, DiscordPosting::StandIn(at)))),
        discord,
        dir,
        player: String::new(),
        gm,
        _temp: Some(temp),
    };
    again.poke("two").await;
    again.until_posted(GMS_HOOK, "two").await;
    let lines = again.lines(GMS_HOOK);
    assert_eq!(
        lines.iter().filter(|l| l.contains("one")).count(),
        1,
        "{lines:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_with_discord_off_keeps_links_and_takes_no_new_webhook() {
    let server = server_posting(Shared::default(), DiscordPosting::Off).await;
    let (status, answer) = server.link("players", PLAYERS_HOOK).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("--discord off"),
        "{answer}"
    );
    let info = server.discord_info(&server.gm).await;
    assert!(info["unavailable"].is_string(), "{info}");
    let voice = json!({ "link": "https://discord.com/channels/7/300" });
    let (status, _) = server
        .send(
            &server.gm,
            "PUT",
            "/worlds/w/discord/voice",
            Some(voice),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "a voice link needs no Discord");
}

/// `charming-rpg serve` makes its worlds before its runtime starts, and Twilight's
/// client cannot be made outside one, so it is made once posting needs it.
#[test]
fn a_server_made_before_its_runtime_posts_within_it() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    write_content(&dir);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (discord, at) = runtime.block_on(stand_in());
    let worlds = Arc::new(worlds_in(&dir, DiscordPosting::StandIn(at)));
    runtime.block_on(async move {
        let server = Server {
            router: router(worlds),
            discord,
            dir,
            player: String::new(),
            gm: String::new(),
            _temp: Some(temp),
        };
        let body = json!({ "id": "w", "system": "chat", "scenario": "talk", "seed": 1 });
        let (_, made) = server.send("", "POST", "/worlds", Some(body), None).await;
        let gm = made["tokens"]["gm"].as_str().unwrap().to_string();
        let server = Server { gm, ..server };
        server.linked("gms", GMS_HOOK).await;
        server.poke("gently").await;
        server.until_posted(GMS_HOOK, "gently").await;
    });
}

/// The next notice on an event stream, as JSON.
async fn next_notice(body: &mut Body, text: &mut String) -> Value {
    loop {
        if let Some(end) = text.find("\n\n") {
            let block: String = text.drain(..end + 2).collect();
            if let Some(data) = block.lines().find_map(|l| l.strip_prefix("data: ")) {
                return serde_json::from_str(data).unwrap();
            }
            continue;
        }
        let frame = tokio::time::timeout(Duration::from_secs(5), body.frame())
            .await
            .expect("no notice came")
            .unwrap()
            .unwrap();
        if let Ok(bytes) = frame.into_data() {
            text.push_str(std::str::from_utf8(&bytes).unwrap());
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_hears_of_a_link_and_nothing_of_the_gms_channel() {
    let server = server().await;
    let request = Request::builder()
        .uri("/api/v1/worlds/w/events")
        .header("authorization", format!("Bearer {}", server.player))
        .header("charming-character", "red")
        .body(Body::empty())
        .unwrap();
    let response = server.router.clone().oneshot(request).await.unwrap();
    let mut body = response.into_body();
    let mut text = String::new();
    // The first notice says where the world is now.
    next_notice(&mut body, &mut text).await;

    server.linked("gms", GMS_HOOK).await;
    let voice = json!({ "link": "https://discord.com/channels/7/300" });
    let (status, _) = server
        .send(
            &server.gm,
            "PUT",
            "/worlds/w/discord/voice",
            Some(voice),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let told = next_notice(&mut body, &mut text).await;
    assert_eq!(
        told["changes"],
        json!(["discord"]),
        "the voice channel: {told}"
    );
    server.shout("red").await;
    let told = next_notice(&mut body, &mut text).await;
    assert_eq!(
        told["changes"],
        json!(["action"]),
        "nothing else came: {told}"
    );
}

/// How long a test gives the posting to end as its server stops: more than
/// it takes, so a busy machine is not a failure.
const STOPPING: Duration = Duration::from_secs(20);

/// A server with world `w`, its GMs' channel linked, which a test stops, and
/// where its stand-in for Discord listens.
async fn to_stop() -> (Server, Arc<Worlds>, String) {
    let (discord, at) = stand_in().await;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    write_content(&dir);
    let worlds = Arc::new(worlds_in(&dir, DiscordPosting::StandIn(at.clone())));
    let server = Server {
        router: router(Arc::clone(&worlds)),
        discord,
        dir,
        player: String::new(),
        gm: String::new(),
        _temp: Some(temp),
    };
    let body = json!({ "id": "w", "system": "chat", "scenario": "talk", "seed": 1 });
    let (_, made) = server.send("", "POST", "/worlds", Some(body), None).await;
    let server = Server {
        gm: made["tokens"]["gm"].as_str().unwrap().to_string(),
        player: made["tokens"]["player"].as_str().unwrap().to_string(),
        ..server
    };
    server.linked("gms", GMS_HOOK).await;
    (server, worlds, at)
}

/// The next server on the same worlds, once `was` has closed them.
fn started_again(was: Server, worlds: Arc<Worlds>, at: String) -> Server {
    worlds.shut_down();
    drop(worlds);
    let next = worlds_in(&was.dir, DiscordPosting::StandIn(at));
    Server {
        router: router(Arc::new(next)),
        ..was
    }
}

/// Waits until the stand-in has been sent a post, which it may be holding.
async fn until_sent(server: &Server) {
    let start = Instant::now();
    let sent = |s: &Server| {
        let d = s.discord.lock().unwrap();
        d.asked.iter().any(|a| a == &format!("POST {GMS_HOOK}"))
    };
    while !sent(server) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "nothing was sent"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn times(server: &Server, said: &str) -> usize {
    let lines = server.lines(GMS_HOOK);
    lines.iter().filter(|l| l.contains(said)).count()
}

/// Stopped with a post under way, the server waits for Discord's answer and
/// notes it, so the next server does not post the same line again.
#[tokio::test(flavor = "multi_thread")]
async fn a_post_under_way_as_the_server_stops_is_not_posted_again() {
    let (server, worlds, at) = to_stop().await;
    server.discord.lock().unwrap().held = true;
    server.poke("one").await;
    until_sent(&server).await;

    worlds.stop_serving();
    let finishing = {
        let worlds = Arc::clone(&worlds);
        tokio::spawn(async move { worlds.finish_posting(STOPPING).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!finishing.is_finished(), "it did not wait for Discord");
    server.discord.lock().unwrap().held = false;
    assert_eq!(finishing.await.unwrap(), Finished::All);

    let again = started_again(server, worlds, at);
    again.poke("two").await;
    again.until_posted(GMS_HOOK, "two").await;
    assert_eq!(times(&again, "one"), 1, "{:?}", again.lines(GMS_HOOK));
}

/// What a request still under way changes, as the server stops, is posted
/// before its worlds are closed, and no poster opens one after.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_server_posts_what_is_left() {
    let (server, worlds, _) = to_stop().await;
    server.poke("before").await;
    server.until_posted(GMS_HOOK, "before").await;

    worlds.stop_serving();
    let w = Arc::clone(&worlds);
    tokio::task::spawn_blocking(move || {
        w.call("w", |g| {
            let red = g.by_key("red").unwrap();
            let how = charming_rpg_engine::world::Value::String("during".into());
            g.run_command("poke", &[red], [("how".to_string(), how)].into())
                .unwrap();
        })
        .unwrap();
    })
    .await
    .unwrap();
    assert_eq!(worlds.finish_posting(STOPPING).await, Finished::All);
    assert_eq!(times(&server, "during"), 1, "{:?}", server.lines(GMS_HOOK));
    // Every poster has ended, so there is nothing more to wait for
    assert_eq!(worlds.finish_posting(STOPPING).await, Finished::Nothing);
    worlds.shut_down();
}

/// A safety signal on its way to the GMs is waited for: it is on no
/// Timeline, so nothing would post it again.
#[tokio::test(flavor = "multi_thread")]
async fn a_signal_on_its_way_as_the_server_stops_reaches_the_gms() {
    let (server, worlds, _) = to_stop().await;
    server.discord.lock().unwrap().held = true;
    assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    until_sent(&server).await;
    worlds.stop_serving();
    let finishing = {
        let worlds = Arc::clone(&worlds);
        tokio::spawn(async move { worlds.finish_posting(STOPPING).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!finishing.is_finished(), "it did not wait for the signal");
    server.discord.lock().unwrap().held = false;
    assert_eq!(finishing.await.unwrap(), Finished::All);
    assert_eq!(times(&server, "X-card"), 1, "{:?}", server.lines(GMS_HOOK));
}

/// Discord down does not hold up a server which stops, and its lines are
/// posted, once, when the server starts again.
#[tokio::test(flavor = "multi_thread")]
async fn lines_discord_does_not_take_as_the_server_stops_wait_for_the_next() {
    let (server, worlds, at) = to_stop().await;
    server.discord.lock().unwrap().fail = u32::MAX;
    server.poke("one").await;
    until_sent(&server).await;
    worlds.stop_serving();
    assert_eq!(worlds.finish_posting(STOPPING).await, Finished::Waiting);
    assert_eq!(times(&server, "one"), 0);

    server.discord.lock().unwrap().fail = 0;
    let again = started_again(server, worlds, at);
    again.poke("two").await;
    again.until_posted(GMS_HOOK, "two").await;
    assert_eq!(times(&again, "one"), 1, "{:?}", again.lines(GMS_HOOK));
}

/// A Discord which never answers is waited for no longer than it is given.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_discord_holds_a_stopping_server_only_so_long() {
    let (server, worlds, _) = to_stop().await;
    server.discord.lock().unwrap().held = true;
    server.poke("one").await;
    until_sent(&server).await;
    worlds.stop_serving();
    let given = Duration::from_millis(100);
    assert_eq!(worlds.finish_posting(given).await, Finished::CutOff);
    server.discord.lock().unwrap().held = false;
}

/// A tap of the X-card or Pause, as a player's token does it.
async fn tap(server: &Server, kind: &str) -> StatusCode {
    let body = json!({ "kind": kind });
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            "/worlds/w/safety/signals",
            Some(body),
            None,
        )
        .await;
    status
}

#[tokio::test(flavor = "multi_thread")]
async fn the_x_card_and_pause_reach_the_gms_channel_with_no_name_and_never_the_players() {
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    server.linked("gms", GMS_HOOK).await;
    // A line and a veil, which are never posted
    for (kind, text) in [("line", "Spiderword"), ("veil", "Veilword")] {
        let body = json!({ "kind": kind, "text": text });
        let (status, _) = server
            .send(
                &server.player,
                "POST",
                "/worlds/w/safety/items",
                Some(body),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK);
    }

    assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    server
        .until_posted(GMS_HOOK, "Someone at w tapped the X-card.")
        .await;
    assert_eq!(tap(&server, "pause").await, StatusCode::OK);
    server
        .until_posted(GMS_HOOK, "Someone at w asked to pause.")
        .await;

    // Then something else, so the players' channel has had time to be wrong
    server.shout("red").await;
    server.until_posted(PLAYERS_HOOK, "Red shouts.").await;
    for hook in [PLAYERS_HOOK, GMS_HOOK] {
        for line in server.lines(hook) {
            for secret in ["Spiderword", "Veilword", &server.player, &server.gm] {
                assert!(!line.contains(secret), "{hook}: {line}");
            }
        }
    }
    assert!(
        server
            .lines(PLAYERS_HOOK)
            .iter()
            .all(|l| !l.contains("Someone") && !l.contains("X-card")),
        "{:?}",
        server.lines(PLAYERS_HOOK)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signal_not_posted_is_lost_quietly_and_changes_nothing() {
    let server = server().await;
    // Nothing linked: nothing is posted, and the tap is heard all the same
    assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    seen(&server).await;
    server.linked("gms", GMS_HOOK).await;
    // Discord down for the post: logged without what was said, and the GM
    // still hears it on the page
    server.discord.lock().unwrap().fail = 1;
    assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    let start = Instant::now();
    while server.discord.lock().unwrap().fail > 0 {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let (status, told) = server
        .send(&server.gm, "GET", "/worlds/w/safety", None, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["signals"][0]["count"], 1);
    // It was not retried, and once the GM has seen it the next goes through
    assert!(server.lines(GMS_HOOK).iter().all(|l| !l.contains("tapped")));
    seen(&server).await;
    assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    server
        .until_posted(GMS_HOOK, "Someone at w tapped the X-card.")
        .await;
}

/// The GM has seen the world's signals.
async fn seen(server: &Server) {
    let (status, told) = server
        .send(&server.gm, "DELETE", "/worlds/w/safety/signals", None, None)
        .await;
    assert!(status.is_success(), "{status}: {told}");
}

#[tokio::test(flavor = "multi_thread")]
async fn tapping_again_and_again_posts_once_until_the_gm_has_seen_it() {
    let server = server().await;
    server.linked("gms", GMS_HOOK).await;
    for _ in 0..5 {
        assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    }
    // Pause, posted after the taps, so the X-card's posts have all been made
    assert_eq!(tap(&server, "pause").await, StatusCode::OK);
    server
        .until_posted(GMS_HOOK, "Someone at w asked to pause.")
        .await;
    server
        .until_posted(GMS_HOOK, "Someone at w tapped the X-card.")
        .await;
    let posted = |server: &Server| {
        server
            .lines(GMS_HOOK)
            .iter()
            .filter(|l| l.contains("tapped the X-card"))
            .count()
    };
    assert_eq!(posted(&server), 1, "{:?}", server.lines(GMS_HOOK));
    // The page counts every tap
    let (_, told) = server
        .send(&server.gm, "GET", "/worlds/w/safety", None, None)
        .await;
    assert_eq!(told["signals"][0]["count"], 5);
    // Once seen, a tap is news again
    seen(&server).await;
    assert_eq!(tap(&server, "x-card").await, StatusCode::OK);
    let start = Instant::now();
    while posted(&server) < 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// What is kept secret (see Discord in docs/server/api-server.md): a webhook's token is in no
// span or log the server sends, and is sealed in the links' file by a key
// which a backup never holds.

/// Every span and event, by name, target and fields, as text.
#[derive(Clone, Default)]
struct Collected(Arc<Mutex<String>>);

impl Collected {
    fn all(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}

struct Fields<'a>(&'a mut String);

impl tracing::field::Visit for Fields<'_> {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Collected {
    fn on_new_span(
        &self,
        attrs: &tracing::span::Attributes<'_>,
        _: &tracing::span::Id,
        _: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let mut text = format!(
            "span {} {}",
            attrs.metadata().target(),
            attrs.metadata().name()
        );
        attrs.record(&mut Fields(&mut text));
        self.0.lock().unwrap().push_str(&format!("{text}\n"));
    }

    fn on_record(
        &self,
        _: &tracing::span::Id,
        values: &tracing::span::Record<'_>,
        _: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let mut text = String::from("record");
        values.record(&mut Fields(&mut text));
        self.0.lock().unwrap().push_str(&format!("{text}\n"));
    }

    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        let mut text = format!("event {}", event.metadata().target());
        event.record(&mut Fields(&mut text));
        self.0.lock().unwrap().push_str(&format!("{text}\n"));
    }
}

/// What every layer of the process sees (the first call sets it), and what
/// the server's own filter sends on to a collector.
fn collecting() -> &'static (Collected, Collected) {
    use tracing_subscriber::Layer;
    use tracing_subscriber::layer::SubscriberExt;
    static BOTH: std::sync::OnceLock<(Collected, Collected)> = std::sync::OnceLock::new();
    BOTH.get_or_init(|| {
        let (seen, sent) = (Collected::default(), Collected::default());
        let subscriber = tracing_subscriber::registry()
            .with(seen.clone())
            .with(sent.clone().with_filter(charming_rpg_server::exported()));
        let _ = tracing::subscriber::set_global_default(subscriber);
        (seen, sent)
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhooks_token_is_in_no_span_or_event_the_server_sends() {
    let (seen, sent) = collecting();
    let server = server().await;
    server.linked("players", PLAYERS_HOOK).await;
    server.linked("gms", GMS_HOOK).await;
    server.shout("red").await;
    server.until_posted(PLAYERS_HOOK, "Red shouts.").await;
    server.until_posted(GMS_HOOK, "Red shouts.").await;
    let token = token(PLAYERS_HOOK);
    // The library's own spans do hold it, so this tests something
    assert!(
        seen.all().contains(&token),
        "no span of the library held the token, so nothing here is tested:\n{}",
        seen.all()
    );
    let sent = sent.all();
    assert!(!sent.contains("Secret-token"), "{sent}");
    assert!(!sent.contains("twilight"), "{sent}");
    // A post is still traced, by Charming's own span: the world, the kind of
    // channel and the webhook's id
    let post = sent
        .lines()
        .find(|l| l.contains("discord post") && l.contains(&PLAYERS_HOOK.to_string()))
        .unwrap_or_else(|| panic!("no span for the post:\n{sent}"));
    assert!(
        post.contains("charming.world=\"w\"")
            && post.contains("charming.discord.channel=\"players\""),
        "{post}"
    );
    assert!(sent.contains("discord ask"), "{sent}");
}

/// A server which linked world `w` and was stopped, to be started again
/// over what it left.
struct Stopped {
    discord: Shared,
    at: String,
    temp: tempfile::TempDir,
    gm: String,
    player: String,
    other_gm: String,
}

impl Stopped {
    fn dir(&self) -> PathBuf {
        self.temp.path().to_path_buf()
    }

    fn worlds(&self, file: &str) -> PathBuf {
        self.dir().join("worlds").join(file)
    }

    fn again(&self) -> Server {
        Server {
            router: router(Arc::new(worlds_in(
                &self.dir(),
                DiscordPosting::StandIn(self.at.clone()),
            ))),
            discord: Arc::clone(&self.discord),
            dir: self.dir(),
            player: self.player.clone(),
            gm: self.gm.clone(),
            _temp: None,
        }
    }
}

/// Worlds `w` and `v`, `w` with both text channels linked, then stopped.
async fn linked_then_stopped() -> Stopped {
    let (discord, at) = stand_in().await;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    write_content(&dir);
    let worlds = Arc::new(worlds_in(&dir, DiscordPosting::StandIn(at.clone())));
    let first = Server {
        router: router(Arc::clone(&worlds)),
        discord: Arc::clone(&discord),
        dir,
        player: String::new(),
        gm: String::new(),
        _temp: None,
    };
    let mut tokens = Vec::new();
    for id in ["w", "v"] {
        let body = json!({ "id": id, "system": "chat", "scenario": "talk", "seed": 1 });
        let (_, made) = first.send("", "POST", "/worlds", Some(body), None).await;
        tokens.push((
            made["tokens"]["gm"].as_str().unwrap().to_string(),
            made["tokens"]["player"].as_str().unwrap().to_string(),
        ));
    }
    let first = Server {
        gm: tokens[0].0.clone(),
        player: tokens[0].1.clone(),
        ..first
    };
    first.linked("players", PLAYERS_HOOK).await;
    first.linked("gms", GMS_HOOK).await;
    worlds.shut_down();
    drop(first);
    Stopped {
        discord,
        at,
        temp,
        gm: tokens[0].0.clone(),
        player: tokens[0].1.clone(),
        other_gm: tokens[1].0.clone(),
    }
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhooks_token_is_sealed_on_disk_for_its_owner_alone() {
    let stopped = linked_then_stopped().await;
    let file = std::fs::read_to_string(stopped.worlds("w.discord.json")).unwrap();
    for hook in [PLAYERS_HOOK, GMS_HOOK] {
        assert!(!file.contains(&token(hook)), "{file}");
        // What was linked is still told, in clear
        assert!(file.contains(&hook.to_string()), "{file}");
    }
    assert!(!file.contains("Secret"), "{file}");
    assert!(file.contains("\"sealed\""), "{file}");
    assert!(
        file.contains("Hook 100") || file.contains("\"name\""),
        "{file}"
    );
    // The bytes of a token are nowhere in the folder, but the Discord's own
    for entry in std::fs::read_dir(stopped.dir().join("worlds"))
        .unwrap()
        .flatten()
    {
        if entry.path().is_file() {
            let bytes = std::fs::read(entry.path()).unwrap();
            let needle = b"Secret-token";
            assert!(
                !bytes.windows(needle.len()).any(|w| w == needle),
                "{}",
                entry.path().display()
            );
        }
    }
    let key = std::fs::read_to_string(stopped.worlds("secrets.key")).unwrap();
    assert_eq!(key.trim().len(), 64, "32 bytes as hexadecimal");
    #[cfg(unix)]
    {
        assert_eq!(mode(&stopped.worlds("w.discord.json")), 0o600);
        assert_eq!(mode(&stopped.worlds("secrets.key")), 0o600);
        assert_eq!(mode(&stopped.worlds("w.tokens.json")), 0o600);
    }
    // And it posts, opened by the key, after a server starts again
    let again = stopped.again();
    let info = again.discord_info(&again.gm).await;
    assert_eq!(info["players"]["lost"], json!(null), "{info}");
    again.shout("red").await;
    again.until_posted(PLAYERS_HOOK, "Red shouts.").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_moved_to_another_world_is_lost_there() {
    let stopped = linked_then_stopped().await;
    std::fs::copy(
        stopped.worlds("w.discord.json"),
        stopped.worlds("v.discord.json"),
    )
    .unwrap();
    let again = stopped.again();
    let (status, info) = again
        .send(&stopped.other_gm, "GET", "/worlds/v/discord", None, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{info}");
    assert_eq!(info["players"]["lost"], json!(true), "{info}");
    assert_eq!(info["gms"]["lost"], json!(true), "{info}");
    // The world it was sealed for is as it was
    let info = again.discord_info(&again.gm).await;
    assert_eq!(info["players"]["lost"], json!(null), "{info}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_replaced_or_lost_costs_only_linking_again() {
    for replace in [true, false] {
        let stopped = linked_then_stopped().await;
        let key = stopped.worlds("secrets.key");
        if replace {
            std::fs::write(&key, "ab".repeat(32)).unwrap();
        } else {
            std::fs::remove_file(&key).unwrap();
        }
        let before = std::fs::read_to_string(stopped.worlds("w.discord.json")).unwrap();
        let asked = stopped.discord.lock().unwrap().asked.len();
        let again = stopped.again();
        // A key which was missing is made
        assert_eq!(std::fs::read_to_string(&key).unwrap().trim().len(), 64);

        // The world opens and plays as ever
        again.shout("red").await;
        again.shout("blue").await;
        assert_eq!(again.gm_log().await.len(), 2);

        // Each channel is read as linked but lost, and says so
        let info = again.discord_info(&again.gm).await;
        for channel in ["players", "gms"] {
            assert_eq!(info[channel]["lost"], json!(true), "{info}");
            let problem = info[channel]["problem"].as_str().unwrap();
            assert!(
                problem.contains("could not be read") && problem.contains("Link it again"),
                "{problem}"
            );
            assert!(info[channel]["name"].is_string(), "{info}");
        }
        // The page's other readers are told nothing of it
        let (_, told) = again
            .send_text(&again.player, "GET", "/worlds/w/discord", None, Some("red"))
            .await;
        assert!(
            !told.contains("lost") && !told.contains("could not be read"),
            "{told}"
        );

        // Nothing is posted, there or anywhere
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(again.discord.lock().unwrap().posted.is_empty());
        assert_eq!(again.discord.lock().unwrap().asked.len(), asked);

        // The file is not made worse by being read, nor by saving another
        // channel's change
        again
            .send(&again.gm, "DELETE", "/worlds/w/discord/gms", None, None)
            .await;
        let after: Value = serde_json::from_str(
            &std::fs::read_to_string(stopped.worlds("w.discord.json")).unwrap(),
        )
        .unwrap();
        let was: Value = serde_json::from_str(&before).unwrap();
        assert_eq!(after["players"], was["players"]);
        assert!(after["gms"].is_null());

        // Linked again, it carries on, with the lines it missed
        again.linked("players", PLAYERS_HOOK).await;
        let info = again.discord_info(&again.gm).await;
        assert_eq!(info["players"]["lost"], json!(null), "{info}");
        assert_eq!(info["players"]["problem"], json!(null), "{info}");
        again.until_posted(PLAYERS_HOOK, "Red shouts.").await;
        again.until_posted(PLAYERS_HOOK, "Bob").await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_from_before_tokens_were_sealed_is_read_and_sealed_at_once() {
    let stopped = linked_then_stopped().await;
    let plain = json!({
        "players": {
            "webhook": { "id": PLAYERS_HOOK.to_string(), "token": token(PLAYERS_HOOK) },
            "server": "7",
            "channel": CHANNEL_PLAYERS.to_string(),
            "name": "Hook 100",
            "posted_to": 0,
        },
    });
    let path = stopped.worlds("w.discord.json");
    std::fs::write(&path, plain.to_string()).unwrap();
    let again = stopped.again();
    let info = again.discord_info(&again.gm).await;
    assert_eq!(info["players"]["lost"], json!(null), "{info}");
    let now = std::fs::read_to_string(&path).unwrap();
    assert!(!now.contains("Secret"), "{now}");
    assert!(now.contains("\"sealed\""), "{now}");
    #[cfg(unix)]
    assert_eq!(mode(&path), 0o600);
    again.shout("red").await;
    again.until_posted(PLAYERS_HOOK, "Red shouts.").await;
}
