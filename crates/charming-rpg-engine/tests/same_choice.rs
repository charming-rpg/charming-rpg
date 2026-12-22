//! Actions which are the same choice: a thing held twice is one choice, and
//! two things which are not the actor's own are never one, however alike
//! (see Actions which are the same choice in docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "item" {}
entity_type "being" {
  slot "main_hand" {
    holds = item
  }
  container "pack" {
    holds = item
  }
}
definition "dagger" {
  type = item
  name = "Dagger"
}
definition "goblin" {
  type = being
  name = "Goblin"
}
definition "adventurer" {
  type = being
  name = "Hero"
  holds {
    main_hand = dagger
    pack      = [dagger, dagger]
  }
}
action "throw" {
  label = "Throw ${input.thing.name}"
  actor = being
  input "thing" {
    select {
      from = item
      in   = contents(self)
    }
  }
}
action "hit" {
  label = "Hit ${input.target.name}"
  actor = being
  input "target" {
    select {
      from  = being
      where = each != self
    }
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "cave" {
  type = place
  name = "Cave"
}
entity "hero" {
  definition = adventurer
  location   = cave
}
entity "g1" {
  definition = goblin
  location   = cave
}
entity "g2" {
  definition = goblin
  location   = cave
}
"#;

/// Each option's label, with where it is the same choice as an earlier one.
fn listed(g: &Game<MemoryStorage>) -> Vec<(String, Option<usize>)> {
    g.seat_actions(id(g, "hero"))
        .into_iter()
        .map(|o| (o.label, o.same_as))
        .collect()
}

#[test]
fn a_thing_held_twice_is_one_choice_and_two_goblins_are_two() {
    let g = world(GAME, 1);
    let options = listed(&g);
    let throws: Vec<_> = options
        .iter()
        .filter(|(l, _)| l == "Throw Dagger")
        .collect();
    // The dagger in hand is in another place from the two in the pack, so
    // one of the three is the same choice as another
    assert_eq!(throws.len(), 3, "{options:?}");
    assert_eq!(
        throws.iter().filter(|(_, s)| s.is_some()).count(),
        1,
        "{options:?}"
    );
    // ... and points at the first of them, which is a choice of its own
    let first = throws.iter().find_map(|(_, s)| *s).unwrap();
    assert_eq!(options[first], ("Throw Dagger".to_string(), None));
    // Two goblins alike in every way are still two to choose between
    let hits: Vec<_> = options.iter().filter(|(l, _)| l == "Hit Goblin").collect();
    assert_eq!(hits.len(), 2, "{options:?}");
    assert!(hits.iter().all(|(_, s)| s.is_none()), "{options:?}");
}
