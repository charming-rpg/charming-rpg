//! A status's own `param`s: given by the effect which starts it, kept by its
//! instance and read as `instance.<name>` (see A status's own params in
//! DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Outcome;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{act, act_on, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "SEEN" {
    type    = number
    default = 0
  }
  attribute "WARDED" {
    type    = number
    default = 0
  }
}
entity_type "place" {}

status "plain" {
  applies_to = being
  label      = "Plain"
}

# What a cast gives it: the level it was cast at
status "charm" {
  applies_to = being
  label      = "Charm"
  param "level" {
    type = number
  }
}

status "ward" {
  applies_to = being
  label      = "Ward"
  param "level" {
    type    = number
    default = 1
  }
  # A bonus reads it, worked out as it starts
  bonus {
    WARDED = instance.level * 10
  }
}

action "cast" {
  label = "Cast at level ${input.level}"
  actor = being

  input "level" {
    options      = [1, 2, 3]
    option_label = "Level ${each}"
  }

  effect "status" {
    status = charm
    target = self
    params {
      level = input.level
    }
  }
}

action "ward_up" {
  label = "Ward"
  actor = being

  effect "status" {
    status = ward
    target = self
  }
}

action "ward_up_high" {
  label = "Ward high"
  actor = being

  effect "status" {
    status = ward
    target = self
    params {
      level = 3
    }
  }
}

action "look" {
  label = "Look"
  actor = being

  effect "set" {
    attribute = self.SEEN
    value     = statuses(self, status.charm)[0].level
  }
}

action "look_plain" {
  label = "Look plain"
  actor = being

  effect "set" {
    attribute = self.SEEN
    value     = default(statuses(self, status.plain)[0].level, 7)
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "home" {
  type = place
  name = "Home"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
"#;

fn whole(n: i64) -> Value {
    Value::whole(n)
}

#[test]
fn an_instance_keeps_what_its_effect_gave_and_reads_it() {
    for level in [1, 2, 3] {
        let mut game = world(GAME, 1);
        let done = act_on(&mut game, "cast", &format!("Cast at level {level}"));
        assert!(matches!(done, Outcome::Accepted { .. }), "{done:?}");
        assert!(matches!(act(&mut game, "look"), Outcome::Accepted { .. }));
        assert_eq!(read(&game, "hero", "SEEN"), whole(level));
    }
}

#[test]
fn the_timeline_says_what_the_instance_started_with() {
    let mut game = world(GAME, 1);
    act_on(&mut game, "cast", "Cast at level 2");
    let stored = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::StatusStarted { stored, .. } => Some(stored.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(stored.get("level"), Some(&whole(2)));
}

#[test]
fn a_param_not_given_is_its_default_and_a_bonus_reads_it() {
    let mut game = world(GAME, 1);
    assert!(matches!(
        act(&mut game, "ward_up"),
        Outcome::Accepted { .. }
    ));
    assert_eq!(read(&game, "hero", "WARDED"), whole(10));
    let mut game = world(GAME, 1);
    assert!(matches!(
        act(&mut game, "ward_up_high"),
        Outcome::Accepted { .. }
    ));
    assert_eq!(read(&game, "hero", "WARDED"), whole(30));
}

#[test]
fn the_gm_starting_a_status_gives_each_param_its_default() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let start = |status: &str| charming_rpg_engine::world::Edit::StartStatus {
        until: None,
        entity: hero,
        status: status.into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    game.edit(start("ward"), None).unwrap();
    assert_eq!(read(&game, "hero", "WARDED"), whole(10));
    // A param with no default is nothing, which the GM's start does not give
    game.edit(start("charm"), None).unwrap();
    let stored = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::StatusStarted { stored, status, .. } if status == "charm" => {
                Some(stored.clone())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(stored.get("level"), Some(&Value::Null));
}

#[test]
fn a_status_which_declares_no_such_param_reads_as_nothing() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let start = charming_rpg_engine::world::Edit::StartStatus {
        until: None,
        entity: hero,
        status: "plain".into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    game.edit(start, None).unwrap();
    let done = act(&mut game, "look_plain");
    assert!(matches!(done, Outcome::Accepted { .. }), "{done:?}");
    assert_eq!(read(&game, "hero", "SEEN"), whole(7));
}
