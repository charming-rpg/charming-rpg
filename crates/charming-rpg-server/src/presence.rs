//! Who is here now: the users with an event stream open on a world, kept in
//! memory only, so a restart forgets it and each page's stream tells it again
//! (see Who is online in docs/server/roles.md). It is presence at the table, shown to the
//! GMs alone, and no part of the game: real time is read here, for how long
//! ago someone was last here, and nothing reads it for a result.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// One user's presence in one world.
#[derive(Default, Clone, Copy)]
struct Here {
    /// Streams open now: a page's shared worker holds one, so a user with
    /// several tabs open holds one.
    open: usize,
    /// When the last one closed, in seconds since 1970.
    left: Option<u64>,
}

/// What is known of a user in a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) online: bool,
    /// Seconds since 1970 when they were last here, if they were since this
    /// server started and are not here now.
    pub(crate) last_here: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Presence {
    users: Mutex<BTreeMap<(String, String), Here>>,
    /// Who played each seat with a world token, and when, by world and seat
    /// key: a token has no user, so only the seat says who it was.
    tokens: Mutex<BTreeMap<(String, String), TokenSeat>>,
}

/// How long a seat stays played by a world token's holder after their last
/// request, in seconds, if they keep no stream open.
const HELD_SECS: u64 = 600;

/// One seat played with a world token.
#[derive(Clone)]
struct TokenSeat {
    /// Who played it: an id each client makes for itself (`Charming-Holder`),
    /// as a token has no account, empty for one which sends none.
    holder: String,
    /// When it last played, in seconds since 1970.
    last: u64,
    /// Streams its holder has open now.
    open: usize,
    /// The GM freed it from `holder`, who is not to take it again unawares.
    freed: bool,
}

/// Why a world token's holder may not play a seat.
pub(crate) enum Refused {
    /// Another holder plays it, last here at this time.
    Held(u64),
    /// The GM freed it from them.
    Freed,
}

impl TokenSeat {
    /// Another holder than `holder` plays it still.
    fn held_against(&self, holder: &str, at: u64) -> bool {
        if self.freed {
            return self.holder == holder;
        }
        self.holder != holder && (self.open > 0 || at.saturating_sub(self.last) < HELD_SECS)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// How long ago `last` was, in words.
pub(crate) fn ago(last: u64) -> String {
    let secs = now().saturating_sub(last);
    match secs {
        0..60 => "just now".into(),
        60..120 => "a minute ago".into(),
        120..3600 => format!("{} minutes ago", secs / 60),
        _ => format!("{} hours ago", secs / 3600),
    }
}

impl Presence {
    /// `user` opens a stream on `world`: true if they were not here before.
    pub(crate) fn arrive(&self, world: &str, user: &str) -> bool {
        let mut held = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        let here = held.entry((world.into(), user.into())).or_default();
        here.open += 1;
        here.open == 1
    }

    /// `user` closes a stream on `world`: true if they are no longer here.
    pub(crate) fn leave(&self, world: &str, user: &str) -> bool {
        let mut held = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(here) = held.get_mut(&(world.to_string(), user.to_string())) else {
            return false;
        };
        here.open = here.open.saturating_sub(1);
        if here.open == 0 {
            here.left = Some(now());
        }
        here.open == 0
    }

    /// A world token's `holder` plays `seat` of `world` just now. If another
    /// holder plays it still, `shared` aside, it is refused, with when they
    /// were last here.
    pub(crate) fn token_played(
        &self,
        world: &str,
        seat: &str,
        holder: &str,
        shared: bool,
    ) -> Result<(), Refused> {
        let at = now();
        let mut held = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        let played = held
            .entry((world.into(), seat.into()))
            .or_insert_with(|| TokenSeat {
                holder: holder.into(),
                last: at,
                open: 0,
                freed: false,
            });
        if played.freed && played.holder == holder {
            return Err(Refused::Freed);
        }
        if !shared && !played.freed && played.held_against(holder, at) {
            return Err(Refused::Held(played.last));
        }
        if played.holder != holder {
            played.holder = holder.into();
            played.open = 0;
        }
        played.freed = false;
        played.last = at;
        Ok(())
    }

    /// `holder` opens a stream as the player of `seat`, or closes one.
    pub(crate) fn token_stream(&self, world: &str, seat: &str, holder: &str, opened: bool) {
        let mut held = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(played) = held.get_mut(&(world.to_string(), seat.to_string()))
            && played.holder == holder
        {
            played.open = if opened {
                played.open + 1
            } else {
                played.open.saturating_sub(1)
            };
            played.last = now();
        }
    }

    /// When a world token last played `seat` of `world` since the server
    /// started, in seconds since 1970.
    pub(crate) fn token_last(&self, world: &str, seat: &str) -> Option<u64> {
        let held = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        held.get(&(world.to_string(), seat.to_string()))
            .filter(|played| !played.freed)
            .map(|played| played.last)
    }

    /// The seats of `world` another holder than `holder` plays with a world
    /// token, by key.
    pub(crate) fn token_seats_against(&self, world: &str, holder: &str) -> Vec<String> {
        let at = now();
        let held = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        held.iter()
            .filter(|((w, _), played)| w == world && played.held_against(holder, at))
            .map(|((_, seat), _)| seat.clone())
            .collect()
    }

    /// The GM frees `seat` of `world` from a world token's holder: true if
    /// one played it.
    pub(crate) fn token_freed(&self, world: &str, seat: &str) -> bool {
        let mut held = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        match held.get_mut(&(world.to_string(), seat.to_string())) {
            Some(played) if !played.freed => {
                played.freed = true;
                played.open = 0;
                true
            }
            _ => false,
        }
    }

    /// What is known of `user` in `world`.
    pub(crate) fn seen(&self, world: &str, user: &str) -> Seen {
        let held = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        match held.get(&(world.to_string(), user.to_string())) {
            Some(h) if h.open > 0 => Seen {
                online: true,
                last_here: None,
            },
            Some(h) => Seen {
                online: false,
                last_here: h.left,
            },
            None => Seen {
                online: false,
                last_here: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Presence;

    #[test]
    fn several_streams_are_one_presence_and_the_last_to_close_ends_it() {
        let p = Presence::default();
        assert!(p.arrive("w", "u"));
        assert!(!p.arrive("w", "u"));
        assert!(p.seen("w", "u").online);
        assert!(!p.leave("w", "u"));
        assert!(p.seen("w", "u").online);
        assert!(p.leave("w", "u"));
        let s = p.seen("w", "u");
        assert!(!s.online && s.last_here.is_some());
        assert!(!p.seen("w", "other").online);
        assert!(p.seen("w", "other").last_here.is_none());
    }

    #[test]
    fn a_seat_a_token_holder_plays_is_closed_to_another_until_freed() {
        let p = Presence::default();
        assert!(p.token_played("w", "ugga", "ann", false).is_ok());
        assert!(p.token_played("w", "ugga", "ann", false).is_ok());
        assert!(p.token_played("w", "ugga", "ben", false).is_err());
        assert_eq!(p.token_seats_against("w", "ben"), ["ugga"]);
        assert!(p.token_seats_against("w", "ann").is_empty());
        // A world with one seat is shared
        assert!(p.token_played("w", "ugga", "ben", true).is_ok());
        assert!(p.token_played("w", "ugga", "ben", false).is_ok());
        assert!(p.token_freed("w", "ugga"));
        assert!(!p.token_freed("w", "ugga"));
        assert!(p.token_last("w", "ugga").is_none());
        // The one it was freed from does not take it again unawares
        assert!(p.token_played("w", "ugga", "ben", false).is_err());
        assert!(p.token_played("w", "ugga", "ann", false).is_ok());
        assert!(p.token_played("w", "ugga", "ann", false).is_ok());
    }
}
