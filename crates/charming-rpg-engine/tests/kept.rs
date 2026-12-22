//! What `create` makes, kept up by a use or lasting a while, and going when
//! that ends (see Keeping up what was made in docs/dsl/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, SustainEnd};
use charming_rpg_engine::world::{Edit, EntityId, Value};

mod support;
use support::{accepted, act, id, world};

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
    mode  = "encounter"
    from  = being
    event = take_turn
    roll "initiative" {
      dice = "1d20"
    }
  }
}
event "round_passes" {}
event "take_turn" {}
event "summoned" {}
event "howl" {}
entity_type "place" {}
entity_type "thing" {}
entity_type "being" {
  attribute "UNCONSCIOUS" {
    type    = bool
    default = false
  }
  attribute "FRIEND" {
    type    = being
    default = null
  }
  attribute "PALS" {
    type    = list(being)
    default = []
  }
  attribute "KEPT" {
    type    = number
    default = 0
  }
  container "pack" {
    holds = thing
  }
}
sustain "concentration" {
  applies_to = being
  label      = "Concentrating"
  limit      = 1
  when_full  = "end_oldest"
  while      = !self.UNCONSCIOUS
}
status "blessed" {
  applies_to = being
  label      = "Blessed"
}
definition "wolf" {
  type = being
  name = "Wolf"
}
definition "stone" {
  type = thing
  name = "Stone"
}
definition "glow" {
  type = thing
  name = "Glow"
}
action "summon" {
  label = "Summon"
  actor = being
  effect "create" {
    definition = definition.wolf
    to         = self.location
    sustain    = concentration
    lasts      = 10
    then       = summoned
  }
}
action "call" {
  label = "Call"
  actor = being
  effect "create" {
    definition = definition.wolf
    to         = self.location
    sustain    = concentration
  }
}
action "wait" {
  label = "Wait"
  actor = being
}
action "light" {
  label = "Light"
  actor = being
  effect "create" {
    definition = definition.glow
    to         = self.location
    lasts      = 2
  }
}
action "bless" {
  label = "Bless"
  actor = being
  effect "status" {
    status  = blessed
    target  = self
    sustain = concentration
  }
}
action "stop" {
  label = "Stop"
  actor = being
  effect "end_sustain" {
    sustain = concentration
  }
}
action "faint" {
  label = "Faint"
  actor = being
  effect "set" {
    attribute = self.UNCONSCIOUS
    value     = true
  }
}
action "count" {
  label = "Count"
  actor = being
  effect "set" {
    attribute = self.KEPT
    value     = length(sustaining(self)[0].made)
  }
}
action "fight" {
  label = "Fight"
  actor = being
  effect "start_encounter" {}
}
# The wolf is named by the hero, carries a stone, will howl, and joins a
# fight going on, so its going has something of each to put right.
rule "befriend" {
  applies_to = being
  on         = summoned

  effect "set" {
    attribute = entity.hero.FRIEND
    value     = self
  }
  effect "set" {
    attribute = entity.hero.PALS
    value     = [self, entity.hero]
  }
  effect "create" {
    definition = definition.stone
    to         = self.pack
  }
  effect "schedule" {
    event  = howl
    target = self
    after  = 5
  }
  effect "join_encounter" {
    when   = in_encounter(entity.hero)
    entity = self
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 0)
}

fn wolves(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let named = |e: &&charming_rpg_engine::world::Entity| e.definition.as_deref() == Some("wolf");
    game.world().things().filter(named).map(|e| e.id).collect()
}

fn named(game: &Game<MemoryStorage>, definition: &str) -> Vec<EntityId> {
    let of = |e: &&charming_rpg_engine::world::Entity| e.definition.as_deref() == Some(definition);
    game.world().things().filter(of).map(|e| e.id).collect()
}

fn read(game: &Game<MemoryStorage>, key: &str, attr: &str) -> Value {
    game.attribute(id(game, key), attr).unwrap()
}

fn ended(game: &Game<MemoryStorage>) -> Vec<SustainEnd> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::SustainEnded { how, .. } => Some(*how),
            _ => None,
        })
        .collect()
}

#[test]
fn what_is_kept_up_is_a_use_of_its_own() {
    let mut game = game();
    accepted(act(&mut game, "summon"));
    let wolf = wolves(&game)[0];
    assert_eq!(game.world().made.len(), 1);
    let made = &game.world().made[0];
    assert_eq!(made.id, wolf);
    assert_eq!(made.sustain.as_deref(), Some("concentration"));
    assert_eq!(made.source, Some(id(&game, "hero")));
    act(&mut game, "count");
    assert_eq!(read(&game, "hero", "KEPT"), Value::whole(1));
    // The engine's own action stops it, and the sheet lists it.
    let stop = game
        .actions()
        .into_iter()
        .find(|o| o.label.starts_with("Stop Concentrating: Wolf"));
    assert!(stop.is_some(), "{:?}", game.actions());
}

#[test]
fn it_goes_when_the_use_ends_and_nothing_is_left_naming_it() {
    let mut game = game();
    accepted(act(&mut game, "summon"));
    let wolf = wolves(&game)[0];
    let stone = named(&game, "stone")[0];
    assert_eq!(read(&game, "hero", "FRIEND"), Value::Entity(wolf));
    accepted(act(&mut game, "stop"));
    assert!(wolves(&game).is_empty());
    assert!(game.world().made.is_empty());
    assert_eq!(ended(&game), [SustainEnd::Effect]);
    // What named it does not, and what it held is where it stood.
    let hero = id(&game, "hero");
    assert_eq!(read(&game, "hero", "FRIEND"), Value::Null);
    assert_eq!(
        read(&game, "hero", "PALS"),
        Value::List(vec![Value::Entity(hero)])
    );
    let home = id(&game, "home");
    let at = game
        .world()
        .entity(stone)
        .unwrap()
        .location
        .clone()
        .unwrap();
    assert_eq!(at.parent(), home);
    // Its howl is dropped, and the use ends with the last thing it made.
    assert!(game.world().time.queue.is_empty());
    let timeline = game.timeline().unwrap();
    let kinds: Vec<&EntryKind> = timeline.iter().map(|e| &e.kind).collect();
    assert!(
        kinds
            .iter()
            .any(|k| matches!(k, EntryKind::ScheduledDropped { event, .. } if event == "howl"))
    );
    assert!(kinds.iter().any(
        |k| matches!(k, EntryKind::UseEnded { status, sustain: Some(s), .. } if status.is_empty() && s == "concentration")
    ));
}

#[test]
fn a_new_use_makes_room_and_the_label_warns_of_it() {
    let mut game = game();
    accepted(act(&mut game, "bless"));
    let summon = game
        .actions()
        .into_iter()
        .find(|o| o.action == "summon")
        .unwrap();
    assert_eq!(summon.label, "Summon (ends Blessed)");
    accepted(act(&mut game, "summon"));
    assert!(game.world().instances.is_empty());
    assert_eq!(wolves(&game).len(), 1);
    // And the other way about.
    let bless = game
        .actions()
        .into_iter()
        .find(|o| o.action == "bless")
        .unwrap();
    assert_eq!(bless.label, "Bless (ends Wolf)");
    accepted(act(&mut game, "bless"));
    assert!(wolves(&game).is_empty());
    assert_eq!(ended(&game), [SustainEnd::Full, SustainEnd::Full]);
}

#[test]
fn while_false_ends_it_too() {
    let mut game = game();
    act(&mut game, "summon");
    act(&mut game, "faint");
    assert!(wolves(&game).is_empty());
    assert_eq!(ended(&game), [SustainEnd::While]);
}

#[test]
fn lasts_ends_it_with_or_without_a_sustain() {
    let mut game = game();
    accepted(act(&mut game, "light"));
    assert_eq!(named(&game, "glow").len(), 1);
    // Each action takes a round, so the round it was made in is the first
    // of its two, as for a status's `lasts`.
    accepted(act(&mut game, "wait"));
    assert!(named(&game, "glow").is_empty());
    assert!(game.world().made.is_empty());
    // With no source, it was a use of nobody's.
    assert!(game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::UseEnded { status, sustain: None, .. } if status.is_empty())
    ));
}

#[test]
fn the_gm_can_stop_it_or_remove_it() {
    // Ending the use by what it made.
    let mut game = game();
    act(&mut game, "summon");
    let wolf = wolves(&game)[0];
    accepted(
        game.edit(Edit::EndSustain { instance: wolf }, None)
            .unwrap(),
    );
    assert!(wolves(&game).is_empty());
    assert_eq!(ended(&game), [SustainEnd::Gm]);

    // Removed as anything is, it is taken out of its use, which ends.
    let mut game = world(GAME, 0);
    act(&mut game, "call");
    let wolf = wolves(&game)[0];
    accepted(game.edit(Edit::Remove { entity: wolf }, None).unwrap());
    assert!(game.world().made.is_empty());
    assert!(ended(&game).is_empty());
    let timeline = game.timeline().unwrap();
    let last = timeline.last().map(|e| &e.kind);
    assert!(
        matches!(last, Some(EntryKind::UseEnded { status, .. }) if status.is_empty()),
        "{last:?}"
    );
}

#[test]
fn going_takes_it_out_of_the_turns() {
    let mut game = game();
    let hero = id(&game, "hero");
    let as_hero = |game: &mut Game<MemoryStorage>, action: &str| {
        game.submit_as(Some(hero), action, &BTreeMap::new(), Answerer::Player)
            .unwrap()
    };
    accepted(as_hero(&mut game, "fight"));
    accepted(as_hero(&mut game, "summon"));
    let wolf = wolves(&game)[0];
    let turns = game.world().time.turns.as_ref().unwrap();
    assert!(turns.participants.iter().any(|(p, _)| *p == wolf));
    accepted(as_hero(&mut game, "stop"));
    assert!(wolves(&game).is_empty());
    let turns = game.world().time.turns.as_ref().unwrap();
    assert!(!turns.participants.iter().any(|(p, _)| *p == wolf));
    assert!(!turns.slots.iter().any(|s| s.rolled_by == wolf));
}

#[test]
fn the_checker_holds_create_to_its_shape() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let unknown = GAME.replace(
        "    sustain    = concentration\n    lasts      = 10\n",
        "    sustain    = concentraton\n    lasts      = 10\n",
    );
    let out = load(&unknown);
    assert!(out.contains("unknown sustain `concentraton`"), "{out}");
    let wrong = GAME.replace(
        "    lasts      = 10\n",
        "    lasts      = \"long\"\n    source     = 3\n",
    );
    let out = load(&wrong);
    assert!(out.contains("`source` must be an entity"), "{out}");
    assert!(out.contains("`lasts` needs numbers"), "{out}");
}
