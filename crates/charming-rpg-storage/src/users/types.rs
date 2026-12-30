//! What the users' store holds and says: users, characters, placements, designs
//! and library assets, and the error it gives.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_engine::draft::{Draft, HeldItem};
use charming_rpg_engine::edit::AppliedEdit;
use charming_rpg_engine::world::Value;
use serde::{Deserialize, Serialize};

/// How many versions of a design are kept, the newest (see Designs in
/// MVP44.md).
pub const DESIGN_VERSIONS_KEPT: u64 = 50;

/// A scenario being made, on a game system the server has: its files, by
/// their paths within it, and the revision they are at, which a save must
/// name, so one window does not write over another's (see Designs in
/// MVP44.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Design {
    pub id: String,
    pub name: String,
    pub system: String,
    pub revision: u64,
    pub files: BTreeMap<String, String>,
    pub created: u64,
    pub updated: u64,
}

/// How the users' store's connections are used now, and how many requests
/// found none free, for an operator to tell a pool used up from a database
/// slow to answer (see Traces, logs and metrics in docs/server/api-server.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PoolState {
    /// The most connections the pool opens.
    pub most: u32,
    /// Connections open, in use or not.
    pub open: u32,
    /// Of them, those not in use.
    pub idle: u32,
    /// Requests waiting for a connection now.
    pub waiting: u32,
    /// Requests which gave up waiting for one since the server started.
    pub timeouts: u64,
}

/// A pool of dice a GM saved by name, in their library, by game system
/// (see The dice pool builder in MVP44.md): its notation and name alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavedPool {
    pub id: String,
    pub system: String,
    pub name: String,
    pub dice: String,
    pub created: u64,
}

/// A picture or a sound in a user's library (see A library of your own in
/// Assets in a world in docs/server/api-server.md): what it is, what it is called, and its file in the file
/// store, by `hash`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LibraryAsset {
    pub id: String,
    /// Its file's SHA-256, in hex.
    pub hash: String,
    /// `picture` or `sound`.
    pub kind: String,
    pub media: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_ms: Option<u64>,
    /// Its file's size, in bytes.
    pub size: u64,
    pub label: String,
    pub description: String,
    pub licence: String,
    pub credit: String,
    /// The address it was fetched from, for one linked (see Linked in
    /// Assets in a world in docs/server/api-server.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// When it was last fetched, in milliseconds since 1970.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetched: Option<u64>,
    /// What went wrong the last time it was fetched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    pub created: u64,
}

/// A world made from a design to play-test it (see Play-testing in
/// MVP44.md), with its design's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesignWorld {
    pub world: String,
    pub design: String,
    pub name: String,
    pub made: u64,
    pub kind: TestKind,
}

/// What a test world was made for: to play the design, or to draw its maps
/// in, which Back to the design takes into it (see Test worlds in docs/server/api-server.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestKind {
    Play,
    Draw,
}

impl TestKind {
    /// As it is stored.
    pub fn as_str(self) -> &'static str {
        match self {
            TestKind::Play => "play",
            TestKind::Draw => "draw",
        }
    }

    /// As it was stored; anything else is a play test, as every world made
    /// before the kind was kept is.
    pub fn stored(text: &str) -> Self {
        match text {
            "draw" => TestKind::Draw,
            _ => TestKind::Play,
        }
    }
}

/// A design published as a scenario (see Published scenarios in docs/server/api-server.md):
/// whose it is, the revision published, the scenario's id, and its files
/// as they were.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Published {
    pub owner: String,
    pub design: String,
    pub name: String,
    pub system: String,
    pub revision: u64,
    pub scenario: String,
    #[serde(skip)]
    pub files: BTreeMap<String, String>,
}

/// What publishing a design did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Publishing {
    Published,
    /// The owner has no such design.
    NoDesign,
    /// Another design is published as that scenario.
    Taken,
}

/// A design as its owner's list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesignSummary {
    pub id: String,
    pub name: String,
    pub system: String,
    pub revision: u64,
    pub updated: u64,
    /// How many files it has.
    pub files: usize,
}

/// A design as it was saved: when, which files changed and by how many
/// lines, the name its designer gave it, if any, and, when asked for, all
/// of its files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesignVersion {
    pub revision: u64,
    pub saved: u64,
    pub changed: Vec<String>,
    /// Lines added and taken out of each file changed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lines: BTreeMap<String, Lines>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
}

/// How many lines of a file a version added and took out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Lines {
    pub added: u64,
    pub removed: u64,
}

/// The lines each of `changed` gained and lost from `before` to `after`:
/// a line is counted as many times as it is written, so a line moved is
/// neither, and one changed is one taken out and one added. A file made is
/// all added; one removed, all taken out.
pub fn lines_changed(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
    changed: &[String],
) -> BTreeMap<String, Lines> {
    fn count(text: Option<&String>) -> BTreeMap<&str, i64> {
        let mut n: BTreeMap<&str, i64> = BTreeMap::new();
        for line in text.map(String::as_str).unwrap_or("").lines() {
            *n.entry(line).or_default() += 1;
        }
        n
    }
    changed
        .iter()
        .map(|path| {
            let (was, now) = (count(before.get(path)), count(after.get(path)));
            let more = |a: &BTreeMap<&str, i64>, b: &BTreeMap<&str, i64>| {
                a.iter()
                    .map(|(line, n)| (n - b.get(line).copied().unwrap_or(0)).max(0))
                    .sum::<i64>()
                    .unsigned_abs()
            };
            (
                path.clone(),
                Lines {
                    added: more(&now, &was),
                    removed: more(&was, &now),
                },
            )
        })
        .collect()
}

/// The most versions of a design which may have a name. A version with a
/// name is kept however many are saved after it.
pub const DESIGN_VERSIONS_NAMED: usize = 20;

/// What went wrong in the users' store, its database or what it holds. It is
/// not a world's `StorageError`, so a failure is never said to be the other's.
#[derive(Debug)]
pub struct UsersError(pub String);

impl std::fmt::Display for UsersError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsersError {}

/// What the identity provider says of a user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    /// The provider's `sub`, which never changes.
    pub id: String,
    pub email: Option<String>,
    pub name: Option<String>,
}

/// A user as the server's operators see them (see The server's users in
/// docs/server/signing-in.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSummary {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Milliseconds since the Unix epoch: when they first signed in, and
    /// when they were last seen, which a session's refresh keeps to within
    /// about an hour.
    pub first_seen: u64,
    pub last_seen: u64,
    /// Made a GM by an operator, beside the server's list of GMs.
    pub gm: bool,
    /// An operator has stopped them signing in.
    pub blocked: bool,
    /// The worlds they belong to, by id, comparing bytes.
    pub worlds: Vec<WorldRole>,
    /// The version of the first sign-in page they last read, if any.
    pub welcome_version: Option<String>,
    /// When they asked the operators to remove their account, while it waits
    /// (see Asking the operator to remove an account in docs/server/signing-in.md).
    pub removal_asked: Option<u64>,
}

/// A user's request to have their account removed, as they see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovalAsk {
    /// When they asked, while the request waits.
    pub asked: Option<u64>,
    /// When an operator turned the request down, until they ask again or
    /// dismiss it.
    pub turned_down: Option<u64>,
}

/// What the server's operators say on the first sign-in page (see The
/// operator's part in MVP62.md).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WelcomeWords {
    /// Their words for a section, by its id, in place of Charming's; and
    /// `own`, their own section.
    pub words: BTreeMap<String, String>,
    /// The least age the server is for, if they set one.
    pub min_age: Option<u8>,
    /// How to reach the operators, in their words, if they gave it.
    pub contact: Option<String>,
}

/// What came of keeping a signature (see `UserStore::add_signature`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureKept {
    Kept,
    /// Its signer has signed that agreement already, or the signature is
    /// countersigned already.
    Twice,
    /// The agreement is retired, or gone.
    Retired,
    /// The key is removed, or gone.
    KeyGone,
    /// The signature to countersign is gone, as its signer was removed.
    SignatureGone,
}

/// A key a user signs agreements with: its public half alone, as a JSON
/// Web Key, which the server checks signatures against (see Agreements
/// recorded and signed in MVP62.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserKey {
    pub id: String,
    /// The user's name for it, e.g. "Laptop".
    pub label: String,
    pub public_key: serde_json::Value,
    /// Milliseconds since the Unix epoch.
    pub added: u64,
    /// When it was removed, if it was: it signs no more, and what it signed
    /// stays signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u64>,
}

/// One of a table's agreements, word for word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreement {
    pub id: String,
    pub world: String,
    pub title: String,
    pub text: String,
    /// The text's SHA-256, as hex, which a signature names.
    pub sha256: String,
    /// Who added it, by id, without a reference, so it outlasts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_by: Option<String>,
    pub added: u64,
    /// When it was retired, if it was: kept, with its signatures, and
    /// signed no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired: Option<u64>,
    /// How many who had signed it have since been removed, with their
    /// signatures.
    pub removed_signers: u64,
}

/// A signature of an agreement, or the GM's countersignature of one: the
/// statement signed, as it was signed, and the key it was signed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgreementSignature {
    pub id: String,
    pub agreement: String,
    pub signer: String,
    pub key: String,
    pub statement: String,
    /// In base64url, as the browser made it.
    pub signature: String,
    pub signed: u64,
    /// The signature this countersigns, for the GM's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub countersigns: Option<String>,
}

/// A user's latest read of the first sign-in page (see Reading it recorded
/// in MVP62.md). Only the latest is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WelcomeRead {
    /// The page's version as they read it: a SHA-256, as hex.
    pub version: String,
    /// Milliseconds since the Unix epoch.
    pub at: u64,
    /// Each section's version as they read it, by its id, so what changed
    /// since can be marked.
    pub sections: BTreeMap<String, String>,
    /// The least age they said they were, where one was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<u8>,
}

/// How long an invitation is kept after it has run out, milliseconds: it
/// cannot be used, and nothing lists it, so only a server's clocks which
/// differ could want it back.
pub const INVITE_KEPT_AFTER_EXPIRY: u64 = 30 * 24 * 60 * 60 * 1000;

/// How long a draft nobody has touched is kept, milliseconds: a year. A
/// draft waiting for a GM is never cleared (see Clearing in docs/server/users.md).
pub const DRAFT_KEPT_IDLE: u64 = 365 * 24 * 60 * 60 * 1000;

/// What `clear_old` cleared.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cleared {
    pub invites: u64,
    pub drafts: u64,
}

/// What the server's operators have said of users, which every request
/// is held to: who they made GMs, and who they blocked, by id; and when
/// each user's sessions were last ended, by signing out or being blocked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    pub gms: BTreeSet<String>,
    pub blocked: BTreeSet<String>,
    /// Milliseconds since the Unix epoch: a session signed in at or before
    /// it is refused, and so is its refresh.
    pub sessions_from: BTreeMap<String, u64>,
}

/// What asking for a turn at renewing a user's sign-in gives (see
/// `UserStore::claim_renewal`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenewalTurn {
    /// Another device of theirs has it.
    Taken,
    /// It is the asker's, with the provider's newest refresh token for the
    /// user, if one is kept.
    Given(Option<String>),
}

/// Something one of the server's operators did, as it is recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperatorAct {
    /// Milliseconds since the Unix epoch.
    pub at: u64,
    /// The operator's user id, or none for the server's token.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operator: Option<String>,
    /// How they are shown: their email, or else their name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operator_name: Option<String>,
    /// What was done, e.g. `blocked`, for a client to tell acts apart.
    pub act: String,
    /// The user or world it was done to, by id.
    pub subject: String,
    /// What was done, in words, e.g. "Blocked ann@example.org".
    pub said: String,
}

/// What a user is in a world. The GM can do everything the player can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Player,
    Gm,
}

impl Role {
    pub(super) fn text(self) -> &'static str {
        match self {
            Role::Player => "player",
            Role::Gm => "gm",
        }
    }

    pub(super) fn from_text(text: &str) -> Result<Role, UsersError> {
        match text {
            "player" => Ok(Role::Player),
            "gm" => Ok(Role::Gm),
            other => Err(UsersError(format!("unknown role `{other}`"))),
        }
    }
}

/// A standing invitation to a world (see Who is who in a world in docs/server/roles.md). Its code is given once,
/// and only its hash is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub id: String,
    pub role: Role,
    /// Milliseconds since the Unix epoch.
    pub expires: u64,
    /// The key of the seat it is for, which whoever joins with it takes if it
    /// is free: a player's invitation may name one, a GM's never does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
}

/// A world a user belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldRole {
    pub id: String,
    pub role: Role,
    /// The key of the seat they hold in it, if they hold one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    /// They created it, so only they, and the server's operators, may remove it (see Who is who in a world in docs/server/roles.md).
    #[serde(default)]
    pub creator: bool,
}

/// A user who belongs to a world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub role: Role,
    /// They created the world, so replacing its tokens keeps them.
    pub creator: bool,
    /// The key of the seat they hold, in a world with several (see Players and seats in docs/engine/seats.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
}

/// A character in a user's library. It belongs to a game system, not a world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: String,
    /// The game system's directory name, e.g. `uugh`.
    pub system: String,
    /// The game system's version when the character was made.
    pub system_version: String,
    pub name: String,
    /// In the form a world stores them, so no number is inexact.
    pub attributes: BTreeMap<String, Value>,
    /// Milliseconds since the Unix epoch.
    pub created: u64,
    pub updated: u64,
    /// The version of the game system whose rules it was made by, if it was
    /// made by them and not changed by hand since (see Creation in docs/engine/characters.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<String>,
    /// What it has of the game system's definitions.
    #[serde(default)]
    pub items: Vec<HeldItem>,
    /// The entity type it is, if it was made by a choice process.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// The choices it was made from, which an edit starts from (see
    /// Editing a character in play in docs/engine/characters.md). They are not shown.
    #[serde(default, skip_serializing)]
    pub made_from: Option<Draft>,
    /// Every edit applied to it, oldest first: append-only.
    #[serde(default)]
    pub edits: Vec<AppliedEdit>,
    /// How many of `edits` there were when it was last taken back from a
    /// world: the rest were made since it last played.
    #[serde(default)]
    pub edits_played: u64,
    /// The GM sent back its last offer, and why, until it is offered again
    /// (see Sending back what a player brings in docs/engine/characters.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_back: Option<SentBack>,
    /// Its owner shows it to the GMs of the worlds they belong to, who may
    /// read it and never change it (see Who can reach a character in
    /// docs/server/users.md).
    #[serde(default)]
    pub shown_to_gms: bool,
    /// Its portrait, by the id of the picture in its owner's library: the
    /// character's own, which goes with it into a world and back (see A
    /// character's portrait in docs/engine/characters.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait: Option<String>,
}

/// An offer the GM did not take, with the GM's reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentBack {
    pub world: String,
    pub seat: String,
    pub reason: String,
}

impl Character {
    /// The edits made in the library since it last played, or since it was
    /// made, which an offer shows the GM (see Edits on an offer in
    /// docs/engine/characters.md).
    pub fn edits_since_played(&self) -> &[AppliedEdit] {
        let from = usize::try_from(self.edits_played).unwrap_or(usize::MAX);
        self.edits.get(from..).unwrap_or(&[])
    }
}

/// A character being made, as a user's library keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredDraft {
    pub id: String,
    pub draft: Draft,
    pub updated: u64,
}

/// Where a library character is. Its id is the key, which is what keeps a
/// character in one world at a time (see Library characters in seats in docs/engine/characters.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub character: String,
    pub owner: String,
    pub world: String,
    pub seat: String,
    /// Accepted and in the seat. Otherwise an offer, waiting for the GM.
    pub seated: bool,
    /// The chapter it took the seat in, which a restart of that chapter
    /// would lose.
    pub chapter: u64,
}

/// What a character takes back to its library.
#[derive(Debug, Clone, PartialEq)]
pub struct TakenBack {
    pub name: String,
    pub attributes: BTreeMap<String, Value>,
    pub system_version: String,
    pub items: Vec<HeldItem>,
    /// The world's copy of its choices, which edits in the world changed
    /// (see Where a character's choices live in docs/engine/characters.md). None keeps the
    /// library's.
    pub made_from: Option<Draft>,
    /// Edits applied to it in the world, to add to its own.
    pub edits: Vec<AppliedEdit>,
    /// Its portrait as the world has it.
    pub portrait: PortraitBack,
}

/// What a character's portrait is as it goes back to its library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortraitBack {
    /// The library's stays: the world could not say.
    Unchanged,
    /// The world's portrait, by its picture's id in the library, or none.
    Is(Option<String>),
}
