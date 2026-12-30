//! Signing in (see Signing in in docs/server/signing-in.md), through the router, against a stand-in for
//! the identity provider which signs real ID tokens on a local port.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Form, State};
use axum::http::{Request, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use http_body_util::BodyExt;
use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::draft::Draft;
use charming_rpg_engine::storage::Clock;
use charming_rpg_engine::world::Value as GameValue;
use charming_rpg_server::{
    Config, OidcConfig, REFRESH_SECONDS, SESSION_SECONDS, Tls, Worlds, router,
};
use charming_rpg_storage::{
    Agreement, AgreementSignature, Character, Invite, LibraryAsset, Member, MemoryUsers,
    OperatorAct, Placement, RemovalAsk, RenewalTurn, Role, SignatureKept, Standing, StoredDraft,
    TakenBack, UserKey, UserRecord, UserStore, UserSummary, UsersError, WelcomeRead, WelcomeWords,
    WorldRole,
};

mod support;
use support::content;

// Its tests, by what they are of; what several use is below
#[path = "signin/agreements.rs"]
mod agreements;
#[path = "signin/archives.rs"]
mod archives;
#[path = "signin/cookies.rs"]
mod cookies;
#[path = "signin/designs.rs"]
mod designs;
#[path = "signin/devices.rs"]
mod devices;
#[path = "signin/editing.rs"]
mod editing;
#[path = "signin/fitting.rs"]
mod fitting;
#[path = "signin/library.rs"]
mod library;
#[path = "signin/limits.rs"]
mod limits;
#[path = "signin/making.rs"]
mod making;
#[path = "signin/members.rs"]
mod members;
#[path = "signin/party.rs"]
mod party;
#[path = "signin/pictures.rs"]
mod pictures;
#[path = "signin/playtests.rs"]
mod playtests;
#[path = "signin/portraits.rs"]
mod portraits;
#[path = "signin/seats.rs"]
mod seats;
#[path = "signin/showing.rs"]
mod showing;
#[path = "signin/signing_in.rs"]
mod signing_in;
#[path = "signin/world_lists.rs"]
mod world_lists;

const CLIENT_ID: &str = "charming";
const CLIENT_SECRET: &str = "the client secret";
const SESSION_SECRET: &str = "a session secret of 32 characters or more";
const KEY_ID: &str = "key-1";
const NOW_SECONDS: u64 = 1_000_000;
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CALLBACK: &str = "https://charming.test/auth/callback";
/// Where the page was opened, which its callback must be at.
const HOST: &str = "charming.test";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn key(name: &str) -> EncodingKey {
    EncodingKey::from_rsa_pem(&std::fs::read(fixture(name)).unwrap()).unwrap()
}

/// What the stand-in provider does.
struct Script {
    /// The ID token it gives, or the error it refuses with.
    answer: Result<String, &'static str>,
    /// The status it refuses with.
    refuses_with: StatusCode,
    /// The form of each request to its token endpoint.
    forms: Vec<BTreeMap<String, String>>,
    /// The issuer it says it is, if not its own.
    says_issuer: Option<String>,
    /// How often its configuration and its keys were read.
    discovered: usize,
    keys_read: usize,
    /// The one refresh token it keeps for its user, as Dex does: signing in
    /// gives another in its place, and so does each refresh, and any other
    /// token is refused. None gives every answer the same one, and takes any.
    one_token: Option<u64>,
    /// How long it takes over a refresh.
    takes: Duration,
}

#[derive(Clone)]
struct Provider {
    issuer: String,
    script: Arc<Mutex<Script>>,
}

async fn discovery(State(p): State<Provider>) -> Json<Value> {
    let issuer = &p.issuer;
    let said = {
        let mut script = p.script.lock().unwrap();
        script.discovered += 1;
        script.says_issuer.clone()
    };
    Json(json!({
        "issuer": said.as_ref().unwrap_or(issuer),
        "authorization_endpoint": format!("{issuer}/auth"),
        "token_endpoint": format!("{issuer}/token"),
        "jwks_uri": format!("{issuer}/keys"),
    }))
}

async fn keys(State(p): State<Provider>) -> Json<JwkSet> {
    p.script.lock().unwrap().keys_read += 1;
    let mut jwk = Jwk::from_encoding_key(&key("tls.key"), Algorithm::RS256).unwrap();
    jwk.common.key_id = Some(KEY_ID.into());
    Json(JwkSet { keys: vec![jwk] })
}

async fn token(
    State(p): State<Provider>,
    Form(form): Form<BTreeMap<String, String>>,
) -> impl IntoResponse {
    let sent = form.get("refresh_token").cloned();
    let takes = {
        let mut script = p.script.lock().unwrap();
        script.forms.push(form);
        script.takes
    };
    if sent.is_some() {
        tokio::time::sleep(takes).await;
    }
    let mut script = p.script.lock().unwrap();
    let mut next = "next refresh".to_string();
    if let Some(n) = script.one_token
        && script.answer.is_ok()
    {
        if sent.is_some_and(|sent| sent != format!("refresh {n}")) {
            let claimed = Json(json!({ "error": "invalid_request" }));
            return (StatusCode::BAD_REQUEST, claimed);
        }
        script.one_token = Some(n + 1);
        next = format!("refresh {}", n + 1);
    }
    match &script.answer {
        Ok(id_token) => (
            StatusCode::OK,
            Json(json!({ "id_token": id_token, "refresh_token": next })),
        ),
        Err("") => (script.refuses_with, Json(Value::Null)),
        Err(e) => (script.refuses_with, Json(json!({ "error": e }))),
    }
}

struct AtClock(Arc<AtomicU64>);

impl Clock for AtClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Stack {
    router: Router,
    worlds: Arc<Worlds>,
    issuer: String,
    script: Arc<Mutex<Script>>,
    now_ms: Arc<AtomicU64>,
    dir: tempfile::TempDir,
    users: Arc<dyn UserStore>,
}

async fn start_provider() -> (String, Arc<Mutex<Script>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", listener.local_addr().unwrap());
    let script = Arc::new(Mutex::new(Script {
        answer: Err("nothing was scripted"),
        refuses_with: StatusCode::BAD_REQUEST,
        forms: Vec::new(),
        says_issuer: None,
        discovered: 0,
        keys_read: 0,
        one_token: None,
        takes: Duration::ZERO,
    }));
    let app = Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        .route("/keys", get(keys))
        .route("/token", post(token))
        .with_state(Provider {
            issuer: issuer.clone(),
            script: Arc::clone(&script),
        });
    tokio::spawn(async move { axum::serve(listener, app).await });
    (issuer, script)
}

fn config(issuer: &str, dir: &tempfile::TempDir, now_ms: &Arc<AtomicU64>) -> Config {
    let clock = Arc::clone(now_ms);
    Config {
        content: content(),
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(move || Box::new(AtClock(Arc::clone(&clock)))),
        server_token: Some("the server token, long enough to keep".into()),
        oidc: Some(OidcConfig {
            issuer: issuer.into(),
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            ca: None,
            session_secret: SESSION_SECRET.into(),
            admins: ["Admin@Example.org".to_string()].into(),
            gms: Default::default(),
            allowed: Default::default(),
            ways: Default::default(),
            world_tokens: true,
            users: Arc::new(MemoryUsers::new()),
        }),
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        // The lock before a first world is tested on its own
        limits: charming_rpg_server::Limits {
            characters_before_a_world: 0,
            ..Default::default()
        },
    }
}

async fn stack() -> Stack {
    stack_with(Arc::new(MemoryUsers::new())).await
}

async fn stack_with(users: Arc<dyn UserStore>) -> Stack {
    stack_allowing(users, &[]).await
}

async fn stack_allowing(users: Arc<dyn UserStore>, allowed: &[&str]) -> Stack {
    stack_offering(users, allowed, &[]).await
}

async fn stack_offering(users: Arc<dyn UserStore>, allowed: &[&str], ways: &[&str]) -> Stack {
    stack_of(users, allowed, ways, content()).await
}

async fn stack_of(
    users: Arc<dyn UserStore>,
    allowed: &[&str],
    ways: &[&str],
    content: std::path::PathBuf,
) -> Stack {
    stack_naming(users, allowed, ways, content, &[]).await
}

/// A stack whose GMs, who may make worlds, are named.
async fn stack_naming(
    users: Arc<dyn UserStore>,
    allowed: &[&str],
    ways: &[&str],
    content: std::path::PathBuf,
    gms: &[&str],
) -> Stack {
    let (issuer, script) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(NOW_SECONDS * 1000));
    let mut config = config(&issuer, &dir, &now_ms);
    config.content = content;
    if let Some(oidc) = &mut config.oidc {
        oidc.users = Arc::clone(&users);
        oidc.allowed = allowed.iter().map(|entry| entry.to_string()).collect();
        oidc.ways = ways.iter().map(|entry| entry.to_string()).collect();
        oidc.gms = gms.iter().map(|entry| entry.to_string()).collect();
    }
    // Made in a blocking thread, as the server makes it before it serves:
    // it reads the users' store, whose PostgreSQL client blocks
    let worlds = Arc::new(
        tokio::task::spawn_blocking(move || Worlds::new(config))
            .await
            .unwrap()
            .unwrap(),
    );
    Stack {
        router: router(Arc::clone(&worlds)),
        worlds,
        issuer,
        script,
        now_ms,
        dir,
        users,
    }
}

impl Stack {
    /// The server started again, with its settings changed by `change`, on
    /// the same provider, clock, session secret and users' store.
    fn restarted(&self, change: impl FnOnce(&mut OidcConfig)) -> Stack {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config(&self.issuer, &dir, &self.now_ms);
        if let Some(oidc) = &mut config.oidc {
            oidc.users = Arc::clone(&self.users);
            change(oidc);
        }
        let worlds = Arc::new(Worlds::new(config).unwrap());
        Stack {
            router: router(Arc::clone(&worlds)),
            worlds,
            issuer: self.issuer.clone(),
            script: Arc::clone(&self.script),
            now_ms: Arc::clone(&self.now_ms),
            dir,
            users: Arc::clone(&self.users),
        }
    }

    /// Signs in as `sub`, and gives their session and refresh token.
    async fn signed_in(&self, sub: &str, email: &str) -> (String, String) {
        self.will_answer(Ok(self.sign(&self.claims(sub, email))));
        let (status, signed) = self.exchange().await;
        assert_eq!(status, StatusCode::OK, "{signed}");
        (
            text(&signed, "access_token"),
            text(&signed, "refresh_token"),
        )
    }

    /// Refreshes with `refresh_token`, the provider saying it is `sub`, in
    /// an ID token good for ten minutes from now.
    async fn refreshed(&self, refresh_token: &str, sub: &str, email: &str) -> (StatusCode, Value) {
        let mut claims = self.claims(sub, email);
        claims["exp"] = json!(self.now_ms.load(Ordering::SeqCst) / 1000 + 600);
        self.will_answer(Ok(self.sign(&claims)));
        self.send(
            "POST",
            "/api/v1/auth/refresh",
            None,
            Some(json!({ "refresh_token": refresh_token })),
        )
        .await
    }

    /// The provider keeps one refresh token for its user from now on, each
    /// used once, as Dex does.
    fn keeps_one_token(&self) {
        self.script.lock().unwrap().one_token = Some(0);
    }

    /// The provider's refresh tokens it has been sent, in order.
    fn tokens_sent(&self) -> Vec<String> {
        let script = self.script.lock().unwrap();
        let sent = script.forms.iter().filter_map(|f| f.get("refresh_token"));
        sent.cloned().collect()
    }

    async fn status_of_me(&self, session: &str) -> StatusCode {
        self.send("GET", "/api/v1/me", Some(session), None).await.0
    }

    fn claims(&self, sub: &str, email: &str) -> Value {
        json!({
            "iss": self.issuer,
            "aud": CLIENT_ID,
            "sub": sub,
            "exp": NOW_SECONDS + 600,
            "email": email,
            "email_verified": true,
            "name": sub,
        })
    }

    fn sign(&self, claims: &Value) -> String {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(KEY_ID.into());
        jsonwebtoken::encode(&header, claims, &key("tls.key")).unwrap()
    }

    fn will_answer(&self, answer: Result<String, &'static str>) {
        self.script.lock().unwrap().answer = answer;
    }

    async fn send(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST);
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match body {
            Some(body) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(body.to_string())
            }
            None => Body::empty(),
        };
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

    /// Sends `body` as it is, and gives the answer's status, its type, and
    /// its bytes.
    async fn send_bytes(
        &self,
        method: &str,
        path: &str,
        token: &str,
        body: Vec<u8>,
    ) -> (StatusCode, String, Vec<u8>) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/zip")
            .body(Body::from(body))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let kind = response
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, kind, bytes.to_vec())
    }

    async fn exchange(&self) -> (StatusCode, Value) {
        self.send(
            "POST",
            "/api/v1/auth/exchange",
            None,
            Some(json!({
                "code": "the code",
                "code_verifier": VERIFIER,
                "redirect_uri": CALLBACK,
            })),
        )
        .await
    }

    /// Signs in as `sub`, and gives their session.
    async fn sign_in(&self, sub: &str, email: &str) -> String {
        self.will_answer(Ok(self.sign(&self.claims(sub, email))));
        let (status, signed) = self.exchange().await;
        assert_eq!(status, StatusCode::OK, "{signed}");
        signed["access_token"].as_str().unwrap().to_string()
    }

    /// Creates a world as `session`, and gives its tokens. Its creator is a
    /// player, who is not given the GM's, so the server's operator replaces
    /// them, keeping the members, and the tests play the GM with those.
    async fn create(&self, session: &str, id: &str) -> Value {
        let (status, made) = self
            .send(
                "POST",
                "/api/v1/worlds",
                Some(session),
                Some(json!({"id": id, "system": "uugh", "scenario": "morning_bonk", "seed": 0})),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        self.operator_tokens(id).await
    }

    /// World `id`'s tokens, replaced by the server's operator, keeping its
    /// members: the GM's too, which a creator who is a player is not given.
    async fn operator_tokens(&self, id: &str) -> Value {
        let path = format!("/api/v1/worlds/{id}/tokens?keep_members=true");
        let (status, tokens) = self
            .send(
                "POST",
                &path,
                Some("the server token, long enough to keep"),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{tokens}");
        tokens
    }

    async fn join(&self, session: &str, world: &str, code: &str) -> (StatusCode, Value) {
        self.send(
            "POST",
            &format!("/api/v1/worlds/{world}/join"),
            Some(session),
            Some(json!({ "code": code })),
        )
        .await
    }

    /// An invitation from whoever holds `token`.
    async fn invitation(&self, token: &str, world: &str, role: &str) -> (StatusCode, Value) {
        let path = format!("/api/v1/worlds/{world}/invites");
        self.send("POST", &path, Some(token), Some(json!({ "role": role })))
            .await
    }

    /// Joins with a new invitation made with the world's GM token.
    async fn invited(
        &self,
        session: &str,
        world: &str,
        tokens: &Value,
        role: &str,
    ) -> (StatusCode, Value) {
        let (status, made) = self.invitation(&text(tokens, "gm"), world, role).await;
        if status != StatusCode::CREATED {
            return (status, made);
        }
        self.join(session, world, made["code"].as_str().unwrap())
            .await
    }

    fn pass_time(&self, seconds: u64) {
        self.now_ms.fetch_add(seconds * 1000, Ordering::SeqCst);
    }

    /// Opens a world's event stream, and reads its first notice.
    async fn stream(&self, world: &str, token: &str) -> Body {
        let request = Request::builder()
            .uri(format!("/api/v1/worlds/{world}/events"))
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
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

    /// The user's own stream, as `session`, read to the comment it begins
    /// with.
    async fn my_stream(&self, session: &str) -> Body {
        let request = Request::builder()
            .uri("/api/v1/me/events")
            .header(header::AUTHORIZATION, format!("Bearer {session}"))
            .body(Body::empty())
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut body = response.into_body();
        body.frame().await.unwrap().unwrap();
        body
    }

    async fn wake_up(&self, world: &str, token: &str) {
        let (status, outcome) = self
            .send(
                "POST",
                &format!("/api/v1/worlds/{world}/actions"),
                Some(token),
                Some(json!({"action": "wake_up"})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{outcome}");
    }
}

/// Reads a stream to its end, and fails if it carries on.
async fn ended(body: Body) -> String {
    let read = tokio::time::timeout(std::time::Duration::from_secs(5), body.collect());
    let bytes = read.await.expect("the stream carried on").unwrap();
    String::from_utf8(bytes.to_bytes().to_vec()).unwrap()
}

/// A step of another request, taken once, between a route's checks and its
/// insert.
type Between = Mutex<Option<Box<dyn FnOnce(&MemoryUsers) + Send>>>;

/// A users' database which can stop working.
#[derive(Default)]
struct Flaky {
    users: MemoryUsers,
    down: AtomicBool,
    /// Seating an offer fails, as a request cut short after the world has
    /// seated it would.
    seating_fails: AtomicBool,
    /// Removing a draft fails, as a request cut short after the world has
    /// applied its edit would.
    removing_drafts_fails: AtomicBool,
    /// Taking a character back fails, as the database going away would.
    taking_back_fails: AtomicBool,
    /// How many times a character, and a list of drafts, were read one at a
    /// time, for the tests of how many reads a request makes.
    characters_read: AtomicU64,
    drafts_read: AtomicU64,
    /// What happens to the store, once, as a signature is about to be kept:
    /// another request's step, between a route's checks and its insert.
    before_signature: Between,
    /// The same, as the operators' words are about to be replaced.
    before_words: Between,
}

impl UserStore for Flaky {
    fn write_character_attribute(
        &self,
        owner: &str,
        id: &str,
        attribute: &str,
        value: &GameValue,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        self.users
            .write_character_attribute(owner, id, attribute, value, now)
    }

    fn set_character_portrait(
        &self,
        owner: &str,
        id: &str,
        portrait: Option<&str>,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        self.users.set_character_portrait(owner, id, portrait, now)
    }

    fn show_character(
        &self,
        owner: &str,
        id: &str,
        shown: bool,
    ) -> Result<Option<Character>, UsersError> {
        self.users.show_character(owner, id, shown)
    }

    fn add_draft(&self, owner: &str, id: &str, draft: &Draft, now: u64) -> Result<(), UsersError> {
        self.users.add_draft(owner, id, draft, now)
    }

    fn add_draft_within(
        &self,
        owner: &str,
        id: &str,
        draft: &Draft,
        now: u64,
        limit: usize,
    ) -> Result<bool, UsersError> {
        self.users.add_draft_within(owner, id, draft, now, limit)
    }

    fn requested_edits(
        &self,
        world: &str,
    ) -> Result<Vec<(charming_rpg_server::Member, StoredDraft)>, UsersError> {
        self.users.requested_edits(world)
    }

    fn clear_old(&self, now: u64) -> Result<charming_rpg_storage::Cleared, UsersError> {
        self.users.clear_old(now)
    }

    fn drafts(&self, owner: &str) -> Result<Vec<StoredDraft>, UsersError> {
        self.drafts_read.fetch_add(1, Ordering::SeqCst);
        self.users.drafts(owner)
    }

    fn draft_count(&self, owner: &str) -> Result<usize, UsersError> {
        self.users.draft_count(owner)
    }

    fn draft(&self, owner: &str, id: &str) -> Result<Option<StoredDraft>, UsersError> {
        self.users.draft(owner, id)
    }

    fn save_draft(
        &self,
        owner: &str,
        id: &str,
        from: u64,
        draft: &Draft,
        now: u64,
    ) -> Result<bool, UsersError> {
        self.users.save_draft(owner, id, from, draft, now)
    }

    fn clear_unheld_edits(&self, world: &str, owner: Option<&str>) -> Result<u64, UsersError> {
        self.users.clear_unheld_edits(world, owner)
    }

    fn remove_draft(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        if self.removing_drafts_fails.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.remove_draft(owner, id)
    }

    fn take_draft(&self, owner: &str, id: &str, from_revision: u64) -> Result<bool, UsersError> {
        self.users.take_draft(owner, id, from_revision)
    }

    fn send_back(
        &self,
        character: &str,
        reason: &charming_rpg_storage::SentBack,
    ) -> Result<bool, UsersError> {
        self.users.send_back(character, reason)
    }

    fn add_design(
        &self,
        owner: &str,
        design: &charming_rpg_storage::Design,
    ) -> Result<(), UsersError> {
        self.users.add_design(owner, design)
    }

    fn designs(&self, owner: &str) -> Result<Vec<charming_rpg_storage::DesignSummary>, UsersError> {
        self.users.designs(owner)
    }

    fn design(
        &self,
        owner: &str,
        id: &str,
    ) -> Result<Option<charming_rpg_storage::Design>, UsersError> {
        self.users.design(owner, id)
    }

    fn save_design(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        files: &BTreeMap<String, String>,
        changed: &BTreeMap<String, charming_rpg_storage::Lines>,
        now: u64,
    ) -> Result<Option<u64>, UsersError> {
        self.users
            .save_design(owner, id, from_revision, files, changed, now)
    }

    fn name_design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        name: Option<&str>,
    ) -> Result<bool, UsersError> {
        self.users.name_design_version(owner, id, revision, name)
    }

    fn design_versions(
        &self,
        owner: &str,
        id: &str,
    ) -> Result<Vec<charming_rpg_storage::DesignVersion>, UsersError> {
        self.users.design_versions(owner, id)
    }

    fn design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
    ) -> Result<Option<charming_rpg_storage::DesignVersion>, UsersError> {
        self.users.design_version(owner, id, revision)
    }

    fn remove_design(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.users.remove_design(owner, id)
    }

    fn add_design_world(
        &self,
        owner: &str,
        design: &str,
        world: &str,
        made: u64,
        kind: charming_rpg_storage::TestKind,
    ) -> Result<(), UsersError> {
        self.users
            .add_design_world(owner, design, world, made, kind)
    }

    fn publish_design(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        scenario: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<charming_rpg_storage::Publishing, UsersError> {
        self.users
            .publish_design(owner, id, revision, scenario, files)
    }

    fn unpublish_design(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.users.unpublish_design(owner, id)
    }

    fn design_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError> {
        self.users.design_lineage(owner, id)
    }

    fn set_design_lineage(&self, owner: &str, id: &str, lineage: &str) -> Result<bool, UsersError> {
        self.users.set_design_lineage(owner, id, lineage)
    }

    fn design_of_lineage(&self, owner: &str, lineage: &str) -> Result<Option<String>, UsersError> {
        self.users.design_of_lineage(owner, lineage)
    }

    fn character_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError> {
        self.users.character_lineage(owner, id)
    }

    fn set_character_lineage(
        &self,
        owner: &str,
        id: &str,
        lineage: &str,
    ) -> Result<bool, UsersError> {
        self.users.set_character_lineage(owner, id, lineage)
    }

    fn published(&self, owner: &str) -> Result<Vec<charming_rpg_storage::Published>, UsersError> {
        self.users.published(owner)
    }

    fn published_as(
        &self,
        scenario: &str,
    ) -> Result<Option<charming_rpg_storage::Published>, UsersError> {
        self.users.published_as(scenario)
    }

    fn design_worlds(
        &self,
        owner: &str,
    ) -> Result<Vec<charming_rpg_storage::DesignWorld>, UsersError> {
        self.users.design_worlds(owner)
    }

    fn design_party(&self, owner: &str, id: &str) -> Result<Option<Value>, UsersError> {
        self.users.design_party(owner, id)
    }

    fn set_design_party(&self, owner: &str, id: &str, party: &Value) -> Result<bool, UsersError> {
        self.users.set_design_party(owner, id, party)
    }

    fn add_pool(
        &self,
        owner: &str,
        pool: &charming_rpg_storage::SavedPool,
    ) -> Result<(), UsersError> {
        self.users.add_pool(owner, pool)
    }

    fn pools(&self, owner: &str) -> Result<Vec<charming_rpg_storage::SavedPool>, UsersError> {
        self.users.pools(owner)
    }

    fn rename_pool(&self, owner: &str, id: &str, name: &str) -> Result<bool, UsersError> {
        self.users.rename_pool(owner, id, name)
    }

    fn remove_pool(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.users.remove_pool(owner, id)
    }

    fn add_library_asset(&self, owner: &str, asset: &LibraryAsset) -> Result<(), UsersError> {
        self.users.add_library_asset(owner, asset)
    }

    fn library_assets(&self, owner: &str) -> Result<Vec<LibraryAsset>, UsersError> {
        self.users.library_assets(owner)
    }

    fn library_asset(&self, owner: &str, id: &str) -> Result<Option<LibraryAsset>, UsersError> {
        self.users.library_asset(owner, id)
    }

    fn change_library_asset(&self, owner: &str, asset: &LibraryAsset) -> Result<bool, UsersError> {
        self.users.change_library_asset(owner, asset)
    }

    fn remove_library_asset(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.users.remove_library_asset(owner, id)
    }

    fn library_held(&self, owner: &str) -> Result<(u64, u64), UsersError> {
        self.users.library_held(owner)
    }

    fn library_hashes(&self) -> Result<std::collections::BTreeSet<String>, UsersError> {
        self.users.library_hashes()
    }

    fn finish_edit(
        &self,
        owner: &str,
        draft: &str,
        from: u64,
        character: &Character,
    ) -> Result<bool, UsersError> {
        self.users.finish_edit(owner, draft, from, character)
    }

    fn finish_draft(
        &self,
        owner: &str,
        id: &str,
        from: u64,
        character: &Character,
    ) -> Result<bool, UsersError> {
        self.users.finish_draft(owner, id, from, character)
    }

    fn save_user(&self, user: &UserRecord, now: u64) -> Result<(), UsersError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.save_user(user, now)
    }

    fn add_character(&self, owner: &str, character: &Character) -> Result<(), UsersError> {
        self.users.add_character(owner, character)
    }

    fn characters(&self, owner: &str) -> Result<Vec<Character>, UsersError> {
        self.users.characters(owner)
    }

    fn character(&self, owner: &str, id: &str) -> Result<Option<Character>, UsersError> {
        self.characters_read.fetch_add(1, Ordering::SeqCst);
        self.users.character(owner, id)
    }

    fn update_character(
        &self,
        owner: &str,
        id: &str,
        name: &str,
        attributes: &BTreeMap<String, GameValue>,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        self.users
            .update_character(owner, id, name, attributes, now)
    }

    fn remove_character(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.users.remove_character(owner, id)
    }

    fn add_member(
        &self,
        world: &str,
        user: &str,
        role: Role,
        creator: bool,
    ) -> Result<Role, UsersError> {
        self.users.add_member(world, user, role, creator)
    }

    fn joined_world(&self, user: &str) -> Result<bool, UsersError> {
        self.users.joined_world(user)
    }

    fn member_role(&self, world: &str, user: &str) -> Result<Option<Role>, UsersError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.member_role(world, user)
    }

    fn worlds_of(&self, user: &str) -> Result<Vec<WorldRole>, UsersError> {
        self.users.worlds_of(user)
    }

    fn members(&self, world: &str) -> Result<Vec<Member>, UsersError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.members(world)
    }

    fn remove_member(&self, world: &str, user: &str) -> Result<bool, UsersError> {
        self.users.remove_member(world, user)
    }

    fn keep_creator(&self, world: &str) -> Result<(), UsersError> {
        self.users.keep_creator(world)
    }

    fn forget_world(&self, world: &str) -> Result<(), UsersError> {
        self.users.forget_world(world)
    }

    fn add_invite(&self, world: &str, invite: &Invite, code_hash: &str) -> Result<(), UsersError> {
        self.users.add_invite(world, invite, code_hash)
    }

    fn join_by_invite(
        &self,
        world: &str,
        user: &str,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<Role>, UsersError> {
        self.users.join_by_invite(world, user, code_hash, now)
    }

    fn invitation(
        &self,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<(String, Role, Option<String>)>, UsersError> {
        self.users.invitation(code_hash, now)
    }

    fn invites(&self, world: &str, now: u64) -> Result<Vec<Invite>, UsersError> {
        self.users.invites(world, now)
    }

    fn remove_invite(&self, world: &str, id: &str) -> Result<bool, UsersError> {
        self.users.remove_invite(world, id)
    }

    fn claim_seat(&self, world: &str, user: &str, character: &str) -> Result<bool, UsersError> {
        self.users.claim_seat(world, user, character)
    }

    fn free_seat(&self, world: &str, character: &str) -> Result<bool, UsersError> {
        self.users.free_seat(world, character)
    }

    fn place_character(&self, placement: &Placement) -> Result<bool, UsersError> {
        self.users.place_character(placement)
    }

    fn placement(&self, character: &str) -> Result<Option<Placement>, UsersError> {
        self.users.placement(character)
    }

    fn placements(&self, world: &str) -> Result<Vec<Placement>, UsersError> {
        self.users.placements(world)
    }

    fn placed_characters(&self, world: &str) -> Result<Vec<(Placement, Character)>, UsersError> {
        self.users.placed_characters(world)
    }

    fn placements_of(&self, owner: &str) -> Result<Vec<Placement>, UsersError> {
        self.users.placements_of(owner)
    }

    fn seat_placement(&self, character: &str, chapter: u64) -> Result<bool, UsersError> {
        if self.seating_fails.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.seat_placement(character, chapter)
    }

    fn take_back(
        &self,
        place: &Placement,
        changed: &TakenBack,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        if self.taking_back_fails.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.take_back(place, changed, now)
    }

    fn withdraw_offer(&self, world: &str, character: &str) -> Result<bool, UsersError> {
        self.users.withdraw_offer(world, character)
    }

    fn users(&self) -> Result<Vec<UserSummary>, UsersError> {
        self.users.users()
    }

    fn standing(&self) -> Result<Standing, UsersError> {
        self.users.standing()
    }

    fn set_gm(&self, user: &str, gm: bool) -> Result<bool, UsersError> {
        self.users.set_gm(user, gm)
    }

    fn set_blocked(&self, user: &str, blocked: bool) -> Result<bool, UsersError> {
        self.users.set_blocked(user, blocked)
    }

    fn end_sessions(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        self.users.end_sessions(user, at)
    }

    fn keep_provider_token(&self, user: &str, token: &str) -> Result<bool, UsersError> {
        self.users.keep_provider_token(user, token)
    }

    fn claim_renewal(&self, user: &str, now: u64, until: u64) -> Result<RenewalTurn, UsersError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(UsersError("connection closed".into()));
        }
        self.users.claim_renewal(user, now, until)
    }

    fn finish_renewal(
        &self,
        user: &str,
        until: u64,
        read: Option<&str>,
        next: Option<&str>,
    ) -> Result<(), UsersError> {
        self.users.finish_renewal(user, until, read, next)
    }

    fn remove_user(&self, user: &str) -> Result<bool, UsersError> {
        self.users.remove_user(user)
    }

    fn record_act(&self, act: &OperatorAct) -> Result<(), UsersError> {
        self.users.record_act(act)
    }

    fn acts(&self, limit: u32) -> Result<Vec<OperatorAct>, UsersError> {
        self.users.acts(limit)
    }

    fn welcome_words(&self) -> Result<WelcomeWords, UsersError> {
        self.users.welcome_words()
    }

    fn set_welcome_words(
        &self,
        before: &WelcomeWords,
        words: &WelcomeWords,
    ) -> Result<bool, UsersError> {
        let step = self.before_words.lock().unwrap().take();
        if let Some(step) = step {
            step(&self.users);
        }
        self.users.set_welcome_words(before, words)
    }

    fn welcome_read(&self, user: &str) -> Result<Option<WelcomeRead>, UsersError> {
        self.users.welcome_read(user)
    }

    fn read_welcome(&self, user: &str, read: &WelcomeRead) -> Result<bool, UsersError> {
        self.users.read_welcome(user, read)
    }

    fn removal_ask(&self, user: &str) -> Result<RemovalAsk, UsersError> {
        self.users.removal_ask(user)
    }

    fn ask_removal(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        self.users.ask_removal(user, at)
    }

    fn withdraw_removal(&self, user: &str) -> Result<bool, UsersError> {
        self.users.withdraw_removal(user)
    }

    fn turn_down_removal(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        self.users.turn_down_removal(user, at)
    }

    fn add_key(&self, owner: &str, key: &UserKey) -> Result<(), UsersError> {
        self.users.add_key(owner, key)
    }

    fn keys(&self, owner: &str) -> Result<Vec<UserKey>, UsersError> {
        self.users.keys(owner)
    }

    fn remove_key(&self, owner: &str, id: &str, at: u64) -> Result<bool, UsersError> {
        self.users.remove_key(owner, id, at)
    }

    fn add_agreement(&self, agreement: &Agreement, most: usize) -> Result<bool, UsersError> {
        self.users.add_agreement(agreement, most)
    }

    fn agreements(&self, world: &str) -> Result<Vec<Agreement>, UsersError> {
        self.users.agreements(world)
    }

    fn retire_agreement(&self, world: &str, id: &str, at: u64) -> Result<bool, UsersError> {
        self.users.retire_agreement(world, id, at)
    }

    fn add_signature(&self, signature: &AgreementSignature) -> Result<SignatureKept, UsersError> {
        let step = self.before_signature.lock().unwrap().take();
        if let Some(step) = step {
            step(&self.users);
        }
        self.users.add_signature(signature)
    }

    fn signatures(&self, world: &str) -> Result<Vec<AgreementSignature>, UsersError> {
        self.users.signatures(world)
    }
}

fn text(tokens: &Value, role: &str) -> String {
    tokens[role].as_str().unwrap().to_string()
}

fn form_query(pairs: &[(&str, &str)]) -> String {
    let mut query = form_urlencoded::Serializer::new(String::new());
    for (name, value) in pairs {
        query.append_pair(name, value);
    }
    query.finish()
}

/// A stack with a GM named by the server's settings, and its users' store.
async fn operated() -> (Stack, Arc<MemoryUsers>) {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_naming(
        Arc::clone(&users) as Arc<dyn UserStore>,
        &[],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    (stack, users)
}

/// One user, as an operator sees them.
fn listed<'v>(list: &'v Value, id: &str) -> &'v Value {
    list["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["id"] == id)
        .unwrap_or_else(|| panic!("no {id} in {list}"))
}

impl Stack {
    async fn add_character(&self, session: &str, system: &str, name: &str) -> Value {
        let (status, made) = self
            .send(
                "POST",
                "/api/v1/characters",
                Some(session),
                Some(json!({"system": system, "name": name})),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made
    }
}

impl Stack {
    /// Creates a world for two players, as `session`, with a chosen seed,
    /// and gives its tokens, as the server's operator has them.
    async fn create_for_two(&self, session: &str, id: &str, seed: u64) -> Value {
        let body = json!({"id": id, "system": "uugh", "scenario": "two_bonk", "seed": seed});
        let (status, made) = self
            .send("POST", "/api/v1/worlds", Some(session), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        self.operator_tokens(id).await
    }

    async fn claim(&self, session: &str, world: &str, seat: &str) -> StatusCode {
        let path = format!("/api/v1/worlds/{world}/seats/{seat}");
        self.send("POST", &path, Some(session), Some(json!({})))
            .await
            .0
    }

    async fn act(&self, session: &str, world: &str, action: Value) -> (StatusCode, Value) {
        let path = format!("/api/v1/worlds/{world}/actions");
        self.send("POST", &path, Some(session), Some(action)).await
    }

    /// Who the last Timeline entries which were actions say acted.
    async fn acted(&self, world: &str, gm: &str) -> Vec<String> {
        let path = format!("/api/v1/worlds/{world}/timeline?limit=1000");
        let (_, page) = self.send("GET", &path, Some(gm), None).await;
        page["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "action")
            .map(|e| e["actor"].as_str().unwrap().to_string())
            .collect()
    }

    /// A GM and two players in a world for two, with no seats taken yet.
    async fn table(&self) -> (String, String, String, Value) {
        let ann = self.sign_in("ann", "ann@example.org").await;
        let tokens = self.create_for_two(&ann, "table", 1).await;
        let gina = self.sign_in("gina", "gina@example.org").await;
        self.invited(&gina, "table", &tokens, "gm").await;
        let bob = self.sign_in("bob", "bob@example.org").await;
        let cy = self.sign_in("cy", "cy@example.org").await;
        self.invited(&bob, "table", &tokens, "player").await;
        self.invited(&cy, "table", &tokens, "player").await;
        (gina, bob, cy, tokens)
    }
}

impl Stack {
    /// A GM, and two players, in a world with a human GM.
    async fn manual_table(&self) -> (String, String, String) {
        let gina = self.sign_in("gina", "gina@example.org").await;
        let body = json!({"id": "table", "system": "uugh", "scenario": "gm_bonk", "seed": 1});
        let (status, made) = self
            .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let bob = self.sign_in("bob", "bob@example.org").await;
        let cy = self.sign_in("cy", "cy@example.org").await;
        self.invited(&bob, "table", &made["tokens"], "player").await;
        self.invited(&cy, "table", &made["tokens"], "player").await;
        (gina, bob, cy)
    }

    /// A strong library character, with something a seat cannot use.
    async fn strong(&self, session: &str, name: &str) -> String {
        let (status, made) = self
            .send(
                "POST",
                "/api/v1/characters",
                Some(session),
                Some(json!({
                    "system": "uugh",
                    "name": name,
                    "attributes": {"THROW": {"kind": "number", "value": "90"}, "TITLE": {"kind": "string", "value": "the Big"}},
                })),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made["id"].as_str().unwrap().to_string()
    }

    async fn bring(&self, session: &str, seat: &str, library: &str) -> (StatusCode, Value) {
        let path = format!("/api/v1/worlds/table/seats/{seat}");
        let body = json!({ "library": library });
        self.send("POST", &path, Some(session), Some(body)).await
    }

    /// Who the Timeline says seated a character, for each time it did.
    async fn seating_actors(&self, gm: &str) -> Vec<String> {
        let timeline = "/api/v1/worlds/table/timeline?limit=1000";
        let (_, page) = self.send("GET", timeline, Some(gm), None).await;
        page["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e.to_string().contains("takes this seat"))
            .map(|e| e["actor"].as_str().unwrap().to_string())
            .collect()
    }

    /// The name of the character in a seat.
    async fn seat_name(&self, gm: &str, key: &str) -> String {
        self.seat(gm, key).await["name"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// What the world says of a seat, from the GM's side.
    async fn seat(&self, gm: &str, key: &str) -> Value {
        let (_, seats) = self
            .send("GET", "/api/v1/worlds/table/seats", Some(gm), None)
            .await;
        let seats = seats.as_array().unwrap();
        seats
            .iter()
            .find(|s| s["character"] == key)
            .unwrap()
            .clone()
    }
}

/// The next frame of a stream, as text.
async fn next_text(body: &mut Body) -> String {
    loop {
        let read = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame());
        let frame = read.await.expect("no notice came").unwrap().unwrap();
        let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
        // The comment a stream begins with is no notice
        if !text.starts_with(':') {
            return text;
        }
    }
}

impl Stack {
    async fn draft(&self, session: &str, system: &str) -> Value {
        let body = json!({ "system": system });
        let (status, made) = self
            .send("POST", "/api/v1/drafts", Some(session), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made
    }

    /// Makes a choice, from the draft's latest revision.
    async fn pick(
        &self,
        session: &str,
        draft: &Value,
        step: &str,
        choice: Value,
    ) -> (StatusCode, Value) {
        let id = draft["id"].as_str().unwrap();
        let path = format!("/api/v1/drafts/{id}");
        let (_, now) = self.send("GET", &path, Some(session), None).await;
        let body = json!({ "revision": now["revision"], "choice": choice });
        self.send(
            "PUT",
            &format!("{path}/steps/{step}"),
            Some(session),
            Some(body),
        )
        .await
    }

    async fn rate(&self, session: &str, draft: &Value, step: &str, id: &str, value: &str) -> Value {
        let choice = json!({ "value": { "id": id, "value": value } });
        let (status, said) = self.pick(session, draft, step, choice).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        said
    }

    /// A Dicey character with a Cudgel, finished, in the library.
    async fn made_character(&self, session: &str) -> Value {
        self.made_character_with(session, &[]).await
    }

    /// The same, made with these house rules: Generous Dicey's two more
    /// points go on GRIT and WITS.
    async fn made_character_with(&self, session: &str, layers: &[&str]) -> Value {
        let draft = if layers.is_empty() {
            self.draft(session, "dicey").await
        } else {
            let body = json!({ "system": "dicey", "layers": layers });
            let (status, made) = self
                .send("POST", "/api/v1/drafts", Some(session), Some(body))
                .await;
            assert_eq!(status, StatusCode::CREATED, "{made}");
            made
        };
        self.finish_dicey_with(session, &draft, layers).await
    }

    /// Fills in a Dicey draft and finishes it.
    async fn finish_dicey(&self, session: &str, draft: &Value) -> Value {
        self.finish_dicey_with(session, draft, &[]).await
    }

    async fn finish_dicey_with(&self, session: &str, draft: &Value, layers: &[&str]) -> Value {
        let draft = draft.clone();
        let name = json!({ "text": { "text": "Sable" } });
        let (status, said) = self.pick(session, &draft, "name", name).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let more = if layers.is_empty() { "3" } else { "4" };
        for (id, value) in [
            ("BRAWN", "4"),
            ("FINESSE", "4"),
            ("GRIT", more),
            ("WITS", more),
            ("NERVE", "3"),
            ("CHARM", "3"),
        ] {
            self.rate(session, &draft, "attributes", id, value).await;
        }
        let id = draft["id"].as_str().unwrap();
        let path = format!("/api/v1/drafts/{id}");
        let (_, now) = self.send("GET", &path, Some(session), None).await;
        let body = json!({ "revision": now["revision"] });
        let (status, said) = self
            .send(
                "POST",
                &format!("{path}/steps/coin/roll"),
                Some(session),
                Some(body),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let pick = json!({ "picked": { "chosen": ["paring_knife"] } });
        let (status, said) = self.pick(session, &draft, "weapon", pick).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let (status, made) = self
            .send(
                "POST",
                &format!("{path}/finish"),
                Some(session),
                Some(json!({})),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made
    }
}

impl Stack {
    /// A Dicey yard run by hand, with Bob as a player, and Bob's Sable in
    /// his library. Gives the GM's token, Bob's session and Sable.
    async fn yard(&self) -> (String, String, Value) {
        let gina = self.sign_in("gina", "gina@example.org").await;
        let body = json!({ "id": "yard", "system": "dicey", "scenario": "dicey_start", "seed": 1 });
        let (status, made) = self
            .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        // Gina created it with the rules as GM, so she is a player, and the
        // GM's token comes from the server's operator.
        let tokens = self.operator_tokens("yard").await;
        let manual = json!({ "kind": "gm", "mode": "manual" });
        let gm = text(&tokens, "gm");
        let (status, said) = self
            .send("POST", "/api/v1/worlds/yard/edits", Some(&gm), Some(manual))
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let bob = self.sign_in("bob", "bob@example.org").await;
        self.invited(&bob, "yard", &tokens, "player").await;
        let sable = self.made_character(&bob).await;
        // The GM's token, which the Timeline needs, as the creator is not
        // the GM of a world run by the rules.
        (gm, bob, sable)
    }

    async fn offer_to_yard(&self, session: &str, character: &Value) -> Value {
        let body = json!({ "library": character["id"] });
        let (status, said) = self
            .send(
                "POST",
                "/api/v1/worlds/yard/seats/first_hero",
                Some(session),
                Some(body),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        said
    }

    async fn finish_draft(&self, session: &str, draft: &Value) -> (StatusCode, Value) {
        let id = draft["id"].as_str().unwrap();
        self.send(
            "POST",
            &format!("/api/v1/drafts/{id}/finish"),
            Some(session),
            Some(json!({})),
        )
        .await
    }
}

/// The page's own content, with duel, whose fighters gain levels.
fn web_content() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content")
}

impl Stack {
    /// A duel fighter who knows Riposte, finished, in the library.
    async fn made_fighter(&self, session: &str) -> Value {
        let draft = self.draft(session, "duel").await;
        let name = json!({ "text": { "text": "Vale" } });
        let (status, said) = self.pick(session, &draft, "name", name).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let trick = json!({ "picked": { "chosen": ["riposte"] } });
        let (status, said) = self.pick(session, &draft, "trick", trick).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let (status, made) = self.finish_draft(session, &draft).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made
    }

    /// The library's entry for a character.
    async fn shelved(&self, session: &str, id: &str) -> Value {
        let (_, shelves) = self
            .send("GET", "/api/v1/characters", Some(session), None)
            .await;
        shelves["systems"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["characters"].as_array().unwrap().clone())
            .find(|c| c["id"] == id)
            .unwrap()
    }

    /// A level gained: the school and the lesson chosen, and finished.
    async fn gain(&self, session: &str, start: &str) -> (StatusCode, Value, Value) {
        let (status, level) = self.send("POST", start, Some(session), None).await;
        assert_eq!(status, StatusCode::CREATED, "{level}");
        let school = json!({ "picked": { "chosen": ["blade_school"] } });
        let (status, said) = self.pick(session, &level, "school", school).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let lesson = json!({ "picked": { "chosen": ["feint"] } });
        let (status, said) = self.pick(session, &level, "lesson", lesson).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let (status, done) = self.finish_draft(session, &level).await;
        (status, done, said)
    }
}

/// A stack whose one GM is `gm@example.org`, for designs.
async fn designing_on(extra: &str) -> (Stack, String, tempfile::TempDir) {
    // A copy of the game system with one more file of its own
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    let from = content();
    for sub in ["systems/uugh", "themes"] {
        copy_tree(&from.join(sub), &root.join(sub));
    }
    std::fs::write(root.join("systems/uugh/extra.charmrpg"), extra).unwrap();
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        root,
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    (stack, gm, dir)
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &to.join(entry.file_name()));
        } else {
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

async fn designing() -> (Stack, String) {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    (stack, gm)
}

/// A design of The Old Mill which can be played, and its path in the API.
async fn playable(stack: &Stack, gm: &str) -> String {
    playable_named(stack, gm, "The Old Mill").await
}

/// A design of that name which can be played, and its path in the API.
async fn playable_named(stack: &Stack, gm: &str, name: &str) -> String {
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(gm),
            Some(json!({"name": name, "system": "uugh"})),
        )
        .await;
    let at = format!("/api/v1/designs/{}", made["id"].as_str().unwrap());
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    let folk = "entity \"cave\" {\n  type = place\n}\n\nentity \"grok\" {\n  type     = character\n  location = cave\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    for (n, (file, text)) in [
        ("scenario.charmrpg", fixed.as_str()),
        ("folk.charmrpg", folk),
    ]
    .into_iter()
    .enumerate()
    {
        let (status, saved) = stack
            .send(
                "PUT",
                &format!("{at}/files/{file}"),
                Some(gm),
                Some(json!({"text": text, "revision": n + 1})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{saved}");
    }
    at
}

fn a_png(shade: u8) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(6, 3, image::Rgba([shade, 40, 40, 255]));
    let mut bytes = Vec::new();
    picture
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    bytes
}

impl Stack {
    /// Uploads a file to `session`'s library.
    async fn add_to_library(
        &self,
        session: &str,
        bytes: Vec<u8>,
        label: &str,
    ) -> (StatusCode, Value) {
        let (status, _, said) = self
            .send_bytes(
                "POST",
                &format!("/api/v1/assets?label={label}"),
                session,
                bytes,
            )
            .await;
        (status, support::answer(&said))
    }
}

fn limits() -> charming_rpg_server::Limits {
    charming_rpg_server::Limits {
        worlds_each: 0,
        characters_each: 0,
        streams_each: 0,
        connections: 0,
        makes_a_minute: 0,
        characters_before_a_world: 0,
    }
}

async fn entities_after(stack: &Stack, gm: &str, after: u64) -> Value {
    let path = format!("/api/v1/worlds/one/entities?limit=2&after={after}");
    let (status, said) = stack.send("GET", &path, Some(gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    said
}

/// A statement signed as WebCrypto signs it: `r` then `s`, in base64url.
fn signed(key: &p256::ecdsa::SigningKey, statement: &str) -> String {
    use base64::Engine;
    use p256::ecdsa::signature::Signer;
    let signature: p256::ecdsa::Signature = key.sign(statement.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(signature.to_bytes())
}
