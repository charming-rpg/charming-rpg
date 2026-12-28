//! Discord: a world's players' and GMs' channels, posted to by webhook, and
//! its voice channel, known by its link (see Discord in docs/server/api-server.md).
//!
//! None of this is game state. The links are kept beside the world's tokens,
//! not in its file, as a webhook's address is a password: each token is
//! sealed by the server's key (see `secrets`), and posting reads the Event
//! Log and changes nothing. Reaching Discord is the `discord`
//! feature's; without it, links are kept and nothing is posted.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, broadcast, watch};
use tracing::Instrument;

use charming_rpg_engine::Viewer;
use charming_rpg_storage::SqliteStorage;

use crate::notices::Notice;
use crate::secrets::{SecretKey, write_private};
use crate::worker::Worker;
use crate::worlds::{ClockFactory, WorldError};

mod post;
pub use post::Client;

/// Whether the server posts to Discord (see The operator in SERVER.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscordPosting {
    /// Links are kept, and nothing is posted: `charming-rpg serve --discord off`.
    Off,
    /// Posting to Discord itself, the default.
    On,
    /// Posting to a stand-in for Discord at this host and port, over plain
    /// HTTP, for tests. Webhooks are still Discord's addresses; only where
    /// they are sent changes, so a world cannot choose it.
    StandIn(String),
}

/// The most characters Discord takes in one message.
pub const MESSAGE_CHARACTERS: usize = 2000;

/// The most messages posted at once, after which the oldest lines are said
/// to be skipped instead (see What is posted in SERVER.md).
pub const MAX_MESSAGES: usize = 10;

/// The hosts a webhook or a channel's link may be at. Each is kept as the
/// first.
const HOSTS: &[&str] = &[
    "discord.com",
    "discordapp.com",
    "ptb.discord.com",
    "canary.discord.com",
];

/// How to find a webhook's address, said whenever one is not.
const HOW: &str = "a webhook's address looks like https://discord.com/api/webhooks/1234567890/AbC..., from the channel's settings in Discord: Integrations, Webhooks, New Webhook, Copy Webhook URL";

/// A Discord text channel a world posts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Told what a player with no seat reads.
    Players,
    /// Told what the GM reads.
    Gms,
}

impl Channel {
    pub fn parse(name: &str) -> Option<Channel> {
        match name {
            "players" => Some(Channel::Players),
            "gms" => Some(Channel::Gms),
            _ => None,
        }
    }

    /// Who the channel reads the Event Log as.
    pub(crate) fn viewer(self) -> Viewer {
        match self {
            Channel::Players => Viewer::player(None),
            Channel::Gms => Viewer::gm(None),
        }
    }

    /// What it is called, in what the GM is told.
    pub fn label(self) -> &'static str {
        match self {
            Channel::Players => "players'",
            Channel::Gms => "GMs'",
        }
    }

    fn other(self) -> Channel {
        match self {
            Channel::Players => Channel::Gms,
            Channel::Gms => Channel::Players,
        }
    }

    fn index(self) -> usize {
        match self {
            Channel::Players => 0,
            Channel::Gms => 1,
        }
    }
}

/// A webhook: its id and its token, which together let anyone post to its
/// channel. Never shown, logged or sent back.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Webhook {
    #[serde(with = "text_number")]
    pub id: u64,
    pub token: String,
}

impl std::fmt::Debug for Webhook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Webhook({}, <token>)", self.id)
    }
}

/// Discord's ids are too large for JSON numbers, so they are kept as text.
mod text_number {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(n: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&n.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// The path of a Discord address on one of its hosts, if it is one: `https`,
/// a host of `HOSTS`, no port, user, query or fragment.
fn discord_path(address: &str) -> Option<&str> {
    let rest = address.trim().strip_prefix("https://")?;
    if rest.contains(['?', '#', '\\']) {
        return None;
    }
    let (host, path) = rest.split_once('/')?;
    HOSTS.contains(&host).then_some(path)
}

/// A Discord id: a whole number above 0, in digits alone.
fn id(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n| *n > 0)
}

/// The webhook at `address`, if it is a Discord webhook's address, and
/// nothing else: no other host, scheme, port or path, so a world cannot make
/// the server ask for an address of its choosing (see The webhook's address
/// in SERVER.md). The error never repeats the address.
pub fn webhook(address: &str) -> Result<Webhook, String> {
    let not = || format!("that is not a Discord webhook's address; {HOW}");
    let path = discord_path(address).ok_or_else(not)?;
    let rest = path.strip_prefix("api/webhooks/").ok_or_else(not)?;
    let (number, token) = rest.split_once('/').ok_or_else(not)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if token.is_empty() || token.len() > 200 || !token.chars().all(plain) {
        return Err(not());
    }
    Ok(Webhook {
        id: id(number).ok_or_else(not)?,
        token: token.into(),
    })
}

/// A voice channel's link, as Discord's Copy Link gives it, kept at
/// `discord.com`.
pub fn voice_link(link: &str) -> Result<String, String> {
    let not = || {
        "that is not a link to a Discord channel; it looks like https://discord.com/channels/111/222, from Copy Link on the voice channel in Discord".to_string()
    };
    // A link a person opens, as any is, then one of Discord's alone
    let link = crate::links::opened_link(link).map_err(|_| not())?;
    let path = discord_path(&link).ok_or_else(not)?;
    let rest = path.strip_prefix("channels/").ok_or_else(not)?;
    let (server, channel) = rest.split_once('/').ok_or_else(not)?;
    let (server, channel) = (id(server).ok_or_else(not)?, id(channel).ok_or_else(not)?);
    Ok(format!("https://discord.com/channels/{server}/{channel}"))
}

/// Where a webhook posts, as Discord says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The ids of the server and channel it posts to.
    pub server: Option<u64>,
    pub channel: u64,
    /// The webhook's own name, which the group chose.
    pub name: String,
}

/// What Discord says of a webhook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Known(Found),
    /// Discord does not know it, e.g. it was deleted.
    Unknown,
    /// Discord could not be reached, or did not answer.
    Unreachable,
}

/// Why a channel could not be linked.
#[derive(Debug)]
pub enum LinkError {
    /// The webhook posts where the other text channel does.
    Clash(&'static str),
    Storage(WorldError),
}

impl From<WorldError> for LinkError {
    fn from(e: WorldError) -> Self {
        LinkError::Storage(e)
    }
}

/// What came of posting a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posted {
    Done,
    /// Discord no longer knows the webhook.
    Gone,
    Unreachable,
}

/// A webhook as a world's links hold it.
#[derive(Debug, Clone)]
enum Hook {
    /// Its token, opened.
    Open(Webhook),
    /// Its token as it was sealed, which this server's key does not open for
    /// this world, as after a restore which did not bring the key (see
    /// Backing up in docs/server/stack.md). Kept as it is, so a file is never made
    /// worse by being read.
    Lost { id: u64, sealed: String },
}

/// A text channel a world is linked to.
#[derive(Debug, Clone)]
struct Linked {
    hook: Hook,
    server: Option<String>,
    channel: String,
    name: String,
    /// The last Timeline entry posted.
    posted_to: u64,
}

impl Linked {
    /// The webhook to post by, unless its token could not be read.
    fn webhook(&self) -> Option<&Webhook> {
        match &self.hook {
            Hook::Open(webhook) => Some(webhook),
            Hook::Lost { .. } => None,
        }
    }
}

/// A links' file's webhook: its id in clear, and its token sealed. A token
/// in clear is from a file written before they were sealed, which is read,
/// and written again sealed at once.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileHook {
    #[serde(with = "text_number")]
    id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sealed: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct FileLinked {
    webhook: FileHook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    server: Option<String>,
    channel: String,
    name: String,
    posted_to: u64,
}

/// What `<id>.discord.json` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileLinks {
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    players: Option<FileLinked>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    gms: Option<FileLinked>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    voice: Option<String>,
}

/// A world's links.
#[derive(Debug, Clone, Default)]
struct Links {
    players: Option<Linked>,
    gms: Option<Linked>,
    voice: Option<String>,
}

/// What reading a links' file came to.
struct Read {
    links: Links,
    /// Whether a token was in clear, so the file is to be written again.
    plain: bool,
    /// How many tokens could not be opened.
    lost: usize,
}

impl FileLinks {
    /// The links, with each token opened by `key` for world `world`.
    fn open(self, key: &SecretKey, world: &str) -> Read {
        let (mut plain, mut lost) = (false, 0);
        let mut one = |file: Option<FileLinked>| {
            let file = file?;
            let hook = match (file.webhook.token, file.webhook.sealed) {
                (Some(token), _) => {
                    plain = true;
                    Hook::Open(Webhook {
                        id: file.webhook.id,
                        token,
                    })
                }
                (None, sealed) => match sealed.as_deref().and_then(|s| key.open(world, s)) {
                    Some(token) => Hook::Open(Webhook {
                        id: file.webhook.id,
                        token,
                    }),
                    None => {
                        lost += 1;
                        Hook::Lost {
                            id: file.webhook.id,
                            sealed: sealed.unwrap_or_default(),
                        }
                    }
                },
            };
            Some(Linked {
                hook,
                server: file.server,
                channel: file.channel,
                name: file.name,
                posted_to: file.posted_to,
            })
        };
        let players = one(self.players);
        let gms = one(self.gms);
        Read {
            links: Links {
                players,
                gms,
                voice: self.voice,
            },
            plain,
            lost,
        }
    }
}

impl Links {
    /// What is written: each token sealed by `key` for world `world`.
    fn sealed(&self, key: &SecretKey, world: &str) -> Result<FileLinks, String> {
        let one = |linked: &Option<Linked>| -> Result<Option<FileLinked>, String> {
            let Some(linked) = linked else {
                return Ok(None);
            };
            let (id, sealed) = match &linked.hook {
                Hook::Open(webhook) => (webhook.id, key.seal(world, &webhook.token)?),
                Hook::Lost { id, sealed } => (*id, sealed.clone()),
            };
            Ok(Some(FileLinked {
                webhook: FileHook {
                    id,
                    token: None,
                    sealed: Some(sealed),
                },
                server: linked.server.clone(),
                channel: linked.channel.clone(),
                name: linked.name.clone(),
                posted_to: linked.posted_to,
            }))
        };
        Ok(FileLinks {
            players: one(&self.players)?,
            gms: one(&self.gms)?,
            voice: self.voice.clone(),
        })
    }
}

impl Links {
    fn get(&self, channel: Channel) -> Option<&Linked> {
        match channel {
            Channel::Players => self.players.as_ref(),
            Channel::Gms => self.gms.as_ref(),
        }
    }

    fn get_mut(&mut self, channel: Channel) -> &mut Option<Linked> {
        match channel {
            Channel::Players => &mut self.players,
            Channel::Gms => &mut self.gms,
        }
    }
}

/// Why a channel is not being posted to as it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    Unreachable,
    Gone,
}

/// How posting to a channel is going, which is not kept.
#[derive(Debug, Default)]
struct Status {
    /// Lines read and not yet posted, while Discord cannot be reached, as of
    /// the last post which failed (see `ChannelInfo::unreachable`).
    waiting: u64,
    /// When they began to wait, in milliseconds since the Unix epoch.
    since: Option<u64>,
    problem: Option<Problem>,
}

/// One text channel's poster: what wakes it, and how it is going.
#[derive(Default)]
struct ChannelState {
    wake: Notify,
    status: Mutex<Status>,
    /// Whether its poster has been started. Once started, it runs until the
    /// world is removed.
    started: AtomicBool,
    /// Goes up whenever the channel is linked or unlinked, so a poster drops
    /// what it read for the link before.
    generation: AtomicU64,
}

/// One world's links, and its posters.
pub(crate) struct WorldLinks {
    id: String,
    path: PathBuf,
    key: Arc<SecretKey>,
    links: Mutex<Links>,
    channels: [ChannelState; 2],
    /// The world was removed, and its posters stop.
    gone: AtomicBool,
}

impl WorldLinks {
    fn links(&self) -> std::sync::MutexGuard<'_, Links> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self, channel: Channel) -> &ChannelState {
        &self.channels[channel.index()]
    }

    fn status(&self, channel: Channel) -> std::sync::MutexGuard<'_, Status> {
        self.state(channel)
            .status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Wakes each poster, to post what is new.
    pub(crate) fn wake(&self) {
        for state in &self.channels {
            state.wake.notify_one();
        }
    }

    /// Writes the links whole, then moves them into place, so they are never
    /// half written, for their owner alone, each token sealed. Removed when
    /// there is nothing to keep.
    fn save(&self, links: &Links) -> Result<(), WorldError> {
        let cannot = |e: &dyn std::fmt::Display| {
            WorldError::Storage(format!("cannot save the world's links to Discord: {e}"))
        };
        if links.players.is_none() && links.gms.is_none() && links.voice.is_none() {
            return match std::fs::remove_file(&self.path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(cannot(&e)),
            };
        }
        let file = links.sealed(&self.key, &self.id).map_err(|e| cannot(&e))?;
        let text = serde_json::to_string_pretty(&file).map_err(|e| cannot(&e))?;
        write_private(&self.path, &text).map_err(|e| cannot(&e))
    }
}

/// A text channel as the GM is told it: never its webhook's address.
#[derive(Debug, Serialize)]
pub struct ChannelInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    pub channel: String,
    pub name: String,
    pub link: String,
    pub posted_to: u64,
    pub waiting: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// Whether its webhook could not be read, so nothing is posted until it
    /// is linked again (see Discord in docs/server/api-server.md).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
    /// Whether lines wait as Discord cannot be reached. `waiting` is then
    /// only as of the last post which failed, up to `RETRY_MOST` ago, so
    /// whoever tells the GM counts the world's lines after `posted_to`.
    #[serde(skip)]
    pub unreachable: bool,
}

/// A voice channel's link.
#[derive(Debug, Serialize)]
pub struct LinkInfo {
    pub link: String,
}

/// What a world is linked to (see The API in SERVER.md).
#[derive(Debug, Serialize)]
pub struct DiscordInfo {
    /// Why nothing can be posted on this server, if nothing can.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<ChannelInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gms: Option<ChannelInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<LinkInfo>,
}

fn channel_link(server: Option<&str>, channel: &str) -> String {
    format!(
        "https://discord.com/channels/{}/{channel}",
        server.unwrap_or("@me")
    )
}

/// Why a server posts nothing, if it does not.
const NOT_BUILT: &str = "Discord is not available on this server: it was built without it";
const TURNED_OFF: &str =
    "Discord is turned off on this server, by `charming-rpg serve --discord off`";

/// The server's Discord: how it reaches Discord, if it does, and each
/// world's links, read once and kept.
pub struct Discord {
    posting: DiscordPosting,
    /// Made the first time it is needed (see `client`).
    client: OnceLock<Arc<Client>>,
    unavailable: Option<&'static str>,
    clock: ClockFactory,
    worlds: PathBuf,
    /// Seals each webhook's token in the links' files.
    key: Arc<SecretKey>,
    links: Mutex<BTreeMap<String, Arc<WorldLinks>>>,
    /// Whether the server takes nothing more, so its posters post what is
    /// left and end (see `finish`).
    ending: watch::Sender<bool>,
    /// The posters running and the signals being posted, waited for as the
    /// server stops.
    busy: Arc<watch::Sender<usize>>,
}

/// One of what `Discord::busy` counts, until it is dropped: as its task
/// ends, or is dropped with the runtime.
struct Busy(Arc<watch::Sender<usize>>);

impl Busy {
    fn new(busy: &Arc<watch::Sender<usize>>) -> Busy {
        busy.send_modify(|n| *n += 1);
        Busy(Arc::clone(busy))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.send_modify(|n| *n -= 1);
    }
}

/// How the posting ended as the server stopped (see `Discord::finish`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finished {
    /// Nothing was being posted.
    Nothing,
    /// Every line and signal was.
    All,
    /// Discord could not be reached, so lines wait for the server to start
    /// again.
    Waiting,
    /// The time ran out first, with something still being posted.
    CutOff,
}

impl Discord {
    pub fn new(
        posting: &DiscordPosting,
        worlds: PathBuf,
        clock: ClockFactory,
        key: Arc<SecretKey>,
    ) -> Self {
        let unavailable = match posting {
            DiscordPosting::Off => Some(TURNED_OFF),
            _ if !cfg!(feature = "discord") => Some(NOT_BUILT),
            _ => None,
        };
        Discord {
            posting: posting.clone(),
            client: OnceLock::new(),
            unavailable,
            clock,
            worlds,
            key,
            links: Mutex::new(BTreeMap::new()),
            ending: watch::channel(false).0,
            busy: Arc::new(watch::channel(0).0),
        }
    }

    /// Tells the posters to post what is left, and end.
    pub fn end(&self) {
        self.ending.send_replace(true);
    }

    /// Ends the posting as the server stops, once no request will add to a
    /// world: each poster posts what is recorded and not yet posted, and
    /// notes that it has, so the next server neither repeats nor misses a
    /// line, and each signal on its way to the GMs is waited for. For up to
    /// `within`, as Discord may be slow or down; a line it has not taken is
    /// posted once the server starts again.
    pub async fn finish(&self, within: Duration) -> Finished {
        let mut busy = self.busy.subscribe();
        let any = *busy.borrow_and_update() > 0;
        self.end();
        if !any {
            return Finished::Nothing;
        }
        let done = tokio::time::timeout(within, busy.wait_for(|n| *n == 0)).await;
        if done.is_err() {
            return Finished::CutOff;
        }
        let links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        let waiting = links.values().any(|world| {
            [Channel::Players, Channel::Gms]
                .into_iter()
                .any(|c| world.status(c).waiting > 0)
        });
        if waiting {
            Finished::Waiting
        } else {
            Finished::All
        }
    }

    /// Why nothing is posted on this server, if nothing is.
    pub fn unavailable(&self) -> Option<&'static str> {
        self.unavailable
    }

    /// How the server reaches Discord, if it does. Twilight's client starts
    /// a task as it is made, so it is made in the runtime, the first time it
    /// is needed, and not as the server starts, before its runtime does.
    /// `None` outside a runtime, too.
    pub fn client(&self) -> Option<Arc<Client>> {
        if self.unavailable.is_some() {
            return None;
        }
        if let Some(client) = self.client.get() {
            return Some(Arc::clone(client));
        }
        let runtime = tokio::runtime::Handle::try_current().ok()?;
        let _inside = runtime.enter();
        let made = Arc::new(Client::new(&self.posting)?);
        Some(Arc::clone(self.client.get_or_init(|| made)))
    }

    fn path(&self, id: &str) -> PathBuf {
        self.worlds.join(format!("{id}.discord.json"))
    }

    /// The file of world `id`'s links, for removing the world.
    pub fn file(&self, id: &str) -> PathBuf {
        self.path(id)
    }

    /// World `id`'s links, read from its file the first time.
    pub(crate) fn world(&self, id: &str) -> Result<Arc<WorldLinks>, WorldError> {
        let mut all = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(world) = all.get(id) {
            return Ok(Arc::clone(world));
        }
        let path = self.path(id);
        let cannot = |e: &dyn std::fmt::Display| {
            WorldError::Storage(format!(
                "cannot read the links to Discord of world `{id}`: {e}"
            ))
        };
        let read = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<FileLinks>(&text)
                .map_err(|e| cannot(&e))?
                .open(&self.key, id),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Read {
                links: Links::default(),
                plain: false,
                lost: 0,
            },
            Err(e) => return Err(cannot(&e)),
        };
        let world = Arc::new(WorldLinks {
            id: id.into(),
            path,
            key: Arc::clone(&self.key),
            links: Mutex::new(read.links),
            channels: Default::default(),
            gone: AtomicBool::new(false),
        });
        if read.lost > 0 {
            // Once for the world, as it is read once; never a token
            tracing::info!(
                "world {id}: its links to Discord could not be read, as this server's key did not seal them (a restore without it, or a new key): they are to be linked again"
            );
        }
        if read.plain {
            // Written before tokens were sealed: sealed at once
            let links = world.links().clone();
            if let Err(e) = world.save(&links) {
                tracing::warn!("{e}");
            }
        }
        all.insert(id.into(), Arc::clone(&world));
        Ok(world)
    }

    /// Forgets world `id`, which was removed: its posters stop.
    pub fn forget(&self, id: &str) {
        let world = self
            .links
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        if let Some(world) = world {
            world.gone.store(true, Ordering::SeqCst);
            world.wake();
        }
    }

    /// The posters of world `id`, started if a text channel is linked and
    /// they are not running, to be woken when its Timeline grows. `None` if
    /// nothing is posted: nothing is linked, the server posts nothing, or
    /// there is no runtime to post from.
    pub(crate) fn posters(
        &self,
        id: &str,
        worker: &Worker<SqliteStorage>,
        notices: &broadcast::Sender<Notice>,
    ) -> Option<Arc<WorldLinks>> {
        if self.unavailable.is_some() {
            return None;
        }
        let world = match self.world(id) {
            Ok(world) => world,
            Err(e) => {
                tracing::warn!("world {id} posts nothing to Discord: {e}");
                return None;
            }
        };
        let linked: Vec<Channel> = {
            let links = world.links();
            [Channel::Players, Channel::Gms]
                .into_iter()
                .filter(|c| links.get(*c).is_some())
                .collect()
        };
        if linked.is_empty() {
            return None;
        }
        let runtime = tokio::runtime::Handle::try_current().ok()?;
        let client = self.client()?;
        for channel in linked {
            let state = world.state(channel);
            if state.started.swap(true, Ordering::SeqCst) {
                continue;
            }
            // A first look, for anything recorded while it was not running.
            state.wake.notify_one();
            let busy = Busy::new(&self.busy);
            let poster = post::poster(post::Poster {
                world: Arc::clone(&world),
                channel,
                client: Arc::clone(&client),
                worker: worker.clone(),
                notices: notices.clone(),
                clock: Arc::clone(&self.clock),
                ending: self.ending.subscribe(),
            });
            runtime.spawn(async move {
                let _busy = busy;
                poster.await;
            });
        }
        Some(world)
    }

    /// Tells world `id`'s GMs' channel, if it is linked, that someone did
    /// `what`, e.g. "tapped the X-card": "Someone at the-cellar tapped the
    /// X-card." It names nobody, and is posted once, away from the request.
    /// A post which fails is logged without what was said, and changes
    /// nothing: the GM's page has been told too. Never the players' channel.
    pub fn announce(&self, id: &str, what: &str) {
        let Some(client) = self.client() else {
            return;
        };
        let world = match self.world(id) {
            Ok(world) => world,
            Err(e) => {
                tracing::warn!("world {id} posts nothing to Discord: {e}");
                return;
            }
        };
        let webhook = {
            let links = world.links();
            let gone = world.status(Channel::Gms).problem == Some(Problem::Gone);
            match links.get(Channel::Gms).and_then(Linked::webhook) {
                Some(webhook) if !gone => webhook.clone(),
                _ => return,
            }
        };
        let text = format!("Someone at {} {what}.", escape(id));
        let id = id.to_string();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let span = post_span(&id, Channel::Gms, webhook.id);
        // Waited for as the server stops, as nothing would post it again
        let busy = Busy::new(&self.busy);
        runtime.spawn(async move {
            let _busy = busy;
            if client.post(&webhook, &text).instrument(span).await != Posted::Done {
                tracing::warn!(
                    "world {id}: a safety signal was not posted to the GMs' Discord channel"
                );
            }
        });
    }

    /// What world `id` is linked to, as the GM is told it.
    pub fn info(&self, id: &str) -> Result<DiscordInfo, WorldError> {
        let world = self.world(id)?;
        let links = world.links();
        let text = |channel: Channel| {
            let linked = links.get(channel)?;
            let status = world.status(channel);
            Some(ChannelInfo {
                server: linked.server.clone(),
                channel: linked.channel.clone(),
                name: linked.name.clone(),
                link: channel_link(linked.server.as_deref(), &linked.channel),
                posted_to: linked.posted_to,
                waiting: status.waiting,
                since: status.since,
                problem: match linked.hook {
                    Hook::Lost { .. } => Some(LOST.into()),
                    Hook::Open(_) => status.problem.map(|p| problem_text(p, channel)),
                },
                lost: matches!(linked.hook, Hook::Lost { .. }),
                unreachable: status.problem == Some(Problem::Unreachable),
            })
        };
        Ok(DiscordInfo {
            unavailable: self.unavailable,
            players: text(Channel::Players),
            gms: text(Channel::Gms),
            voice: links.voice.clone().map(|link| LinkInfo { link }),
        })
    }

    /// Links world `id`'s `channel` to `webhook`, which Discord said posts to
    /// `found`, posting from after entry `last`. A webhook posting where the
    /// other text channel does is refused. Linked again to the same channel,
    /// e.g. with a new webhook for one deleted, it carries on from where it
    /// was.
    pub fn link(
        &self,
        id: &str,
        channel: Channel,
        webhook: Webhook,
        found: &Found,
        last: u64,
    ) -> Result<(), LinkError> {
        let world = self.world(id)?;
        let mut links = world.links();
        let posts_to = found.channel.to_string();
        if links
            .get(channel.other())
            .is_some_and(|other| other.channel == posts_to)
        {
            return Err(LinkError::Clash(match channel {
                Channel::Gms => {
                    "That webhook posts to the players' channel. The GMs' channel must be another, or the players would see every secret."
                }
                Channel::Players => {
                    "That webhook posts to the GMs' channel. The players' channel must be another, or the players would see every secret."
                }
            }));
        }
        let posted_to = links
            .get(channel)
            .filter(|was| was.channel == posts_to)
            .map_or(last, |was| was.posted_to);
        let mut changed = links.clone();
        *changed.get_mut(channel) = Some(Linked {
            hook: Hook::Open(webhook),
            server: found.server.map(|s| s.to_string()),
            channel: posts_to,
            name: found.name.clone(),
            posted_to,
        });
        world.save(&changed)?;
        *links = changed;
        drop(links);
        let state = world.state(channel);
        state.generation.fetch_add(1, Ordering::SeqCst);
        *world.status(channel) = Status::default();
        state.wake.notify_one();
        Ok(())
    }

    /// Unlinks world `id`'s `channel`: posting there stops at once.
    pub fn unlink(&self, id: &str, channel: Channel) -> Result<(), WorldError> {
        let world = self.world(id)?;
        let mut links = world.links();
        let mut changed = links.clone();
        *changed.get_mut(channel) = None;
        world.save(&changed)?;
        *links = changed;
        drop(links);
        let state = world.state(channel);
        state.generation.fetch_add(1, Ordering::SeqCst);
        *world.status(channel) = Status::default();
        state.wake.notify_one();
        Ok(())
    }

    /// Sets or clears world `id`'s voice channel.
    pub fn set_voice(&self, id: &str, link: Option<String>) -> Result<(), WorldError> {
        let world = self.world(id)?;
        let mut links = world.links();
        let mut changed = links.clone();
        changed.voice = link;
        world.save(&changed)?;
        *links = changed;
        Ok(())
    }
}

/// What the GM is told of a webhook which could not be read.
const LOST: &str =
    "Its webhook could not be read: the server's key is new, as after a restore. Link it again.";

/// A span of Charming's own for a post to a channel, with the world, the kind
/// of channel and the webhook's id, never its token, so a post is traced
/// without the library's spans, whose paths hold the token (see Traces,
/// logs and metrics in docs/server/api-server.md).
fn post_span(world: &str, channel: Channel, webhook: u64) -> tracing::Span {
    tracing::info_span!(
        "discord post",
        charming.world = world,
        charming.discord.channel = match channel {
            Channel::Players => "players",
            Channel::Gms => "gms",
        },
        charming.discord.webhook = webhook,
    )
}

/// What the GM is told of a problem.
fn problem_text(problem: Problem, channel: Channel) -> String {
    match problem {
        Problem::Unreachable => {
            "Discord cannot be reached. Lines wait, and are posted when it answers again.".into()
        }
        Problem::Gone => format!(
            "Discord no longer knows the {} webhook. Make another and paste it here.",
            channel.label()
        ),
    }
}

/// A line of the game's text as Discord shows it as written: its markdown
/// escaped, so `**Bob**` is not bold, `[a](b)` is not a link and `<@1>`
/// names nobody. A quote, heading or list is markdown only at the start of
/// a line, so `>`, `#` and `-` are escaped only there, and `->` reads as
/// written.
pub fn escape(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    if line.starts_with(['>', '#', '-', '+']) {
        out.push('\\');
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    for (i, c) in line.chars().enumerate() {
        let numbered = digits > 0 && i == digits && c == '.';
        if numbered || matches!(c, '\\' | '*' | '_' | '~' | '`' | '|' | '[' | ']' | '<') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Lines as messages of up to `MESSAGE_CHARACTERS` each, split at lines, a
/// line too long for one message split where it must. Each message gives how
/// many lines start in it.
fn messages(lines: &[String]) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    let mut current = String::new();
    let mut count = 0;
    let mut length = 0;
    for line in lines {
        let line = escape(line);
        let chars = line.chars().count();
        if count > 0 && length + 1 + chars > MESSAGE_CHARACTERS {
            out.push((std::mem::take(&mut current), count));
            (count, length) = (0, 0);
        }
        if chars > MESSAGE_CHARACTERS {
            let mut piece = String::new();
            let mut first = true;
            for (i, c) in line.chars().enumerate() {
                if i > 0 && i % MESSAGE_CHARACTERS == 0 {
                    out.push((std::mem::take(&mut piece), u64::from(first)));
                    first = false;
                }
                piece.push(c);
            }
            current = piece;
            length = current.chars().count();
            count = u64::from(first);
            continue;
        }
        if count > 0 || length > 0 {
            current.push('\n');
            length += 1;
        }
        current.push_str(&line);
        length += chars;
        count += 1;
    }
    if !current.is_empty() {
        out.push((current, count));
    }
    out
}

/// What is posted of `lines`: up to `MAX_MESSAGES` messages, the newest,
/// with one saying how many lines before them were not posted, if any were.
/// `outage` says that they waited for Discord.
pub fn batch(lines: &[String], outage: bool) -> VecDeque<String> {
    let mut all = messages(lines);
    if all.len() <= MAX_MESSAGES {
        return all.into_iter().map(|(text, _)| text).collect();
    }
    let kept = all.split_off(all.len() - (MAX_MESSAGES - 1));
    let skipped: u64 = all.iter().map(|(_, n)| n).sum();
    let lines = if skipped == 1 {
        "line was"
    } else {
        "lines were"
    };
    let why = if outage {
        "while Discord could not be reached"
    } else {
        "as there were too many at once"
    };
    let mut out = VecDeque::from([format!(
        "({skipped} {lines} not posted {why}. The Event Log in Charming has them.)"
    )]);
    out.extend(kept.into_iter().map(|(text, _)| text));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_discord_webhook_is_taken() {
        let hook = webhook("https://discord.com/api/webhooks/1234567890/AbC-d_9").unwrap();
        assert_eq!((hook.id, hook.token.as_str()), (1234567890, "AbC-d_9"));
        for host in ["discordapp.com", "ptb.discord.com", "canary.discord.com"] {
            let hook = webhook(&format!("https://{host}/api/webhooks/1/t")).unwrap();
            assert_eq!(hook.id, 1);
        }
        for refused in [
            "http://discord.com/api/webhooks/1/t",
            "https://discord.com:443/api/webhooks/1/t",
            "https://user@discord.com/api/webhooks/1/t",
            "https://evil.com/api/webhooks/1/t",
            "https://discord.com.evil.com/api/webhooks/1/t",
            "https://discord.com/api/webhooks/1/t?wait=true",
            "https://discord.com/api/webhooks/1/t#x",
            "https://discord.com/api/webhooks/1/t/extra",
            "https://discord.com/api/webhooks/1/",
            "https://discord.com/api/webhooks/0/t",
            "https://discord.com/api/webhooks/x1/t",
            "https://discord.com/api/webhooks/1/../../users/@me",
            "https://discord.com/api/v10/webhooks/1/t",
            "https://discord.com/channels/1/2",
            "https://discord.com\\@evil.com/api/webhooks/1/t",
            "",
        ] {
            let e = webhook(refused).unwrap_err();
            assert!(e.contains("not a Discord webhook"), "{refused}: {e}");
            assert!(!e.contains(refused) || refused.is_empty(), "{e}");
        }
    }

    #[test]
    fn a_voice_link_is_kept_at_discord_com() {
        assert_eq!(
            voice_link(" https://discordapp.com/channels/111/222 ").unwrap(),
            "https://discord.com/channels/111/222"
        );
        for refused in [
            "https://discord.com/channels/111",
            "https://discord.com/channels/111/222/333",
            "https://evil.com/channels/111/222",
            "https://discord.com/api/webhooks/1/t",
            // Held first to what any link a person opens may be (see
            // `opened_link`)
            "http://discord.com/channels/111/222",
            "https://ann:secret@discord.com/channels/111/222",
            "https://discord.com/channels/111/222 333",
        ] {
            assert!(voice_link(refused).is_err(), "{refused}");
        }
        let long = format!("https://discord.com/channels/111/{}", "2".repeat(2000));
        assert!(voice_link(&long).is_err());
    }

    #[test]
    fn markdown_is_escaped() {
        assert_eq!(escape("@everyone **Bob**"), "@everyone \\*\\*Bob\\*\\*");
        assert_eq!(escape("[a](b) -> #c <@1>"), "\\[a\\](b) -> #c \\<@1>");
        assert_eq!(escape("> quote"), "\\> quote");
        assert_eq!(escape("# Big"), "\\# Big");
        assert_eq!(escape("- item"), "\\- item");
        assert_eq!(escape("12. item 3. x"), "12\\. item 3. x");
        assert_eq!(escape("a\\b"), "a\\\\b");
    }

    #[test]
    fn a_long_run_is_split_at_lines_and_cut_short() {
        let line = "x".repeat(900);
        let lines: Vec<String> = (0..5).map(|_| line.clone()).collect();
        let sent = batch(&lines, false);
        assert_eq!(sent.len(), 3, "two lines to a message");
        assert!(sent.iter().all(|m| m.chars().count() <= MESSAGE_CHARACTERS));
        assert_eq!(sent[0], format!("{line}\n{line}"));

        let long = vec!["y".repeat(4500)];
        let sent = batch(&long, false);
        assert_eq!(sent.len(), 3);
        assert_eq!(sent.iter().map(String::len).sum::<usize>(), 4500);

        let many: Vec<String> = (0..30).map(|_| line.clone()).collect();
        let sent = batch(&many, true);
        assert_eq!(sent.len(), MAX_MESSAGES);
        assert_eq!(
            sent[0],
            "(12 lines were not posted while Discord could not be reached. The Event Log in Charming has them.)"
        );
    }
}
