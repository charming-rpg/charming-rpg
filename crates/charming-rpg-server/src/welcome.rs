//! The first sign-in page, Safety and privacy (see The first sign-in page in
//! MVP62.md): what Charming does for a user's safety and privacy, who sees
//! what, and where the group talks, with the operator's own words, and the
//! version a user's read is recorded by.
//!
//! Charming's words are files of their own, in `welcome/`, so they can be
//! read and reviewed without reading code. They are a draft, for a legal
//! review done offline (see The words are a draft in MVP62.md), and each
//! statement in them is a promise the server keeps: a change to what the
//! server does changes them in the same commit.

use std::collections::BTreeMap;

use crate::secrets::to_hex as hex;
use charming_rpg_storage::WelcomeWords;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// The most characters an operator's words for one section may have.
pub const MAX_WORDS: usize = 20_000;

/// The least age an operator may set, and the most.
pub const AGES: std::ops::RangeInclusive<u8> = 1..=99;

/// The section of the operator's own words, which Charming has none of.
pub const OWN: &str = "own";

/// The section saying who the server is for, made from its least age.
pub const AGE: &str = "age";

/// Charming's example of the operator's own words: a code of conduct.
pub const CODE_OF_CONDUCT: &str = include_str!("../welcome/code_of_conduct.md");

/// Where the group talks, where the server can post to Discord.
const TALK_DISCORD: &str = include_str!("../welcome/talk_discord.md");
/// Where the group talks, where it cannot.
const TALK: &str = include_str!("../welcome/talk.md");

/// Each section the operator may give words of their own for, in the order
/// the page shows them, with its heading and Charming's words. `age` is
/// made from the least age, and `own` is the operator's alone.
const SECTIONS: [(&str, &str, Option<&str>); 9] = [
    (
        "intro",
        "Before you play",
        Some(include_str!("../welcome/intro.md")),
    ),
    (
        "table",
        "Safety at the table",
        Some(include_str!("../welcome/table.md")),
    ),
    (
        "gm",
        "What your GM sees",
        Some(include_str!("../welcome/gm.md")),
    ),
    (
        "players",
        "What other players see",
        Some(include_str!("../welcome/players.md")),
    ),
    (
        "operator",
        "What the server's operator sees",
        Some(include_str!("../welcome/operator.md")),
    ),
    (
        "kept",
        "What is kept about you",
        Some(include_str!("../welcome/kept.md")),
    ),
    ("talk", "Where your group talks", None),
    (OWN, "From the people who run this server", None),
    (
        "warranty",
        "About this page",
        Some(include_str!("../welcome/warranty.md")),
    ),
];

/// Whose words a section is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Charming,
    Operator,
}

/// One section of the page, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    /// Markdown, as the page's reader draws it.
    pub text: String,
    pub by: By,
    /// The SHA-256 of its heading, words and whose they are, as hex, so a
    /// read can say which sections changed since.
    pub version: String,
}

/// The page as it is shown now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub sections: Vec<Section>,
    /// The least age the server is for, which the reader confirms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_age: Option<u8>,
    /// The SHA-256 of every section's version and the least age, in order,
    /// as hex: a change to any word, or to the age, changes it.
    pub version: String,
}

/// Whether the server can post to Discord: built with it.
pub fn posts_to_discord() -> bool {
    cfg!(feature = "discord")
}

/// Charming's words for a section, if it has any, as `discord` says where
/// the group talks.
pub fn charming_words(id: &str, discord: bool) -> Option<&'static str> {
    if id == "talk" {
        return Some(if discord { TALK_DISCORD } else { TALK });
    }
    SECTIONS
        .iter()
        .find(|(section, _, _)| *section == id)
        .and_then(|(_, _, words)| *words)
}

/// The ids of the sections an operator may give words for, in order.
pub fn section_ids() -> impl Iterator<Item = &'static str> {
    SECTIONS.iter().map(|(id, _, _)| *id)
}

/// A section's heading, by its id, or nothing for one there is not.
pub fn title(id: &str) -> &'static str {
    if id == AGE {
        return "Who this server is for";
    }
    SECTIONS
        .iter()
        .find(|(section, _, _)| *section == id)
        .map_or("", |(_, title, _)| *title)
}

/// The words in a section which stand for how to reach the operator, in the
/// example code of conduct.
const CONTACT: &str = "[how to reach the operator]";
/// The sentence of What is kept about you which says how to reach them.
const CONTACT_SENTENCE: &str = "[operator contact]";

/// Longest the operator's contact may be.
pub const MAX_CONTACT: usize = 300;

/// A section's words, with the operator's contact where they ask for it,
/// or a plain statement that none is given.
fn with_contact(text: &str, contact: Option<&str>) -> String {
    let (blank, sentence) = match contact {
        Some(c) => (c.to_string(), format!("You can also reach them at {c}.")),
        None => (
            "(the operator has given no contact yet)".to_string(),
            "The operator has given no contact here, but that button still reaches them."
                .to_string(),
        ),
    };
    text.replace(CONTACT_SENTENCE, &sentence)
        .replace(CONTACT, &blank)
}

/// What the age section says for a least age.
pub fn age_words(age: u8) -> String {
    format!(
        "This server is for people aged {age} and older. A world may ask for an older age, and Discord sets its own."
    )
}

fn section(id: &'static str, title: &'static str, text: String, by: By) -> Section {
    let mut hash = Sha256::new();
    for part in [
        id,
        title,
        &text,
        if by == By::Operator {
            "operator"
        } else {
            "charming"
        },
    ] {
        hash.update(part.len().to_le_bytes());
        hash.update(part.as_bytes());
    }
    Section {
        id,
        title,
        text,
        by,
        version: hex(&hash.finalize()),
    }
}

/// The page, from Charming's words and the operator's, in order: the age
/// section before the operator's own, where a least age is set, and a
/// section with no words left out.
pub fn page(said: &WelcomeWords, discord: bool) -> Page {
    let mut sections = Vec::new();
    for (id, heading, _) in SECTIONS {
        if id == OWN
            && let Some(age) = said.min_age
        {
            sections.push(section(AGE, title(AGE), age_words(age), By::Charming));
        }
        let (text, by) = match said.words.get(id) {
            Some(theirs) => (theirs.trim().to_string(), By::Operator),
            None => match charming_words(id, discord) {
                Some(ours) => (ours.trim().to_string(), By::Charming),
                None => continue,
            },
        };
        let text = with_contact(&text, said.contact.as_deref());
        if !text.is_empty() {
            sections.push(section(id, heading, text, by));
        }
    }
    let mut hash = Sha256::new();
    for s in &sections {
        hash.update(s.version.as_bytes());
    }
    hash.update([said.min_age.unwrap_or(0)]);
    Page {
        sections,
        min_age: said.min_age,
        version: hex(&hash.finalize()),
    }
}

/// The sections which changed since a read, by id: each whose version is
/// not what was read, or was not there to read.
pub fn changed_since(page: &Page, read: &BTreeMap<String, String>) -> Vec<&'static str> {
    page.sections
        .iter()
        .filter(|s| read.get(s.id) != Some(&s.version))
        .map(|s| s.id)
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::*;

    #[test]
    fn charmings_words_alone_make_a_page_of_every_section_but_the_operators() {
        let page = page(&WelcomeWords::default(), true);
        let ids: Vec<_> = page.sections.iter().map(|s| s.id).collect();
        assert_eq!(
            ids,
            [
                "intro", "table", "gm", "players", "operator", "kept", "talk", "warranty"
            ]
        );
        assert!(page.sections.iter().all(|s| s.by == By::Charming));
        assert!(page.sections[6].text.contains("Discord"));
        let without = super::page(&WelcomeWords::default(), false);
        assert!(!without.sections[6].text.contains("Discord"));
        assert_ne!(page.version, without.version);
    }

    #[test]
    fn the_operators_words_are_marked_and_change_the_version() {
        let ours = page(&WelcomeWords::default(), true);
        let mut said = WelcomeWords::default();
        said.words
            .insert("gm".into(), "Our GMs read everything.".into());
        said.words.insert(OWN.into(), "Be kind.".into());
        let theirs = page(&said, true);
        let gm = theirs.sections.iter().find(|s| s.id == "gm").unwrap();
        assert_eq!(gm.by, By::Operator);
        assert_eq!(gm.text, "Our GMs read everything.");
        assert_eq!(theirs.sections[7].id, OWN);
        assert_ne!(ours.version, theirs.version);
        let read: BTreeMap<_, _> = ours
            .sections
            .iter()
            .map(|s| (s.id.to_string(), s.version.clone()))
            .collect();
        assert_eq!(changed_since(&theirs, &read), ["gm", OWN]);
        // Charming's words given back are the same page as before
        assert_eq!(page(&WelcomeWords::default(), true), ours);
    }

    #[test]
    fn a_least_age_comes_before_the_operators_words_and_changes_the_version() {
        let said = WelcomeWords {
            min_age: Some(16),
            ..WelcomeWords::default()
        };
        let aged = page(&said, true);
        let age = aged.sections.iter().position(|s| s.id == AGE).unwrap();
        assert_eq!(aged.sections[age + 1].id, "warranty");
        assert!(aged.sections[age].text.contains("aged 16 and older"));
        let older = page(
            &WelcomeWords {
                min_age: Some(18),
                ..said
            },
            true,
        );
        assert_ne!(aged.version, older.version);
    }

    #[test]
    fn the_contact_is_shown_where_the_page_asks_for_it_and_says_when_there_is_none() {
        let mut said = WelcomeWords::default();
        said.words.insert(
            OWN.into(),
            "Contact us at [how to reach the operator].".into(),
        );
        let none = page(&said, true);
        let kept = |p: &Page| {
            p.sections
                .iter()
                .find(|s| s.id == "kept")
                .unwrap()
                .text
                .clone()
        };
        let own = |p: &Page| {
            p.sections
                .iter()
                .find(|s| s.id == OWN)
                .unwrap()
                .text
                .clone()
        };
        assert!(kept(&none).contains("The operator has given no contact here"));
        assert!(own(&none).contains("(the operator has given no contact yet)"));
        said.contact = Some("sam@example.org".into());
        let given = page(&said, true);
        assert!(kept(&given).contains("You can also reach them at sam@example.org."));
        assert_eq!(own(&given), "Contact us at sam@example.org.");
        assert!(!kept(&given).contains('['));
        assert_ne!(none.version, given.version);
    }

    #[test]
    fn every_section_charming_words_has_words() {
        for id in section_ids().filter(|id| *id != OWN) {
            assert!(
                charming_words(id, true).is_some_and(|w| !w.trim().is_empty()),
                "{id}"
            );
        }
    }
}
