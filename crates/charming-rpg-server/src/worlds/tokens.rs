//! Tokens: a world's, and the server's own (see Tokens on the server in
//! docs/server/api-server.md).

use std::path::PathBuf;
use std::sync::PoisonError;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use charming_rpg_storage::Role;

use super::{WorldError, Worlds, check_name};

/// A world's tokens, shown once, when they are made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub player: String,
    pub gm: String,
}

/// What the server keeps of a world's tokens: their hashes, so its records
/// do not give the tokens away.
#[derive(Serialize, Deserialize)]
pub(super) struct TokenHashes {
    pub(super) player: String,
    pub(super) gm: String,
}

pub(super) use crate::secrets::to_hex as hex;

pub(super) fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// A new token: 32 bytes from the operating system's random source, as hex.
/// Tokens are not game state, so they do not come from the world's seeded
/// generator (see Determinism in AGENTS.md); they must not be guessable.
pub(super) fn new_token() -> Result<String, WorldError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|e| WorldError::Storage(format!("cannot make a token: {e}")))?;
    Ok(hex(&bytes))
}

impl Worlds {
    /// The server's record of a world's tokens, kept out of the world file.
    pub(super) fn tokens_path(&self, id: &str) -> PathBuf {
        self.config.worlds.join(format!("{id}.tokens.json"))
    }

    /// Makes new tokens for a world, replacing any it had.
    pub(super) fn write_tokens(&self, id: &str) -> Result<Tokens, WorldError> {
        let tokens = Tokens {
            player: new_token()?,
            gm: new_token()?,
        };
        let hashes = TokenHashes {
            player: hash(&tokens.player),
            gm: hash(&tokens.gm),
        };
        let text = serde_json::to_string_pretty(&hashes)
            .map_err(|e| WorldError::Storage(e.to_string()))?;
        // Written whole, then moved into place, so it is never half written,
        // for its owner alone
        let path = self.tokens_path(id);
        crate::secrets::write_private(&path, &text).map_err(|e| {
            WorldError::Storage(format!("cannot save the tokens of world `{id}`: {e}"))
        })?;
        Ok(tokens)
    }

    /// Whether a world's tokens open it: always, with no sign-in, which has
    /// no other way in; with sign-in, only if the server was started to
    /// allow them (see Tokens on the server in docs/server/api-server.md).
    pub fn world_tokens(&self) -> bool {
        self.sign_in.as_ref().is_none_or(|s| s.world_tokens())
    }

    /// Whose token `token` is, for world `id`, if it is one of its tokens.
    pub fn role(&self, id: &str, token: &str) -> Result<Option<Role>, WorldError> {
        self.exists(id)?;
        if !self.world_tokens() {
            return Ok(None);
        }
        let text = match std::fs::read_to_string(self.tokens_path(id)) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(WorldError::NoTokens(id.into()));
            }
            Err(e) => {
                return Err(WorldError::Storage(format!(
                    "cannot read the tokens of world `{id}`: {e}"
                )));
            }
        };
        let hashes: TokenHashes = serde_json::from_str(&text).map_err(|e| {
            WorldError::Storage(format!("cannot read the tokens of world `{id}`: {e}"))
        })?;
        let given = hash(token);
        Ok(if given == hashes.gm {
            Some(Role::Gm)
        } else if given == hashes.player {
            Some(Role::Player)
        } else {
            None
        })
    }

    /// Replaces a world's tokens, e.g. when they are lost or leaked. The old
    /// ones stop working, and so does what they gave: only the world's
    /// creator stays a member, unless `keep_members`, which is for turning
    /// out one person without turning out the rest.
    pub fn reset_tokens(&self, id: &str, keep_members: bool) -> Result<Tokens, WorldError> {
        check_name("world", id)?;
        let lifecycle = self.lifecycle(id);
        let _lifecycle = lifecycle.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.path(id).exists() {
            return Err(WorldError::NoWorld(id.into()));
        }
        let _members = self.members.lock().unwrap_or_else(PoisonError::into_inner);
        // Members first, as the database is what may fail. Nothing has then
        // changed, and no new tokens are lost with the answer.
        if let Some(users) = self.users().filter(|_| !keep_members) {
            self.changing_members(|| users.keep_creator(id))?;
        }
        self.write_tokens(id)
    }

    /// Whether anything guards the server: its token, or sign-in. Without
    /// either, anyone who reaches it can create worlds.
    pub fn guarded(&self) -> bool {
        self.config.server_token.is_some() || self.sign_in.is_some()
    }

    /// Whether the server itself serves HTTPS.
    pub fn serves_tls(&self) -> bool {
        self.config.tls.is_some()
    }

    /// Whether `token` may create and list worlds: it is the server's token
    /// or a signed-in user's session, or nothing guards the server.
    pub fn server_access(&self, token: Option<&str>) -> bool {
        !self.guarded()
            || token.is_some_and(|t| self.is_server_token(t) || self.session(t).is_some())
    }

    /// Whether `token` is the server's own token. A server started without
    /// one has none to match.
    pub fn is_server_token(&self, token: &str) -> bool {
        self.config
            .server_token
            .as_ref()
            .is_some_and(|server| hash(token) == hash(server))
    }

    /// Whether `token` speaks for the server's operator: it is the server's
    /// token, or the session of a user the server names as an administrator.
    pub fn is_operator(&self, token: &str) -> bool {
        self.is_server_token(token) || self.session(token).is_some_and(|u| u.admin)
    }
}
