//! Who or what caused a Timeline entry, as the engine works with it.
//!
//! The Timeline records the text (see `Entry::actor`), and a world file
//! stores that text; `Actor` is the engine's code only, with one place,
//! `Display`, which gives the text.

use std::fmt;

/// Who or what caused a change: the GM, the engine, the turns, the rules
/// answering for a player, a character's player, or a named piece of content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Actor {
    Gm,
    /// The GM, as the game runs on by itself (time approved, a chapter begun).
    AutoGm,
    Engine,
    Turns,
    /// An event scheduled earlier, coming due.
    Queue,
    /// The rules answering for a player (a GM ask settled by its default).
    Rules,
    /// A player with no character to name.
    User,
    /// A player, named by their character's key, or by its name where an
    /// edit has no key.
    Character(String),
    /// What an entry already on the Timeline says, taken as it is.
    Recorded(String),
    Rule(String),
    Trigger(String),
    Zone(String),
    Ask(String),
    /// An ask answered by every player at once.
    AskTogether(String),
    Encounter(String),
    Action(String),
    Command(String),
    Ending(String),
    Procedure(String),
    Status(String),
    Sustain(String),
    Watcher(String),
    Reaction(String),
}

impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gm => f.write_str("GM"),
            Self::AutoGm => f.write_str("auto GM"),
            Self::Engine => f.write_str("engine"),
            Self::Turns => f.write_str("turns"),
            Self::Queue => f.write_str("queue"),
            Self::Rules => f.write_str("rules"),
            Self::User => f.write_str("user"),
            Self::Character(text) | Self::Recorded(text) => f.write_str(text),
            Self::Rule(name) => write!(f, "rule {name}"),
            Self::Trigger(name) => write!(f, "trigger {name}"),
            Self::Zone(name) => write!(f, "zone {name}"),
            Self::Ask(name) => write!(f, "ask {name}"),
            Self::AskTogether(name) => write!(f, "ask {name} together"),
            Self::Encounter(name) => write!(f, "encounter {name}"),
            Self::Action(name) => write!(f, "action {name}"),
            Self::Command(name) => write!(f, "command {name}"),
            Self::Ending(name) => write!(f, "ending {name}"),
            Self::Procedure(name) => write!(f, "procedure {name}"),
            Self::Status(name) => write!(f, "status {name}"),
            Self::Sustain(name) => write!(f, "sustain {name}"),
            Self::Watcher(name) => write!(f, "watcher {name}"),
            Self::Reaction(name) => write!(f, "reaction {name}"),
        }
    }
}

impl Actor {
    /// The name of the content which acted, without its kind (`wake_up` for
    /// `rule wake_up`); the whole text for an actor which names none.
    pub(crate) fn name(&self) -> String {
        match self {
            Self::Rule(n)
            | Self::Trigger(n)
            | Self::Zone(n)
            | Self::Ask(n)
            | Self::Encounter(n)
            | Self::Action(n)
            | Self::Command(n)
            | Self::Ending(n)
            | Self::Procedure(n)
            | Self::Status(n)
            | Self::Sustain(n)
            | Self::Watcher(n)
            | Self::Reaction(n) => n.clone(),
            Self::AskTogether(n) => format!("{n} together"),
            other => other.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Actor;

    /// The Timeline records these words, and a world file keeps them.
    #[test]
    fn an_actor_is_recorded_as_the_words_the_timeline_always_used() {
        let named = |a: Actor| a.to_string();
        assert_eq!(named(Actor::Gm), "GM");
        assert_eq!(named(Actor::AutoGm), "auto GM");
        assert_eq!(named(Actor::Engine), "engine");
        assert_eq!(named(Actor::Turns), "turns");
        assert_eq!(named(Actor::Queue), "queue");
        assert_eq!(named(Actor::Rules), "rules");
        assert_eq!(named(Actor::User), "user");
        assert_eq!(named(Actor::Character("uugh".into())), "uugh");
        assert_eq!(named(Actor::Rule("wake".into())), "rule wake");
        assert_eq!(named(Actor::Trigger("t".into())), "trigger t");
        assert_eq!(named(Actor::Zone("z".into())), "zone z");
        assert_eq!(named(Actor::Ask("a".into())), "ask a");
        assert_eq!(named(Actor::AskTogether("a".into())), "ask a together");
        assert_eq!(named(Actor::Encounter("e".into())), "encounter e");
        assert_eq!(named(Actor::Action("hit".into())), "action hit");
        assert_eq!(named(Actor::Command("c".into())), "command c");
        assert_eq!(named(Actor::Ending("e".into())), "ending e");
        assert_eq!(named(Actor::Procedure("p".into())), "procedure p");
        assert_eq!(named(Actor::Status("s".into())), "status s");
        assert_eq!(named(Actor::Sustain("s".into())), "sustain s");
        assert_eq!(named(Actor::Watcher("w".into())), "watcher w");
        assert_eq!(named(Actor::Reaction("r".into())), "reaction r");
    }

    /// A roll change is named by the content which made it, as it was by
    /// the text after the first space.
    #[test]
    fn the_name_leaves_out_the_kind() {
        assert_eq!(Actor::Rule("wake".into()).name(), "wake");
        assert_eq!(Actor::AskTogether("a".into()).name(), "a together");
        assert_eq!(Actor::Gm.name(), "GM");
    }
}
