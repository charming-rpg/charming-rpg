//! The table's safety tools (see Safety tools in docs/server/api-server.md): a world's lines
//! and veils, and the X-card and the pause, heard by the GM with no name.
//!
//! None of this is game state, and none of it is on the Timeline, which is
//! complete and append-only, where a boundary could never be taken back.
//! The lines and veils are kept beside the world's tokens, in
//! `<id>.safety.json`, removed with the world and never backed up; who
//! tapped the X-card is never known to the server at all, and what was
//! tapped, how many times and when first and last, is kept in the same
//! file, until it has been seen, so a server which restarts after a tap
//! does not forget it.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::worlds::WorldError;

/// The most lines and veils a world keeps.
pub const MAX_ITEMS: usize = 100;

/// The most characters a line or veil may have.
pub const MAX_TEXT: usize = 200;

/// The least age Discord's terms set in most countries, said beside a
/// world's where the world is linked to Discord, which holds its users to
/// it whatever the world says (see Age in MVP62.md).
pub const DISCORD_MIN_AGE: u8 = 13;

/// How long a signal not yet seen goes on being heard with nothing told
/// outside the page, before a tap of it is told again: five minutes.
pub const TOLD_AGAIN_MS: u64 = 5 * 60 * 1000;

/// A line, never in the game, or a veil, which happens off screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Line,
    Veil,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Line => "line",
            Kind::Veil => "veil",
        }
    }
}

/// What a player may tap, which the GM hears with no name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Signal {
    /// Take out what is happening now.
    XCard,
    /// Stop for a moment, to talk or take a breath.
    Pause,
}

impl Signal {
    /// What it says was done, with no one doing it, e.g. for "Someone at the
    /// cellar tapped the X-card."
    pub fn told(self) -> &'static str {
        match self {
            Signal::XCard => "tapped the X-card",
            Signal::Pause => "asked to pause",
        }
    }
}

/// One line or veil, as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    id: u64,
    kind: Kind,
    text: String,
    /// The user who added it, unless they added it anonymously, or with a
    /// token, which names nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
}

/// What `<id>.safety.json` holds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    /// The id the next one added takes, so an id is never used twice.
    #[serde(default)]
    next: u64,
    #[serde(default)]
    items: Vec<Item>,
    /// What was tapped and not yet seen, the X-card first.
    #[serde(default)]
    signals: Vec<Heard>,
    /// The least age the world's GM set, in place of its scenario's (see
    /// Age in MVP62.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    min_age: Option<u8>,
}

/// A line or veil as someone is told it: never who added it, but to the GM
/// when it was not added anonymously.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemInfo {
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    /// The one asking added it, so may take it away again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub yours: bool,
    /// Who added it, by their user id, for the GM alone, and only if they
    /// gave their name. The API names them.
    #[serde(skip)]
    pub by: Option<String>,
}

/// A signal as it is kept and told: how many times, and when first and last,
/// in milliseconds since the Unix epoch. Never who.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    pub kind: Signal,
    pub count: u64,
    pub first: u64,
    pub last: u64,
}

/// Why a change to the lines and veils is refused.
#[derive(Debug)]
pub enum SafetyError {
    /// What was sent will not do, and why.
    Refused(String),
    /// It is not theirs to take away.
    NotYours,
    NoItem(u64),
    World(WorldError),
}

impl From<WorldError> for SafetyError {
    fn from(e: WorldError) -> Self {
        SafetyError::World(e)
    }
}

/// The server's safety tools: each world's lines and veils, and the
/// signals not yet seen, in a file beside it.
pub struct Safety {
    worlds: PathBuf,
    /// Held while a world's file is read and written, so two changes at
    /// once do not lose one.
    kept: Mutex<()>,
}

impl Safety {
    pub fn new(worlds: PathBuf) -> Self {
        Safety {
            worlds,
            kept: Mutex::new(()),
        }
    }

    /// The file of world `id`'s lines, veils and signals, for removing the
    /// world.
    pub fn file(&self, id: &str) -> PathBuf {
        self.worlds.join(format!("{id}.safety.json"))
    }

    fn read(&self, id: &str) -> Result<Kept, WorldError> {
        let cannot = |e: &dyn std::fmt::Display| {
            WorldError::Storage(format!(
                "cannot read the lines and veils of world `{id}`: {e}"
            ))
        };
        match std::fs::read_to_string(self.file(id)) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| cannot(&e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
            Err(e) => Err(cannot(&e)),
        }
    }

    /// Writes them whole, then moves them into place, so they are never
    /// half written. Kept when there are none, as it holds the next id,
    /// so an id is never used for another, which a page showing the old
    /// one could take away.
    fn save(&self, id: &str, kept: &Kept) -> Result<(), WorldError> {
        let cannot = |e: &dyn std::fmt::Display| {
            WorldError::Storage(format!(
                "cannot save the lines and veils of world `{id}`: {e}"
            ))
        };
        let path = self.file(id);
        let text = serde_json::to_string_pretty(kept).map_err(|e| cannot(&e))?;
        let partial = path.with_extension("json.new");
        std::fs::write(&partial, text)
            .and_then(|()| std::fs::rename(&partial, &path))
            .map_err(|e| cannot(&e))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// World `id`'s lines, then its veils, each in the order they were
    /// added, as `user` is told them.
    pub fn items(&self, id: &str, user: Option<&str>) -> Result<Vec<ItemInfo>, WorldError> {
        let _held = self.lock();
        let mut items: Vec<ItemInfo> = self
            .read(id)?
            .items
            .into_iter()
            .map(|i| ItemInfo {
                yours: user.is_some() && i.by.as_deref() == user,
                id: i.id,
                kind: i.kind,
                text: i.text,
                by: i.by,
            })
            .collect();
        items.sort_by_key(|i| (i.kind, i.id));
        Ok(items)
    }

    /// Adds a line or veil to world `id`, by `by`, or by nobody, and gives
    /// its id.
    pub fn add(
        &self,
        id: &str,
        kind: Kind,
        text: &str,
        by: Option<String>,
    ) -> Result<u64, SafetyError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(SafetyError::Refused(format!(
                "say what the {} is, in a few words, e.g. \"spiders\"",
                kind.word()
            )));
        }
        if text.chars().count() > MAX_TEXT {
            return Err(SafetyError::Refused(format!(
                "a {} is at most {MAX_TEXT} characters; say it in a few words",
                kind.word()
            )));
        }
        if text.contains(['<', '>']) || text.chars().any(char::is_control) {
            return Err(SafetyError::Refused(format!(
                "a {} is plain text, with no `<`, `>` or new lines",
                kind.word()
            )));
        }
        let _held = self.lock();
        let mut kept = self.read(id)?;
        if let Some(had) = kept
            .items
            .iter()
            .find(|i| i.text.to_lowercase() == text.to_lowercase())
        {
            return Err(SafetyError::Refused(format!(
                "\"{}\" is already a {} of this world",
                had.text,
                had.kind.word()
            )));
        }
        if kept.items.len() >= MAX_ITEMS {
            return Err(SafetyError::Refused(format!(
                "a world keeps at most {MAX_ITEMS} lines and veils; ask the GM to take away some which say the same"
            )));
        }
        kept.next = kept
            .next
            .max(kept.items.iter().map(|i| i.id).max().unwrap_or(0))
            + 1;
        let added = kept.next;
        kept.items.push(Item {
            id: added,
            kind,
            text: text.to_string(),
            by,
        });
        self.save(id, &kept)?;
        Ok(added)
    }

    /// Takes line or veil `item` away from world `id`: any, for the GM;
    /// otherwise only one `user` added under their name.
    pub fn remove(
        &self,
        id: &str,
        item: u64,
        gm: bool,
        user: Option<&str>,
    ) -> Result<(), SafetyError> {
        let _held = self.lock();
        let mut kept = self.read(id)?;
        let at = kept
            .items
            .iter()
            .position(|i| i.id == item)
            .ok_or(SafetyError::NoItem(item))?;
        let theirs = user.is_some() && kept.items[at].by.as_deref() == user;
        if !gm && !theirs {
            return Err(SafetyError::NotYours);
        }
        kept.items.remove(at);
        self.save(id, &kept)?;
        Ok(())
    }

    /// Hears `signal` in world `id`, at `now`, and keeps it until it is
    /// seen. Who sent it is not given, and so cannot be kept. Says whether
    /// it is news to be told outside the page: the first of its kind not yet
    /// seen, or one heard again after `TOLD_AGAIN_MS` with none between, so
    /// a tap again and again posts once (see Safety tools in docs/server/api-server.md).
    pub fn signal(&self, id: &str, signal: Signal, now: u64) -> Result<bool, WorldError> {
        let _held = self.lock();
        let mut kept = self.read(id)?;
        let news = match kept.signals.iter_mut().find(|h| h.kind == signal) {
            Some(heard) => {
                let again = now.saturating_sub(heard.last) >= TOLD_AGAIN_MS;
                heard.count += 1;
                heard.last = now;
                again
            }
            None => {
                kept.signals.push(Heard {
                    kind: signal,
                    count: 1,
                    first: now,
                    last: now,
                });
                kept.signals.sort_by_key(|h| h.kind);
                true
            }
        };
        self.save(id, &kept)?;
        Ok(news)
    }

    /// World `id`'s signals not yet seen, the X-card first.
    pub fn signals(&self, id: &str) -> Result<Vec<Heard>, WorldError> {
        let _held = self.lock();
        Ok(self.read(id)?.signals)
    }

    /// The least age world `id`'s GM set, if they set one.
    pub fn min_age(&self, id: &str) -> Result<Option<u8>, WorldError> {
        let _held = self.lock();
        Ok(self.read(id)?.min_age)
    }

    /// Sets the least age of world `id`, or, with none, gives it back to
    /// its scenario's.
    pub fn set_min_age(&self, id: &str, age: Option<u8>) -> Result<(), WorldError> {
        let _held = self.lock();
        let mut kept = self.read(id)?;
        if kept.min_age == age {
            return Ok(());
        }
        kept.min_age = age;
        self.save(id, &kept)
    }

    /// World `id`'s signals have been seen, and are forgotten.
    pub fn seen(&self, id: &str) -> Result<(), WorldError> {
        let _held = self.lock();
        let mut kept = self.read(id)?;
        if kept.signals.is_empty() {
            return Ok(());
        }
        kept.signals.clear();
        self.save(id, &kept)
    }
}

/// Whether a scenario's content note meets a line or veil: one says the
/// other, whatever its case, e.g. "spiders" and "giant spiders".
pub fn meets(note: &str, text: &str) -> bool {
    let (note, text) = (note.to_lowercase(), text.to_lowercase());
    note.contains(&text) || text.contains(&note)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn lines_and_veils_are_kept_and_taken_away() {
        let dir = tempfile::tempdir().unwrap();
        let safety = Safety::new(dir.path().to_path_buf());
        let file = safety.file("w");
        assert!(safety.items("w", None).unwrap().is_empty());
        let a = safety.add("w", Kind::Veil, " torture ", None).unwrap();
        let b = safety
            .add("w", Kind::Line, "spiders", Some("ann".into()))
            .unwrap();
        assert!(file.exists());
        let items = safety.items("w", Some("ann")).unwrap();
        // Lines first, then veils
        assert_eq!(
            items
                .iter()
                .map(|i| (i.text.as_str(), i.yours))
                .collect::<Vec<_>>(),
            [("spiders", true), ("torture", false)]
        );
        assert!(matches!(
            safety.add("w", Kind::Line, "Spiders", None),
            Err(SafetyError::Refused(_))
        ));
        assert!(matches!(
            safety.add("w", Kind::Line, "  ", None),
            Err(SafetyError::Refused(_))
        ));
        // Not theirs, then theirs
        assert!(matches!(
            safety.remove("w", a, false, Some("ann")),
            Err(SafetyError::NotYours)
        ));
        safety.remove("w", b, false, Some("ann")).unwrap();
        safety.remove("w", a, true, None).unwrap();
        let kept = std::fs::read_to_string(&file).unwrap();
        assert!(!kept.contains("torture"), "{kept}");
        // An id is never used again
        let c = safety.add("w", Kind::Line, "gore", None).unwrap();
        assert!(c > b);
    }

    #[test]
    fn a_signal_is_news_once_until_seen_or_heard_again_after_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let safety = Safety::new(dir.path().to_path_buf());
        assert!(safety.signal("w", Signal::XCard, 10).unwrap());
        assert!(!safety.signal("w", Signal::XCard, 20).unwrap());
        // Each kind is its own news
        assert!(safety.signal("w", Signal::Pause, 30).unwrap());
        // Tapped again and again, it is news only after a while with none
        assert!(
            !safety
                .signal("w", Signal::XCard, 20 + TOLD_AGAIN_MS - 1)
                .unwrap()
        );
        assert!(
            safety
                .signal("w", Signal::XCard, 20 + 2 * TOLD_AGAIN_MS)
                .unwrap()
        );
        // Seen, the next is news again
        safety.seen("w").unwrap();
        assert!(
            safety
                .signal("w", Signal::XCard, 20 + 2 * TOLD_AGAIN_MS + 1)
                .unwrap()
        );
    }

    #[test]
    fn signals_name_nobody_and_are_kept_until_seen() {
        let dir = tempfile::tempdir().unwrap();
        let safety = Safety::new(dir.path().to_path_buf());
        safety.signal("w", Signal::Pause, 10).unwrap();
        safety.signal("w", Signal::XCard, 20).unwrap();
        safety.signal("w", Signal::XCard, 30).unwrap();
        let heard = safety.signals("w").unwrap();
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].kind, Signal::XCard);
        assert_eq!((heard[0].count, heard[0].first, heard[0].last), (2, 20, 30));
        assert!(safety.signals("other").unwrap().is_empty());
        // Kept in the file, so a server which stops and starts hears them
        let again = Safety::new(dir.path().to_path_buf());
        assert_eq!(again.signals("w").unwrap(), heard);
        let kept = std::fs::read_to_string(safety.file("w")).unwrap();
        assert!(kept.contains("x-card") && !kept.contains("by"), "{kept}");
        safety.seen("w").unwrap();
        assert!(again.signals("w").unwrap().is_empty());
        // Lines and veils are kept beside them, and survive their being seen
        let a = safety.add("w", Kind::Line, "spiders", None).unwrap();
        safety.signal("w", Signal::Pause, 40).unwrap();
        safety.seen("w").unwrap();
        assert_eq!(safety.items("w", None).unwrap().len(), 1);
        safety.remove("w", a, true, None).unwrap();
        assert!(safety.signals("w").unwrap().is_empty());
    }

    #[test]
    fn a_note_meets_a_line_which_says_it() {
        assert!(meets("Spiders", "spiders"));
        assert!(meets("giant spiders", "spider"));
        assert!(meets("gore", "gore and blood"));
        assert!(!meets("horror", "spiders"));
    }
}
