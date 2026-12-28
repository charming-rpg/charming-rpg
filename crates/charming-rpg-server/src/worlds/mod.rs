//! The worlds a server offers: world files in one directory, made from the
//! game systems and scenarios in a content directory (see Worlds on the server in
//! docs/server/api-server.md). Each world is reached through its worker.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use charming_rpg_dsl::dice::Sides;
use charming_rpg_dsl::model::{GameDefinition, GmMode};
use charming_rpg_engine::chances::{Chances, DiceTable, Part, Uncountable};
use charming_rpg_engine::storage::Clock;
use charming_rpg_engine::{Game, GameError};
use charming_rpg_storage::{Role, SqliteStorage, UserStore, UsersError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore, broadcast, watch};

use crate::discord::{Discord, DiscordPosting, Finished};
use crate::notices::{Notice, UserNotice, notice_since};
use crate::safety::Safety;
use crate::secrets::{self, SecretKey};
use crate::serve::Tls;
use crate::served::{FilesConfig, Served};
use crate::signin::{OidcConfig, SignIn, User};
use crate::worker::{OnPart, Opener, Worker, WorkerError};

mod carried;
mod content;
mod gm_layers;
mod members;
mod picture_work;
mod published;
mod tilesets;
mod tokens;

use content::unmatched_system;
pub use content::{
    CheckReport, Content, ContentGraph, CreationRules, DESIGN_BYTES, DESIGN_FILE_BYTES,
    DESIGN_FILES, LayerIds, MOST_CREATION_RULES, Problem, ScenarioInfo, SystemInfo,
    design_files_problem, design_path_problem, is_layer_design,
};
pub use picture_work::PictureWork;
pub use tilesets::{PictureStamps, SMALL as SMALL_PICTURES};
pub use tokens::Tokens;

/// How many designs are checked at once, in the whole server (see Limits in
/// docs/server/api-server.md).
pub const DESIGN_CHECKS_AT_ONCE: usize = 4;

/// The shortest server token, as for the session secret, so it cannot be
/// guessed.
pub const MIN_SERVER_TOKEN: usize = 32;

/// How many sign-ins wait for the identity provider at once, in the whole
/// server (see Limits in docs/server/api-server.md).
pub const SIGN_INS_AT_ONCE: usize = 8;

/// How many notices a subscriber may fall behind before it is sent one
/// notice of everything it missed instead.
pub const NOTICE_BUFFER: usize = 64;

/// Makes the clock for each world, so tests can fix the time.
pub type ClockFactory = Arc<dyn Fn() -> Box<dyn Clock> + Send + Sync>;

pub struct Config {
    /// Holds `systems/<name>` and `scenarios/<name>`, as `content/` does.
    pub content: PathBuf,
    /// Holds the world files, one `<id>.db` per world.
    pub worlds: PathBuf,
    /// How long an open world waits for requests before it is closed.
    /// `None` keeps worlds open.
    pub idle: Option<Duration>,
    pub clock: ClockFactory,
    /// The server's own token, which creating and listing worlds then need
    /// (see Tokens on the server in docs/server/api-server.md). `None` lets anyone who can reach
    /// the server create worlds.
    pub server_token: Option<String>,
    /// Signing in with an identity provider (see Signing in in docs/server/signing-in.md). `None` leaves
    /// tokens as the only way in.
    pub oidc: Option<OidcConfig>,
    /// Serves HTTPS, for `serve`. `None` serves plain HTTP.
    pub tls: Option<Tls>,
    /// Whether worlds post to Discord (see Discord in docs/server/api-server.md).
    pub discord: DiscordPosting,
    /// Where files of pictures and sounds are kept and served from (see
    /// Assets in a world in docs/server/api-server.md).
    pub files: FilesConfig,
    /// What one user may take of the server, and its connections (see
    /// Limits for those signed in in docs/server/api-server.md).
    pub limits: crate::quotas::Limits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldError {
    /// A world, game system or scenario name which cannot be used.
    BadName {
        what: &'static str,
        name: String,
    },
    NoWorld(String),
    /// A world whose file is of another layout than this version of
    /// Charming reads, so it cannot be opened (see Old worlds in docs/engine/worlds.md).
    OtherLayout(String),
    /// A world whose file another program has open, e.g. `charming-rpg play`,
    /// which holds it alone (see Role of the Database in docs/engine/worlds.md).
    InUse(String),
    /// A world whose file is damaged, as SQLite finds it, which is not
    /// opened (see Backing up in docs/server/stack.md).
    Damaged(String),
    WorldExists(String),
    /// A game system or scenario which is not in the content directory.
    NoContent {
        what: &'static str,
        name: String,
    },
    /// The game system or scenario has errors, as `charming-rpg check` reports
    /// them.
    Content(String),
    Storage(String),
    Worker(WorkerError),
    /// A world with no tokens, e.g. one made by `charming-rpg new`.
    NoTokens(String),
    /// The users' database failed.
    Users(String),
    /// The creator of a world stays a member of it.
    Creator(String),
    /// Signing in, or the server's token, is set up in a way which cannot
    /// work.
    SignIn(String),
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorldError::BadName { what, name } => write!(
                f,
                "`{name}` cannot be a {what} name: use lower case letters, digits, `_` and `-`, up to {MAX_NAME} characters"
            ),
            // A world has no name but its id, which no one reads
            WorldError::NoWorld(_) => f.write_str(
                "this world is not here any more: the GM may have removed it, or it was never made",
            ),
            WorldError::OtherLayout(id) => write!(
                f,
                "world `{id}` was made by a different version of Charming, which this one cannot open; remove it and make it again"
            ),
            WorldError::InUse(id) => write!(
                f,
                "world `{id}` is open in another program, such as `charming-rpg play` or another server; close it there, and try again"
            ),
            WorldError::Damaged(id) => write!(
                f,
                "world `{id}`'s file is damaged, so it is not opened, and nothing is written to it; the server's operator can restore it from a backup"
            ),
            WorldError::WorldExists(id) => {
                write!(f, "there is already a world `{id}`; choose another name")
            }
            // A GM's own house rules are theirs, not the server's
            WorldError::NoContent {
                what: "layer",
                name,
            } => write!(
                f,
                "there are no house rules `{name}` on this server, nor among your designs"
            ),
            WorldError::NoContent { what, name } => {
                write!(f, "there is no {what} `{name}` in the content directory")
            }
            WorldError::Content(e) => f.write_str(e),
            WorldError::Storage(e) => f.write_str(e),
            WorldError::Worker(e) => e.fmt(f),
            WorldError::NoTokens(id) => write!(
                f,
                "world `{id}` has no tokens, so it cannot be played through the server; the server's operator can make them with `POST /api/v1/worlds/{id}/tokens`"
            ),
            WorldError::Users(e) => write!(f, "the users' database failed: {e}"),
            WorldError::Creator(id) => write!(
                f,
                "the creator of world `{id}` stays a member; to end it, remove the world"
            ),
            WorldError::SignIn(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for WorldError {}

impl From<UsersError> for WorldError {
    fn from(e: UsersError) -> Self {
        WorldError::Users(e.0)
    }
}

impl From<WorkerError> for WorldError {
    fn from(e: WorkerError) -> Self {
        WorldError::Worker(e)
    }
}

const MAX_NAME: usize = 64;

/// How long an invitation lasts: a week, in milliseconds.
pub const INVITE_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Names become file and directory names, so they are kept plain.
pub(crate) fn check_name(what: &'static str, name: &str) -> Result<(), WorldError> {
    let plain = name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if plain && !name.is_empty() && name.len() <= MAX_NAME {
        Ok(())
    } else {
        Err(WorldError::BadName {
            what,
            name: name.into(),
        })
    }
}

/// How long a world's name may be, in characters.
pub const MAX_TITLE: usize = 60;

/// A world's name as it is kept: with the spaces at its ends taken off, and
/// else as its GM wrote it, or why it cannot be kept. The id stays what is
/// in a URL, so a name may be any text a person reads on a page, but for
/// line breaks and other control characters.
pub fn check_title(title: &str) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(
            "a world's name cannot be empty: give it a few words, e.g. `Friday at the Field`"
                .into(),
        );
    }
    let length = title.chars().count();
    if length > MAX_TITLE {
        return Err(format!(
            "a world's name is up to {MAX_TITLE} characters, and this one is {length}: shorten it"
        ));
    }
    if let Some(bad) = title.chars().find(|c| c.is_control()) {
        let said = if bad == '\n' || bad == '\r' {
            "a line break".to_string()
        } else {
            format!("the control character U+{:04X}", u32::from(bad))
        };
        return Err(format!(
            "a world's name is one line of plain text, and this one has {said}: take it out"
        ));
    }
    Ok(title.to_string())
}

pub struct Worlds {
    config: Config,
    /// The worlds used since the server started. A worker has no thread
    /// while its world is closed. Held only to look in the map, so one
    /// world's slow work holds up no other world.
    workers: Mutex<BTreeMap<String, Worker<SqliteStorage>>>,
    /// Held while a world is made, removed, opened or has its tokens
    /// replaced, so nothing opens it meanwhile.
    lifecycles: Mutex<BTreeMap<String, Arc<Mutex<()>>>>,
    /// Where each world's notices are sent, for its subscribers.
    notices: Mutex<BTreeMap<String, broadcast::Sender<Notice>>>,
    /// Where each user's own notices are sent, for the streams they have
    /// open, which are kept only while one is (see `subscribe_user`).
    user_notices: Mutex<BTreeMap<String, broadcast::Sender<UserNotice>>>,
    sign_in: Option<SignIn>,
    /// Held while a world's members are changed, so no change is lost.
    members: Mutex<()>,
    /// Each world's roles and seats, read from the users' store once and
    /// kept, let go of as this server changes a member (see `Worlds::held`).
    held: Mutex<members::Kept>,
    /// When each person last pinged, by world and who they are.
    pings: Mutex<BTreeMap<String, VecDeque<Instant>>>,
    /// When each person last sent what their page measured.
    measures: Mutex<BTreeMap<String, VecDeque<Instant>>>,
    /// When each user last made a world, an archive's worth or a library
    /// character.
    makes: Mutex<BTreeMap<String, VecDeque<Instant>>>,
    /// The event streams each user has open.
    streams: Arc<crate::quotas::Streams>,
    /// Who has a stream open on each world now, in memory.
    pub(crate) presence: Arc<crate::presence::Presence>,
    /// Each game system loaded for drafts, with a stamp of its files, so a
    /// request reads and checks it again only when a file has changed.
    systems: Mutex<BTreeMap<String, (content::FilesStamp, Arc<GameDefinition>)>>,
    /// Held while a game system for drafts is loaded, so requests which
    /// arrive together, as a page's do, wait for the one load rather than
    /// each loading it again.
    systems_loading: Mutex<()>,
    /// What the browser's module is sent of each game system, with its
    /// Content Layers, made once for the definitions kept in `systems`.
    creation_rules: Mutex<Vec<Arc<content::CreationRules>>>,
    /// Each game system and scenario loaded for its graph, kept as
    /// `systems` is (see The graph in MVP44.md).
    graphs: Mutex<content::Graphs>,
    /// Each design loaded for the editor, by its owner, id and revision,
    /// the newest last (see `Worlds::design_graph`).
    design_graphs: Mutex<content::DesignGraphs>,
    /// What each design holds of its own, for the GM page, by owner, id and
    /// revision (see `Worlds::design_things`).
    design_things: Mutex<content::DesignThings>,
    /// How many designs have been loaded, graph and all, since the server
    /// started (see `Worlds::design_loads`).
    design_loads: AtomicUsize,
    /// Pools counted, the newest last, by their notation and the faces of
    /// the dice they name (see The dice pool builder in MVP44.md).
    chances: Mutex<VecDeque<(String, Arc<Chances>)>>,
    /// The decoding and cutting of pictures, limited.
    pictures: PictureWork,
    /// Turns to check a design, `DESIGN_CHECKS_AT_ONCE` at once.
    design_checks: Arc<Semaphore>,
    /// Turns to wait for the identity provider, `SIGN_INS_AT_ONCE` at once.
    sign_ins: Arc<Semaphore>,
    /// The list of content, with a stamp of the directories it was read
    /// from, so a request reads them again only when a file has changed.
    listing: Mutex<Option<(content::FilesStamp, Content)>>,
    /// Held while the list of content is made, as `systems_loading` is.
    listing_made: Mutex<()>,
    /// The worlds which could not be opened when last tried, which a list of
    /// worlds says (see `Worlds::glimpse`).
    unopened: Mutex<BTreeSet<String>>,
    /// The names of each world's scenario and game system, with the hash of
    /// the definitions they were read from, which take time to unpack.
    scenario_names: Mutex<BTreeMap<String, (String, charming_rpg_storage::Named)>>,
    /// The tile sets, with a stamp of their folder and of each picture (see
    /// Tile sets in docs/dsl/maps.md).
    tilesets: Mutex<Option<tilesets::KeptTilesets>>,
    /// The game systems in directories whose names could not be their ids,
    /// by id, kept as `listing` is.
    unplain: Mutex<Option<(content::FilesStamp, BTreeMap<String, PathBuf>)>>,
    /// How many times the content directory has been read to list it or to
    /// find a game system, for tests of the above.
    content_reads: AtomicU64,
    /// How many times a game system's files have been read and checked,
    /// alone or with a scenario, to list the content or for drafts, for
    /// tests that they are not read again when they are kept.
    definitions_read: AtomicU64,
    /// Whether the server is stopping: it takes no new requests, and event
    /// streams end (see `charming-rpg serve` in docs/server/command-line.md).
    stopping: watch::Sender<bool>,
    /// Its worlds are closed for good, as the server stops (see
    /// `shut_down`).
    shut: AtomicBool,
    /// How long a request waits for a world's answer, in milliseconds.
    world_time_ms: AtomicU64,
    /// Each world's links to Discord, and its posters.
    discord: Discord,
    /// Each world's lines and veils, and the signals its GM has not seen
    /// (see Safety tools in docs/server/api-server.md).
    safety: Safety,
    /// The file store, and how its files are served.
    served: Arc<Served>,
    /// Who has the page's sound on, by world, and when they last said so
    /// (see Assets in a world in docs/server/api-server.md).
    listening: Mutex<BTreeMap<String, Heard>>,
}

/// Who has said whether their sound is on, by name: what they said, and
/// when.
type Heard = BTreeMap<String, (bool, Instant)>;

/// How long a page's word that its sound is on or off holds.
const LISTENING_HOLDS: Duration = Duration::from_secs(120);

/// What a pool's chances depend on: its notation, each declared die it
/// names with its faces, and the order of the game's symbols.
fn chances_key(parts: &[Part], table: &DiceTable) -> String {
    let mut key = String::new();
    for p in parts {
        key.push_str(if p.negative { "-" } else { "+" });
        key.push_str(&p.dice.to_string());
        key.push(';');
    }
    for p in parts {
        for t in &p.dice.terms {
            if let Sides::Named(name) = &t.sides {
                let faces = table.dice.get(name);
                let _ = write!(
                    key,
                    "{name}={};",
                    serde_json::to_string(&faces).unwrap_or_default()
                );
            }
        }
    }
    key.push_str(&table.symbols.join(","));
    key
}

/// How many counted pools the server keeps.
const CHANCES_KEPT: usize = 256;

/// How many pings one person may send in a second.
const PINGS_A_SECOND: usize = 2;

/// How many batches of what their page measured one person may send in a
/// minute: the page sends one every 30 seconds at most, and as it is put out
/// of sight, from each browser.
pub(crate) const MEASURES_A_MINUTE: usize = 30;

/// The most batches of measures a minute from all the pages which send no
/// token, on a server which needs none, each page counted apart by its own
/// id as well (see What the page sends in docs/server/api-server.md).
pub(crate) const MEASURES_FROM_ANYONE_A_MINUTE: usize = 600;

impl Worlds {
    /// Makes the worlds directory if it is missing.
    pub fn new(config: Config) -> Result<Self, WorldError> {
        if let Some(token) = &config.server_token
            && token.len() < MIN_SERVER_TOKEN
        {
            return Err(WorldError::SignIn(format!(
                "the server's token must be {MIN_SERVER_TOKEN} characters or more, e.g. the output of `openssl rand -hex 32`"
            )));
        }
        let sign_in = config
            .oidc
            .as_ref()
            .map(SignIn::new)
            .transpose()
            .map_err(WorldError::SignIn)?;
        std::fs::create_dir_all(&config.worlds).map_err(|e| {
            WorldError::Storage(format!(
                "cannot make the worlds directory {}: {e}",
                config.worlds.display()
            ))
        })?;
        let served =
            Served::new(config.files.clone(), &config.worlds).map_err(WorldError::Storage)?;
        let secrets =
            SecretKey::kept(&config.worlds.join(secrets::KEY_FILE)).map_err(WorldError::Storage)?;
        let discord = Discord::new(
            &config.discord,
            config.worlds.clone(),
            Arc::clone(&config.clock),
            Arc::new(secrets),
        );
        let safety = Safety::new(config.worlds.clone());
        let worlds = Worlds {
            config,
            workers: Mutex::new(BTreeMap::new()),
            lifecycles: Mutex::new(BTreeMap::new()),
            notices: Mutex::new(BTreeMap::new()),
            user_notices: Mutex::new(BTreeMap::new()),
            sign_in,
            members: Mutex::new(()),
            held: Mutex::default(),
            pings: Mutex::new(BTreeMap::new()),
            measures: Mutex::new(BTreeMap::new()),
            makes: Mutex::new(BTreeMap::new()),
            streams: Arc::default(),
            presence: Arc::default(),
            systems: Mutex::new(BTreeMap::new()),
            systems_loading: Mutex::new(()),
            creation_rules: Mutex::new(Vec::new()),
            graphs: Mutex::new(BTreeMap::new()),
            design_graphs: Mutex::new(Vec::new()),
            design_things: Mutex::new(BTreeMap::new()),
            design_loads: AtomicUsize::new(0),
            chances: Mutex::new(VecDeque::new()),
            pictures: PictureWork::new(),
            design_checks: Arc::new(Semaphore::new(DESIGN_CHECKS_AT_ONCE)),
            sign_ins: Arc::new(Semaphore::new(SIGN_INS_AT_ONCE)),
            listing: Mutex::new(None),
            listing_made: Mutex::new(()),
            unopened: Mutex::new(BTreeSet::new()),
            scenario_names: Mutex::new(BTreeMap::new()),
            tilesets: Mutex::new(None),
            unplain: Mutex::new(None),
            content_reads: AtomicU64::new(0),
            definitions_read: AtomicU64::new(0),
            stopping: watch::channel(false).0,
            shut: AtomicBool::new(false),
            world_time_ms: AtomicU64::new(30_000),
            discord,
            safety,
            served: Arc::new(served),
            listening: Mutex::new(BTreeMap::new()),
        };
        worlds.import_members()?;
        Ok(worlds)
    }

    /// A turn to check a design, held until it is dropped, or `None` when
    /// `DESIGN_CHECKS_AT_ONCE` are being checked. A check cannot be stopped
    /// once it has begun, so its turn is held by the thread doing it, until
    /// it is done, and not by whoever waits for its answer.
    pub fn try_design_check(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.design_checks).try_acquire_owned().ok()
    }

    /// A turn to wait for the identity provider, held by the thread which
    /// waits, or `None` when `SIGN_INS_AT_ONCE` are waiting.
    pub fn sign_in_turn(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.sign_ins).try_acquire_owned().ok()
    }

    /// The limits on decoding and cutting pictures.
    pub fn picture_work(&self) -> &PictureWork {
        &self.pictures
    }

    /// A pool's chances, counted once and kept: the same pool, of dice with
    /// the same faces, is counted again only when it has been passed over
    /// for `CHANCES_KEPT` others. Counting can take a second, so it is done
    /// on a blocking thread, and the cache is not held meanwhile.
    pub fn chances(&self, parts: &[Part], table: &DiceTable) -> Result<Arc<Chances>, Uncountable> {
        let key = chances_key(parts, table);
        let lock = || self.chances.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, kept)) = lock().iter().find(|(k, _)| *k == key) {
            return Ok(Arc::clone(kept));
        }
        let counted = Arc::new(Chances::of_table(parts, table)?);
        let mut kept = lock();
        if !kept.iter().any(|(k, _)| *k == key) {
            kept.push_back((key, Arc::clone(&counted)));
            while kept.len() > CHANCES_KEPT {
                kept.pop_front();
            }
        }
        Ok(counted)
    }

    pub fn sign_in(&self) -> Option<&SignIn> {
        self.sign_in.as_ref()
    }

    /// The file store, and how its files are served.
    pub fn served(&self) -> &Arc<Served> {
        &self.served
    }

    /// Keeps whether `who` has the page's sound on in `world`, and says
    /// whether that is news: one not heard of, or who has changed.
    pub fn listen(&self, world: &str, who: &str, on: bool) -> bool {
        let mut all = self
            .listening
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        // Those not heard from lately are forgotten, in every world
        for heard in all.values_mut() {
            heard.retain(|_, (_, at)| now.duration_since(*at) < LISTENING_HOLDS);
        }
        all.retain(|_, heard| !heard.is_empty());
        let had = all
            .entry(world.to_string())
            .or_default()
            .insert(who.to_string(), (on, now));
        had.is_none_or(|(was, _)| was != on)
    }

    /// Who has said lately whether their sound is on in `world`, by name.
    pub fn listening(&self, world: &str) -> Vec<(String, bool)> {
        let all = self
            .listening
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        all.get(world)
            .map(|heard| {
                heard
                    .iter()
                    .filter(|(_, (_, at))| now.duration_since(*at) < LISTENING_HOLDS)
                    .map(|(who, (on, _))| (who.clone(), *on))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The worlds' links to Discord.
    pub fn discord(&self) -> &Discord {
        &self.discord
    }

    /// The worlds' lines and veils, and their signals.
    pub fn safety(&self) -> &Safety {
        &self.safety
    }

    /// How long a request waits for a world's answer: 30 seconds.
    pub fn world_time(&self) -> Duration {
        Duration::from_millis(self.world_time_ms.load(Ordering::Relaxed))
    }

    /// Changes `world_time`, for tests which hold a world past it.
    pub fn set_world_time(&self, time: Duration) {
        let ms = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        self.world_time_ms.store(ms, Ordering::Relaxed);
    }

    /// Milliseconds since the Unix epoch.
    pub fn now(&self) -> u64 {
        (self.config.clock)().now()
    }

    /// A world of `defs` in memory, which is never kept: for the encounter
    /// builder to draw a design's maps and weigh its fights (see The
    /// builder in MVP44.md).
    pub fn in_memory(
        &self,
        defs: GameDefinition,
    ) -> Result<Game<charming_rpg_engine::storage::MemoryStorage>, WorldError> {
        Game::create_seeded(
            defs,
            charming_rpg_engine::storage::MemoryStorage::default(),
            (self.config.clock)(),
            0,
        )
        .map_err(|e| WorldError::Content(e.to_string()))
    }

    /// A world made from `defs` in memory, on a storage of the kind a world
    /// has, which is thrown away: for the workshop's map tools to make an
    /// edit in, as a world would, with nothing kept but what the caller takes
    /// out of it (see Drawing a design's maps in docs/page/gm-screen.md).
    pub fn scratch_world(&self, defs: GameDefinition) -> Result<Game<SqliteStorage>, WorldError> {
        let storage = SqliteStorage::in_memory().map_err(|e| WorldError::Content(e.to_string()))?;
        Game::create_seeded(defs, storage, (self.config.clock)(), 0)
            .map_err(|e| WorldError::Content(e.to_string()))
    }

    /// The signed-in user `token` belongs to, if it is a session which is
    /// still good.
    pub fn session(&self, token: &str) -> Option<User> {
        self.sign_in.as_ref()?.session(token, self.now())
    }

    /// The users' store, on a server with sign-in, which alone has members.
    fn users(&self) -> Option<&dyn UserStore> {
        self.sign_in.as_ref().map(SignIn::users)
    }

    fn path(&self, id: &str) -> PathBuf {
        self.config.worlds.join(format!("{id}.db"))
    }

    /// The file the answers to requests sent again are kept in, beside the
    /// worlds (see Requests sent again in docs/API.md).
    pub(crate) fn kept_answers_file(&self) -> PathBuf {
        self.config.worlds.join(crate::api::KEPT_FILE)
    }

    /// An error unless world `id` exists.
    pub fn exists(&self, id: &str) -> Result<(), WorldError> {
        check_name("world", id)?;
        if self.path(id).exists() {
            Ok(())
        } else {
            Err(WorldError::NoWorld(id.into()))
        }
    }

    /// A worker which resumes the world from its file.
    /// What to hold while world `id` is made, removed or opened.
    pub(super) fn lifecycle(&self, id: &str) -> Arc<Mutex<()>> {
        let mut all = self
            .lifecycles
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(all.entry(id.into()).or_default())
    }

    fn worker(&self, id: &str, path: PathBuf) -> Worker<SqliteStorage> {
        let clock = Arc::clone(&self.config.clock);
        let open: Opener<SqliteStorage> = Arc::new(move || {
            let storage = SqliteStorage::open_file(&path).map_err(GameError::Read)?;
            Game::resume(storage, clock())
        });
        // Each part of a stretch of time passing in parts is told as a
        // request's change is (see Time passing in docs/engine/time.md)
        let notices = self.sender(id);
        let named = id.to_string();
        let on_part: OnPart<SqliteStorage> = Arc::new(move |g, before| {
            if g.last_entry() != before {
                // Nobody may be listening, which is fine.
                let _ = notices.send(notice_since(g, &named, before));
            }
        });
        let worker = Worker::new(open, self.config.idle, Some(on_part)).named(id);
        // Made after the server shut its worlds: it never opens one
        if self.shut.load(Ordering::SeqCst) {
            worker.shut();
        }
        worker
    }

    /// Creates world `id` from a game system and scenario in the content
    /// directory, with a chosen seed or one from the clock, and opens it.
    /// Gives its tokens, which are not kept, so cannot be shown again.
    pub fn create(
        &self,
        id: &str,
        system: &str,
        scenario: &str,
        seed: Option<u64>,
    ) -> Result<Tokens, WorldError> {
        self.create_for(id, system, scenario, seed, None, None)
    }

    /// As `create`, with the signed-in user who asked, if any, as its GM,
    /// or as a player where `role` says so, or by default with an automatic
    /// GM (see A world with an automatic GM in docs/server/roles.md).
    pub fn create_for(
        &self,
        id: &str,
        system: &str,
        scenario: &str,
        seed: Option<u64>,
        creator: Option<&User>,
        role: Option<Role>,
    ) -> Result<Tokens, WorldError> {
        let none = LayerIds::default();
        self.create_layered(id, system, scenario, &none, seed, creator, role)
    }

    /// As `create_for`, with Content Layers under and over the scenario, by
    /// their ids in the server's `layers` folder (see Content Layers in
    /// DSL.md).
    #[allow(clippy::too_many_arguments)]
    pub fn create_layered(
        &self,
        id: &str,
        system: &str,
        scenario: &str,
        layers: &LayerIds,
        seed: Option<u64>,
        creator: Option<&User>,
        role: Option<Role>,
    ) -> Result<Tokens, WorldError> {
        self.create_titled(id, system, scenario, layers, seed, creator, role, None)
    }

    /// As `create_layered`, with the name its GM gave the world, which is
    /// the scenario's title where there is none (see A world's name in
    /// SERVER.md). `title` is as `check_title` returns it.
    #[allow(clippy::too_many_arguments)]
    pub fn create_titled(
        &self,
        id: &str,
        system: &str,
        scenario: &str,
        layers: &LayerIds,
        seed: Option<u64>,
        creator: Option<&User>,
        role: Option<Role>,
        title: Option<&str>,
    ) -> Result<Tokens, WorldError> {
        check_name("world", id)?;
        let name = system;
        let scenario_id = scenario;
        let system = self.content_dir("game system", "systems", system)?;
        let scenario = self.content_dir("scenario", "scenarios", scenario)?;
        // A game system and scenario kept loaded (see `graph`) take no time
        // to find, and others are loaded and kept, in a `load content` within it
        let content = tracing::info_span!("world content").entered();
        let kept = (layers.under.is_empty() && layers.over.is_empty())
            .then(|| self.kept_game(name, scenario_id))
            .flatten();
        let defs = match kept {
            Some(defs) => defs,
            None => {
                let dirs = self.layer_dirs(layers)?;
                charming_rpg_dsl::load_game_with(&system, &scenario, &dirs)
                    .map_err(|f| WorldError::Content(f.render()))?
            }
        };
        drop(content);
        if defs.system.id != name {
            return Err(WorldError::Content(unmatched_system(name, &defs.system.id)));
        }
        self.create_with_title(id, defs, seed, creator, role, Some(scenario), title)
    }

    /// Creates world `id` from definitions already loaded, e.g. a design's
    /// (see Play-testing in MVP44.md), as `create_for` does. Pictures are
    /// stored from `pictures_from`, a scenario's directory, if there is one.
    pub fn create_with(
        &self,
        id: &str,
        defs: GameDefinition,
        seed: Option<u64>,
        creator: Option<&User>,
        role: Option<Role>,
        pictures_from: Option<PathBuf>,
    ) -> Result<Tokens, WorldError> {
        self.create_with_title(id, defs, seed, creator, role, pictures_from, None)
    }

    /// As `create_with`, named `title` (as `check_title` returns it) in place
    /// of the scenario's name: a test world is named by its id, as the
    /// workshop lists it, "the-old-mill-test-1".
    #[allow(clippy::too_many_arguments)]
    pub fn create_with_title(
        &self,
        id: &str,
        defs: GameDefinition,
        seed: Option<u64>,
        creator: Option<&User>,
        role: Option<Role>,
        pictures_from: Option<PathBuf>,
        title: Option<&str>,
    ) -> Result<Tokens, WorldError> {
        check_name("world", id)?;
        // Named as its GM says, else for its scenario, kept to the length a
        // name may be
        let title = title.map_or_else(
            || {
                defs.scenario
                    .name
                    .chars()
                    .take(MAX_TITLE)
                    .collect::<String>()
            },
            str::to_string,
        );
        // With no GM at the table, its creator is one of the players, unless
        // they choose to run it. A world with a human GM needs its creator as
        // that GM, as only a GM can invite another.
        if defs.scenario.gm == GmMode::Manual && role == Some(Role::Player) {
            return Err(WorldError::Content(format!(
                "{} has a GM, who runs it, so its creator is its GM: only a GM can invite another. Create it as its GM, and invite the players",
                defs.scenario.name
            )));
        }
        let creator_role = role.unwrap_or(match defs.scenario.gm {
            GmMode::Auto => Role::Player,
            GmMode::Manual => Role::Gm,
        });
        let path = self.path(id);
        let lifecycle = self.lifecycle(id);
        let _lifecycle = lifecycle.lock().unwrap_or_else(PoisonError::into_inner);
        if path.exists() {
            return Err(WorldError::WorldExists(id.into()));
        }
        let room = tracing::info_span!("world room").entered();
        self.make_room(id, creator.map(|user| (user, creator_role)))?;
        let tokens = self.write_tokens(id)?;
        drop(room);
        let worker = self.worker(id, path.clone());
        let clock = Arc::clone(&self.config.clock);
        let store = Arc::clone(self.served.store());
        let now = self.now();
        let started = worker.start(move || {
            let storage = SqliteStorage::create_file(&path)?;
            let game = match seed {
                Some(seed) => Game::create_seeded(defs, storage, clock(), seed),
                None => Game::create(defs, storage, clock()),
            }?;
            game.storage().set_name(&title)?;
            if let Some(scenario) = &pictures_from {
                crate::pictures::store_from_scenario(&game, store.as_ref(), scenario, now);
            }
            Ok(game)
        });
        if let Err(e) = started {
            self.undo_making(id, "made");
            return Err(e.into());
        }
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.into(), worker);
        Ok(tokens)
    }

    /// Readies id `id` for a new world, whose file is not there, under its
    /// lifecycle lock: a world removed by hand may still be open, holding
    /// the lock its file had, which the new one's takes (see `hold` in
    /// charming-rpg-storage), so it is closed; and it leaves members,
    /// invitations and a design it tested, which the new one gets nothing
    /// of. Then the new world's creator is its first member.
    fn make_room(&self, id: &str, creator: Option<(&User, Role)>) -> Result<(), WorldError> {
        let gone = self
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        if let Some(worker) = gone {
            worker.retire();
        }
        if let Some(users) = self.users() {
            self.changing_members(|| users.forget_world(id))?;
        }
        self.clear_edits(id, None);
        if let (Some(sign_in), Some((user, role))) = (&self.sign_in, creator) {
            sign_in
                .remember(user, self.now())
                .map_err(WorldError::Users)?;
            self.changing_members(|| sign_in.users().add_member(id, &user.id, role, true))?;
        }
        Ok(())
    }

    /// Takes away what making world `id` left, as it failed: nothing can
    /// open it, and its id is not to be lost. What cannot be taken away is
    /// warned of, as the failure itself is what is answered.
    fn undo_making(&self, id: &str, made: &str) {
        if let Err(gone) = self.remove_files(id) {
            tracing::warn!("world {id} could not be {made}, nor its files removed: {gone}");
        }
        if let Some(users) = self.users()
            && let Err(gone) = self.changing_members(|| users.forget_world(id))
        {
            tracing::warn!("world {id} could not be {made}, nor its members removed: {gone}");
        }
    }

    /// Removes world `id` for good: closes it, once the requests already
    /// sent are done, then deletes its file and its tokens. Its subscribers'
    /// event streams end. The id can then be used for a new world.
    pub fn remove(&self, id: &str) -> Result<(), WorldError> {
        check_name("world", id)?;
        // Held throughout, so nothing opens the world again meanwhile.
        let lifecycle = self.lifecycle(id);
        let _lifecycle = lifecycle.lock().unwrap_or_else(PoisonError::into_inner);
        let path = self.path(id);
        if !path.exists() {
            return Err(WorldError::NoWorld(id.into()));
        }
        let worker = self
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        if let Some(worker) = worker {
            worker.retire();
        }
        let _members = self.members.lock().unwrap_or_else(PoisonError::into_inner);
        self.opened_ok(id, true);
        self.scenario_names
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        self.discord.forget(id);
        self.remove_files(id)?;
        // The members last, which do no harm if the database fails here (see
        // `create_for`).
        if let Some(users) = self.users() {
            self.changing_members(|| users.forget_world(id))?;
        }
        self.clear_edits(id, None);
        // Once no request holds a copy, the subscribers' streams end.
        self.notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        Ok(())
    }

    /// Deletes world `id`'s file, any journal SQLite left beside it, its
    /// tokens, its links to Discord and its lines and veils. The world file goes first: if it
    /// cannot be removed, nothing is lost.
    fn remove_files(&self, id: &str) -> Result<(), WorldError> {
        let path = self.path(id);
        let journals =
            ["db-wal", "db-shm", "db-journal", "db-lock"].map(|e| path.with_extension(e));
        for file in std::iter::once(path).chain(journals).chain([
            self.tokens_path(id),
            self.discord.file(id),
            self.safety.file(id),
        ]) {
            match std::fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(WorldError::Storage(format!(
                        "cannot remove {} of world `{id}`: {e}",
                        file.display()
                    )));
                }
            }
        }
        Ok(())
    }

    /// The ids of every world, in order.
    pub fn list(&self) -> Result<Vec<String>, WorldError> {
        let entries = std::fs::read_dir(&self.config.worlds).map_err(|e| {
            WorldError::Storage(format!(
                "cannot read the worlds directory {}: {e}",
                self.config.worlds.display()
            ))
        })?;
        let mut ids: Vec<String> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "db"))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
            .filter(|id| check_name("world", id).is_ok())
            .collect();
        ids.sort();
        Ok(ids)
    }

    /// The worker for world `id`, which opens it when needed.
    pub fn get(&self, id: &str) -> Result<Worker<SqliteStorage>, WorldError> {
        check_name("world", id)?;
        let path = self.path(id);
        // Before anything is kept for this id, which may be any name at all.
        if !Path::new(&path).exists() {
            return Err(WorldError::NoWorld(id.into()));
        }
        let lifecycle = self.lifecycle(id);
        let _lifecycle = lifecycle.lock().unwrap_or_else(PoisonError::into_inner);
        let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(worker) = workers.get(id) {
            return Ok(worker.clone());
        }
        // It may have been removed while this waited.
        if !Path::new(&path).exists() {
            return Err(WorldError::NoWorld(id.into()));
        }
        let worker = self.worker(id, path);
        workers.insert(id.into(), worker.clone());
        Ok(worker)
    }

    /// Runs `f` on world `id`, in turn with every other request to it. If
    /// it adds to the Timeline, the world's subscribers are sent a notice.
    pub fn call<R: Send + 'static>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static,
    ) -> Result<R, WorldError> {
        let worker = self.get(id)?;
        let called = worker.call(self.noticed(id, &worker, f));
        self.opening(id, called)
    }

    /// As `call`, but gives the answer to wait for without a thread, which
    /// fails as `WorkerError::Stopped` does. Getting it may open the world, so
    /// it is got on a blocking thread.
    pub fn call_async<R: Send + 'static>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static,
    ) -> Result<tokio::sync::oneshot::Receiver<R>, WorldError> {
        self.call_async_with(id, None, false, f)
    }

    /// As `call_async`, for a request `asker` sent, who has a share of the
    /// world's places, or places of their own if the GM (see `Asker`).
    pub fn call_async_for<R: Send + 'static>(
        &self,
        id: &str,
        asker: Option<&crate::worker::Asker>,
        f: impl FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static,
    ) -> Result<tokio::sync::oneshot::Receiver<R>, WorldError> {
        self.call_async_with(id, asker, false, f)
    }

    /// As `call_async`, for a request which only `reads` the world, or not:
    /// one which reads is served while time passes in parts, and any other
    /// waits until it has passed (see `Worker::call_async_as`).
    pub fn call_async_as<R: Send + 'static>(
        &self,
        id: &str,
        reads: bool,
        f: impl FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static,
    ) -> Result<tokio::sync::oneshot::Receiver<R>, WorldError> {
        self.call_async_with(id, None, reads, f)
    }

    /// As `call_async`, for a request `asker` sent (see `call_async_for`),
    /// which only `reads` the world, or not (see `call_async_as`).
    pub fn call_async_with<R: Send + 'static>(
        &self,
        id: &str,
        asker: Option<&crate::worker::Asker>,
        reads: bool,
        f: impl FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static,
    ) -> Result<tokio::sync::oneshot::Receiver<R>, WorldError> {
        let worker = self.get(id)?;
        let sent = worker.call_async_with(asker, reads, self.noticed(id, &worker, f));
        self.opening(id, sent)
    }

    /// `f`, which sends world `id`'s subscribers a notice if it adds to the
    /// Timeline.
    fn noticed<R, F: FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static>(
        &self,
        id: &str,
        worker: &Worker<SqliteStorage>,
        f: F,
    ) -> impl FnOnce(&mut Game<SqliteStorage>) -> R + Send + 'static + use<R, F> {
        let notices = self.sender(id);
        let named = id.to_string();
        let posters = self.discord.posters(id, worker, &notices);
        move |g| {
            let before = g.last_entry();
            let result = f(g);
            if g.last_entry() != before {
                // Nobody may be listening, which is fine.
                let _ = notices.send(notice_since(g, &named, before));
                if let Some(posters) = &posters {
                    posters.wake();
                }
            }
            result
        }
    }

    /// A worker's answer, or why it gave none as a world's, remembering
    /// whether the world opens, which the lists of worlds say.
    fn opening<R>(&self, id: &str, answer: Result<R, WorkerError>) -> Result<R, WorldError> {
        let answer = answer.map_err(|e| opened(e, id, &self.path(id)));
        match &answer {
            Ok(_) => self.opened_ok(id, true),
            Err(WorldError::OtherLayout(_) | WorldError::InUse(_) | WorldError::Damaged(_)) => {
                self.opened_ok(id, false);
            }
            Err(_) => {}
        }
        answer
    }

    /// Remembers whether world `id` opened when it was last tried.
    fn opened_ok(&self, id: &str, opens: bool) {
        let mut unopened = self.unopened.lock().unwrap_or_else(PoisonError::into_inner);
        if opens {
            unopened.remove(id);
        } else {
            unopened.insert(id.into());
        }
    }

    /// Whether this person may ping now: at most 2 a second, by the real
    /// time, as a ping is no part of the game.
    pub fn may_ping(&self, who: &str) -> bool {
        within(&self.pings, who, PINGS_A_SECOND, Duration::from_secs(1))
    }

    /// Whether this person, or page, may send a batch of what their page
    /// measured now: at most `most` a minute (see What the page sends in
    /// docs/server/api-server.md).
    pub fn may_send_measures(&self, who: &str, most: usize) -> bool {
        within(&self.measures, who, most, Duration::from_secs(60))
    }

    /// What one user may take of the server.
    pub fn limits(&self) -> crate::quotas::Limits {
        self.config.limits
    }

    /// Whether this user may make another world, archive or library
    /// character now: at most `Limits::makes_a_minute` a minute, by the real
    /// time, as it is no part of the game. Operators are held to none.
    pub fn may_make(&self, user: &User) -> bool {
        let most = self.config.limits.makes_a_minute;
        user.admin || most == 0 || within(&self.makes, &user.id, most, Duration::from_secs(60))
    }

    /// A place among `user`'s open event streams, or `None` if they have
    /// `Limits::streams_each` already. Operators have no limit.
    pub(crate) fn stream_place(&self, user: &User) -> Option<crate::quotas::StreamPlace> {
        let most = if user.admin {
            0
        } else {
            self.config.limits.streams_each
        };
        self.streams.take(&user.id, most)
    }

    /// Sends a notice with no change to the Timeline, e.g. a ping.
    pub fn tell(&self, id: &str, notice: Notice) {
        // Nobody may be listening, which is fine.
        let _ = self.sender(id).send(notice);
    }

    fn sender(&self, id: &str) -> broadcast::Sender<Notice> {
        let mut notices = self.notices.lock().unwrap_or_else(PoisonError::into_inner);
        notices
            .entry(id.to_string())
            .or_insert_with(|| broadcast::channel(NOTICE_BUFFER).0)
            .clone()
    }

    /// Subscribes to the notices of user `user`'s own, from now on (see
    /// `GET /me/events` in docs/API.md).
    pub fn subscribe_user(&self, user: &str) -> broadcast::Receiver<UserNotice> {
        let mut all = self
            .user_notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        all.entry(user.to_string())
            .or_insert_with(|| broadcast::channel(NOTICE_BUFFER).0)
            .subscribe()
    }

    /// Tells user `user`, on each stream they have open. Nobody is kept for
    /// who has none open: it is told to nobody.
    pub fn tell_user(&self, user: &str, notice: &UserNotice) {
        let mut all = self
            .user_notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // The ones nobody listens to any more are let go as any is told
        all.retain(|_, sender| sender.receiver_count() > 0);
        if let Some(sender) = all.get(user) {
            // Nobody may be listening, which is fine.
            let _ = sender.send(notice.clone());
        }
    }

    /// Whether a page, or another client, is reading world `id`'s notices
    /// now, so it is open somewhere.
    pub fn is_open(&self, id: &str) -> bool {
        let notices = self.notices.lock().unwrap_or_else(PoisonError::into_inner);
        notices.get(id).is_some_and(|n| n.receiver_count() > 0)
    }

    /// Subscribes to world `id`'s notices, from now on.
    pub fn subscribe(&self, id: &str) -> Result<broadcast::Receiver<Notice>, WorldError> {
        self.exists(id)?;
        Ok(self.sender(id).subscribe())
    }

    /// Starts stopping the server: new requests are refused, and event
    /// streams end, so only the requests under way are waited for.
    pub fn stop_serving(&self) {
        self.stopping.send_replace(true);
    }

    pub fn is_stopping(&self) -> bool {
        *self.stopping.borrow()
    }

    /// Done once the server starts stopping.
    pub async fn until_stopping(&self) {
        let mut stopping = self.stopping.subscribe();
        // The sender is ours, so it is never dropped while this waits.
        let _ = stopping.wait_for(|s| *s).await;
    }

    /// Posts what is waiting for Discord, once the requests under way are
    /// done, and ends its posters, for up to `within` (see `Discord::finish`).
    /// Before `shut_down`, as a poster reads its world.
    pub async fn finish_posting(&self, within: Duration) -> Finished {
        self.discord.finish(within).await
    }

    /// Closes the users' database's connections, once none is in use, for up
    /// to `within`: whether they all are, or `None` for a server with no
    /// sign-in. Last, as anything else may still ask it something.
    pub fn close_users(&self, within: Duration) -> Option<bool> {
        self.sign_in.as_ref().map(|s| s.users().close(within))
    }

    /// How many requests wait for each open world, counting the one it
    /// works on, in order of the worlds' ids (see Traces, logs and metrics
    /// in docs/server/api-server.md).
    pub fn waiting(&self) -> Vec<(String, usize)> {
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, worker)| worker.is_running())
            .map(|(id, worker)| (id.clone(), worker.waiting()))
            .collect()
    }

    /// Closes every open world, once the requests already sent are done.
    pub fn close_all(&self) {
        let workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
        for worker in workers.values() {
            worker.close();
        }
    }

    /// Closes every open world, and waits until each is closed, for good:
    /// the server is stopping, so Discord's posters stop, and every request
    /// after, by anything which still holds a world's worker, is refused,
    /// rather than opening the world again (`WorkerError::ShutDown`).
    pub fn shut_down(&self) {
        self.stopping.send_replace(true);
        self.discord.end();
        self.shut.store(true, Ordering::SeqCst);
        let workers: Vec<_> = self
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        for worker in workers {
            worker.shut();
        }
    }
}

/// A worker's error as a world's: one which could not open, as its file was
/// removed while the request waited for it, is no world at all, and one whose
/// file is of another layout, another program holds, or is damaged, says so,
/// without the file's path.
fn opened(e: WorkerError, id: &str, path: &Path) -> WorldError {
    match e {
        WorkerError::Removed => WorldError::NoWorld(id.into()),
        WorkerError::Open(_) if !path.exists() => WorldError::NoWorld(id.into()),
        WorkerError::Open(_) if SqliteStorage::is_in_use(path) => WorldError::InUse(id.into()),
        WorkerError::Open(_) if SqliteStorage::is_damaged(path) => WorldError::Damaged(id.into()),
        WorkerError::Open(_) if SqliteStorage::is_other_layout(path) => {
            WorldError::OtherLayout(id.into())
        }
        e => e.into(),
    }
}

/// Whether `who` may do something once more now, having done it fewer than
/// `most` times in the last `per`, and counts it if so. Nobody who has not
/// done it in that time is remembered, and each is kept by the hash of
/// `who`, which may hold a token, which is not to be kept.
fn within(
    kept: &Mutex<BTreeMap<String, VecDeque<Instant>>>,
    who: &str,
    most: usize,
    per: Duration,
) -> bool {
    let now = Instant::now();
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|_, times| times.back().is_some_and(|t| now.duration_since(*t) < per));
    let times = kept.entry(tokens::hash(who)).or_default();
    while times.front().is_some_and(|t| now.duration_since(*t) >= per) {
        times.pop_front();
    }
    let room = times.len() < most;
    if room {
        times.push_back(now);
    }
    room
}

#[cfg(test)]
mod tests {
    use super::*;
    use charming_rpg_engine::storage::FixedClock;

    #[test]
    fn pings_are_counted_by_a_hash_and_forgotten_after_a_second() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let worlds = Worlds::new(Config {
            content: dir.path().join("content"),
            worlds: dir.path().join("worlds"),
            idle: None,
            clock: Arc::new(|| Box::new(FixedClock(0))),
            server_token: None,
            oidc: None,
            tls: None,
            discord: DiscordPosting::Off,
            files: FilesConfig::default(),
            limits: Default::default(),
        })
        .unwrap_or_else(|e| panic!("{e}"));
        let ann = "w/the player token/7";
        assert!(worlds.may_ping(ann));
        assert!(worlds.may_ping(ann));
        assert!(!worlds.may_ping(ann), "2 a second");
        let kept = |w: &Worlds| -> Vec<String> {
            let pings = w.pings.lock().unwrap_or_else(PoisonError::into_inner);
            pings.keys().cloned().collect()
        };
        assert!(!kept(&worlds).iter().any(|k| k.contains("token")));

        // A second later, Ann is forgotten as Bob pings.
        std::thread::sleep(Duration::from_millis(1100));
        assert!(worlds.may_ping("w/the player token/8"));
        assert_eq!(kept(&worlds).len(), 1);
        assert!(worlds.may_ping(ann));
    }
}
