//! Functions of text: `lower` and `upper`, the case of a word, so a message
//! can say "has the frightened condition" from a parameter's "Frightened"
//! (see Functions in docs/dsl/procedures.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::world::Value;

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "WORD" {
    type    = string
    default = "Frightened"
  }
  attribute "LOW" {
    type    = string
    default = ""
  }
  attribute "HIGH" {
    type    = string
    default = ""
  }
}
action "say" {
  label = "Say"
  actor = being
  effect "set" {
    attribute = self.LOW
    value     = lower(self.WORD)
  }
  effect "set" {
    attribute = self.HIGH
    value     = upper(self.WORD)
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
  name = "Hero"
}
"#;

#[test]
fn lower_and_upper_change_the_case_of_text() {
    let mut game = world(GAME, 1);
    act(&mut game, "say");
    let hero = id(&game, "hero");
    let read = |attr: &str| game.attribute(hero, attr).unwrap();
    assert_eq!(read("LOW"), Value::String("frightened".into()));
    assert_eq!(read("HIGH"), Value::String("FRIGHTENED".into()));
}

#[test]
fn the_checker_holds_lower_and_upper_to_one_text() {
    let refused = |text: &str| {
        let game = GAME.replace("lower(self.WORD)", text);
        charming_rpg_dsl::load_sources(&[("game.charmrpg", game.as_str())], true)
            .err()
            .map(|f| f.render())
            .unwrap_or_default()
    };
    assert!(
        refused("lower(3)").contains("`lower` must be text"),
        "{}",
        refused("lower(3)")
    );
    assert!(
        refused("lower(self.WORD, 1)").contains("lower"),
        "{}",
        refused("lower(self.WORD, 1)")
    );
}

/// `to_number` reads a number written as text, such as one a GM types in a
/// command's text field, and gives nothing for text which is not one.
#[test]
fn to_number_reads_a_number_written_as_text() {
    for (word, read) in [
        ("12", Value::whole(12)),
        ("-3", Value::whole(-3)),
        (
            "1.5",
            Value::Number(charming_rpg_dsl::decimal::Decimal::parse("1.5").unwrap()),
        ),
        ("2d6", Value::Null),
        ("", Value::Null),
    ] {
        let text = GAME
            .replace("default = \"Frightened\"", &format!("default = \"{word}\""))
            .replace(
                "attribute \"LOW\" {\n    type    = string\n    default = \"\"",
                "attribute \"LOW\" {\n    type    = number\n    default = 0",
            )
            .replace("lower(self.WORD)", "default(to_number(self.WORD), 0)");
        let mut game = world(&text, 1);
        act(&mut game, "say");
        let hero = id(&game, "hero");
        let got = game.attribute(hero, "LOW").unwrap();
        let want = if read == Value::Null {
            Value::whole(0)
        } else {
            read
        };
        assert_eq!(got, want, "{word}");
    }
}

const GM_WORDS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
}
action "open" {
  label   = "Open"
  actor   = being
  message = "${self.name} opens it.${for_gm(" The GM says what is inside, to ${self.name}.")}"
}
action "hush" {
  label   = "Hush"
  actor   = being
  message = "${for_gm("Only the GM reads this.")}"
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
  name = "Hero"
}
"#;

#[test]
fn words_for_the_gm_alone_are_not_read_by_players() {
    use charming_rpg_engine::Viewer;
    let mut game = world(GM_WORDS, 1);
    act(&mut game, "open");
    act(&mut game, "hush");
    let gm = game.event_log_after_for(0, Viewer::gm(None));
    let player = game.event_log_after_for(0, Viewer::player(None));
    assert!(
        gm.iter()
            .any(|l| l == "Hero opens it. The GM says what is inside, to Hero."),
        "{gm:?}"
    );
    assert!(gm.iter().any(|l| l == "Only the GM reads this."), "{gm:?}");
    assert!(player.iter().any(|l| l == "Hero opens it."), "{player:?}");
    assert!(
        !player.iter().any(|l| l.contains("GM") || l.is_empty()),
        "{player:?}"
    );
}

#[test]
fn the_timeline_is_said_as_the_table_says_it() {
    let mut game = world(GM_WORDS, 1);
    act(&mut game, "open");
    let said: Vec<Option<String>> = game
        .timeline()
        .unwrap()
        .iter()
        .map(|e| game.entry_words(e))
        .collect();
    let lines: Vec<&str> = said.iter().flatten().map(String::as_str).collect();
    assert!(lines.contains(&"Hero: Open"), "{lines:?}");
    assert!(
        lines.contains(&"Hero opens it. The GM says what is inside, to Hero."),
        "{lines:?}"
    );
    // No ids, ticks or arrows, and nothing of the program's
    for line in &lines {
        assert!(
            !line.contains("t1.p") && !line.contains("->") && !line.contains("(cause"),
            "{line}"
        );
    }
    // The seed is the program's: folded, as the entry is still there
    let seed = game
        .timeline()
        .unwrap()
        .iter()
        .find(|e| e.kind.name() == "seed")
        .unwrap()
        .clone();
    assert_eq!(game.entry_words(&seed), None);
}
