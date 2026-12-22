//! Rewards chosen: an ending's effects built from a `Reward` are the ones
//! the loader reads from the block it writes, and read back from them (see
//! Procedures offered as rewards in docs/dsl/procedures.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::chosen::{EndingWords, Given, GivenTo, Named, Recipient, Reward, ending_hcl};
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "holder" {
  attribute "GOLD" {
    type    = number
    default = 0
  }
  container "pack" {
    holds = item
  }
}
entity_type "hero" {
  extends = holder
  attribute "XP" {
    type    = number
    default = 0
  }
}
entity_type "purse" {
  extends = holder
}
entity_type "item" {}
definition "ruby" {
  type = item
  name = "Ruby"
}
procedure "gain_xp" {
  label = "Experience"

  param "who" {
    type  = hero
    label = "Who"
  }
  param "amount" {
    type  = number
    label = "XP"
  }

  effect "change" {
    attribute = param.who.XP
    by        = param.amount
  }
}
procedure "give_gold" {
  label = "Gold"

  param "to" {
    type  = holder
    label = "To"
  }
  param "amount" {
    type  = number
    label = "Gold pieces"
  }

  effect "change" {
    attribute = param.to.GOLD
    by        = param.amount
  }
}
procedure "give_item" {
  label = "An item"

  param "to" {
    type  = holder
    label = "To"
  }
  param "item" {
    type  = definition(item)
    label = "Item"
  }
  param "count" {
    type    = number
    label   = "How many"
    default = 1
  }

  effect "create" {
    for_each   = range(0, param.count)
    definition = param.item
    to         = param.to.pack
  }
}
procedure "remember" {
  label = "A note"

  param "note" {
    type  = string
    label = "Note"
  }
  param "loud" {
    type  = bool
    label = "Loud"
  }

  effect "change" {
    attribute = entity.ann.XP
    by        = 0
  }
}
procedure "private_matter" {
  param "who" {}

  effect "change" {
    attribute = param.who.XP
    by        = 1
  }
}
entity "ann" {
  type = hero
}
entity "treasure" {
  type = purse
  name = "The party's treasure"
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann]
  gm      = "manual"
}
"#;

fn number(n: i64) -> Given {
    Given::Number(Decimal::from_int(n).unwrap())
}

fn recipient(param: &str, whom: GivenTo) -> Recipient {
    Recipient {
        param: param.into(),
        whom,
    }
}

fn named(name: &str, value: Given) -> Named {
    Named {
        name: name.into(),
        value,
    }
}

fn rewards() -> Vec<Reward> {
    vec![
        Reward {
            procedure: "gain_xp".into(),
            to: Some(recipient("who", GivenTo::Seated)),
            values: vec![named("amount", number(100))],
        },
        Reward {
            procedure: "give_gold".into(),
            to: Some(recipient("to", GivenTo::Entity("treasure".into()))),
            values: vec![named(
                "amount",
                Given::Number(Decimal::parse("12.5").unwrap()),
            )],
        },
        Reward {
            procedure: "give_item".into(),
            to: Some(recipient("to", GivenTo::Seated)),
            values: vec![
                named("item", Given::Definition("ruby".into())),
                named("count", number(2)),
            ],
        },
        Reward {
            procedure: "remember".into(),
            to: None,
            values: vec![
                named("note", Given::Text("a \"quiet\" word".into())),
                named("loud", Given::Bool(false)),
            ],
        },
    ]
}

fn words() -> EndingWords {
    EndingWords {
        label: Some("The idol taken".into()),
        read_aloud: Some("You walk out.\nIn the sun.".into()),
        notes: None,
        rewards: Some("100 XP each, 12.5 gold".into()),
        likely: Some("entity.ann.XP > 5".into()),
        templated: Vec::new(),
    }
}

fn loaded(ending: &str) -> GameDefinition {
    load_sources(&[("s.charmrpg", SYSTEM), ("e.charmrpg", ending)], true)
        .unwrap_or_else(|f| panic!("{}\n{ending}", f.render()))
}

/// A value as JSON, with no spans: where it was read from is all that
/// tells a written effect from one made on the page.
fn as_written<T: serde::Serialize>(value: &T) -> serde_json::Value {
    fn no_spans(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                fields.remove("span");
                fields.values_mut().for_each(no_spans);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(no_spans),
            _ => {}
        }
    }
    let mut json = serde_json::to_value(value).unwrap();
    no_spans(&mut json);
    json
}

/// Each reward made is the effect the loader reads from the block it
/// writes, and the block holds what it was given.
#[test]
fn a_reward_is_the_effect_its_block_is() {
    for reward in rewards() {
        let block = ending_hcl("won", &words(), std::slice::from_ref(&reward));
        let game = loaded(&block);
        let read = &game.ending("won").unwrap().effects;
        assert_eq!(as_written(read), as_written(&reward.effects()), "{block}");
        assert_eq!(
            Reward::of(&game, read).unwrap(),
            vec![reward],
            "read back from {block}"
        );
    }
}

/// Written together, the rewards are one ending, formatted as `charming
/// fmt` leaves it, and read back the same.
#[test]
fn an_ending_written_is_formatted_and_read_back() {
    let all = rewards();
    let block = ending_hcl("won", &words(), &all);
    assert_eq!(charming_rpg_dsl::fmt::format(&block), block, "{block}");
    let game = loaded(&block);
    let ending = game.ending("won").unwrap();
    assert_eq!(ending.label.as_deref(), Some("The idol taken"));
    assert_eq!(
        ending.read_aloud.as_ref().and_then(|w| w.literal()),
        Some("You walk out.\nIn the sun.")
    );
    assert_eq!(
        ending.rewards.as_ref().and_then(|w| w.literal()),
        Some("100 XP each, 12.5 gold")
    );
    assert!(ending.likely.is_some());
    assert_eq!(ending.notes, None);
    let made: Vec<_> = all.iter().flat_map(Reward::effects).collect();
    assert_eq!(as_written(&ending.effects), as_written(&made));
    assert_eq!(Reward::of(&game, &ending.effects).unwrap(), all);
    // An ending with no rewards and no words is a block of its own
    let bare = ending_hcl("none", &EndingWords::default(), &[]);
    assert_eq!(bare, "ending \"none\" {\n}\n");
}

/// What the form could not have made is said, with why.
#[test]
fn an_effect_the_form_could_not_make_is_not_read_back() {
    let reads = |effects: &str| {
        let game = loaded(&format!(
            "ending \"won\" {{\n  label = \"Won\"\n{effects}}}\n"
        ));
        Reward::of(&game, &game.ending("won").unwrap().effects)
    };
    let why = |effects: &str| reads(effects).unwrap_err();
    assert!(
        why("  effect \"change\" {\n    attribute = entity.ann.XP\n    by        = 1\n  }\n")
            .contains("not a call to one of the game's procedures")
    );
    assert!(
        why("  effect \"private_matter\" {\n    who = entity.ann\n  }\n")
            .contains("does not offer as a reward")
    );
    assert!(
        why("  effect \"gain_xp\" {\n    when   = entity.ann.XP > 1\n    who    = entity.ann\n    amount = 1\n  }\n")
            .contains("has a `when`")
    );
    assert!(
        why("  effect \"gain_xp\" {\n    who    = entity.ann\n    amount = 1 + 1\n  }\n")
            .contains("gives `amount` a value worked out")
    );
    assert!(
        why("  effect \"gain_xp\" {\n    for_each = [entity.ann]\n    who      = each\n    amount   = 1\n  }\n")
            .contains("something other than the characters in the seats")
    );
    // One written by hand which it could have made reads back
    let one =
        reads("  effect \"gain_xp\" {\n    who    = entity.ann\n    amount = 7\n  }\n").unwrap();
    assert_eq!(
        one,
        vec![Reward {
            procedure: "gain_xp".into(),
            to: Some(recipient("who", GivenTo::Entity("ann".into()))),
            values: vec![named("amount", number(7))],
        }]
    );
    assert_eq!(reads("").unwrap(), vec![]);
}

/// A reward as the page sends it, in JSON.
#[test]
fn a_reward_is_read_from_json() {
    let reward: Reward = serde_json::from_str(
        r#"{"procedure":"give_gold","to":{"param":"to","whom":{"kind":"entity","value":"treasure"}},"values":[{"name":"amount","value":{"kind":"number","value":"50"}}]}"#,
    )
    .unwrap();
    assert_eq!(
        reward,
        Reward {
            procedure: "give_gold".into(),
            to: Some(recipient("to", GivenTo::Entity("treasure".into()))),
            values: vec![named("amount", number(50))],
        }
    );
    let seated: Reward = serde_json::from_str(
        r#"{"procedure":"gain_xp","to":{"param":"who","whom":{"kind":"seated"}},"values":[]}"#,
    )
    .unwrap();
    assert_eq!(seated.to, Some(recipient("who", GivenTo::Seated)));
}

/// Words typed into a form are text as typed, a `${` a literal one; words
/// which are templates, named in `templated`, are written as the language
/// writes them, so changing another word leaves them as they were (see Words
/// read as they are shown in docs/dsl/text-templates.md).
#[test]
fn words_which_are_templates_are_written_back_as_they_were() {
    let words = EndingWords {
        label: Some("Won".into()),
        read_aloud: Some("The crowd roars for ${entity.red.name}.\nAgain.".into()),
        notes: Some("Typed ${as} is".into()),
        rewards: Some("<<-EOT\n    Fame for ${entity.red.name}\n  EOT".into()),
        templated: vec!["read_aloud".into(), "rewards".into()],
        ..EndingWords::default()
    };
    let block = ending_hcl("won", &words, &[]);
    assert!(
        block.contains(r#"read_aloud = "The crowd roars for ${entity.red.name}.\nAgain.""#),
        "{block}"
    );
    assert!(
        block.contains(r#"notes      = "Typed $${as} is""#),
        "{block}"
    );
    assert!(block.contains("rewards    = <<-EOT"), "{block}");
    let text = format!(
        "system \"s\" {{\n  name = \"S\"\n  version = \"1\"\n}}\nentity_type \"h\" {{}}\nentity \"red\" {{\n  type = h\n  name = \"Red\"\n}}\nscenario \"sc\" {{\n  name = \"Sc\"\n  system = s\n  player = red\n}}\n{block}"
    );
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    let ending = &game.endings[0];
    assert!(ending.read_aloud.as_ref().unwrap().literal().is_none());
    assert_eq!(
        ending.notes.as_ref().unwrap().literal(),
        Some("Typed ${as} is")
    );
}
