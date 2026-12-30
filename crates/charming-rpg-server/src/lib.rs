//! The API server: the engine behind a network API, for a GM and other
//! clients (see The API server in docs/server/api-server.md).
//!
//! Each open world is owned by one worker thread, which takes requests one
//! at a time in the order they arrive (see Each world in its own worker in
//! docs/server/api-server.md). The engine itself is not shared between threads.

mod agreements;
mod api;
mod base;
mod discord;
mod files;
mod help;
mod links;
mod logs;
mod notices;
mod pictures;
mod presence;
mod quotas;
mod safety;
mod secrets;
mod serve;
mod served;
mod signin;
mod telemetry;
mod version;
mod web;
mod welcome;
mod worker;
mod worlds;
mod zip;

pub use api::{ApiError, TEXT_NUMBERS, TIMELINE_PAGE_LIMIT, entry_json, router};

pub use base::{base_path, under};
pub use discord::{DiscordPosting, Finished};
pub use links::Links;
pub use notices::{MapMove, Notice, Ping, notice_since};
pub use quotas::{
    CHARACTERS_BEFORE_A_WORLD, CHARACTERS_EACH, CONNECTIONS, Connections, Limits, MAKES_A_MINUTE,
    STREAMS_EACH, WORLDS_EACH,
};
pub use serve::{Tls, serve};
pub use served::FilesConfig;
pub use signin::{OidcConfig, REFRESH_SECONDS, SESSION_SECONDS, User};
#[doc(hidden)]
pub use telemetry::exported;
pub use version::{API_VERSION, COMMIT, DIRTY, VERSION, VersionInfo, modules_note};
pub use worker::{Asker, GM_PLACES, MAX_WAITING, Opener, PLAYER_PLACES, Worker, WorkerError};
pub use worlds::{
    CheckReport, ClockFactory, Config, Content, DESIGN_CHECKS_AT_ONCE, MOST_CREATION_RULES,
    NOTICE_BUFFER, Problem, ScenarioInfo, SystemInfo, Tokens, WorldError, Worlds,
};

pub use charming_rpg_storage::{Member, Role, WorldRole};
