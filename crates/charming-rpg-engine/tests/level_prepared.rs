//! A level gained in a world readies what its step chose to ready, not the
//! first of what the level learns (see Advancement in ENGINE.md), in a
//! small game written here, with no part of a fifth edition game in it.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Request};
use charming_rpg_engine::edit::{self, AppliedEdit};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::{Game, Outcome, Viewer};

const SYSTEM: &str = r#"
system "grove" {
  name    = "Grove"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 0
  }
  attribute "PREPARED" {
    type    = number
    default = 0
  }
  container "paths" {
    holds = path
  }
}
entity_type "path" {}
definition "druid" {
  type  = path
  name  = "Druid"
  description = "Tends."
}
entity_type "charm" {
  ability {
    holder = hero
    label  = "Charms"

    ready {
      label = "Prepared"
      limit = holder.PREPARED
    }
  }
}
definition "mist" {
  type = charm
  name = "Mist"
  description = "A charm."
}
definition "thorn" {
  type = charm
  name = "Thorn"
  description = "A charm."
}
definition "moss" {
  type = charm
  name = "Moss"
  description = "A charm."
}
definition "dew" {
  type = charm
  name = "Dew"
  description = "A charm."
}
definition "ember" {
  type = charm
  name = "Ember"
  description = "A charm."
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "charms" {
      label = "Charms"
      abilities "charms" {
        kind = charm
      }
    }
  }
}
view "hero_view" {
  subject = viewer
  sheet   = hero_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "path" {
    kind  = "choose"
    label = "Path"
    short = "Choose one."
    from  = path
    to    = self.paths
    min   = 1
    max   = 1
  }
  step "book" {
    kind  = "choose"
    label = "Book"
    from  = charm
    min   = 3
    max   = 3
  }
  step "prepared" {
    kind  = "choose"
    label = "Prepared"
    from  = charm
    ready = true
    min   = 1
    max   = 1
  }
  finish {
    LEVEL    = 1
    PREPARED = 1
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "class" {
    kind  = "advance"
    label = "Path"
    short = "Which path gains the level?"
    from  = path
    to    = self.paths
  }
  step "book" {
    kind  = "choose"
    label = "Book"
    from  = charm
    min   = 1
    max   = 1
  }
  step "prepared" {
    kind  = "choose"
    label = "Prepared"
    from  = charm
    ready = true
    min   = 1
    max   = 1
  }
  finish {
    LEVEL    = self.LEVEL + 1
    PREPARED = self.PREPARED + 1
  }
}
"#;

const SCENARIO: &str = r#"
scenario "glade" {
  name    = "The Glade"
  version = "1"
  system  = grove
  players = [wren]
}
entity "glade" {
  type = place
  name = "The glade"
}
entity "wren" {
  type     = hero
  name     = "Wren"
  location = glade
}
"#;

fn load() -> GameDefinition {
    draft::checked(charming_rpg_dsl::load_sources(
        &[("system.charmrpg", SYSTEM), ("scenario.charmrpg", SCENARIO)],
        true,
    ))
    .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn pick(game: &GameDefinition, d: &mut Draft, step: &str, chosen: &[&str]) {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen })
        .unwrap_or_else(|e| panic!("{step}: {e}"));
}

/// Wren, with three charms in her book and one prepared, seated, who gains
/// a level learning a charm, and prepares `prepare`. Gives her charms, in
/// the order they are held, each with whether it is ready.
fn after_a_level(prepare: &str) -> Vec<(String, bool)> {
    let game = load();
    let mut made = draft::new_draft(&game, 1).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(&game, &mut made, "name", &name).unwrap();
    pick(&game, &mut made, "path", &["druid"]);
    pick(&game, &mut made, "book", &["mist", "thorn", "moss"]);
    pick(&game, &mut made, "prepared", &["mist"]);
    let done = draft::finish(&game, &made).unwrap();
    let mut world = Game::create_seeded(
        game.clone(),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        1,
    )
    .unwrap();
    let seat = world.by_key("wren").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&made),
            &[],
        )
        .unwrap();
    let charms = |world: &Game<MemoryStorage>| -> Vec<(String, bool)> {
        world
            .abilities_of(seat, Viewer::gm(None))
            .into_iter()
            .filter(|a| a.kind == "charm")
            .map(|a| (a.name, a.ready))
            .collect()
    };
    let before = charms(&world);
    assert_eq!(before.iter().filter(|c| c.1).count(), 1, "{before:?}");

    let made_from = world.seat_choices(seat).unwrap().made_from.clone();
    let mut level = edit::start_level(&game, &made_from, "wren", "Wren", None).unwrap();
    pick(&game, &mut level, "class", &["druid"]);
    pick(&game, &mut level, "book", &["dew"]);
    pick(&game, &mut level, "prepared", &[prepare]);
    let change = edit::change(&game, &level, &world.current_character(seat)).unwrap();
    assert!(change.can_apply(), "{change:?}");
    let applied = AppliedEdit {
        at: 0,
        world: None,
        change,
    };
    let rolls = edit::rolled(&level);
    let out = world
        .apply_character_edit(
            seat,
            "Level".into(),
            applied,
            edit::made_from(&level),
            &rolls,
        )
        .unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    let mut now = charms(&world);
    now.sort();
    now
}

fn ready(charms: &[(String, bool)]) -> Vec<&str> {
    charms
        .iter()
        .filter(|c| c.1)
        .map(|c| c.0.as_str())
        .collect()
}

#[test]
fn the_charm_a_level_prepares_is_the_one_chosen_whether_held_or_learnt_by_it() {
    // One held already, not the one the level learns
    let now = after_a_level("thorn");
    assert_eq!(ready(&now), ["Mist", "Thorn"], "{now:?}");
    // The one the level learns
    let now = after_a_level("dew");
    assert_eq!(ready(&now), ["Dew", "Mist"], "{now:?}");
    assert_eq!(now.len(), 4, "{now:?}");
}
