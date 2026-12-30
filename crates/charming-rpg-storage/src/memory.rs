//! A `UserStore` held in memory, for tests, which need no database. It is
//! behind the `memory` feature, so a server cannot be built on it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use charming_rpg_engine::draft::Draft;
use charming_rpg_engine::world::Value;

use crate::users::{
    Agreement, AgreementSignature, Character, Cleared, DESIGN_VERSIONS_KEPT, DRAFT_KEPT_IDLE,
    Design, DesignSummary, DesignVersion, DesignWorld, INVITE_KEPT_AFTER_EXPIRY, Invite,
    LibraryAsset, Member, OperatorAct, Placement, PortraitBack, Published, Publishing, RemovalAsk,
    RenewalTurn, Role, SavedPool, SentBack, SignatureKept, Standing, StoredDraft, TakenBack,
    TestKind, UserKey, UserRecord, UserStore, UserSummary, UsersError, WelcomeRead, WelcomeWords,
    WorldRole,
};

/// A user kept in memory: what the provider says, and what the server
/// keeps of them.
struct KeptUser {
    record: UserRecord,
    first_seen: u64,
    last_seen: u64,
    gm: bool,
    blocked: bool,
    sessions_from: Option<u64>,
    provider_token: Option<String>,
    renewing_until: Option<u64>,
    welcome_read: Option<WelcomeRead>,
    removal: RemovalAsk,
    joined_world: bool,
}

/// A member kept in memory.
struct Seated {
    role: Role,
    creator: bool,
    character: Option<String>,
}

/// By user.
type WorldMembers = BTreeMap<String, Seated>;

/// Users kept in memory, for tests and for trying things out.
#[derive(Default)]
pub struct MemoryUsers {
    /// By owner, then id.
    characters: Mutex<BTreeMap<String, BTreeMap<String, Character>>>,
    drafts: Mutex<BTreeMap<(String, String), StoredDraft>>,
    users: Mutex<BTreeMap<String, KeptUser>>,
    /// Oldest first.
    acts: Mutex<Vec<OperatorAct>>,
    welcome: Mutex<WelcomeWords>,
    /// By owner, oldest first.
    keys: Mutex<BTreeMap<String, Vec<UserKey>>>,
    /// Oldest first, every world's.
    agreements: Mutex<Vec<Agreement>>,
    /// Oldest first, every agreement's.
    signatures: Mutex<Vec<AgreementSignature>>,
    /// By world.
    members: Mutex<BTreeMap<String, WorldMembers>>,
    /// By the hash of its code: the world, and the invitation.
    invites: Mutex<BTreeMap<String, (String, Invite)>>,
    /// By character.
    placements: Mutex<BTreeMap<String, Placement>>,
    /// By owner and id.
    designs: Mutex<BTreeMap<(String, String), KeptDesign>>,
    /// By owner and id.
    pools: Mutex<BTreeMap<(String, String), SavedPool>>,
    /// By owner and id.
    library: Mutex<BTreeMap<(String, String), LibraryAsset>>,
    /// By world: its owner, design and when it was made.
    design_worlds: Mutex<BTreeMap<String, (String, String, u64, TestKind)>>,
    /// By owner and design: the party the encounter builder measures by.
    design_parties: Mutex<BTreeMap<(String, String), serde_json::Value>>,
    /// By owner and design: what it published.
    published: Mutex<BTreeMap<(String, String), Published>>,
    /// By owner and design: the lineage its archives carry.
    lineages: Mutex<BTreeMap<(String, String), String>>,
    /// By owner and library character: the lineage its archives carry.
    character_lineages: Mutex<BTreeMap<(String, String), String>>,
}

/// A design, and its versions, oldest first.
type KeptDesign = (Design, Vec<DesignVersion>);

/// What a lock holds, also after a test which held it panicked.
fn locked<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MemoryUsers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Releases every character this says should go.
    fn release(&self, gone: impl Fn(&Placement) -> bool) {
        self.placed().retain(|_, p| !gone(p));
    }

    fn forget_invites(&self, world: &str) {
        let mut all = locked(&self.invites);
        all.retain(|_, (w, _)| w != world);
    }

    fn placed(&self) -> MutexGuard<'_, BTreeMap<String, Placement>> {
        locked(&self.placements)
    }

    fn all_drafts(&self) -> MutexGuard<'_, BTreeMap<(String, String), StoredDraft>> {
        locked(&self.drafts)
    }

    /// What is recorded of a user.
    pub fn user(&self, id: &str) -> Option<UserRecord> {
        let users = locked(&self.users);
        users.get(id).map(|u| u.record.clone())
    }

    fn kept_users(&self) -> MutexGuard<'_, BTreeMap<String, KeptUser>> {
        locked(&self.users)
    }
}

impl UserStore for MemoryUsers {
    fn save_user(&self, user: &UserRecord, now: u64) -> Result<(), UsersError> {
        let mut users = self.kept_users();
        let kept = users.entry(user.id.clone()).or_insert_with(|| KeptUser {
            record: user.clone(),
            first_seen: now,
            last_seen: now,
            gm: false,
            blocked: false,
            sessions_from: None,
            provider_token: None,
            renewing_until: None,
            welcome_read: None,
            removal: RemovalAsk::default(),
            joined_world: false,
        });
        kept.record = user.clone();
        kept.last_seen = now;
        Ok(())
    }

    fn add_character(&self, owner: &str, character: &Character) -> Result<(), UsersError> {
        if self.user(owner).is_none() {
            return Err(UsersError(format!("there is no user `{owner}`")));
        }
        let mut all = locked(&self.characters);
        all.entry(owner.to_string())
            .or_default()
            .insert(character.id.clone(), character.clone());
        Ok(())
    }

    fn characters(&self, owner: &str) -> Result<Vec<Character>, UsersError> {
        let all = locked(&self.characters);
        let mut found: Vec<Character> = all
            .get(owner)
            .map(|own| own.values().cloned().collect())
            .unwrap_or_default();
        found.sort_by(|a, b| (&a.system, &a.name, &a.id).cmp(&(&b.system, &b.name, &b.id)));
        Ok(found)
    }

    fn character(&self, owner: &str, id: &str) -> Result<Option<Character>, UsersError> {
        let all = locked(&self.characters);
        Ok(all.get(owner).and_then(|own| own.get(id)).cloned())
    }

    fn update_character(
        &self,
        owner: &str,
        id: &str,
        name: &str,
        attributes: &BTreeMap<String, Value>,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let mut all = locked(&self.characters);
        if self.placed().contains_key(id) {
            return Ok(None);
        }
        let found = all.get_mut(owner).and_then(|own| own.get_mut(id));
        Ok(found.map(|character| {
            character.name = name.to_string();
            character.attributes.clone_from(attributes);
            character.updated = now;
            character.checked = None;
            character.clone()
        }))
    }

    fn write_character_attribute(
        &self,
        owner: &str,
        id: &str,
        attribute: &str,
        value: &Value,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let mut all = locked(&self.characters);
        if self.placed().contains_key(id) {
            return Ok(None);
        }
        let found = all.get_mut(owner).and_then(|own| own.get_mut(id));
        Ok(found.map(|character| {
            character
                .attributes
                .insert(attribute.to_string(), value.clone());
            character.updated = now;
            character.clone()
        }))
    }

    fn set_character_portrait(
        &self,
        owner: &str,
        id: &str,
        portrait: Option<&str>,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let mut all = locked(&self.characters);
        if self.placed().contains_key(id) {
            return Ok(None);
        }
        // One of the game system's own pictures, `art:` and a file's name,
        // is no library picture: the server has checked the game ships it
        if let Some(picture) = portrait.filter(|p| !p.starts_with("art:")) {
            let library = locked(&self.library);
            let held = library.get(&(owner.to_string(), picture.to_string()));
            if held.is_none_or(|a| a.kind != "picture") {
                return Ok(None);
            }
        }
        let found = all.get_mut(owner).and_then(|own| own.get_mut(id));
        Ok(found.map(|character| {
            character.portrait = portrait.map(str::to_string);
            character.updated = now;
            character.clone()
        }))
    }

    fn show_character(
        &self,
        owner: &str,
        id: &str,
        shown: bool,
    ) -> Result<Option<Character>, UsersError> {
        let mut all = locked(&self.characters);
        let found = all.get_mut(owner).and_then(|own| own.get_mut(id));
        Ok(found.map(|character| {
            character.shown_to_gms = shown;
            character.clone()
        }))
    }

    fn add_draft(&self, owner: &str, id: &str, draft: &Draft, now: u64) -> Result<(), UsersError> {
        if self.user(owner).is_none() {
            return Err(UsersError(format!("there is no user `{owner}`")));
        }
        let stored = StoredDraft {
            id: id.to_string(),
            draft: draft.clone(),
            updated: now,
        };
        self.all_drafts()
            .insert((owner.to_string(), id.to_string()), stored);
        Ok(())
    }

    fn add_draft_within(
        &self,
        owner: &str,
        id: &str,
        draft: &Draft,
        now: u64,
        limit: usize,
    ) -> Result<bool, UsersError> {
        if self.user(owner).is_none() {
            return Err(UsersError(format!("there is no user `{owner}`")));
        }
        let design = draft.design.as_ref().map(|d| &d.design);
        // Held from the count to the write.
        let mut all = self.all_drafts();
        let held = all
            .iter()
            .filter(|((who, _), d)| {
                who == owner && d.draft.design.as_ref().map(|d| &d.design) == design
            })
            .count();
        if held >= limit {
            return Ok(false);
        }
        let stored = StoredDraft {
            id: id.to_string(),
            draft: draft.clone(),
            updated: now,
        };
        all.insert((owner.to_string(), id.to_string()), stored);
        Ok(true)
    }

    fn requested_edits(&self, world: &str) -> Result<Vec<(Member, StoredDraft)>, UsersError> {
        let mut found = Vec::new();
        for member in self.members(world)? {
            let mut waiting: Vec<StoredDraft> = self
                .drafts(&member.id)?
                .into_iter()
                .filter(|d| {
                    d.draft
                        .editing
                        .as_ref()
                        .is_some_and(|e| e.requested && e.world.as_deref() == Some(world))
                })
                .collect();
            waiting.sort_by(|a, b| (&a.draft.system, &a.id).cmp(&(&b.draft.system, &b.id)));
            found.extend(waiting.into_iter().map(|d| (member.clone(), d)));
        }
        Ok(found)
    }

    fn clear_old(&self, now: u64) -> Result<Cleared, UsersError> {
        let invites_before = now.saturating_sub(INVITE_KEPT_AFTER_EXPIRY);
        let drafts_before = now.saturating_sub(DRAFT_KEPT_IDLE);
        let mut invites = locked(&self.invites);
        let held = invites.len();
        invites.retain(|_, (_, invite)| invite.expires >= invites_before);
        let cleared_invites = held - invites.len();
        let mut drafts = self.all_drafts();
        let held = drafts.len();
        drafts.retain(|_, d| {
            d.updated >= drafts_before || d.draft.editing.as_ref().is_some_and(|e| e.requested)
        });
        Ok(Cleared {
            invites: u64::try_from(cleared_invites).unwrap_or(u64::MAX),
            drafts: u64::try_from(held - drafts.len()).unwrap_or(u64::MAX),
        })
    }

    fn draft_count(&self, owner: &str) -> Result<usize, UsersError> {
        Ok(self
            .all_drafts()
            .keys()
            .filter(|(who, _)| who == owner)
            .count())
    }

    fn drafts(&self, owner: &str) -> Result<Vec<StoredDraft>, UsersError> {
        let all = self.all_drafts();
        let mut found: Vec<StoredDraft> = all
            .iter()
            .filter(|((who, _), _)| who == owner)
            .map(|(_, d)| d.clone())
            .collect();
        found.sort_by(|a, b| (&a.draft.system, &a.id).cmp(&(&b.draft.system, &b.id)));
        Ok(found)
    }

    fn draft(&self, owner: &str, id: &str) -> Result<Option<StoredDraft>, UsersError> {
        let key = (owner.to_string(), id.to_string());
        Ok(self.all_drafts().get(&key).cloned())
    }

    fn save_draft(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        draft: &Draft,
        now: u64,
    ) -> Result<bool, UsersError> {
        let key = (owner.to_string(), id.to_string());
        let mut all = self.all_drafts();
        match all.get_mut(&key) {
            Some(stored) if stored.draft.revision == from_revision => {
                stored.draft = draft.clone();
                stored.updated = now;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn take_draft(&self, owner: &str, id: &str, from_revision: u64) -> Result<bool, UsersError> {
        let key = (owner.to_string(), id.to_string());
        let mut all = self.all_drafts();
        if all
            .get(&key)
            .is_none_or(|d| d.draft.revision != from_revision)
        {
            return Ok(false);
        }
        Ok(all.remove(&key).is_some())
    }

    fn remove_draft(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        let key = (owner.to_string(), id.to_string());
        Ok(self.all_drafts().remove(&key).is_some())
    }

    fn clear_unheld_edits(&self, world: &str, owner: Option<&str>) -> Result<u64, UsersError> {
        let seated: Vec<Placement> = self
            .placed()
            .values()
            .filter(|p| p.world == world && p.seated)
            .cloned()
            .collect();
        let mut all = self.all_drafts();
        let before = all.len();
        all.retain(|(who, _), stored| {
            let Some(editing) = stored.draft.editing.as_ref() else {
                return true;
            };
            let held = seated.iter().any(|p| {
                p.owner == *who
                    && p.seat == editing.character
                    && editing.library.as_ref().is_none_or(|l| *l == p.character)
            });
            editing.world.as_deref() != Some(world)
                || editing.requested
                || owner.is_some_and(|o| o != who)
                || held
        });
        Ok((before - all.len()) as u64)
    }

    fn finish_draft(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        character: &Character,
    ) -> Result<bool, UsersError> {
        let key = (owner.to_string(), id.to_string());
        {
            let mut all = self.all_drafts();
            if all
                .get(&key)
                .is_none_or(|d| d.draft.revision != from_revision)
            {
                return Ok(false);
            }
            all.remove(&key);
        }
        self.add_character(owner, character)?;
        Ok(true)
    }

    fn finish_edit(
        &self,
        owner: &str,
        draft: &str,
        from_revision: u64,
        character: &Character,
    ) -> Result<bool, UsersError> {
        let key = (owner.to_string(), draft.to_string());
        let mut drafts = self.all_drafts();
        if drafts
            .get(&key)
            .is_none_or(|d| d.draft.revision != from_revision)
        {
            return Ok(false);
        }
        let mut all = locked(&self.characters);
        if self.placed().contains_key(&character.id) {
            return Ok(false);
        }
        let Some(found) = all
            .get_mut(owner)
            .and_then(|own| own.get_mut(&character.id))
        else {
            return Ok(false);
        };
        let created = found.created;
        *found = character.clone();
        found.created = created;
        drafts.remove(&key);
        Ok(true)
    }

    fn remove_character(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        let mut all = locked(&self.characters);
        if self.placed().contains_key(id) {
            return Ok(false);
        }
        Ok(all
            .get_mut(owner)
            .is_some_and(|own| own.remove(id).is_some()))
    }

    fn add_member(
        &self,
        world: &str,
        user: &str,
        role: Role,
        creator: bool,
    ) -> Result<Role, UsersError> {
        if self.user(user).is_none() {
            return Err(UsersError(format!("there is no user `{user}`")));
        }
        let mut all = locked(&self.members);
        let member = all
            .entry(world.to_string())
            .or_default()
            .entry(user.to_string())
            .or_insert(Seated {
                role,
                creator,
                character: None,
            });
        member.role = member.role.max(role);
        member.creator = member.creator || creator;
        let role = member.role;
        drop(all);
        if let Some(kept) = self.kept_users().get_mut(user) {
            kept.joined_world = true;
        }
        Ok(role)
    }

    fn joined_world(&self, user: &str) -> Result<bool, UsersError> {
        Ok(self.kept_users().get(user).is_some_and(|u| u.joined_world))
    }

    fn member_role(&self, world: &str, user: &str) -> Result<Option<Role>, UsersError> {
        let all = locked(&self.members);
        Ok(all.get(world).and_then(|w| w.get(user)).map(|m| m.role))
    }

    fn worlds_of(&self, user: &str) -> Result<Vec<WorldRole>, UsersError> {
        let all = locked(&self.members);
        Ok(all
            .iter()
            .filter_map(|(world, members)| {
                members.get(user).map(|m| WorldRole {
                    id: world.clone(),
                    role: m.role,
                    seat: m.character.clone(),
                    creator: m.creator,
                })
            })
            .collect())
    }

    fn members(&self, world: &str) -> Result<Vec<Member>, UsersError> {
        let all = locked(&self.members);
        let Some(members) = all.get(world) else {
            return Ok(Vec::new());
        };
        Ok(members
            .iter()
            .map(|(id, member)| {
                let user = self.user(id);
                Member {
                    id: id.clone(),
                    email: user.as_ref().and_then(|u| u.email.clone()),
                    name: user.and_then(|u| u.name),
                    role: member.role,
                    creator: member.creator,
                    character: member.character.clone(),
                }
            })
            .collect())
    }

    fn remove_member(&self, world: &str, user: &str) -> Result<bool, UsersError> {
        // The members first, and held, as placing a character holds them.
        let mut all = locked(&self.members);
        self.release(|p| p.world == world && p.owner == user);
        Ok(all
            .get_mut(world)
            .is_some_and(|members| members.remove(user).is_some()))
    }

    fn keep_creator(&self, world: &str) -> Result<(), UsersError> {
        let mut all = locked(&self.members);
        if let Some(members) = all.get_mut(world) {
            members.retain(|_, m| m.creator);
            let kept = &*members;
            self.release(|p| p.world == world && !kept.contains_key(&p.owner));
        }
        // Joining holds the invitations, then the members, so not both here.
        drop(all);
        self.forget_invites(world);
        Ok(())
    }

    fn forget_world(&self, world: &str) -> Result<(), UsersError> {
        let mut all = locked(&self.members);
        self.release(|p| p.world == world);
        all.remove(world);
        drop(all);
        self.forget_invites(world);
        let mut agreements = locked(&self.agreements);
        let gone: BTreeSet<String> = agreements
            .iter()
            .filter(|a| a.world == world)
            .map(|a| a.id.clone())
            .collect();
        agreements.retain(|a| a.world != world);
        drop(agreements);
        locked(&self.signatures).retain(|s| !gone.contains(&s.agreement));
        locked(&self.design_worlds).remove(world);
        Ok(())
    }

    fn add_invite(&self, world: &str, invite: &Invite, code_hash: &str) -> Result<(), UsersError> {
        let mut all = locked(&self.invites);
        all.insert(code_hash.to_string(), (world.to_string(), invite.clone()));
        Ok(())
    }

    fn invitation(
        &self,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<(String, Role, Option<String>)>, UsersError> {
        let all = locked(&self.invites);
        let found = all
            .get(code_hash)
            .filter(|(_, invite)| invite.expires > now);
        Ok(found.map(|(world, invite)| (world.clone(), invite.role, invite.seat.clone())))
    }

    fn join_by_invite(
        &self,
        world: &str,
        user: &str,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<Role>, UsersError> {
        let mut all = locked(&self.invites);
        let Some(given) = all
            .get(code_hash)
            .filter(|(w, invite)| w == world && invite.expires > now)
            .map(|(_, invite)| invite.role)
        else {
            return Ok(None);
        };
        let role = self.add_member(world, user, given, false)?;
        all.remove(code_hash);
        if role == Role::Gm {
            let held = self.members(world)?.into_iter().find(|m| m.id == user);
            if let Some(seat) = held.and_then(|m| m.character) {
                self.free_seat(world, &seat)?;
            }
        }
        Ok(Some(role))
    }

    fn invites(&self, world: &str, now: u64) -> Result<Vec<Invite>, UsersError> {
        let all = locked(&self.invites);
        let mut found: Vec<Invite> = all
            .values()
            .filter(|(w, invite)| w == world && invite.expires > now)
            .map(|(_, invite)| invite.clone())
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(found)
    }

    fn remove_invite(&self, world: &str, id: &str) -> Result<bool, UsersError> {
        let mut all = locked(&self.invites);
        let before = all.len();
        all.retain(|_, (w, invite)| w != world || invite.id != id);
        Ok(all.len() < before)
    }

    fn claim_seat(&self, world: &str, user: &str, character: &str) -> Result<bool, UsersError> {
        let mut all = locked(&self.members);
        let Some(members) = all.get_mut(world) else {
            return Ok(false);
        };
        let held = members
            .iter()
            .any(|(id, m)| id != user && m.character.as_deref() == Some(character));
        match members.get_mut(user) {
            Some(member) if !held => {
                member.character = Some(character.to_string());
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn free_seat(&self, world: &str, character: &str) -> Result<bool, UsersError> {
        self.release(|p| p.world == world && p.seat == character && p.seated);
        let mut all = locked(&self.members);
        let seat = all.get_mut(world).and_then(|members| {
            let held = |m: &&mut Seated| m.character.as_deref() == Some(character);
            members.values_mut().find(held)
        });
        Ok(seat.map(|m| m.character = None).is_some())
    }

    fn place_character(&self, placement: &Placement) -> Result<bool, UsersError> {
        // The characters first, as a write which must not change a placed
        // character holds them while it looks.
        let mut characters = locked(&self.characters);
        // The members held until it is placed, as removing one releases what
        // they placed.
        let members = locked(&self.members);
        let member = members
            .get(&placement.world)
            .is_some_and(|m| m.contains_key(&placement.owner));
        let own = characters
            .get(&placement.owner)
            .is_some_and(|own| own.contains_key(&placement.character));
        let mut all = self.placed();
        if !member || !own || all.contains_key(&placement.character) {
            return Ok(false);
        }
        all.insert(placement.character.clone(), placement.clone());
        drop(all);
        drop(members);
        for own in characters.values_mut() {
            if let Some(c) = own.get_mut(&placement.character) {
                c.sent_back = None;
            }
        }
        Ok(true)
    }

    fn send_back(&self, character: &str, reason: &SentBack) -> Result<bool, UsersError> {
        {
            let mut all = self.placed();
            if all.get(character).is_none_or(|p| p.seated) {
                return Ok(false);
            }
            all.remove(character);
        }
        let mut characters = locked(&self.characters);
        for own in characters.values_mut() {
            if let Some(c) = own.get_mut(character) {
                c.sent_back = Some(reason.clone());
            }
        }
        Ok(true)
    }

    fn placement(&self, character: &str) -> Result<Option<Placement>, UsersError> {
        Ok(self.placed().get(character).cloned())
    }

    fn placements(&self, world: &str) -> Result<Vec<Placement>, UsersError> {
        let mut found: Vec<Placement> = self.placed().values().cloned().collect();
        found.retain(|p| p.world == world);
        found.sort_by(|a, b| (&a.seat, &a.character).cmp(&(&b.seat, &b.character)));
        Ok(found)
    }

    fn placements_of(&self, owner: &str) -> Result<Vec<Placement>, UsersError> {
        let mut found: Vec<Placement> = self.placed().values().cloned().collect();
        found.retain(|p| p.owner == owner);
        found.sort_by(|a, b| {
            (&a.world, &a.seat, &a.character).cmp(&(&b.world, &b.seat, &b.character))
        });
        Ok(found)
    }

    fn seat_placement(&self, character: &str, chapter: u64) -> Result<bool, UsersError> {
        let mut all = self.placed();
        let Some(wanted) = all.get(character).cloned() else {
            return Ok(false);
        };
        let taken = all.values().any(|p| {
            p.character != character && p.world == wanted.world && p.seat == wanted.seat && p.seated
        });
        if taken {
            return Ok(false);
        }
        let seated = all.get_mut(character).map(|p| {
            p.seated = true;
            p.chapter = chapter;
        });
        Ok(seated.is_some())
    }

    fn take_back(
        &self,
        place: &Placement,
        changed: &TakenBack,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let held = self.placed().get(&place.character).cloned();
        let Some(held) = held.filter(|p| p.seated && p.owner == place.owner) else {
            return Ok(None);
        };
        self.placed().remove(&place.character);
        // The owner's seat, if they still hold it, and nobody else's.
        let mut members = locked(&self.members);
        if let Some(owner) = members
            .get_mut(&held.world)
            .and_then(|m| m.get_mut(&held.owner))
            .filter(|m| m.character.as_deref() == Some(held.seat.as_str()))
        {
            owner.character = None;
        }
        drop(members);
        let mut all = locked(&self.characters);
        let found = all
            .get_mut(&place.owner)
            .and_then(|own| own.get_mut(&place.character));
        Ok(found.map(|character| {
            character.name.clone_from(&changed.name);
            character.attributes.clone_from(&changed.attributes);
            character.system_version.clone_from(&changed.system_version);
            character.items.clone_from(&changed.items);
            if let Some(made) = &changed.made_from {
                character.made_from = Some(made.clone());
            }
            if let PortraitBack::Is(portrait) = &changed.portrait {
                character.portrait.clone_from(portrait);
            }
            character.edits.extend(changed.edits.iter().cloned());
            character.edits_played = character.edits.len() as u64;
            character.updated = now;
            character.clone()
        }))
    }

    fn withdraw_offer(&self, world: &str, character: &str) -> Result<bool, UsersError> {
        let mut all = self.placed();
        if all
            .get(character)
            .is_none_or(|p| p.seated || p.world != world)
        {
            return Ok(false);
        }
        Ok(all.remove(character).is_some())
    }

    fn add_design(&self, owner: &str, design: &Design) -> Result<(), UsersError> {
        let changed: Vec<String> = design.files.keys().cloned().collect();
        let first = DesignVersion {
            revision: design.revision,
            saved: design.updated,
            lines: crate::users::lines_changed(&BTreeMap::new(), &design.files, &changed),
            changed,
            name: None,
            files: design.files.clone(),
        };
        locked(&self.designs).insert(
            (owner.to_string(), design.id.clone()),
            (design.clone(), vec![first]),
        );
        Ok(())
    }

    fn designs(&self, owner: &str) -> Result<Vec<DesignSummary>, UsersError> {
        let all = locked(&self.designs);
        let mut list: Vec<DesignSummary> = all
            .iter()
            .filter(|((o, _), _)| o == owner)
            .map(|(_, (d, _))| DesignSummary {
                id: d.id.clone(),
                name: d.name.clone(),
                system: d.system.clone(),
                revision: d.revision,
                updated: d.updated,
                files: d.files.len(),
            })
            .collect();
        list.sort_by(|a, b| {
            a.name
                .as_bytes()
                .cmp(b.name.as_bytes())
                .then(a.id.cmp(&b.id))
        });
        Ok(list)
    }

    fn design(&self, owner: &str, id: &str) -> Result<Option<Design>, UsersError> {
        let all = locked(&self.designs);
        Ok(all
            .get(&(owner.to_string(), id.to_string()))
            .map(|(d, _)| d.clone()))
    }

    fn save_design(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        files: &BTreeMap<String, String>,
        changed: &BTreeMap<String, crate::users::Lines>,
        now: u64,
    ) -> Result<Option<u64>, UsersError> {
        let mut all = locked(&self.designs);
        let Some((design, versions)) = all.get_mut(&(owner.to_string(), id.to_string())) else {
            return Ok(None);
        };
        if design.revision != from_revision {
            return Ok(None);
        }
        design.revision += 1;
        design.files = files.clone();
        design.updated = now;
        versions.push(DesignVersion {
            revision: design.revision,
            saved: now,
            changed: changed.keys().cloned().collect(),
            lines: changed.clone(),
            name: None,
            files: files.clone(),
        });
        let newest = design.revision;
        // Those with a name are kept
        versions.retain(|v| v.revision + DESIGN_VERSIONS_KEPT > newest || v.name.is_some());
        Ok(Some(newest))
    }

    fn design_versions(&self, owner: &str, id: &str) -> Result<Vec<DesignVersion>, UsersError> {
        let all = locked(&self.designs);
        Ok(all
            .get(&(owner.to_string(), id.to_string()))
            .map(|(_, versions)| {
                versions
                    .iter()
                    .rev()
                    .map(|v| DesignVersion {
                        files: BTreeMap::new(),
                        ..v.clone()
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    fn design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
    ) -> Result<Option<DesignVersion>, UsersError> {
        let all = locked(&self.designs);
        Ok(all
            .get(&(owner.to_string(), id.to_string()))
            .and_then(|(_, versions)| versions.iter().find(|v| v.revision == revision).cloned()))
    }

    fn name_design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        name: Option<&str>,
    ) -> Result<bool, UsersError> {
        let mut all = locked(&self.designs);
        let Some(v) = all
            .get_mut(&(owner.to_string(), id.to_string()))
            .and_then(|(_, versions)| versions.iter_mut().find(|v| v.revision == revision))
        else {
            return Ok(false);
        };
        v.name = name.map(str::to_string);
        Ok(true)
    }

    fn remove_design(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        let mut all = locked(&self.designs);
        let key = (owner.to_string(), id.to_string());
        locked(&self.design_parties).remove(&key);
        // Its rows go with it, as PostgreSQL's cascade takes them
        locked(&self.lineages).remove(&key);
        locked(&self.published).remove(&key);
        locked(&self.design_worlds).retain(|_, (o, design, _, _)| *o != key.0 || *design != key.1);
        Ok(all.remove(&key).is_some())
    }

    fn design_party(&self, owner: &str, id: &str) -> Result<Option<serde_json::Value>, UsersError> {
        Ok(locked(&self.design_parties)
            .get(&(owner.to_string(), id.to_string()))
            .cloned())
    }

    fn set_design_party(
        &self,
        owner: &str,
        id: &str,
        party: &serde_json::Value,
    ) -> Result<bool, UsersError> {
        let key = (owner.to_string(), id.to_string());
        if !locked(&self.designs).contains_key(&key) {
            return Ok(false);
        }
        locked(&self.design_parties).insert(key, party.clone());
        Ok(true)
    }

    fn publish_design(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        scenario: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<Publishing, UsersError> {
        let designs = locked(&self.designs);
        let key = (owner.to_string(), id.to_string());
        let Some((design, _)) = designs.get(&key) else {
            return Ok(Publishing::NoDesign);
        };
        let mut all = locked(&self.published);
        if all.iter().any(|(k, p)| p.scenario == scenario && *k != key) {
            return Ok(Publishing::Taken);
        }
        all.insert(
            key,
            Published {
                owner: owner.to_string(),
                design: id.to_string(),
                name: design.name.clone(),
                system: design.system.clone(),
                revision,
                scenario: scenario.to_string(),
                files: files.clone(),
            },
        );
        Ok(Publishing::Published)
    }

    fn design_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError> {
        Ok(locked(&self.lineages)
            .get(&(owner.to_string(), id.to_string()))
            .cloned())
    }

    fn set_design_lineage(&self, owner: &str, id: &str, lineage: &str) -> Result<bool, UsersError> {
        let key = (owner.to_string(), id.to_string());
        if !locked(&self.designs).contains_key(&key) {
            return Ok(false);
        }
        locked(&self.lineages).insert(key, lineage.to_string());
        Ok(true)
    }

    fn character_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError> {
        Ok(locked(&self.character_lineages)
            .get(&(owner.to_string(), id.to_string()))
            .cloned())
    }

    fn set_character_lineage(
        &self,
        owner: &str,
        id: &str,
        lineage: &str,
    ) -> Result<bool, UsersError> {
        let held = locked(&self.characters)
            .get(owner)
            .is_some_and(|own| own.contains_key(id));
        if !held {
            return Ok(false);
        }
        locked(&self.character_lineages)
            .insert((owner.to_string(), id.to_string()), lineage.to_string());
        Ok(true)
    }

    fn design_of_lineage(&self, owner: &str, lineage: &str) -> Result<Option<String>, UsersError> {
        Ok(locked(&self.lineages)
            .iter()
            .find(|((o, _), l)| o == owner && *l == lineage)
            .map(|((_, id), _)| id.clone()))
    }

    fn unpublish_design(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        Ok(locked(&self.published)
            .remove(&(owner.to_string(), id.to_string()))
            .is_some())
    }

    fn published(&self, owner: &str) -> Result<Vec<Published>, UsersError> {
        let designs = locked(&self.designs);
        let mut mine: Vec<Published> = locked(&self.published)
            .values()
            .filter(|p| p.owner == owner)
            .map(|p| {
                // Named as the design is now, as PostgreSQL reads it
                let mut p = p.clone();
                if let Some((d, _)) = designs.get(&(p.owner.clone(), p.design.clone())) {
                    p.name.clone_from(&d.name);
                }
                p
            })
            .collect();
        mine.sort_by(|a, b| a.scenario.cmp(&b.scenario));
        Ok(mine)
    }

    fn published_as(&self, scenario: &str) -> Result<Option<Published>, UsersError> {
        Ok(locked(&self.published)
            .values()
            .find(|p| p.scenario == scenario)
            .cloned())
    }

    fn add_design_world(
        &self,
        owner: &str,
        design: &str,
        world: &str,
        made: u64,
        kind: TestKind,
    ) -> Result<(), UsersError> {
        locked(&self.design_worlds).insert(
            world.to_string(),
            (owner.to_string(), design.to_string(), made, kind),
        );
        Ok(())
    }

    fn design_worlds(&self, owner: &str) -> Result<Vec<DesignWorld>, UsersError> {
        let designs = locked(&self.designs);
        let all = locked(&self.design_worlds);
        let mut mine: Vec<DesignWorld> = all
            .iter()
            .filter(|(_, (o, _, _, _))| o == owner)
            .filter_map(|(world, (o, design, made, kind))| {
                let (kept, _) = designs.get(&(o.clone(), design.clone()))?;
                Some(DesignWorld {
                    world: world.clone(),
                    design: design.clone(),
                    name: kept.name.clone(),
                    made: *made,
                    kind: *kind,
                })
            })
            .collect();
        mine.sort_by(|a, b| (&a.design, a.made, &a.world).cmp(&(&b.design, b.made, &b.world)));
        Ok(mine)
    }

    fn add_pool(&self, owner: &str, pool: &SavedPool) -> Result<(), UsersError> {
        locked(&self.pools).insert((owner.to_string(), pool.id.clone()), pool.clone());
        Ok(())
    }

    fn pools(&self, owner: &str) -> Result<Vec<SavedPool>, UsersError> {
        let all = locked(&self.pools);
        let mut mine: Vec<SavedPool> = all
            .iter()
            .filter(|((o, _), _)| o == owner)
            .map(|(_, p)| p.clone())
            .collect();
        mine.sort_by(|a, b| (&a.system, &a.name, &a.id).cmp(&(&b.system, &b.name, &b.id)));
        Ok(mine)
    }

    fn rename_pool(&self, owner: &str, id: &str, name: &str) -> Result<bool, UsersError> {
        let mut all = locked(&self.pools);
        Ok(match all.get_mut(&(owner.to_string(), id.to_string())) {
            Some(p) => {
                p.name = name.to_string();
                true
            }
            None => false,
        })
    }

    fn remove_pool(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        Ok(locked(&self.pools)
            .remove(&(owner.to_string(), id.to_string()))
            .is_some())
    }

    fn add_library_asset(&self, owner: &str, asset: &LibraryAsset) -> Result<(), UsersError> {
        locked(&self.library).insert((owner.to_string(), asset.id.clone()), asset.clone());
        Ok(())
    }

    fn library_assets(&self, owner: &str) -> Result<Vec<LibraryAsset>, UsersError> {
        let all = locked(&self.library);
        let mut mine: Vec<LibraryAsset> = all
            .iter()
            .filter(|((o, _), _)| o == owner)
            .map(|(_, a)| a.clone())
            .collect();
        mine.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
        Ok(mine)
    }

    fn library_asset(&self, owner: &str, id: &str) -> Result<Option<LibraryAsset>, UsersError> {
        Ok(locked(&self.library)
            .get(&(owner.to_string(), id.to_string()))
            .cloned())
    }

    fn change_library_asset(&self, owner: &str, asset: &LibraryAsset) -> Result<bool, UsersError> {
        let mut all = locked(&self.library);
        Ok(match all.get_mut(&(owner.to_string(), asset.id.clone())) {
            Some(kept) => {
                let created = kept.created;
                *kept = asset.clone();
                kept.created = created;
                true
            }
            None => false,
        })
    }

    fn remove_library_asset(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        // A portrait of it is gone with it: a world's copy stays
        if let Some(own) = locked(&self.characters).get_mut(owner) {
            for character in own.values_mut() {
                if character.portrait.as_deref() == Some(id) {
                    character.portrait = None;
                }
            }
        }
        Ok(locked(&self.library)
            .remove(&(owner.to_string(), id.to_string()))
            .is_some())
    }

    fn library_held(&self, owner: &str) -> Result<(u64, u64), UsersError> {
        let all = locked(&self.library);
        Ok(all
            .iter()
            .filter(|((o, _), _)| o == owner)
            .fold((0, 0), |(n, b), (_, a)| (n + 1, b + a.size)))
    }

    fn library_hashes(&self) -> Result<BTreeSet<String>, UsersError> {
        let all = locked(&self.library);
        Ok(all.values().map(|a| a.hash.clone()).collect())
    }

    fn users(&self) -> Result<Vec<UserSummary>, UsersError> {
        let members = locked(&self.members);
        Ok(self
            .kept_users()
            .iter()
            .map(|(id, u)| UserSummary {
                id: id.clone(),
                email: u.record.email.clone(),
                name: u.record.name.clone(),
                first_seen: u.first_seen,
                last_seen: u.last_seen,
                gm: u.gm,
                blocked: u.blocked,
                welcome_version: u.welcome_read.as_ref().map(|r| r.version.clone()),
                removal_asked: u.removal.asked,
                worlds: members
                    .iter()
                    .filter_map(|(world, them)| {
                        them.get(id).map(|m| WorldRole {
                            id: world.clone(),
                            role: m.role,
                            seat: None,
                            creator: m.creator,
                        })
                    })
                    .collect(),
            })
            .collect())
    }

    fn standing(&self) -> Result<Standing, UsersError> {
        let users = self.kept_users();
        let with = |f: fn(&KeptUser) -> bool| {
            users
                .iter()
                .filter(|(_, u)| f(u))
                .map(|(id, _)| id.clone())
                .collect()
        };
        Ok(Standing {
            gms: with(|u| u.gm),
            blocked: with(|u| u.blocked),
            sessions_from: users
                .iter()
                .filter_map(|(id, u)| u.sessions_from.map(|from| (id.clone(), from)))
                .collect(),
        })
    }

    fn set_gm(&self, user: &str, gm: bool) -> Result<bool, UsersError> {
        Ok(self.kept_users().get_mut(user).map(|u| u.gm = gm).is_some())
    }

    fn set_blocked(&self, user: &str, blocked: bool) -> Result<bool, UsersError> {
        Ok(self
            .kept_users()
            .get_mut(user)
            .map(|u| u.blocked = blocked)
            .is_some())
    }

    fn end_sessions(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        Ok(self
            .kept_users()
            .get_mut(user)
            .map(|u| {
                u.sessions_from = u.sessions_from.max(Some(at));
                u.provider_token = None;
            })
            .is_some())
    }

    fn keep_provider_token(&self, user: &str, token: &str) -> Result<bool, UsersError> {
        Ok(self
            .kept_users()
            .get_mut(user)
            .map(|u| {
                u.provider_token = Some(token.to_string());
                u.renewing_until = None;
            })
            .is_some())
    }

    fn claim_renewal(&self, user: &str, now: u64, until: u64) -> Result<RenewalTurn, UsersError> {
        let mut users = self.kept_users();
        let Some(u) = users.get_mut(user) else {
            return Ok(RenewalTurn::Given(None));
        };
        if u.renewing_until.is_some_and(|until| until > now) {
            return Ok(RenewalTurn::Taken);
        }
        u.renewing_until = Some(until);
        Ok(RenewalTurn::Given(u.provider_token.clone()))
    }

    fn finish_renewal(
        &self,
        user: &str,
        until: u64,
        read: Option<&str>,
        next: Option<&str>,
    ) -> Result<(), UsersError> {
        if let Some(u) = self.kept_users().get_mut(user) {
            if let Some(next) = next
                && u.provider_token.as_deref() == read
            {
                u.provider_token = Some(next.to_string());
            }
            u.renewing_until = u.renewing_until.filter(|held| *held != until);
        }
        Ok(())
    }

    fn remove_user(&self, user: &str) -> Result<bool, UsersError> {
        if self.kept_users().remove(user).is_none() {
            return Ok(false);
        }
        // Each agreement they signed counts them, as their signatures go
        // with them, and the countersignatures of theirs
        let mut signatures = locked(&self.signatures);
        let signed: BTreeSet<String> = signatures
            .iter()
            .filter(|s| s.signer == user && s.countersigns.is_none())
            .map(|s| s.agreement.clone())
            .collect();
        let gone: BTreeSet<String> = signatures
            .iter()
            .filter(|s| s.signer == user)
            .map(|s| s.id.clone())
            .collect();
        signatures.retain(|s| {
            !gone.contains(&s.id) && !s.countersigns.as_ref().is_some_and(|c| gone.contains(c))
        });
        drop(signatures);
        for agreement in locked(&self.agreements)
            .iter_mut()
            .filter(|a| signed.contains(&a.id))
        {
            agreement.removed_signers += 1;
        }
        // Nor does an agreement they added go on naming them
        for agreement in locked(&self.agreements)
            .iter_mut()
            .filter(|a| a.added_by.as_deref() == Some(user))
        {
            agreement.added_by = None;
        }
        locked(&self.keys).remove(user);
        locked(&self.characters).remove(user);
        self.all_drafts().retain(|(owner, _), _| owner != user);
        for them in locked(&self.members).values_mut() {
            them.remove(user);
        }
        self.release(|p| p.owner == user);
        locked(&self.designs).retain(|(owner, _), _| owner != user);
        locked(&self.pools).retain(|(owner, _), _| owner != user);
        locked(&self.library).retain(|(owner, _), _| owner != user);
        locked(&self.design_worlds).retain(|_, (owner, _, _, _)| owner != user);
        locked(&self.design_parties).retain(|(owner, _), _| owner != user);
        Ok(true)
    }

    fn record_act(&self, act: &OperatorAct) -> Result<(), UsersError> {
        locked(&self.acts).push(act.clone());
        Ok(())
    }

    fn acts(&self, limit: u32) -> Result<Vec<OperatorAct>, UsersError> {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        Ok(locked(&self.acts)
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect())
    }

    fn welcome_words(&self) -> Result<WelcomeWords, UsersError> {
        Ok(locked(&self.welcome).clone())
    }

    fn set_welcome_words(
        &self,
        before: &WelcomeWords,
        words: &WelcomeWords,
    ) -> Result<bool, UsersError> {
        let mut kept = locked(&self.welcome);
        if *kept != *before {
            return Ok(false);
        }
        *kept = words.clone();
        Ok(true)
    }

    fn welcome_read(&self, user: &str) -> Result<Option<WelcomeRead>, UsersError> {
        Ok(self
            .kept_users()
            .get(user)
            .and_then(|u| u.welcome_read.clone()))
    }

    fn removal_ask(&self, user: &str) -> Result<RemovalAsk, UsersError> {
        Ok(self
            .kept_users()
            .get(user)
            .map(|u| u.removal)
            .unwrap_or_default())
    }

    fn ask_removal(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        Ok(self
            .kept_users()
            .get_mut(user)
            .map(|u| {
                u.removal = RemovalAsk {
                    asked: u.removal.asked.or(Some(at)),
                    turned_down: None,
                }
            })
            .is_some())
    }

    fn withdraw_removal(&self, user: &str) -> Result<bool, UsersError> {
        Ok(self
            .kept_users()
            .get_mut(user)
            .map(|u| u.removal = RemovalAsk::default())
            .is_some())
    }

    fn turn_down_removal(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        Ok(self.kept_users().get_mut(user).is_some_and(|u| {
            if u.removal.asked.is_none() {
                return false;
            }
            u.removal = RemovalAsk {
                asked: None,
                turned_down: Some(at),
            };
            true
        }))
    }

    fn read_welcome(&self, user: &str, read: &WelcomeRead) -> Result<bool, UsersError> {
        Ok(self
            .kept_users()
            .get_mut(user)
            .map(|u| u.welcome_read = Some(read.clone()))
            .is_some())
    }

    fn add_key(&self, owner: &str, key: &UserKey) -> Result<(), UsersError> {
        locked(&self.keys)
            .entry(owner.to_string())
            .or_default()
            .push(key.clone());
        Ok(())
    }

    fn keys(&self, owner: &str) -> Result<Vec<UserKey>, UsersError> {
        Ok(locked(&self.keys).get(owner).cloned().unwrap_or_default())
    }

    fn remove_key(&self, owner: &str, id: &str, at: u64) -> Result<bool, UsersError> {
        let mut keys = locked(&self.keys);
        let key = keys
            .get_mut(owner)
            .and_then(|them| them.iter_mut().find(|k| k.id == id && k.removed.is_none()));
        Ok(key.map(|k| k.removed = Some(at)).is_some())
    }

    fn add_agreement(&self, agreement: &Agreement, most: usize) -> Result<bool, UsersError> {
        let mut all = locked(&self.agreements);
        if all.iter().filter(|a| a.world == agreement.world).count() >= most {
            return Ok(false);
        }
        all.push(agreement.clone());
        Ok(true)
    }

    fn agreements(&self, world: &str) -> Result<Vec<Agreement>, UsersError> {
        Ok(locked(&self.agreements)
            .iter()
            .filter(|a| a.world == world)
            .cloned()
            .collect())
    }

    fn retire_agreement(&self, world: &str, id: &str, at: u64) -> Result<bool, UsersError> {
        let mut all = locked(&self.agreements);
        let found = all
            .iter_mut()
            .find(|a| a.world == world && a.id == id && a.retired.is_none());
        Ok(found.map(|a| a.retired = Some(at)).is_some())
    }

    fn add_signature(&self, signature: &AgreementSignature) -> Result<SignatureKept, UsersError> {
        let open = locked(&self.agreements)
            .iter()
            .any(|a| a.id == signature.agreement && a.retired.is_none());
        if !open {
            return Ok(SignatureKept::Retired);
        }
        let key = locked(&self.keys)
            .get(&signature.signer)
            .is_some_and(|them| {
                them.iter()
                    .any(|k| k.id == signature.key && k.removed.is_none())
            });
        if !key {
            return Ok(SignatureKept::KeyGone);
        }
        let mut all = locked(&self.signatures);
        if let Some(theirs) = &signature.countersigns
            && !all
                .iter()
                .any(|s| &s.id == theirs && s.agreement == signature.agreement)
        {
            return Ok(SignatureKept::SignatureGone);
        }
        let twice = all
            .iter()
            .any(|s| match (&signature.countersigns, &s.countersigns) {
                (Some(theirs), Some(ours)) => theirs == ours,
                (None, None) => s.agreement == signature.agreement && s.signer == signature.signer,
                _ => false,
            });
        if twice {
            return Ok(SignatureKept::Twice);
        }
        all.push(signature.clone());
        Ok(SignatureKept::Kept)
    }

    fn signatures(&self, world: &str) -> Result<Vec<AgreementSignature>, UsersError> {
        let ids: BTreeSet<String> = locked(&self.agreements)
            .iter()
            .filter(|a| a.world == world)
            .map(|a| a.id.clone())
            .collect();
        Ok(locked(&self.signatures)
            .iter()
            .filter(|s| ids.contains(&s.agreement))
            .cloned()
            .collect())
    }
}
