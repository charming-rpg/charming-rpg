//! A prepared encounter's treasure: the effects the GM gives in one press,
//! through the game's own rules, each change on the Timeline caused by the
//! encounter (see Encounters in DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }

  turns {
    mode = "encounter"
    from = being
    roll "initiative" {
      dice = "1d20"
    }
  }
}
event "round_passes" {}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "GOLD" {
    type    = number
    default = 0
  }
  attribute "ZERO" {
    type    = number
    default = 0
  }
}
entity_type "relic" {}
definition "skeleton" {
  type = being
  name = "Skeleton"
}
definition "fish" {
  type = relic
  name = "A jade fish"
}
procedure "pay" {
  label = "Gold"

  param "to" {
    type = being
  }
  param "amount" {
    type = number
  }

  require {
    condition = param.to.GOLD + param.amount >= 0
    reason    = "${param.to.name} has ${param.to.GOLD}."
  }

  effect "change" {
    attribute = param.to.GOLD
    by        = param.amount
  }
  effect "emit" {
    event  = paid
    target = param.to
    args {
      amount = param.amount
    }
  }
}
event "paid" {
  param "amount" {
    type = number
  }
}
rule "paid_said" {
  applies_to = being
  on         = paid

  message = "${self.name} is paid ${trigger.amount}."
}
encounter "hall" {
  label    = "The hall"
  place    = entity.crypt
  treasure = "Grave goods: 30 gold in old coins."
  rewards  = "${30 + entity.hero.GOLD * 0} gold"

  creature "skeletons" {
    definition = definition.skeleton
  }

  effect "pay" {
    for_each = seated()
    to       = each
    amount   = 30
  }
  effect "create" {
    definition = definition.fish
    to         = entity.crypt
  }
}
encounter "rotten" {
  label = "The rotten hall"
  place = entity.crypt

  creature "skeletons" {
    definition = definition.skeleton
  }

  effect "pay" {
    to     = entity.hero
    amount = 5
  }
  effect "change" {
    attribute = entity.hero.GOLD
    by        = 1 / entity.hero.ZERO
  }
}
encounter "bare" {
  label = "The bare hall"
  place = entity.crypt

  creature "skeletons" {
    definition = definition.skeleton
  }
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [hero]
  gm      = "auto"
}
map "crypt" {
  type    = place
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "hero" {
  type     = being
  location = crypt
  at       = point(5, 5)
}
"#;

fn start(game: &mut Game<MemoryStorage>, name: &str) {
    let hero = id(game, "hero");
    accepted(
        game.start_prepared(name, Some(vec![hero]), Vec::new(), Default::default())
            .unwrap(),
    );
}

fn said(game: &Game<MemoryStorage>) -> Vec<String> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => Some(game.render(message)),
            _ => None,
        })
        .collect()
}

/// Once it has started, its treasure is given in one press: each effect
/// through the game's rules, the Log says what it gave, and each change is
/// on the Timeline, caused by the encounter's gift.
#[test]
fn the_gm_gives_the_treasure_in_one_press_through_the_rules() {
    let mut game = world(GAME, 1);
    start(&mut game, "hall");
    let hall = &game.prepared()[0];
    assert!(hall.gives && !hall.given);
    assert_eq!(hall.rewards.as_deref(), Some("30 gold"));
    accepted(game.give_treasure("hall").unwrap());
    assert_eq!(
        game.attribute(id(&game, "hero"), "GOLD").unwrap(),
        Value::whole(30)
    );
    assert!(game.prepared()[0].given);
    let said = said(&game);
    assert!(said.iter().any(|s| s == "Treasure: 30 gold"), "{said:?}");
    assert!(said.iter().any(|s| s.contains("is paid 30")), "{said:?}");
    // The gift is on the Timeline, and what it changed is caused by it
    let timeline = game.timeline().unwrap();
    let gift = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::TreasureAsked { encounter } if encounter == "hall"))
        .expect("the gift is recorded");
    let changed = timeline
        .iter()
        .find(|e| {
            e.actor == "procedure pay" && matches!(e.kind, EntryKind::AttributeChanged { .. })
        })
        .expect("the gold changed");
    let mut cause = changed.cause;
    let mut by_gift = false;
    while let Some(c) = cause {
        if c == gift.id {
            by_gift = true;
            break;
        }
        cause = timeline.iter().find(|e| e.id == c).and_then(|e| e.cause);
    }
    assert!(by_gift, "what it gave is caused by the gift");
}

/// A second press is refused, saying so, and gives nothing more; starting
/// the encounter again lets it be given again.
#[test]
fn a_second_press_is_refused_until_it_is_started_again() {
    let mut game = world(GAME, 1);
    start(&mut game, "hall");
    accepted(game.give_treasure("hall").unwrap());
    let why = rejected(game.give_treasure("hall").unwrap());
    assert!(why.contains("has been given already"), "{why}");
    assert_eq!(
        game.attribute(id(&game, "hero"), "GOLD").unwrap(),
        Value::whole(30)
    );
    accepted(game.set_encounter(false, None).unwrap());
    start(&mut game, "hall");
    assert!(!game.prepared()[0].given);
    accepted(game.give_treasure("hall").unwrap());
    assert_eq!(
        game.attribute(id(&game, "hero"), "GOLD").unwrap(),
        Value::whole(60)
    );
}

/// It is not given before the encounter has started, nor where there is
/// nothing to give, nor an encounter there is none of.
#[test]
fn it_is_not_given_unfound_or_where_there_is_none() {
    let mut game = world(GAME, 1);
    let why = rejected(game.give_treasure("hall").unwrap());
    assert!(why.contains("has not been started"), "{why}");
    start(&mut game, "bare");
    let why = rejected(game.give_treasure("bare").unwrap());
    assert!(why.contains("no treasure to give"), "{why}");
    assert!(
        !game
            .prepared()
            .iter()
            .find(|e| e.name == "bare")
            .unwrap()
            .gives
    );
    let why = rejected(game.give_treasure("nothing").unwrap());
    assert!(why.contains("no prepared encounter"), "{why}");
    assert_eq!(
        game.attribute(id(&game, "hero"), "GOLD").unwrap(),
        Value::whole(0)
    );
}

/// An effect which fails halts the tick, so nothing is half given, and it
/// may be tried again.
#[test]
fn a_failing_effect_gives_nothing() {
    let mut game = world(GAME, 1);
    start(&mut game, "rotten");
    let _ = game.give_treasure("rotten");
    assert_eq!(
        game.attribute(id(&game, "hero"), "GOLD").unwrap(),
        Value::whole(0)
    );
    assert!(
        !game
            .prepared()
            .iter()
            .find(|e| e.name == "rotten")
            .unwrap()
            .given
    );
}
