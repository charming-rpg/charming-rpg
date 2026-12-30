//! Signing in through an OpenID Connect identity provider, e.g. Dex (see
//! Signing in in docs/server/signing-in.md). The provider holds the users and their passwords, and this
//! server never sees a password. A client gets a code from the provider, and
//! this server turns it into a session of its own, for `SESSION_SECONDS`, and
//! back again with the provider's refresh token, of which a user has one,
//! kept in the users' store, for every device they are signed in on.
//!
//! Nothing here touches a game. Sessions are not game state, and real time
//! is only compared with their ends.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock, Weak};
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rustls::crypto::ring;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use charming_rpg_storage::{RenewalTurn, Standing, UserRecord, UserStore};

/// How long a session lasts before it must be refreshed. A user removed at
/// the provider is refused at the next refresh, so at most this late.
pub const SESSION_SECONDS: u64 = 3600;

/// How far the provider's clock may be from this server's.
const LEEWAY_SECONDS: u64 = 60;
const MIN_SECRET: usize = 32;
const PROVIDER_TIMEOUT: Duration = Duration::from_secs(10);
const SCOPES: &str = "openid email profile offline_access";
/// Whose sessions these are, so nothing else signed with the secret passes.
const SESSION_ISSUER: &str = "charming";
const SESSION_AUDIENCE: &str = "charming-session";
/// Whose refresh tokens these are, so a session is never one, nor one a
/// session.
const REFRESH_AUDIENCE: &str = "charming-refresh";
const MAX_STATE: usize = 512;
/// How often what the operators say of users is read again, so a block or
/// a GM given by another server sharing the database holds here too.
const STANDING_EVERY: Duration = Duration::from_secs(15);
/// How long the provider's addresses and keys are kept before they are read
/// again, so signing in does not ask the provider each time.
const PROVIDER_KEPT_MS: u64 = 5 * 60 * 1000;
/// How long the provider may answer one refresh with a failure of its own
/// before that is taken for a refusal. Dex says the same whether Google took
/// the sign-in back or only did not answer, so one failure is not enough.
const FAILING_MS: u64 = 60 * 1000;
/// How long a failing refresh is remembered, so those never tried again go.
const FAILING_KEPT_MS: u64 = 24 * 60 * 60 * 1000;
/// How long one device has the turn at renewing its user's sign-in, if it
/// never says it is done, as its server stopped. Longer than a renewal can
/// take, so no other uses the provider's token beside it: the provider asked
/// for the token and for its keys, and the users' database read.
const RENEWAL_TURN_MS: u64 = 30 * 1000;
const _: () = assert!(RENEWAL_TURN_MS / 1000 >= 2 * PROVIDER_TIMEOUT.as_secs() + 5);
/// How long another device waits for that turn before it is told to try
/// again, and how often it looks. It has one of the server's few turns at
/// signing in as it waits, so not long.
const RENEWAL_WAIT: Duration = Duration::from_secs(5);
const RENEWAL_LOOK: Duration = Duration::from_millis(50);
/// How long a refresh token of this server's is good for, as long as the
/// stack's Dex keeps one which is not used. Each refresh gives a new one.
pub const REFRESH_SECONDS: u64 = 30 * 24 * 3600;

pub struct OidcConfig {
    /// The issuer's URL, exactly as the provider says it.
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// The certificate authority for a provider with a private certificate.
    pub ca: Option<PathBuf>,
    /// Signs this server's sessions.
    pub session_secret: String,
    /// The verified emails of the server's operators.
    pub admins: BTreeSet<String>,
    /// The verified emails of those who may make worlds, its GMs. Empty
    /// lets everyone signed in make them, as before there was a list.
    pub gms: BTreeSet<String>,
    /// Who may sign in, if not everyone the provider lets through: verified
    /// emails, and `@domain` for everyone at a domain. Empty lists nobody out.
    pub allowed: BTreeSet<String>,
    /// The ways in to offer, in order, each `connector=label`, such as
    /// `google=Google`. Empty leaves the choice to the provider.
    pub ways: Vec<String>,
    /// Whether a world's tokens open it, as they do on a server with no
    /// sign-in. Off, only those signed in, and the server's token, get in
    /// (see Tokens on the server in docs/server/api-server.md).
    pub world_tokens: bool,
    /// Where users and their character libraries are kept (see Users and their libraries in docs/server/users.md).
    pub users: Arc<dyn UserStore>,
}

/// A signed-in user. `id` is the provider's `sub`, which never changes; an
/// email can, so it is shown, and never used to say who owns what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub admin: bool,
    /// May make worlds: on the server's list of GMs, or its operator, or
    /// made one by an operator, or anyone if the server keeps no list.
    #[serde(default)]
    pub gm: bool,
    /// On the server's list of GMs, which only the server's settings change.
    #[serde(skip)]
    pub named_gm: bool,
}

/// A way to sign in the page offers: a connector at the provider, and what
/// to call it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Way {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInError {
    /// What the client sent is not in the form signing in takes.
    BadRequest(String),
    /// The sign-in is not good.
    Refused(String),
    /// The provider could not be reached, or gave something unusable.
    Provider(String),
    /// The provider answered, in the form its refusals take, that it failed.
    Failed(String),
    /// The user could not be recorded.
    Store(String),
    /// Another device of the user's is being renewed, and was not done in
    /// `RENEWAL_WAIT`.
    Busy,
}

impl std::fmt::Display for SignInError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignInError::BadRequest(e) => write!(f, "the request to sign in is not right: {e}"),
            SignInError::Refused(e) => write!(f, "signing in was refused: {e}"),
            SignInError::Provider(e) | SignInError::Failed(e) => {
                write!(f, "the identity provider failed: {e}")
            }
            SignInError::Store(e) => write!(f, "the user could not be recorded: {e}"),
            SignInError::Busy => write!(
                f,
                "this sign-in is being renewed on another device; try again in a moment"
            ),
        }
    }
}

/// A new session, for the client.
#[derive(Debug, Serialize)]
pub struct Signed {
    pub access_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub token_type: &'static str,
    pub expires_in: u64,
    pub user: User,
}

#[derive(Serialize, Deserialize)]
struct SessionClaims {
    iss: String,
    aud: String,
    sub: String,
    exp: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    admin: bool,
    #[serde(default)]
    gm: bool,
    /// On the server's list of GMs, so a GM the operators made can be
    /// unmade during the session. A session from before has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    named_gm: Option<bool>,
    /// Whether the provider said the email is verified, so the session is
    /// held to the list of who may sign in as it is now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verified: Option<bool>,
    /// When the user signed in, in milliseconds since the Unix epoch, kept
    /// through every refresh, so ending their sessions ends this one. A
    /// session from before has none, and is ended with the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    signed_at: Option<u64>,
}

/// This server's refresh token: the provider's, with who it is for and when
/// they signed in, signed as a session is, so ending a user's sessions ends
/// its refreshes too. The provider's token can be read in it, as it was
/// given to the client before, but is no use without the client's secret,
/// which only this server has.
///
/// The provider may keep one token for each user, as Dex does, so the one in
/// here is no use once another device has signed in or been renewed: the
/// users' store has the newest, which is tried first, and this one is for
/// when the store cannot be read, or has lost it.
#[derive(Serialize, Deserialize)]
struct RefreshClaims {
    iss: String,
    aud: String,
    sub: String,
    signed_at: u64,
    provider: String,
    /// When it is no longer good, in seconds since the Unix epoch. One from
    /// before has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exp: Option<u64>,
}

/// A turn at renewing a user's sign-in: until when, and the provider's token
/// for them it was given.
struct Turn {
    until: u64,
    token: Option<String>,
}

/// A user as an ID token says, and whether their email is verified.
struct Checked {
    user: User,
    verified: bool,
}

/// What the operators say of users, and when each user's sessions were
/// ended, as every request is held to it: read at start, again every
/// `STANDING_EVERY`, and changed here at once by an operator or a user
/// signing out on this server. Those removed here are refused until a restart,
/// as their sessions may outlast them.
#[derive(Default)]
struct Known {
    standing: Standing,
    removed: BTreeSet<String>,
}

#[derive(Clone, Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
}

#[derive(Deserialize)]
struct TokenAnswer {
    id_token: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct IdClaims {
    sub: String,
    exp: u64,
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
    name: Option<String>,
}

pub struct SignIn {
    issuer: String,
    client_id: String,
    client_secret: String,
    admins: BTreeSet<String>,
    gms: BTreeSet<String>,
    allowed: BTreeSet<String>,
    ways: Vec<Way>,
    world_tokens: bool,
    users: Arc<dyn UserStore>,
    agent: ureq::Agent,
    signing: EncodingKey,
    checking: DecodingKey,
    known: Arc<RwLock<Known>>,
    kept: Mutex<Kept>,
    /// The provider's refresh tokens it fails to refresh, with when it first
    /// did, by the server's clock.
    failing: Mutex<BTreeMap<String, u64>>,
}

/// What was last read from the provider, with when, by the server's clock.
#[derive(Default)]
struct Kept {
    discovery: Option<(Discovery, u64)>,
    keys: Option<(JwkSet, u64)>,
}

/// Whether something read at `at` is still to be used at `now_ms`.
fn fresh(at: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(at) < PROVIDER_KEPT_MS
}

/// Whether `value` is a PKCE verifier or S256 challenge in form: 43 to 128
/// characters from the unreserved set (RFC 7636, section 4.1).
fn is_pkce(value: &str) -> bool {
    (43..=128).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// A way to sign in, from its `connector=label`.
fn way(entry: &str) -> Result<Way, String> {
    match entry.split_once('=') {
        Some((id, label)) if !id.trim().is_empty() && !label.trim().is_empty() => Ok(Way {
            id: id.trim().to_string(),
            label: label.trim().to_string(),
        }),
        _ => Err(format!(
            "`{entry}` is not a way to sign in: it needs a connector and a label, such as `google=Google`"
        )),
    }
}

/// A secret, or a user's password, sent to anything but this computer goes
/// over TLS.
fn is_safe_issuer(issuer: &str) -> bool {
    issuer.starts_with("https://")
        || ["http://localhost", "http://127.0.0.1"]
            .iter()
            .any(|start| {
                issuer
                    .strip_prefix(start)
                    .is_some_and(|rest| rest.starts_with([':', '/']))
            })
}

/// The HTTP client for the provider, trusting only `ca` if it is given.
fn agent(ca: Option<&Path>) -> Result<ureq::Agent, String> {
    let builder = ureq::AgentBuilder::new()
        .timeout(PROVIDER_TIMEOUT)
        .redirects(0);
    let Some(ca) = ca else {
        return Ok(builder.build());
    };
    let bad = |e: &dyn std::fmt::Display| {
        format!(
            "cannot read the certificate authority {}: {e}",
            ca.display()
        )
    };
    let mut roots = rustls::RootCertStore::empty();
    for cert in CertificateDer::pem_file_iter(ca).map_err(|e| bad(&e))? {
        roots.add(cert.map_err(|e| bad(&e))?).map_err(|e| bad(&e))?;
    }
    if roots.is_empty() {
        return Err(bad(&"it has no certificates"));
    }
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| bad(&e))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(builder.tls_config(Arc::new(tls)).build())
}

/// Reads what the operators say of users into `known`. A database which
/// cannot be read leaves what was known.
fn read_standing(users: &dyn UserStore, known: &RwLock<Known>) {
    match users.standing() {
        Ok(standing) => {
            known
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .standing = standing;
        }
        Err(e) => tracing::warn!("who is blocked could not be read: {}", e.0),
    }
}

/// Reads it again every `STANDING_EVERY`, for as long as the sign-in lasts.
fn keep_standing(known: Weak<RwLock<Known>>, users: Arc<dyn UserStore>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(STANDING_EVERY);
            let Some(known) = known.upgrade() else {
                return;
            };
            read_standing(users.as_ref(), &known);
        }
    });
}

fn record_of(user: &User) -> UserRecord {
    UserRecord {
        id: user.id.clone(),
        email: user.email.clone(),
        name: user.name.clone(),
    }
}

impl SignIn {
    pub fn new(config: &OidcConfig) -> Result<Self, String> {
        let issuer = config.issuer.trim_end_matches('/');
        if !is_safe_issuer(issuer) {
            return Err(format!(
                "the issuer `{issuer}` must use https, or be on this computer"
            ));
        }
        if config.session_secret.len() < MIN_SECRET {
            return Err(format!(
                "the session secret must be {MIN_SECRET} characters or more, e.g. the output of `openssl rand -hex 32`"
            ));
        }
        let allowed: BTreeSet<String> = config
            .allowed
            .iter()
            .map(|entry| entry.trim().to_lowercase())
            .filter(|entry| !entry.is_empty())
            .collect();
        if let Some(entry) = allowed.iter().find(|entry| !entry.contains('@')) {
            return Err(format!(
                "`{entry}` is not an email, or a domain with its `@`, such as `@{entry}`, so it cannot be on the list of who may sign in"
            ));
        }
        let ways = config
            .ways
            .iter()
            .map(|entry| entry.trim())
            .filter(|entry| !entry.is_empty())
            .map(way)
            .collect::<Result<Vec<_>, _>>()?;
        let secret = config.session_secret.as_bytes();
        let unusable =
            |e: &dyn std::fmt::Display| format!("the session secret cannot be used: {e}");
        let known = Arc::new(RwLock::new(Known::default()));
        read_standing(config.users.as_ref(), &known);
        keep_standing(Arc::downgrade(&known), Arc::clone(&config.users));
        Ok(SignIn {
            issuer: issuer.to_string(),
            client_id: config.client_id.clone(),
            client_secret: config.client_secret.clone(),
            admins: config.admins.iter().map(|e| e.to_lowercase()).collect(),
            gms: config.gms.iter().map(|e| e.to_lowercase()).collect(),
            allowed,
            ways,
            world_tokens: config.world_tokens,
            users: Arc::clone(&config.users),
            agent: agent(config.ca.as_deref())?,
            signing: EncodingKey::from_secret(secret).map_err(|e| unusable(&e))?,
            checking: DecodingKey::from_secret(secret).map_err(|e| unusable(&e))?,
            known,
            kept: Mutex::new(Kept::default()),
            failing: Mutex::default(),
        })
    }

    /// Whether an email is on the server's list of operators, or of GMs:
    /// those the operators' page cannot change (see The server's users in
    /// docs/server/signing-in.md).
    pub fn named(&self, email: Option<&str>) -> (bool, bool) {
        let email = email.map(str::to_lowercase);
        let on = |list: &BTreeSet<String>| email.as_ref().is_some_and(|e| list.contains(e));
        (on(&self.admins), on(&self.gms))
    }

    /// Whether the server keeps a list of GMs. With none, everyone is one.
    pub fn lists_gms(&self) -> bool {
        !self.gms.is_empty()
    }

    /// Holds requests to what an operator has just said of a user, at once.
    pub fn now_gm(&self, user: &str, gm: bool) {
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        if gm {
            known.standing.gms.insert(user.to_string());
        } else {
            known.standing.gms.remove(user);
        }
    }

    pub fn now_blocked(&self, user: &str, blocked: bool) {
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        if blocked {
            known.standing.blocked.insert(user.to_string());
        } else {
            known.standing.blocked.remove(user);
        }
    }

    /// Ends every session of `user` signed in at or before `at`, here at
    /// once; the users' store keeps it for the rest.
    pub fn now_ended(&self, user: &str, at: u64) {
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        let from = known
            .standing
            .sessions_from
            .entry(user.to_string())
            .or_insert(at);
        *from = (*from).max(at);
    }

    /// Whether the sessions of `user` signed in at `signed_at` have been
    /// ended. One from before sessions said when is ended with the rest.
    fn ended(known: &Known, user: &str, signed_at: Option<u64>) -> bool {
        known
            .standing
            .sessions_from
            .get(user)
            .is_some_and(|from| signed_at.is_none_or(|at| at <= *from))
    }

    pub fn now_removed(&self, user: &str) {
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        known.standing.gms.remove(user);
        known.removed.insert(user.to_string());
    }

    /// The ways in to offer, in order.
    pub fn ways(&self) -> &[Way] {
        &self.ways
    }

    /// Whether only those on the list may sign in.
    pub fn world_tokens(&self) -> bool {
        self.world_tokens
    }

    pub fn by_invitation(&self) -> bool {
        !self.allowed.is_empty()
    }

    pub fn users(&self) -> &dyn UserStore {
        self.users.as_ref()
    }

    /// Records a user again, as a session can outlast the record made when
    /// they signed in, e.g. if the database was restored.
    pub fn remember(&self, user: &User, now_ms: u64) -> Result<(), String> {
        self.users
            .save_user(&record_of(user), now_ms)
            .map_err(|e| e.0)
    }

    fn get<T: DeserializeOwned>(&self, url: &str, what: &str) -> Result<T, SignInError> {
        self.agent
            .get(url)
            .call()
            .map_err(|e| SignInError::Provider(format!("cannot read its {what}: {e}")))?
            .into_json()
            .map_err(|e| SignInError::Provider(format!("cannot read its {what}: {e}")))
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The provider's endpoints, kept for `PROVIDER_KEPT_MS`, so a change at
    /// the provider is seen within that.
    fn discover(&self, now_ms: u64) -> Result<Discovery, SignInError> {
        if let Some((found, at)) = &self.kept().discovery
            && fresh(*at, now_ms)
        {
            return Ok(found.clone());
        }
        let url = format!("{}/.well-known/openid-configuration", self.issuer);
        let found: Discovery = self.get(&url, "configuration")?;
        if found.issuer.trim_end_matches('/') == self.issuer {
            self.kept().discovery = Some((found.clone(), now_ms));
            Ok(found)
        } else {
            Err(SignInError::Provider(format!(
                "it says its issuer is `{}`, and this server was told `{}`",
                found.issuer, self.issuer
            )))
        }
    }

    /// Where to send the browser. The state and the PKCE challenge come
    /// from the client, which checks the one and keeps the verifier of the
    /// other, so a code is no use to anyone else who sees it.
    pub fn login_url(
        &self,
        redirect_uri: &str,
        state: &str,
        code_challenge: &str,
        connector: Option<&str>,
        now_ms: u64,
    ) -> Result<String, SignInError> {
        if !is_pkce(code_challenge) {
            return Err(SignInError::BadRequest(
                "`code_challenge` must be a PKCE S256 challenge: 43 characters of base64url".into(),
            ));
        }
        if state.is_empty() || state.len() > MAX_STATE {
            return Err(SignInError::BadRequest(format!(
                "`state` must be from 1 to {MAX_STATE} characters"
            )));
        }
        if let Some(connector) = connector
            && !self.ways.iter().any(|way| way.id == connector)
        {
            return Err(SignInError::BadRequest(format!(
                "this server does not offer signing in with `{connector}`"
            )));
        }
        let endpoint = self.discover(now_ms)?.authorization_endpoint;
        let mut query = form_urlencoded::Serializer::new(String::new());
        query
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPES)
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        if let Some(connector) = connector {
            query.append_pair("connector_id", connector);
        }
        let query = query.finish();
        let joiner = if endpoint.contains('?') { '&' } else { '?' };
        Ok(format!("{endpoint}{joiner}{query}"))
    }

    /// Asks the token endpoint, and checks who its answer says the user is.
    /// Gives them, and the provider's refresh token.
    fn tokens(
        &self,
        provider: &Discovery,
        form: &[(&str, &str)],
        now_ms: u64,
    ) -> Result<(Checked, Option<String>), SignInError> {
        let mut fields = vec![
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
        ];
        fields.extend_from_slice(form);
        let answer = match self.agent.post(&provider.token_endpoint).send_form(&fields) {
            Ok(answer) => answer,
            Err(ureq::Error::Status(status, answer)) => {
                let error = answer
                    .into_json::<serde_json::Value>()
                    .ok()
                    .and_then(|v| v["error"].as_str().map(String::from));
                return Err(if status < 500 {
                    SignInError::Refused(error.unwrap_or_else(|| format!("status {status}")))
                } else if let Some(error) = error {
                    SignInError::Failed(format!("it answered {status}, {error}"))
                } else {
                    SignInError::Provider(format!("it answered {status}"))
                });
            }
            Err(e) => return Err(SignInError::Provider(format!("cannot reach it: {e}"))),
        };
        let answer: TokenAnswer = answer
            .into_json()
            .map_err(|e| SignInError::Provider(format!("cannot read its answer: {e}")))?;
        let Some(id_token) = answer.id_token else {
            return Err(SignInError::Provider("it gave no ID token".into()));
        };
        let checked = self.check_id_token(provider, &id_token, now_ms)?;
        Ok((checked, answer.refresh_token))
    }

    /// A session for `checked`, signed in at `signed_at`, and this server's
    /// refresh token for the provider's.
    fn signed(
        &self,
        checked: Checked,
        refresh_token: Option<String>,
        signed_at: u64,
        now_ms: u64,
    ) -> Result<Signed, SignInError> {
        let refresh_token = match refresh_token {
            Some(provider) => Some(self.refresh_for(&checked.user, provider, signed_at, now_ms)?),
            None => None,
        };
        Ok(Signed {
            access_token: self.session_for(&checked, signed_at, now_ms)?,
            refresh_token,
            token_type: "Bearer",
            expires_in: SESSION_SECONDS,
            user: checked.user,
        })
    }

    fn refresh_for(
        &self,
        user: &User,
        provider: String,
        signed_at: u64,
        now_ms: u64,
    ) -> Result<String, SignInError> {
        let claims = RefreshClaims {
            iss: SESSION_ISSUER.into(),
            aud: REFRESH_AUDIENCE.into(),
            sub: user.id.clone(),
            signed_at,
            provider,
            exp: Some(now_ms / 1000 + REFRESH_SECONDS),
        };
        jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &self.signing)
            .map_err(|e| SignInError::Provider(format!("cannot make a refresh token: {e}")))
    }

    /// What this server's refresh token holds, if it is one.
    fn kept_refresh(&self, token: &str) -> Option<RefreshClaims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[SESSION_ISSUER]);
        validation.set_audience(&[REFRESH_AUDIENCE]);
        validation.set_required_spec_claims(&["iss", "aud", "sub"]);
        // Time comes from the server's clock, in `refresh`
        validation.validate_exp = false;
        jsonwebtoken::decode::<RefreshClaims>(token, &self.checking, &validation)
            .ok()
            .map(|data| data.claims)
    }

    pub fn exchange(
        &self,
        code: &str,
        code_verifier: &str,
        redirect_uri: &str,
        now_ms: u64,
    ) -> Result<Signed, SignInError> {
        if !is_pkce(code_verifier) {
            return Err(SignInError::BadRequest(
                "`code_verifier` must be the PKCE verifier the challenge was made from".into(),
            ));
        }
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", code_verifier),
            ("redirect_uri", redirect_uri),
        ];
        let (checked, refresh_token) = self.tokens(&self.discover(now_ms)?, &form, now_ms)?;
        self.users
            .save_user(&record_of(&checked.user), now_ms)
            .map_err(|e| SignInError::Store(e.0))?;
        if let Some(token) = &refresh_token {
            self.keep_token(&checked.user.id, token);
        }
        self.signed(checked, refresh_token, now_ms, now_ms)
    }

    /// Keeps the provider's token for every device of the user's. A failure
    /// is only reported: the device just signed in has it too.
    fn keep_token(&self, user: &str, token: &str) {
        if let Err(e) = self.users.keep_provider_token(user, token) {
            tracing::warn!("the provider's token for a user was not kept: {}", e.0);
        }
    }

    /// A new session for a refresh token.
    ///
    /// `refresh_token` is this server's, or the provider's own, as a client
    /// was given before this server kept when its user signed in. Either is
    /// refused once the user's sessions are ended, the provider's whenever
    /// they were.
    pub fn refresh(&self, refresh_token: &str, now_ms: u64) -> Result<Signed, SignInError> {
        let Some(kept) = self.kept_refresh(refresh_token) else {
            return self.refresh_with_the_providers(refresh_token, now_ms);
        };
        if kept.exp.is_some_and(|exp| exp <= now_ms / 1000) {
            return Err(SignInError::Refused(
                "this sign-in was not used for too long; sign in again".into(),
            ));
        }
        // Before the provider is asked, so a session which was ended does not
        // use up the token of those which were not. What another server ended
        // since this one last looked is seen as the answer is checked
        self.not_ended(&kept.sub, Some(kept.signed_at))?;
        // Kept for five minutes, and read before the turn, which it would
        // make longer
        let provider = self.discover(now_ms)?;
        let (checked, next) = self.renewed(&provider, &kept, now_ms)?;
        self.signed(checked, next, kept.signed_at, now_ms)
    }

    /// A refresh with the provider's own token, whose user is not known until
    /// the provider says.
    fn refresh_with_the_providers(&self, token: &str, now_ms: u64) -> Result<Signed, SignInError> {
        let provider = self.discover(now_ms)?;
        let (checked, next) = self.ask_to_renew(&provider, token, now_ms)?;
        self.not_ended(&checked.user.id, None)?;
        self.record_refreshed(&checked.user, now_ms);
        if let Some(next) = &next {
            self.keep_token(&checked.user.id, next);
        }
        self.signed(checked, next, now_ms, now_ms)
    }

    /// Who the provider says a user is now, and its next token for them.
    ///
    /// The provider may keep one token for each user, and gives each one use,
    /// so every device is renewed by the newest, from the users' store, and
    /// one at a time. The device's own is tried if that is refused, as the
    /// store may have been restored from a copy, or not written; and one
    /// which came to the store meanwhile, from signing in, is tried too.
    fn renewed(
        &self,
        provider: &Discovery,
        kept: &RefreshClaims,
        now_ms: u64,
    ) -> Result<(Checked, Option<String>), SignInError> {
        let mut tried: BTreeSet<String> = BTreeSet::new();
        let mut refused = None;
        loop {
            let turn = self.turn(&kept.sub, now_ms)?;
            let stored = turn.as_ref().and_then(|t| t.token.as_ref());
            let Some(token) = stored
                .into_iter()
                .chain([&kept.provider])
                .find(|token| !tried.contains(*token))
                .cloned()
            else {
                self.finish(&kept.sub, turn.as_ref(), None);
                // Tried once at least, so there is a refusal
                return Err(refused.unwrap_or(SignInError::Busy));
            };
            let answer = match self.ask_to_renew(provider, &token, now_ms) {
                Ok((checked, _)) if checked.user.id != kept.sub => Err(SignInError::Refused(
                    "that refresh token is not for the user the provider says it is".into(),
                )),
                answer => answer,
            };
            match answer {
                Ok((checked, next)) => {
                    let ended = self.not_ended(&kept.sub, Some(kept.signed_at));
                    // With no turn, the store could not be read, and waiting
                    // for it again could lose the answer
                    if turn.is_some() && ended.is_ok() {
                        self.record_refreshed(&checked.user, now_ms);
                    }
                    // A session found to have ended only now, on another
                    // server, has used up the token of the user's others,
                    // which are given the next. With none kept there are none
                    let others = ended.is_ok() || stored.is_some();
                    let keep = next.as_deref().filter(|_| others);
                    self.finish(&kept.sub, turn.as_ref(), keep);
                    ended?;
                    return Ok((checked, next));
                }
                Err(e) => {
                    self.finish(&kept.sub, turn.as_ref(), None);
                    if !matches!(e, SignInError::Refused(_)) {
                        return Err(e);
                    }
                    tried.insert(token);
                    refused.get_or_insert(e);
                }
            }
        }
    }

    /// The turn at renewing a user, once no other device of theirs has it, or
    /// none if the store cannot be read, which stops nobody being renewed: a
    /// device has a token of its own.
    fn turn(&self, user: &str, now_ms: u64) -> Result<Option<Turn>, SignInError> {
        let began = Instant::now();
        loop {
            let waited = began.elapsed();
            let now = now_ms.saturating_add(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX));
            let until = now.saturating_add(RENEWAL_TURN_MS);
            match self.users.claim_renewal(user, now, until) {
                Ok(RenewalTurn::Given(token)) => return Ok(Some(Turn { until, token })),
                Ok(RenewalTurn::Taken) if waited >= RENEWAL_WAIT => return Err(SignInError::Busy),
                Ok(RenewalTurn::Taken) => std::thread::sleep(RENEWAL_LOOK),
                Err(e) => {
                    tracing::warn!("the provider's token for a user could not be read: {}", e.0);
                    return Ok(None);
                }
            }
        }
    }

    /// Ends a turn, keeping the provider's `next` token for the user's other
    /// devices. A failure is only reported: the turn ends by itself, and the
    /// device renewed has the token.
    fn finish(&self, user: &str, turn: Option<&Turn>, next: Option<&str>) {
        let Some(turn) = turn else {
            return;
        };
        if let Err(e) = self
            .users
            .finish_renewal(user, turn.until, turn.token.as_deref(), next)
        {
            tracing::warn!("a renewal was not finished in the users' store: {}", e.0);
        }
    }

    /// Records a user as their session is refreshed. The provider gives each
    /// refresh token one use, so by now the client's is gone, and a failure
    /// is only reported: refusing would sign them out over something they
    /// can't fix, and the next sign-in or refresh records them.
    fn record_refreshed(&self, user: &User, now_ms: u64) {
        if let Err(e) = self.users.save_user(&record_of(user), now_ms) {
            tracing::warn!("a refresh did not record its user: {}", e.0);
        }
    }

    /// Refused if an operator blocked `user`.
    fn not_blocked(known: &Known, user: &str) -> Result<(), SignInError> {
        if known.standing.blocked.contains(user) {
            return Err(SignInError::Refused(
                "an operator of this server has stopped this account signing in. Ask whoever runs it"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Refused if the sessions of `user` signed in at `signed_at` were ended,
    /// or, which ends them too and is said first, `user` is blocked.
    fn not_ended(&self, user: &str, signed_at: Option<u64>) -> Result<(), SignInError> {
        let known = self.known.read().unwrap_or_else(PoisonError::into_inner);
        Self::not_blocked(&known, user)?;
        if Self::ended(&known, user, signed_at) {
            return Err(SignInError::Refused(
                "this session was ended, by signing out or by an operator of this server; sign in again"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Asks the provider to renew a sign-in by its own `token`. Who is
    /// blocked, and whose sessions ended, is read afresh here.
    fn ask_to_renew(
        &self,
        provider: &Discovery,
        token: &str,
        now_ms: u64,
    ) -> Result<(Checked, Option<String>), SignInError> {
        let form = [("grant_type", "refresh_token"), ("refresh_token", token)];
        let answer = self.tokens(provider, &form, now_ms);
        self.held_failing(token, answer, now_ms)
    }

    /// The provider's answer to a refresh with its `token`, where a failure
    /// it has gone on giving for `FAILING_MS` is a refusal: it is up, as it
    /// answers, and will not refresh this sign-in, e.g. as the user took
    /// their leave back at Google. Signing in again is then all that helps.
    fn held_failing<T>(
        &self,
        token: &str,
        answer: Result<T, SignInError>,
        now_ms: u64,
    ) -> Result<T, SignInError> {
        // Only an answer about the token itself says anything of it
        if matches!(answer, Err(SignInError::Provider(_))) {
            return answer;
        }
        let mut failing = self.failing.lock().unwrap_or_else(PoisonError::into_inner);
        failing.retain(|_, since| now_ms.saturating_sub(*since) < FAILING_KEPT_MS);
        let Err(SignInError::Failed(e)) = answer else {
            failing.remove(token);
            return answer;
        };
        let since = *failing.entry(token.to_string()).or_insert(now_ms);
        if now_ms.saturating_sub(since) < FAILING_MS {
            return Err(SignInError::Failed(e));
        }
        tracing::warn!("a sign-in the identity provider no longer refreshes was ended: {e}");
        Err(SignInError::Refused(
            "the identity provider no longer renews this sign-in; sign in again".into(),
        ))
    }

    /// Checks an ID token against the provider's keys. The algorithm must
    /// be one of the two asymmetric ones, whatever the token says, so a
    /// token cannot choose how it is checked.
    fn check_id_token(
        &self,
        provider: &Discovery,
        token: &str,
        now_ms: u64,
    ) -> Result<Checked, SignInError> {
        let refused = |e: &dyn std::fmt::Display| {
            SignInError::Provider(format!("its ID token is not good: {e}"))
        };
        let header = jsonwebtoken::decode_header(token).map_err(|e| refused(&e))?;
        if !matches!(header.alg, Algorithm::RS256 | Algorithm::ES256) {
            return Err(refused(&format!("{:?} is not allowed", header.alg)));
        }
        let kid = header.kid.ok_or_else(|| refused(&"it names no key"))?;
        let key = self.key(provider, &kid, now_ms)?;
        let key = DecodingKey::from_jwk(&key).map_err(|e| refused(&e))?;
        let mut validation = Validation::new(header.alg);
        validation.set_audience(std::slice::from_ref(&self.client_id));
        validation.set_issuer(std::slice::from_ref(&self.issuer));
        validation.set_required_spec_claims(&["exp", "sub", "iss", "aud"]);
        // Time comes from the server's clock, below.
        validation.validate_exp = false;
        let claims = jsonwebtoken::decode::<IdClaims>(token, &key, &validation)
            .map_err(|e| refused(&e))?
            .claims;
        if claims.exp.saturating_add(LEEWAY_SECONDS) <= now_ms / 1000 {
            return Err(refused(&"it has expired"));
        }
        if !self.allows(claims.email.as_deref(), claims.email_verified) {
            return Err(SignInError::Refused(format!(
                "this server is by invitation, and {} is not on its list. Ask whoever runs it to add you",
                claims.email.as_deref().unwrap_or("this account")
            )));
        }
        let admin = claims.email_verified
            && claims
                .email
                .as_ref()
                .is_some_and(|e| self.admins.contains(&e.to_lowercase()));
        let named_gm = claims.email_verified
            && claims
                .email
                .as_ref()
                .is_some_and(|e| self.gms.contains(&e.to_lowercase()));
        // Read afresh, as signing in is where a block is first met
        read_standing(self.users.as_ref(), &self.known);
        let known = self.known.read().unwrap_or_else(PoisonError::into_inner);
        Self::not_blocked(&known, &claims.sub)?;
        let gm =
            admin || self.gms.is_empty() || named_gm || known.standing.gms.contains(&claims.sub);
        Ok(Checked {
            user: User {
                id: claims.sub,
                email: claims.email,
                name: claims.name,
                admin,
                gm,
                named_gm,
            },
            verified: claims.email_verified,
        })
    }

    /// The provider's key `kid`, from the keys kept, or read again if they
    /// are old or do not have it, as a provider adds a key before it signs
    /// with it.
    fn key(
        &self,
        provider: &Discovery,
        kid: &str,
        now_ms: u64,
    ) -> Result<jsonwebtoken::jwk::Jwk, SignInError> {
        if let Some((keys, at)) = &self.kept().keys
            && fresh(*at, now_ms)
            && let Some(key) = keys.find(kid)
        {
            return Ok(key.clone());
        }
        let keys: JwkSet = self.get(&provider.jwks_uri, "keys")?;
        let found = keys.find(kid).cloned();
        self.kept().keys = Some((keys, now_ms));
        found.ok_or_else(|| {
            SignInError::Provider(format!(
                "its ID token is not good: it names the unknown key `{kid}`"
            ))
        })
    }

    /// Whether the list of who may sign in lets this user in. Only an email
    /// the provider has verified counts, as anyone can claim one.
    fn allows(&self, email: Option<&str>, verified: bool) -> bool {
        if self.allowed.is_empty() {
            return true;
        }
        let Some(email) = email.filter(|_| verified) else {
            return false;
        };
        let email = email.to_lowercase();
        self.allowed.contains(&email)
            || email
                .rfind('@')
                .is_some_and(|at| self.allowed.contains(&email[at..]))
    }

    fn session_for(
        &self,
        checked: &Checked,
        signed_at: u64,
        now_ms: u64,
    ) -> Result<String, SignInError> {
        let user = &checked.user;
        let claims = SessionClaims {
            iss: SESSION_ISSUER.into(),
            aud: SESSION_AUDIENCE.into(),
            sub: user.id.clone(),
            exp: now_ms / 1000 + SESSION_SECONDS,
            email: user.email.clone(),
            name: user.name.clone(),
            admin: user.admin,
            gm: user.gm,
            named_gm: Some(user.named_gm),
            verified: Some(checked.verified),
            signed_at: Some(signed_at),
        };
        jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &self.signing)
            .map_err(|e| SignInError::Provider(format!("cannot make a session: {e}")))
    }

    /// The user a session belongs to, if it is this server's, and has not
    /// run out.
    pub fn session(&self, token: &str, now_ms: u64) -> Option<User> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[SESSION_ISSUER]);
        validation.set_audience(&[SESSION_AUDIENCE]);
        validation.validate_exp = false;
        let claims = match jsonwebtoken::decode::<SessionClaims>(token, &self.checking, &validation)
        {
            Ok(data) => data.claims,
            // World tokens come this way too, and are not an error.
            Err(_) => return None,
        };
        if claims.exp <= now_ms / 1000 {
            return None;
        }
        // Held to what the operators say now, not when it was made
        let known = self.known.read().unwrap_or_else(PoisonError::into_inner);
        if known.standing.blocked.contains(&claims.sub)
            || known.removed.contains(&claims.sub)
            || Self::ended(&known, &claims.sub, claims.signed_at)
        {
            return None;
        }
        // and to the server's lists now, as a restart may have changed them.
        // A session from before said whether its email was verified passed
        // the list of who may sign in as it was made, within the hour
        if claims
            .verified
            .is_some_and(|verified| !self.allows(claims.email.as_deref(), verified))
        {
            return None;
        }
        let email = claims.email.as_deref().map(str::to_lowercase);
        let listed = |list: &BTreeSet<String>| email.as_ref().is_some_and(|e| list.contains(e));
        // Each was given only for a verified email on its list
        let admin = claims.admin && listed(&self.admins);
        let named_gm = claims.named_gm.unwrap_or(claims.gm) && listed(&self.gms);
        let gm =
            named_gm || admin || self.gms.is_empty() || known.standing.gms.contains(&claims.sub);
        Some(User {
            id: claims.sub,
            email: claims.email,
            name: claims.name,
            admin,
            gm,
            named_gm,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{is_pkce, is_safe_issuer};

    #[test]
    fn plain_http_is_for_this_computer_only() {
        assert!(is_safe_issuer("https://dex.example.org/dex"));
        assert!(is_safe_issuer("http://localhost:5556/dex"));
        assert!(is_safe_issuer("http://127.0.0.1:5556/dex"));
        assert!(!is_safe_issuer("http://dex.example.org/dex"));
        assert!(!is_safe_issuer("http://localhost.example.org/dex"));
        assert!(!is_safe_issuer("http://127.0.0.1.example.org/dex"));
    }

    #[test]
    fn pkce_values_are_in_form() {
        assert!(is_pkce(&"a".repeat(43)));
        assert!(is_pkce(&"a-._~".repeat(20)));
        assert!(!is_pkce(&"a".repeat(42)));
        assert!(!is_pkce(&"a".repeat(129)));
        assert!(!is_pkce(&format!("{}&x=y", "a".repeat(43))));
    }
}
