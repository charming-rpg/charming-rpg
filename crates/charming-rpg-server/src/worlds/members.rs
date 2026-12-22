//! Who belongs to a world: members, invitations and seats (see Who is who in a world in docs/server/roles.md).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;

use charming_rpg_storage::{Invite, Member, Role, SqliteStorage, UserRecord, WorldRole};

use super::tokens::{hash, new_token};
use super::{INVITE_MS, WorldError, Worlds};
use crate::signin::User;

/// A member in the file `<id>.members.json`, as servers before PostgreSQL
/// held members, which is read once (see `import_members`).
#[derive(Deserialize)]
pub(super) struct FiledMember {
    pub(super) role: Role,
    pub(super) email: Option<String>,
    #[serde(default)]
    pub(super) creator: bool,
}

/// What a person's list of worlds says of one of them, read without opening
/// it (see `Worlds::glimpse`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Glimpse {
    /// The name its GM gave it, if it has one.
    pub name: Option<String>,
    /// Whether it opens. `false` only when it is known not to.
    pub opens: bool,
    /// The name of its scenario.
    pub scenario: Option<String>,
    /// The key of its game system, and its name.
    pub system: Option<String>,
    pub system_name: Option<String>,
    /// The name of the character in the seat they hold.
    pub character: Option<String>,
    /// When it was last played, in milliseconds since 1970, by the server's
    /// clock: its last Timeline entry which is not a resume.
    pub last_played: Option<u64>,
    /// The session being played, or the last one ended, as `(number,
    /// open)`, if the GM has started one.
    pub session: Option<(u64, bool)>,
    /// The link to where the group says when it next meets, if its GM
    /// gave one.
    pub next_session: Option<String>,
}

impl Worlds {
    /// Whether world `id` opens, as far as is known without opening it (see
    /// `glimpse`).
    pub fn opens(&self, id: &str) -> bool {
        let known = self
            .unopened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(id);
        !known && !SqliteStorage::is_other_layout(&self.path(id))
    }

    /// The name its GM gave world `id`, read from its file, which is not
    /// opened.
    pub fn name_of(&self, id: &str) -> Option<String> {
        SqliteStorage::name_of(&self.path(id))
    }

    /// What the world of `member` looks like in their list of worlds.
    /// Nothing opens: the world file is looked into read only, which costs a
    /// few queries, and the scenario's name, which takes unpacking, is kept
    /// until the world's definitions change. It is not known that a world
    /// will not open until it is tried, as a request tries it, or it is of a
    /// layout this Charming does not read.
    pub fn glimpse(&self, member: &WorldRole) -> Glimpse {
        let path = self.path(&member.id);
        let opens = self.opens(&member.id);
        let Some(seen) = SqliteStorage::glance(&path, member.seat.as_deref()) else {
            return Glimpse {
                opens,
                ..Glimpse::default()
            };
        };
        let kept = self
            .scenario_names
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&member.id)
            .filter(|(definitions, _)| *definitions == seen.definitions)
            .map(|(_, named)| named.clone());
        let named = kept.or_else(|| {
            let name = SqliteStorage::scenario_name(&path, &seen.definitions)?;
            self.scenario_names
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(member.id.clone(), (seen.definitions.clone(), name.clone()));
            Some(name)
        });
        Glimpse {
            name: seen.name,
            opens,
            scenario: named.as_ref().map(|n| n.scenario.clone()),
            system: named.as_ref().and_then(|n| n.system.clone()),
            system_name: named.and_then(|n| n.system_name),
            character: seen.character,
            last_played: seen.last_played,
            session: seen.session,
            next_session: seen.next_session,
        }
    }

    /// Moves the members of each world from its file into the users'
    /// database, once. The file goes when its members are safely across. A
    /// user with no record yet gets one from what the file says, and their
    /// name when they next sign in.
    pub(super) fn import_members(&self) -> Result<(), WorldError> {
        let Some(sign_in) = &self.sign_in else {
            return Ok(());
        };
        let users = sign_in.users();
        for id in self.list()? {
            let path = self.config.worlds.join(format!("{id}.members.json"));
            let cannot = |e: &dyn std::fmt::Display| {
                WorldError::Storage(format!("cannot read the members of world `{id}`: {e}"))
            };
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(cannot(&e)),
            };
            let filed: BTreeMap<String, FiledMember> =
                serde_json::from_str(&text).map_err(|e| cannot(&e))?;
            for (user, member) in filed {
                let record = UserRecord {
                    id: user.clone(),
                    email: member.email,
                    name: None,
                };
                users.save_user(&record, self.now())?;
                self.changing_members(|| {
                    users.add_member(&id, &user, member.role, member.creator)
                })?;
            }
            std::fs::remove_file(&path).map_err(|e| cannot(&e))?;
        }
        Ok(())
    }

    /// What `user` is in world `id`, if they belong to it.
    pub fn member_role(&self, id: &str, user: &User) -> Result<Option<Role>, WorldError> {
        self.exists(id)?;
        Ok(self.held(id)?.roles.get(&user.id).copied())
    }

    /// Who holds each seat of world `id`, and each member's role, as the
    /// users' store has them. Read once, and kept until this server changes
    /// a member of any world (see `changing_members`), so a request, and an
    /// event stream at each notice, need not read them again. A server
    /// sharing the store with another would not know of its changes (see Who
    /// is who in a world in docs/server/roles.md).
    pub fn held(&self, id: &str) -> Result<Arc<Held>, WorldError> {
        let Some(users) = self.users() else {
            return Ok(Arc::default());
        };
        let changes = {
            let kept = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(held) = kept.worlds.get(id) {
                let (held, changes) = (Arc::clone(held), kept.changes);
                drop(kept);
                crate::telemetry::members_read(true);
                // A debug build, which every test is, reads them again, and
                // fails if they differ, as a change not let go of would
                #[cfg(debug_assertions)]
                if let Ok(members) = users.members(id) {
                    let kept = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                    let quiet = kept.writing == 0 && kept.changes == changes;
                    assert!(
                        !quiet || Held::of(&members) == *held,
                        "the roles and seats kept of world {id} are not the store's: a change to members did not let them go"
                    );
                }
                return Ok(held);
            }
            kept.changes
        };
        crate::telemetry::members_read(false);
        let held = Arc::new(Held::of(&users.members(id)?));
        let mut kept = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        // Not if a change began or ended meanwhile, which what was read may
        // have missed
        if kept.writing == 0 && kept.changes == changes {
            kept.worlds.insert(id.to_string(), Arc::clone(&held));
        }
        Ok(held)
    }

    /// Runs `change`, which changes who is in a world or which seat they
    /// hold, and lets go of every world's roles and seats kept, so none
    /// outlasts it. A member is changed only this way.
    pub fn changing_members<T>(&self, change: impl FnOnce() -> T) -> T {
        /// Lets go as the change ends, however it ends.
        struct Changing<'a>(&'a Mutex<Kept>);
        impl Drop for Changing<'_> {
            fn drop(&mut self) {
                let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                kept.writing -= 1;
                kept.changes += 1;
                crate::telemetry::members_dropped(kept.worlds.len());
                kept.worlds.clear();
            }
        }
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .writing += 1;
        let _changing = Changing(&self.held);
        change()
    }

    /// The world an invitation code is to, and the role it gives, if it is
    /// a good one. A code is long and random, so it is all someone needs to
    /// give.
    /// With the key of the seat it names, if it names one.
    pub fn invited_to(
        &self,
        code: &str,
    ) -> Result<Option<(String, Role, Option<String>)>, WorldError> {
        let Some(sign_in) = &self.sign_in else {
            return Ok(None);
        };
        Ok(sign_in.users().invitation(&hash(code), self.now())?)
    }

    /// Makes `user` a member of world `id`, with the role of the invitation
    /// they give, which it uses up. Nobody loses a role by this. A GM has no
    /// character, so someone made GM gives up any seat they held: a library
    /// character in it is to be taken back first, as freeing it does.
    pub fn join(&self, id: &str, user: &User, code: &str) -> Result<Option<Role>, WorldError> {
        self.exists(id)?;
        let Some(sign_in) = &self.sign_in else {
            return Ok(None);
        };
        let users = sign_in.users();
        // Under the lock, so neither replacing the tokens nor removing the
        // world can fall between the check and the member being written.
        let _members = self.members.lock().unwrap_or_else(PoisonError::into_inner);
        self.exists(id)?;
        // Remembered first, as a member must be a user: an invitation is
        // used up only as they join.
        sign_in
            .remember(user, self.now())
            .map_err(WorldError::Users)?;
        // Someone made GM gives up their seat as they join, in one
        // transaction, so they are never a GM holding one.
        let code = hash(code);
        Ok(self.changing_members(|| users.join_by_invite(id, &user.id, &code, self.now()))?)
    }

    /// Makes an invitation to world `id`, and gives it with its code, which
    /// is not kept, so cannot be shown again.
    /// A player's may name `seat`, which whoever joins with it takes if it
    /// is free.
    pub fn invite(
        &self,
        id: &str,
        role: Role,
        seat: Option<String>,
    ) -> Result<(Invite, String), WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Err(WorldError::SignIn("this server has no sign-in".into()));
        };
        let (code, handle) = (new_token()?, new_token()?);
        let invite = Invite {
            id: handle[..16].to_string(),
            role,
            expires: self.now() + INVITE_MS,
            seat,
        };
        users.add_invite(id, &invite, &hash(&code))?;
        Ok((invite, code))
    }

    /// The invitations to world `id` which can still be used.
    pub fn invites(&self, id: &str) -> Result<Vec<Invite>, WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Ok(Vec::new());
        };
        Ok(users.invites(id, self.now())?)
    }

    /// Takes back an invitation, and says whether it was there.
    pub fn remove_invite(&self, id: &str, invite: &str) -> Result<bool, WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Ok(false);
        };
        Ok(users.remove_invite(id, invite)?)
    }

    /// Whether `user` created world `id`, so looks after it.
    pub fn is_creator(&self, id: &str, user: &User) -> Result<bool, WorldError> {
        self.exists(id)?;
        Ok(self.held(id)?.creators.contains(&user.id))
    }

    /// Every world `user` belongs to, in order. A world removed by hand
    /// leaves its members behind, so only those which exist are given.
    pub fn worlds_of(&self, user: &User) -> Result<Vec<WorldRole>, WorldError> {
        let Some(users) = self.users() else {
            return Ok(Vec::new());
        };
        let mut worlds = users.worlds_of(&user.id)?;
        worlds.retain(|w| self.path(&w.id).exists());
        Ok(worlds)
    }

    /// Who belongs to world `id`.
    pub fn members(&self, id: &str) -> Result<Vec<Member>, WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Ok(Vec::new());
        };
        Ok(users.members(id)?)
    }

    /// Who holds each seat of world `id`, by the character's key.
    pub fn seat_holders(&self, id: &str) -> Result<BTreeMap<String, Member>, WorldError> {
        let holders = self.members(id)?.into_iter();
        Ok(holders
            .filter_map(|m| Some((m.character.clone()?, m)))
            .collect())
    }

    /// Gives `user` a seat of world `id`, and says whether they got it.
    pub fn claim_seat(&self, id: &str, user: &User, character: &str) -> Result<bool, WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Ok(false);
        };
        Ok(self.changing_members(|| users.claim_seat(id, &user.id, character))?)
    }

    /// Frees a seat of world `id`, and says whether anyone held it.
    pub fn free_seat(&self, id: &str, character: &str) -> Result<bool, WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Ok(false);
        };
        let freed = self.changing_members(|| users.free_seat(id, character))?;
        self.clear_edits(id, None);
        Ok(freed)
    }

    /// Takes a user out of world `id`, and says whether they were in it.
    /// They can join again with a token they hold, until it is replaced.
    pub fn remove_member(&self, id: &str, user: &str) -> Result<bool, WorldError> {
        self.exists(id)?;
        let Some(users) = self.users() else {
            return Ok(false);
        };
        let _members = self.members.lock().unwrap_or_else(PoisonError::into_inner);
        if users.members(id)?.iter().any(|m| m.id == user && m.creator) {
            return Err(WorldError::Creator(id.into()));
        }
        let removed = self.changing_members(|| users.remove_member(id, user))?;
        self.clear_edits(id, Some(user));
        Ok(removed)
    }

    /// Clears the drafts of edits of world `id`'s seats which their owners
    /// no longer hold (`owner`'s alone, if one is named), once what let go of
    /// the seats is done. Failing is only clutter, which is warned of, as what
    /// it follows is done.
    pub fn clear_edits(&self, id: &str, owner: Option<&str>) {
        let Some(users) = self.users() else {
            return;
        };
        if let Err(e) = users.clear_unheld_edits(id, owner) {
            tracing::warn!("edits of world {id} which nobody holds could not be cleared: {e}");
        }
    }
}

/// Each world's roles and seats kept, and the changes to members under way
/// (see `Worlds::held`).
#[derive(Default)]
pub(super) struct Kept {
    /// Changes begun and not yet ended: nothing read meanwhile is kept.
    writing: u64,
    /// How many changes have ended, so what was read before one is not kept.
    changes: u64,
    worlds: BTreeMap<String, Arc<Held>>,
}

/// A world's members' roles, by user, who created it, and who holds each
/// seat, by its key.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub roles: BTreeMap<String, Role>,
    pub creators: BTreeSet<String>,
    pub seats: BTreeMap<String, String>,
    /// The name of who holds each seat, by its key, where they have one, so
    /// what waits can say whose player answers it.
    pub names: BTreeMap<String, String>,
}

impl Held {
    fn of(members: &[Member]) -> Self {
        Held {
            roles: members.iter().map(|m| (m.id.clone(), m.role)).collect(),
            creators: members
                .iter()
                .filter(|m| m.creator)
                .map(|m| m.id.clone())
                .collect(),
            seats: members
                .iter()
                .filter_map(|m| Some((m.character.clone()?, m.id.clone())))
                .collect(),
            names: members
                .iter()
                .filter_map(|m| Some((m.character.clone()?, m.name.clone()?)))
                .collect(),
        }
    }
}
