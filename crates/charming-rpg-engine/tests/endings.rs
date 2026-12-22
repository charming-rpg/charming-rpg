//! Endings: the ways a scenario can end, each with its rewards given
//! through the game's rules as it ends, by a rule or the GM (see Endings in
//! DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Outcome;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{accepted, act, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "XP" {
    type    = number
    default = 0
  }
  attribute "ZERO" {
    type    = number
    default = 0
  }
}
entity_type "relic" {
  attribute "FOUND" {
    type    = bool
    default = false
  }
}
entity "hall" {
  type = place
}
entity "ann" {
  type     = hero
  location = hall
}
entity "bob" {
  type     = hero
  location = hall
}
entity "idol" {
  type     = relic
  location = hall
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann, bob]
  gm      = "manual"
}
ending "rich" {
  label      = "The idol taken"
  read_aloud = "You walk out into the sun, the idol wrapped in a cloak."
  notes      = "The temple's guardians will remember."
  rewards    = "100 XP each"
  likely     = entity.idol.FOUND

  effect "change" {
    for_each  = seated()
    attribute = each.XP
    by        = 100
  }
}
ending "poor" {
  label   = "Empty handed"
  rewards = "10 XP each"

  effect "change" {
    for_each  = seated()
    attribute = each.XP
    by        = 10
  }
}
ending "broken" {
  label = "Something goes wrong"

  effect "change" {
    attribute = entity.ann.XP
    by        = 1 / entity.ann.ZERO
  }
}
action "find" {
  label = "Find the idol"
  actor = hero

  effect "set" {
    attribute = entity.idol.FOUND
    value     = true
  }
}
# What is shared out once the scenario has ended
action "share" {
  label     = "Share out"
  actor     = hero
  after_end = true

  effect "change" {
    attribute = self.XP
    by        = 1
  }
}
action "escape" {
  label = "Escape with the idol"
  actor = hero

  effect "end_scenario" {
    ending = ending.rich
  }
}
"#;

fn xp(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    who: &str,
) -> Value {
    game.attribute(id(game, who), "XP").unwrap()
}

/// The GM sees each ending, with its words, and the one the world points
/// to marked as likely, as it changes.
#[test]
fn the_gm_sees_the_endings_and_which_is_likely() {
    let mut game = world(GAME, 1);
    let endings = game.endings();
    let names: Vec<&str> = endings.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["rich", "poor", "broken"]);
    let rich = &endings[0];
    assert_eq!(rich.label, "The idol taken");
    assert_eq!(rich.rewards.as_deref(), Some("100 XP each"));
    assert_eq!(
        rich.notes.as_deref(),
        Some("The temple's guardians will remember.")
    );
    assert!(!rich.likely);
    accepted(act(&mut game, "find"));
    assert!(game.endings()[0].likely);
    assert!(!game.endings()[1].likely);
}

/// Ending with one gives its rewards to each character in a seat, each
/// change caused by the ending, says its label and read-aloud, and then
/// nothing more can be done.
#[test]
fn the_gm_ends_it_with_an_ending_and_its_rewards_are_given() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("rich")).unwrap());
    assert_eq!(xp(&game, "ann"), Value::whole(100));
    assert_eq!(xp(&game, "bob"), Value::whole(100));
    assert_eq!(
        game.ended().as_deref(),
        Some("The scenario ends: The idol taken.")
    );
    assert_eq!(game.ending().unwrap().name, "rich");
    let by_it = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| e.actor == "ending rich")
        .filter(|e| matches!(e.kind, EntryKind::AttributeChanged { .. }))
        .count();
    assert_eq!(by_it, 2);
    let said: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => Some(game.render(message)),
            _ => None,
        })
        .collect();
    assert!(
        said.iter()
            .any(|s| s == "You walk out into the sun, the idol wrapped in a cloak."),
        "{said:?}"
    );
    rejected(act(&mut game, "find"));
    let again = rejected(game.end_scenario(Some("poor")).unwrap());
    assert_eq!(again, "The scenario has ended already.");
}

/// A rule ends it with an ending, as the GM does.
#[test]
fn a_rule_ends_it_with_an_ending() {
    let mut game = world(GAME, 1);
    accepted(act(&mut game, "escape"));
    assert_eq!(game.ending().unwrap().name, "rich");
    assert_eq!(xp(&game, "ann"), Value::whole(100));
}

/// Ending with none gives nothing, for a story abandoned.
#[test]
fn ending_with_none_gives_nothing() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(None).unwrap());
    assert_eq!(game.ended().as_deref(), Some("The scenario ends."));
    assert!(game.ending().is_none());
    assert_eq!(xp(&game, "ann"), Value::whole(0));
}

/// A reward which cannot be given halts, and the scenario has not ended,
/// so nothing is half given.
#[test]
fn a_reward_which_fails_halts_and_it_does_not_end() {
    let mut game = world(GAME, 1);
    let outcome = game.end_scenario(Some("broken")).unwrap();
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert!(game.ended().is_none());
    accepted(game.end_scenario(Some("poor")).unwrap());
    assert_eq!(xp(&game, "bob"), Value::whole(10));
}

/// An ending the scenario does not have is refused.
#[test]
fn an_ending_not_declared_is_refused() {
    let mut game = world(GAME, 1);
    let why = rejected(game.end_scenario(Some("lost")).unwrap());
    assert_eq!(why, "This scenario has no ending `lost`.");
}

/// Once it has ended, its rewards are said in the Log, and only an action
/// which says `after_end` is offered or taken, as sharing out what was
/// found is.
#[test]
fn after_the_end_its_rewards_are_said_and_only_after_end_actions_are_taken() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("rich")).unwrap());
    assert!(
        game.event_log().iter().any(|l| l == "Rewards: 100 XP each"),
        "{:?}",
        game.event_log()
    );
    let ann = id(&game, "ann");
    let offered: Vec<String> = game
        .actions_for(ann)
        .into_iter()
        .map(|o| o.action)
        .collect();
    assert_eq!(offered, ["share"]);
    accepted(
        game.submit_as(
            Some(ann),
            "share",
            &Default::default(),
            charming_rpg_engine::timeline::Answerer::Player,
        )
        .unwrap(),
    );
    assert_eq!(xp(&game, "ann"), Value::whole(101));
    rejected(act(&mut game, "find"));
}

/// A text attribute, such as a side, is offered with the values the world's
/// creatures hold for it, for the Endings tab to choose from.
#[test]
fn a_text_attribute_offers_what_the_world_holds() {
    let text = GAME.replace(
        "  attribute \"ZERO\" {",
        "  attribute \"SIDE\" {\n    type    = string\n    default = \"party\"\n    visible = false\n  }\n  attribute \"ZERO\" {",
    );
    let text = text.replace(
        "entity \"bob\" {\n  type     = hero\n",
        "entity \"bob\" {\n  type     = hero\n  SIDE     = \"dark\"\n",
    );
    let game = world(&text, 1);
    let offers = game.condition_offers();
    let ann = offers.who.iter().find(|w| w.key == "ann").unwrap();
    let side = ann
        .subject
        .attributes
        .iter()
        .find(|a| a.name == "SIDE")
        .unwrap();
    assert_eq!(side.kind, "text");
    assert_eq!(side.seen, ["dark", "party"]);
    let seated = offers.seated.unwrap();
    let side = seated.attributes.iter().find(|a| a.name == "SIDE").unwrap();
    assert_eq!(side.seen, ["dark", "party"]);
}

/// What a condition may say is what a GM means: a creature's own things are
/// not who, what the game does not label is the program's, and what the
/// game's token shows, hit points, comes first.
#[test]
fn conditions_offer_what_a_gm_means_first() {
    let text = GAME
        .replace(
            "entity_type \"hero\" {\n",
            "entity_type \"hero\" {\n  attribute \"AAA\" {\n    type    = number\n    default = 0\n    label   = \"Zeal\"\n  }\n  attribute \"HP\" {\n    type    = number\n    default = 5\n    label   = \"Hit points\"\n  }\n  attribute \"PLAIN\" {\n    type    = number\n    default = 0\n  }\n  token {\n    bar \"hp\" {\n      value = self.HP\n      max   = 9\n    }\n  }\n",
        )
        .replace(
            "entity \"idol\" {",
            "entity \"blade\" {\n  type     = relic\n  location = ann\n}\nentity \"idol\" {",
        );
    let game = world(&text, 1);
    let offers = game.condition_offers();
    let keys: Vec<&str> = offers.who.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(keys, ["ann", "bob", "idol"], "held by ann is not who");
    let ann = offers.who.iter().find(|w| w.key == "ann").unwrap();
    let names: Vec<&str> = ann
        .subject
        .attributes
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(names, ["HP", "AAA"], "labelled only, the token's first");
    // An entity with nothing labelled offers all it has
    let idol = offers.who.iter().find(|w| w.key == "idol").unwrap();
    assert_eq!(idol.subject.attributes.len(), 1);
}

/// The chapter after Sc: it follows two of its endings, and starts
/// differently for each, as a party with a guide would (see Endings in
/// DSL.md).
fn after() -> charming_rpg_dsl::model::GameDefinition {
    let scenario = r#"scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann, bob]
  gm      = "manual"
}"#;
    assert!(GAME.contains(scenario));
    let text = GAME.replace(
        scenario,
        r#"scenario "after" {
  name    = "After"
  system  = s
  players = [ann, bob]
  gm      = "auto"
  follows = { scenario = "sc", endings = ["rich", "poor", "fled"] }
}
rule "welcomed" {
  on   = engine.chapter_started
  when = previous_ending() == "rich"

  effect "change" {
    attribute = entity.ann.XP
    by        = 1000
  }
}
rule "shunned" {
  on   = engine.chapter_started
  when = previous_ending() == null

  effect "change" {
    attribute = entity.bob.XP
    by        = 7
  }
}"#,
    );
    charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

/// The next chapter reads the ending the last one reached, and starts
/// differently for it: welcomed after the idol was taken, and neither
/// welcomed nor shunned after leaving empty handed.
#[test]
fn the_next_chapter_reads_the_ending_reached() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("rich")).unwrap());
    let report = game.check_scenario(after());
    assert_eq!(report.reached.as_ref().unwrap().label, "The idol taken");
    assert_eq!(report.follows.as_deref(), Some("rich"));
    let offered: Vec<&str> = report.endings.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(offered, ["rich", "poor", "broken", "fled"]);
    game.start_scenario(after()).unwrap();
    assert_eq!(xp(&game, "ann"), Value::whole(1100));
    assert_eq!(xp(&game, "bob"), Value::whole(100));

    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("poor")).unwrap());
    let report = game.start_scenario(after()).unwrap();
    assert_eq!(report.follows.as_deref(), Some("poor"));
    assert_eq!(xp(&game, "ann"), Value::whole(10));
    assert_eq!(xp(&game, "bob"), Value::whole(10));
}

/// A story ended with no ending, or not ended at all, leaves the next
/// chapter `null`.
#[test]
fn after_no_ending_the_next_chapter_reads_null() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(None).unwrap());
    let report = game.start_scenario(after()).unwrap();
    assert!(report.reached.is_none() && report.follows.is_none());
    assert_eq!(xp(&game, "bob"), Value::whole(7));

    let mut game = world(GAME, 1);
    game.start_scenario(after()).unwrap();
    assert_eq!(xp(&game, "bob"), Value::whole(7));
}

/// The GM says which ending the next chapter follows from, whatever the
/// last reached, or none, and it is on the Timeline; an ending neither
/// scenario knows is refused, saying which it can follow.
#[test]
fn the_gm_chooses_which_ending_the_next_chapter_follows() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("poor")).unwrap());
    let report = game
        .start_scenario_following(after(), Some("rich".into()))
        .unwrap();
    assert_eq!(report.follows.as_deref(), Some("rich"));
    assert_eq!(xp(&game, "ann"), Value::whole(1010));
    let started = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::ChapterStarted {
                follows, reached, ..
            } => Some((follows.clone(), reached.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(started, (Some("rich".into()), Some("poor".into())));

    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("rich")).unwrap());
    game.start_scenario_following(after(), None).unwrap();
    assert_eq!(xp(&game, "ann"), Value::whole(100));
    assert_eq!(xp(&game, "bob"), Value::whole(107));

    // One only the next scenario follows may be chosen too
    let mut game = world(GAME, 1);
    game.start_scenario_following(after(), Some("fled".into()))
        .unwrap();
    assert_eq!(xp(&game, "bob"), Value::whole(0));

    let mut game = world(GAME, 1);
    let Err(charming_rpg_engine::GameError::Chapter(why)) =
        game.start_scenario_following(after(), Some("lost".into()))
    else {
        panic!("an ending neither knows was taken");
    };
    assert_eq!(
        why,
        [
            "Sc has no ending `lost`, and After follows none so named. It can follow `rich`, `poor`, `broken`, `fled`, or none."
        ]
    );
    assert_eq!(game.world().chapter, 1);
}

/// The ending reached is the last chapter's once the next starts, so a
/// chapter of the same scenario has not ended, can end again, and a
/// restart of it keeps what it follows.
#[test]
fn a_chapter_of_the_same_scenario_has_not_ended_with_the_last_ending() {
    let mut game = world(GAME, 1);
    accepted(game.end_scenario(Some("rich")).unwrap());
    let same = charming_rpg_dsl::load_sources(&[("game.charmrpg", GAME)], true).unwrap();
    game.start_scenario(same).unwrap();
    assert!(game.ending().is_none());
    assert!(game.summary().ending.is_none());
    assert_eq!(game.world().previous_ending.as_deref(), Some("rich"));
    game.restart().unwrap();
    assert_eq!(game.world().previous_ending.as_deref(), Some("rich"));
    accepted(game.end_scenario(Some("poor")).unwrap());
    assert_eq!(game.ending().unwrap().name, "poor");
}

const NAMED: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "XP" {
    type    = number
    default = 0
  }
  attribute "ZERO" {
    type    = number
    default = 0
  }
}
entity "hall" {
  type = place
}
entity "ann" {
  type     = hero
  name     = "Ann"
  location = hall
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann]
  gm      = "manual"
}
ending "thanks" {
  label      = "Thanked"
  read_aloud = "The village thanks **${entity.ann.name}**."
  notes      = "${entity.ann.name} may ask for more."
  rewards    = "100 XP for ${entity.ann.name}"
}
ending "slip" {
  label      = "A slip"
  read_aloud = "Thanks to ${entity.ann.name}, after ${1 / entity.ann.ZERO} days."
  rewards    = "Nothing from ${1 / entity.ann.ZERO}"
}
"#;

fn rename(
    game: &mut charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    to: &str,
) {
    use charming_rpg_engine::world::Edit;
    accepted(
        game.edit(
            Edit::Rename {
                entity: id(game, "ann"),
                name: to.into(),
            },
            None,
        )
        .unwrap(),
    );
}

fn said(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
) -> Vec<String> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => Some(game.render(message)),
            _ => None,
        })
        .collect()
}

/// A character a player renamed is named by the new name wherever an ending
/// is read: in the GM's list, and the Log as it ends (see Words read as they
/// are shown in docs/dsl/text-templates.md).
#[test]
fn an_ending_names_a_renamed_character_as_it_is_now() {
    let mut game = world(NAMED, 1);
    let first = game.endings();
    assert_eq!(
        first[0].read_aloud.as_deref(),
        Some("The village thanks **Ann**.")
    );
    rename(&mut game, "Annie *Vale*");
    let offer = &game.endings()[0];
    // A prose mark in a name is escaped, so the name stays a name
    assert_eq!(
        offer.read_aloud.as_deref(),
        Some("The village thanks **Annie \\*Vale\\***.")
    );
    assert_eq!(
        offer.notes.as_deref(),
        Some("Annie \\*Vale\\* may ask for more.")
    );
    // Rewards are text as written
    assert_eq!(offer.rewards.as_deref(), Some("100 XP for Annie *Vale*"));
    assert!(offer.problems.is_empty());

    accepted(game.end_scenario(Some("thanks")).unwrap());
    let said = said(&game);
    assert!(
        said.iter()
            .any(|s| s == "The village thanks **Annie *Vale***."),
        "{said:?}"
    );
    assert!(
        said.iter().any(|s| s == "Rewards: 100 XP for Annie *Vale*"),
        "{said:?}"
    );
}

/// A part which cannot be worked out reads `ERROR`, the rest as written, never
/// blank, and the error is said to the GM, and the scenario still ends.
#[test]
fn a_part_of_an_endings_words_which_fails_reads_error_and_says_why() {
    let mut game = world(NAMED, 1);
    rename(&mut game, "Annie");
    let slip = &game.endings()[1];
    assert_eq!(
        slip.read_aloud.as_deref(),
        Some("Thanks to Annie, after ERROR days.")
    );
    assert_eq!(slip.rewards.as_deref(), Some("Nothing from ERROR"));
    assert_eq!(slip.problems.len(), 2, "{:?}", slip.problems);
    assert!(
        slip.problems.iter().all(|p| p.contains("game.charmrpg:")),
        "{:?}",
        slip.problems
    );

    accepted(game.end_scenario(Some("slip")).unwrap());
    assert!(game.ended().is_some());
    let said = said(&game);
    assert!(
        said.iter()
            .any(|s| s == "Thanks to Annie, after ERROR days."),
        "{said:?}"
    );
    let errors = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Error { .. }))
        .count();
    assert_eq!(errors, 2);
}
