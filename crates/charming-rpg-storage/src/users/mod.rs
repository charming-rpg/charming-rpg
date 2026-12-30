//! The users of a server, their character libraries, which belong to no world
//! (see Users and their libraries in docs/server/users.md), and who belongs to which world (see Members in docs/server/roles.md).
//! The identity provider says who a user is; this keeps what Charming knows of
//! them. Unlike a world, this is shared by everything on the server, so it
//! lives in PostgreSQL, not in a file per world.
//!
//! Nothing here is game state: real time is only recorded, and no game result
//! depends on it.

mod conn;
mod postgres;
mod rows;
mod schema;
mod types;

pub use charming_rpg_engine::edit::AppliedEdit;
pub use postgres::PostgresUsers;
pub use types::{
    Agreement, AgreementSignature, Character, Cleared, DESIGN_VERSIONS_KEPT, DESIGN_VERSIONS_NAMED,
    DRAFT_KEPT_IDLE, Design, DesignSummary, DesignVersion, DesignWorld, INVITE_KEPT_AFTER_EXPIRY,
    Invite, LibraryAsset, Lines, Member, OperatorAct, Placement, PoolState, PortraitBack,
    Published, Publishing, RemovalAsk, RenewalTurn, Role, SavedPool, SentBack, SignatureKept,
    Standing, StoredDraft, TakenBack, TestKind, UserKey, UserRecord, UserSummary, UsersError,
    WelcomeRead, WelcomeWords, WorldRole, lines_changed,
};

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use charming_rpg_engine::draft::Draft;
use charming_rpg_engine::world::Value;

/// Where users and their characters are kept. Every call about a character
/// names its owner, so one user cannot reach another's. Characters come in a
/// defined order: by system, then name, then id, comparing bytes.
pub trait UserStore: Send + Sync {
    /// How the store's connections are used, if it has a pool of them.
    fn pool_state(&self) -> Option<PoolState> {
        None
    }

    /// Closes the store's connections, as the server stops, waiting up to
    /// `within` for those in use, and refuses every call after. Whether all
    /// are closed: one still in use closes as its call ends.
    fn close(&self, _within: Duration) -> bool {
        true
    }

    /// Records a user, or what has changed about them.
    fn save_user(&self, user: &UserRecord, now: u64) -> Result<(), UsersError>;

    fn add_character(&self, owner: &str, character: &Character) -> Result<(), UsersError>;

    fn characters(&self, owner: &str) -> Result<Vec<Character>, UsersError>;

    /// How many characters a user keeps, for a limit on their library.
    fn count_characters(&self, owner: &str) -> Result<usize, UsersError> {
        Ok(self.characters(owner)?.len())
    }

    fn character(&self, owner: &str, id: &str) -> Result<Option<Character>, UsersError>;

    /// Changes a character's name and attributes, and gives it, if it is
    /// there and not placed in a world. The two are one step, so a placing
    /// can never come between them.
    fn update_character(
        &self,
        owner: &str,
        id: &str,
        name: &str,
        attributes: &BTreeMap<String, Value>,
        now: u64,
    ) -> Result<Option<Character>, UsersError>;

    /// Writes one attribute of a character, what its player writes of it,
    /// e.g. its notes, and gives it, if it is there and not placed in a
    /// world, in one step. Nothing else changes: not `checked`, as what a
    /// player writes is nothing the rules read (see Notes in docs/engine/sheets.md).
    fn write_character_attribute(
        &self,
        owner: &str,
        id: &str,
        attribute: &str,
        value: &Value,
        now: u64,
    ) -> Result<Option<Character>, UsersError>;

    /// Whether there was such a character to remove: one placed in a world
    /// is not removed, in the same step.
    fn remove_character(&self, owner: &str, id: &str) -> Result<bool, UsersError>;

    /// Shows a character to the GMs of its owner's worlds, or hides it, and
    /// gives it, if it is there. It changes nothing of the character, so it
    /// may be done while it is in a world, and leaves `updated` as it was.
    fn show_character(
        &self,
        owner: &str,
        id: &str,
        shown: bool,
    ) -> Result<Option<Character>, UsersError>;

    /// Starts a draft.
    /// Starts a draft, unless the owner has `limit` of its kind already: those
    /// of the same design, or, for a draft with no design, those with none.
    /// The count and the write are held together, so two at once cannot both
    /// pass. False if the owner has that many.
    fn add_draft_within(
        &self,
        owner: &str,
        id: &str,
        draft: &Draft,
        now: u64,
        limit: usize,
    ) -> Result<bool, UsersError>;

    fn add_draft(&self, owner: &str, id: &str, draft: &Draft, now: u64) -> Result<(), UsersError>;
    /// The edits of this world's characters waiting for its GM, each with its
    /// member, by member id, then system, then draft id, comparing bytes: one
    /// read, in place of a member's drafts for each member.
    fn requested_edits(&self, world: &str) -> Result<Vec<(Member, StoredDraft)>, UsersError>;

    /// Clears what nobody can still use, for good: invitations which ran out
    /// `INVITE_KEPT_AFTER_EXPIRY` ago, and drafts untouched for
    /// `DRAFT_KEPT_IDLE`, but for one waiting for a GM. Members of a world
    /// removed by hand are not cleared (see Clearing in docs/server/users.md).
    fn clear_old(&self, now: u64) -> Result<Cleared, UsersError>;

    /// A user's drafts: by system, then id, comparing bytes.
    fn drafts(&self, owner: &str) -> Result<Vec<StoredDraft>, UsersError>;
    fn draft(&self, owner: &str, id: &str) -> Result<Option<StoredDraft>, UsersError>;
    /// How many drafts a user has, without reading them.
    fn draft_count(&self, owner: &str) -> Result<usize, UsersError> {
        Ok(self.drafts(owner)?.len())
    }
    /// Replaces a draft, if it is still at the revision the change was made
    /// from, so two tabs cannot lose each other's choices.
    fn save_draft(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        draft: &Draft,
        now: u64,
    ) -> Result<bool, UsersError>;
    fn remove_draft(&self, owner: &str, id: &str) -> Result<bool, UsersError>;

    /// Removes the drafts of edits of a world's seated characters whose owner
    /// no longer holds the seat, as their characters were taken back, their
    /// members removed, their seats freed or the world removed: an edit of a
    /// seat reads nothing of its character once its owner has left it. The
    /// owner's alone, if one is named, else every owner's. An edit of a seat
    /// which is still held stays, and so does one waiting for the GM, which
    /// the GM applies or sends back. Gives how many it
    /// removed.
    fn clear_unheld_edits(&self, world: &str, owner: Option<&str>) -> Result<u64, UsersError>;
    /// Removes a draft only if it is at this revision, as it is applied, so
    /// two requests cannot both apply it. False if it has gone or moved on.
    fn take_draft(&self, owner: &str, id: &str, from_revision: u64) -> Result<bool, UsersError>;
    /// A draft becomes a character, all at once. False if the draft has gone
    /// or moved on.
    fn finish_draft(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        character: &Character,
    ) -> Result<bool, UsersError>;
    /// An edit is applied: the character is replaced by this, which keeps
    /// its id, and the edit's draft goes, all at once. False if the draft
    /// has gone or moved on, or the character has gone or is placed in a
    /// world.
    fn finish_edit(
        &self,
        owner: &str,
        draft: &str,
        from_revision: u64,
        character: &Character,
    ) -> Result<bool, UsersError>;

    /// Makes a user a member of a world, and gives what they now are. Nobody
    /// loses anything by this: the greater role stays, and so does `creator`.
    fn add_member(
        &self,
        world: &str,
        user: &str,
        role: Role,
        creator: bool,
    ) -> Result<Role, UsersError>;

    /// Whether a user has ever been made a member of a world, kept if they
    /// leave it (see Limits for those signed in in docs/server/api-server.md).
    fn joined_world(&self, user: &str) -> Result<bool, UsersError>;

    fn member_role(&self, world: &str, user: &str) -> Result<Option<Role>, UsersError>;

    /// The worlds a user belongs to, by id, comparing bytes.
    fn worlds_of(&self, user: &str) -> Result<Vec<WorldRole>, UsersError>;

    /// How many worlds a user made, for a limit on them: those they are
    /// the creator of.
    fn worlds_made(&self, user: &str) -> Result<usize, UsersError> {
        let mut made = 0;
        for world in self.worlds_of(user)? {
            if self
                .members(&world.id)?
                .iter()
                .any(|m| m.id == user && m.creator)
            {
                made += 1;
            }
        }
        Ok(made)
    }

    /// The members of a world, by id, comparing bytes.
    fn members(&self, world: &str) -> Result<Vec<Member>, UsersError>;

    /// Whether there was such a member to remove.
    fn remove_member(&self, world: &str, user: &str) -> Result<bool, UsersError>;

    /// Removes everyone from a world but its creator, with what they placed
    /// in it, and takes back its invitations, all at once, as its tokens are
    /// replaced: a failure leaves nobody a way in which they had not before.
    fn keep_creator(&self, world: &str) -> Result<(), UsersError>;

    /// Forgets a world, which is going or was removed by hand: its members,
    /// what is placed in it, its invitations and the design it tests, all at
    /// once, so a new world of its id inherits none of them.
    fn forget_world(&self, world: &str) -> Result<(), UsersError>;

    /// Keeps an invitation, by the hash of its code.
    fn add_invite(&self, world: &str, invite: &Invite, code_hash: &str) -> Result<(), UsersError>;

    /// Uses up the invitation with this code, if it has not run out, and
    /// makes the user a member with its role, all at once, so a failure
    /// loses neither. Gives the role they now have, which may be greater.
    /// A code works once, however close two tries are. Someone made GM gives
    /// up their seat in the same transaction, with whatever is placed in it,
    /// so a library character there is taken back before (see Leaving a
    /// world in docs/engine/statuses.md).
    fn join_by_invite(
        &self,
        world: &str,
        user: &str,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<Role>, UsersError>;
    /// The world a live invitation is to, and the role it gives, without
    /// using it up.
    /// With the key of the seat it names, if it names one.
    fn invitation(
        &self,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<(String, Role, Option<String>)>, UsersError>;

    /// A world's invitations which have not run out, by id, comparing bytes.
    fn invites(&self, world: &str, now: u64) -> Result<Vec<Invite>, UsersError>;

    /// Whether there was such an invitation to take back.
    fn remove_invite(&self, world: &str, id: &str) -> Result<bool, UsersError>;

    /// Gives a member a seat, in place of any they held, and says whether
    /// they got it: nobody else may hold it, and they must be a member.
    fn claim_seat(&self, world: &str, user: &str, character: &str) -> Result<bool, UsersError>;

    /// Frees a seat, and says whether anyone held it.
    fn free_seat(&self, world: &str, character: &str) -> Result<bool, UsersError>;

    /// Offers a character to a seat. False if it is already somewhere, or
    /// its owner is not a member of the world: the membership is held until
    /// the offer is written, so removing the member cannot come between.
    fn place_character(&self, placement: &Placement) -> Result<bool, UsersError>;

    /// Where a character is, if it is anywhere.
    fn placement(&self, character: &str) -> Result<Option<Placement>, UsersError>;

    /// The characters offered to or seated in a world, by seat, then id.
    fn placements(&self, world: &str) -> Result<Vec<Placement>, UsersError>;

    /// The characters offered to or seated in a world, each with its owner's
    /// record of it, in the order of `placements`: one read, in place of a
    /// character's for each. A placement whose character is gone is left out.
    fn placed_characters(&self, world: &str) -> Result<Vec<(Placement, Character)>, UsersError> {
        let mut found = Vec::new();
        for place in self.placements(world)? {
            if let Some(character) = self.character(&place.owner, &place.character)? {
                found.push((place, character));
            }
        }
        Ok(found)
    }

    /// Where a user's characters are, by world, then seat, then id.
    fn placements_of(&self, owner: &str) -> Result<Vec<Placement>, UsersError>;

    /// An offer takes its seat. False if another character is in it.
    fn seat_placement(&self, character: &str, chapter: u64) -> Result<bool, UsersError>;

    /// A seated character goes back to its library with what it gained, all
    /// at once: it replaces what is stored, and its place and seat are given
    /// up. `None` if it was not seated.
    fn take_back(
        &self,
        place: &Placement,
        changed: &TakenBack,
        now: u64,
    ) -> Result<Option<Character>, UsersError>;

    /// Gives a character its portrait, a picture of its owner's library by
    /// its id, or none, if it is there and not placed in a world. The
    /// picture is checked in the same step: one the owner has not is `None`
    /// too, as it is for a character not there. One of the game system's own
    /// pictures, `art:` and a file's name, is kept as it is: the caller has
    /// checked that the game ships it.
    fn set_character_portrait(
        &self,
        owner: &str,
        id: &str,
        portrait: Option<&str>,
        now: u64,
    ) -> Result<Option<Character>, UsersError>;

    /// A character's offer to `world` is withdrawn, refused or given up.
    /// False if it was not offered there: one seated stays, as only taking
    /// it back brings it out of a seat.
    fn withdraw_offer(&self, world: &str, character: &str) -> Result<bool, UsersError>;

    /// The GM sends back an offer, with why: it is no longer offered, and
    /// the character keeps the reason until it is offered again. False if
    /// it was not offered.
    fn send_back(&self, character: &str, reason: &SentBack) -> Result<bool, UsersError>;

    /// Keeps a new design, at its revision, as its first version.
    fn add_design(&self, owner: &str, design: &Design) -> Result<(), UsersError>;
    /// The owner's designs, by name, then id.
    fn designs(&self, owner: &str) -> Result<Vec<DesignSummary>, UsersError>;
    fn design(&self, owner: &str, id: &str) -> Result<Option<Design>, UsersError>;
    /// Saves a design's files, if it is still at `from_revision`, as a new
    /// revision and version, keeping the newest `DESIGN_VERSIONS_KEPT`.
    /// `changed` is each file changed, with its lines (see `lines_changed`). The
    /// new revision, or `None` if another save came first.
    fn save_design(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        files: &BTreeMap<String, String>,
        changed: &BTreeMap<String, Lines>,
        now: u64,
    ) -> Result<Option<u64>, UsersError>;
    /// Names a version, or takes its name off with `None`. False if the
    /// owner has no such design, or it keeps no such version.
    fn name_design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        name: Option<&str>,
    ) -> Result<bool, UsersError>;
    /// Its versions kept, newest first, without their files.
    fn design_versions(&self, owner: &str, id: &str) -> Result<Vec<DesignVersion>, UsersError>;
    /// One version kept, with its files.
    fn design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
    ) -> Result<Option<DesignVersion>, UsersError>;
    fn remove_design(&self, owner: &str, id: &str) -> Result<bool, UsersError>;
    /// The party the encounter builder measures the owner's design against,
    /// as the server wrote it (see The builder in MVP44.md).
    fn design_party(&self, owner: &str, id: &str) -> Result<Option<serde_json::Value>, UsersError>;
    /// Keeps it, if the owner has the design. It is no part of its files or
    /// versions.
    fn set_design_party(
        &self,
        owner: &str,
        id: &str,
        party: &serde_json::Value,
    ) -> Result<bool, UsersError>;

    /// Publishes the owner's design as scenario `scenario`, with these
    /// files, at `revision`, in place of what it published before, unless
    /// another design has published `scenario`.
    fn publish_design(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        scenario: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<Publishing, UsersError>;
    /// The lineage its archives carry, once it has one.
    fn design_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError>;
    /// Gives the design a lineage, its first archive's or the one it was
    /// imported from. False if the owner has no such design.
    fn set_design_lineage(&self, owner: &str, id: &str, lineage: &str) -> Result<bool, UsersError>;
    /// The owner's design of this lineage, the first by id if two share it.
    fn design_of_lineage(&self, owner: &str, lineage: &str) -> Result<Option<String>, UsersError>;
    /// The lineage its archives carry, once the character has one.
    fn character_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError>;
    /// Gives the library character a lineage, its first archive's or the
    /// one it was imported from. False if the owner has no such character.
    fn set_character_lineage(
        &self,
        owner: &str,
        id: &str,
        lineage: &str,
    ) -> Result<bool, UsersError>;
    /// Takes the design out of New world. False if it was not published.
    fn unpublish_design(&self, owner: &str, id: &str) -> Result<bool, UsersError>;
    /// What the owner has published, by scenario.
    fn published(&self, owner: &str) -> Result<Vec<Published>, UsersError>;
    /// The design published as `scenario`, whoever's it is.
    fn published_as(&self, scenario: &str) -> Result<Option<Published>, UsersError>;

    /// Records a world made from the owner's design, to play or to draw in.
    fn add_design_world(
        &self,
        owner: &str,
        design: &str,
        world: &str,
        made: u64,
        kind: TestKind,
    ) -> Result<(), UsersError>;
    /// The worlds made from the owner's designs, by design, then when they
    /// were made, then world. A design removed takes its rows with it.
    fn design_worlds(&self, owner: &str) -> Result<Vec<DesignWorld>, UsersError>;

    fn add_pool(&self, owner: &str, pool: &SavedPool) -> Result<(), UsersError>;
    /// The owner's saved pools, by game system, then name, then id.
    fn pools(&self, owner: &str) -> Result<Vec<SavedPool>, UsersError>;
    /// Renames one, if the owner has it.
    fn rename_pool(&self, owner: &str, id: &str, name: &str) -> Result<bool, UsersError>;
    fn remove_pool(&self, owner: &str, id: &str) -> Result<bool, UsersError>;

    fn add_library_asset(&self, owner: &str, asset: &LibraryAsset) -> Result<(), UsersError>;
    /// The owner's pictures and sounds, the newest first.
    fn library_assets(&self, owner: &str) -> Result<Vec<LibraryAsset>, UsersError>;
    fn library_asset(&self, owner: &str, id: &str) -> Result<Option<LibraryAsset>, UsersError>;
    /// Keeps what has changed of one, by its id, if the owner has it.
    fn change_library_asset(&self, owner: &str, asset: &LibraryAsset) -> Result<bool, UsersError>;
    fn remove_library_asset(&self, owner: &str, id: &str) -> Result<bool, UsersError>;
    /// How many the owner has, and how many bytes their files come to.
    fn library_held(&self, owner: &str) -> Result<(u64, u64), UsersError>;
    /// Every file any library holds, by hash, for sweeping the file store.
    fn library_hashes(&self) -> Result<BTreeSet<String>, UsersError>;

    /// Every user recorded, by id, comparing bytes (see The server's users
    /// in docs/server/signing-in.md).
    fn users(&self) -> Result<Vec<UserSummary>, UsersError>;
    /// Who the operators made GMs, and who they blocked.
    fn standing(&self) -> Result<Standing, UsersError>;
    /// Makes a user a GM, or not. False if there is no such user.
    fn set_gm(&self, user: &str, gm: bool) -> Result<bool, UsersError>;
    /// Blocks a user from signing in, or not. False if there is no such user.
    fn set_blocked(&self, user: &str, blocked: bool) -> Result<bool, UsersError>;
    /// Ends every session of a user signed in at or before `at`, keeping a
    /// later time already kept, and forgets the provider's refresh token for
    /// them. False if there is no such user.
    fn end_sessions(&self, user: &str, at: u64) -> Result<bool, UsersError>;
    /// Keeps the provider's refresh token for a user who has just signed in,
    /// in place of any before it, and ends any turn at renewing them, which
    /// had the one before. False if there is no such user.
    fn keep_provider_token(&self, user: &str, token: &str) -> Result<bool, UsersError>;
    /// Takes the turn at renewing a user's sign-in, until `until`, if nobody
    /// has it at `now`, on any server sharing the store: the provider's token
    /// is used once, so two devices may not use it at the same time. A user
    /// not recorded has no token and no turns, and is always given one.
    fn claim_renewal(&self, user: &str, now: u64, until: u64) -> Result<RenewalTurn, UsersError>;
    /// Ends the turn which was to last until `until`, and keeps `next`, if
    /// there is one, as the provider's token, where the one kept is still
    /// `read`, which the turn was given: signing in or out meanwhile wins.
    fn finish_renewal(
        &self,
        user: &str,
        until: u64,
        read: Option<&str>,
        next: Option<&str>,
    ) -> Result<(), UsersError>;
    /// Removes a user, and with them their library, drafts, designs, pools
    /// and places in worlds. False if there was no such user.
    fn remove_user(&self, user: &str) -> Result<bool, UsersError>;
    fn record_act(&self, act: &OperatorAct) -> Result<(), UsersError>;
    /// The latest acts recorded, newest first.
    fn acts(&self, limit: u32) -> Result<Vec<OperatorAct>, UsersError>;

    /// What the operators say on the first sign-in page: nothing, until
    /// they say something (see The operator's part in MVP62.md).
    fn welcome_words(&self) -> Result<WelcomeWords, UsersError>;
    /// Replaces what the operators say on the first sign-in page.
    /// Replaces what the operators say, if it is still `before`, what the
    /// change was made from. False if another change came first.
    fn set_welcome_words(
        &self,
        before: &WelcomeWords,
        words: &WelcomeWords,
    ) -> Result<bool, UsersError>;
    /// A user's request to have their account removed, as they see it.
    /// Nothing asked for a user there is not.
    fn removal_ask(&self, user: &str) -> Result<RemovalAsk, UsersError>;
    /// Asks for a user's account to be removed, at `at`. A request which
    /// waits is kept as it was, so asking twice is one request. False if
    /// there is no such user.
    fn ask_removal(&self, user: &str, at: u64) -> Result<bool, UsersError>;
    /// Takes the request back, or dismisses what was said of it. False if
    /// there is no such user.
    fn withdraw_removal(&self, user: &str) -> Result<bool, UsersError>;
    /// Turns a waiting request down, at `at`. False if none waits.
    fn turn_down_removal(&self, user: &str, at: u64) -> Result<bool, UsersError>;

    /// A user's latest read of the first sign-in page, if they have read it.
    fn welcome_read(&self, user: &str) -> Result<Option<WelcomeRead>, UsersError>;
    /// Keeps a user's read of the first sign-in page in place of the one
    /// before. False if there is no such user.
    fn read_welcome(&self, user: &str, read: &WelcomeRead) -> Result<bool, UsersError>;

    /// Keeps a key a user signs with.
    fn add_key(&self, owner: &str, key: &UserKey) -> Result<(), UsersError>;
    /// A user's keys, those removed too, oldest first.
    fn keys(&self, owner: &str) -> Result<Vec<UserKey>, UsersError>;
    /// Marks a user's key removed at `at`. False if they have no such key
    /// not yet removed.
    fn remove_key(&self, owner: &str, id: &str, at: u64) -> Result<bool, UsersError>;
    /// Keeps an agreement, unless the world has `most` already, retired
    /// ones too (the count and the insert are one step, so two at once
    /// cannot pass the limit). False if it has.
    fn add_agreement(&self, agreement: &Agreement, most: usize) -> Result<bool, UsersError>;
    /// A world's agreements, retired too, oldest first.
    fn agreements(&self, world: &str) -> Result<Vec<Agreement>, UsersError>;
    /// Retires one of a world's agreements at `at`. False if it has no such
    /// agreement not yet retired.
    fn retire_agreement(&self, world: &str, id: &str, at: u64) -> Result<bool, UsersError>;
    /// Keeps a signature, or a countersignature, if the agreement is not
    /// retired, the key is the signer's and not removed, and the signature
    /// countersigned is still there, all as it is kept, so none can go
    /// between a check and the insert.
    fn add_signature(&self, signature: &AgreementSignature) -> Result<SignatureKept, UsersError>;
    /// Every signature of a world's agreements, oldest first.
    fn signatures(&self, world: &str) -> Result<Vec<AgreementSignature>, UsersError>;
}
