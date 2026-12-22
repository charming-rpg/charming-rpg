//! Equipment by definition (see Statuses in docs/dsl/statuses.md): what a definition `holds` is made
//! with every entity made from it, in a scenario or in play, unless the
//! scenario puts something there itself.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{EntityId, Location};

mod support;
use support::{act, id, world};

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
definition "sword" {
  type = item
  name = "Sword"
}
definition "dagger" {
  type = item
  name = "Dagger"
}
definition "axe" {
  type = item
  name = "Axe"
}
definition "goblin" {
  type = being
  name = "Goblin"
  holds {
    main_hand = sword
    pack      = [dagger, dagger]
  }
}
action "summon" {
  label = "Summon"
  actor = being
  effect "create" {
    definition = definition.goblin
    to         = self.location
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
  type     = being
  name     = "Hero"
  location = cave
}
entity "g1" {
  definition = goblin
  location   = cave
}
entity "g2" {
  definition = goblin
  location   = cave
}
entity "g2_own_axe" {
  definition = axe
  location   = g2
  holder     = "main_hand"
}
"#;

/// What an entity holds in a slot or container, by definition.
fn held(game: &Game<MemoryStorage>, who: EntityId, holder: &str) -> Vec<String> {
    game.world()
        .entities
        .iter()
        .filter(|e| {
            matches!(&e.location, Some(Location::Held { parent, holder: Some(h) }) if *parent == who && h == holder)
        })
        .filter_map(|e| e.definition.clone())
        .collect()
}

#[test]
fn a_definition_holds_its_equipment_in_a_scenario_and_in_play() {
    let mut game = world(GAME, 0);
    let (g1, g2) = (id(&game, "g1"), id(&game, "g2"));
    assert_eq!(held(&game, g1, "main_hand"), ["sword"]);
    assert_eq!(held(&game, g1, "pack"), ["dagger", "dagger"]);
    // The scenario's own axe replaces the sword; the pack is still filled
    assert_eq!(held(&game, g2, "main_hand"), ["axe"]);
    assert_eq!(held(&game, g2, "pack"), ["dagger", "dagger"]);
    assert!(game.world().by_key("g1_main_hand_1").is_some());

    act(&mut game, "summon");
    let made = game
        .world()
        .entities
        .iter()
        .rev()
        .find(|e| e.definition.as_deref() == Some("goblin"))
        .map(|e| e.id)
        .unwrap();
    assert!(made != g1 && made != g2);
    assert_eq!(held(&game, made, "main_hand"), ["sword"]);
    assert_eq!(held(&game, made, "pack"), ["dagger", "dagger"]);
}

#[test]
fn what_a_definition_holds_is_checked() {
    let errors = |from: &str, to: &str| {
        let text = GAME.replace(from, to);
        assert_ne!(text, GAME, "test setup");
        charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
            .err()
            .map(|f| f.render())
            .unwrap_or_default()
    };
    let e = errors("    main_hand = sword\n", "    off_hand = sword\n");
    assert!(
        e.contains(
            "`goblin` holds something in `off_hand`, which is no slot or container of `being`"
        ),
        "{e}"
    );
    let e = errors("    main_hand = sword\n", "    main_hand = [sword, axe]\n");
    assert!(
        e.contains("`goblin` holds 2 things in slot `main_hand`, which holds one"),
        "{e}"
    );
    let e = errors("    main_hand = sword\n", "    main_hand = goblin\n");
    assert!(
        e.contains(
            "`goblin` holds `goblin` in `main_hand`, which holds a item, and `goblin` is a being"
        ),
        "{e}"
    );
}
