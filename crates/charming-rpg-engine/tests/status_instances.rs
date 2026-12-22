//! Statuses (see Statuses in docs/engine/statuses.md). Tests of reading put instances into a world by hand,
//! and tests of playing start them with actions.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::eval::Eval;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage, Storage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, StatusEnd};

use charming_rpg_engine::world::{Edit, Entity, EntityId, Instance, Location, Value, World};
use charming_rpg_engine::{Game, Outcome, PanelModel, Viewer};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type = number
  }
  attribute "LIF" {
    type    = number
    default = 5
  }
  attribute "INT" {
    type    = number
    default = 7
  }
  derived "HIT" {
    value = self.STR + 1
  }
  derived "OWN_STR" {
    value = underlying(self).STR
  }
  derived "OWN_LIF" {
    value = underlying(self).LIF
  }
  derived "OWN_HIT" {
    value = underlying(self).HIT
  }
  derived "OWN_NAME" {
    value = underlying(self).name
  }
  derived "BOTH_STR" {
    value = underlying(self).STR + self.STR
  }
  derived "SHEEP" {
    value = has_status(self, status.sheep)
  }
  derived "BLESSED" {
    value = has_status(self, status.blessed)
  }
}
entity_type "place" {}
status "sheep" {
  applies_to = being
  label      = "Sheep"

  values {
    name        = "${under.name}, a sheep"
    description = "Woolly."
    STR         = 1
  }

  stores {
    LIF = 3
  }
}
status "blessed" {
  applies_to = being
  label      = "Blessed"

  values {
    name = "Holy ${under.name}"
    STR  = under.STR + 10
    INT  = under.HIT
  }
}
status "first" {
  applies_to = being
  label      = "First"

  values {
    STR = under.STR * 2
  }
}
panel "attributes" {
  kind = "attributes"
}
view "sheet" {
  panels = [panel.attributes]
  subject_type = being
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
  STR      = 4
}
entity "other" {
  type     = being
  name     = "Other"
  location = home
  STR      = 2
}
"#;

/// Puts an instance of a status on an entity, as starting it would.
fn put(w: &mut World, status: &str, target: EntityId, stored: &[(&str, i64)]) {
    let id = EntityId(w.entities.iter().map(|e| e.id.0).max().unwrap() + 1);
    w.entities.insert(Entity {
        id,
        key: None,
        entity_type: status.to_string(),
        definition: None,
        location: Some(Location::On { target }),
        stored: stored
            .iter()
            .map(|(k, v)| ((*k).to_string(), Value::whole(*v)))
            .collect::<BTreeMap<_, _>>(),
        name: None,
        description: None,
        number: None,
        sessions: 0,
    });
    w.instances.push(Instance {
        id,
        status: status.to_string(),
        target,
        source: None,
        source_name: String::new(),
        use_id: 0,
        started: 0,
        due: None,
        bonuses: Vec::new(),
        sustain: None,
        waits: Vec::new(),
        ends: Vec::new(),
    });
}

/// What the first instance holds.
fn held(game: &Game<MemoryStorage>, attr: &str) -> Value {
    let instance = game.world().instances[0].id;
    game.world().entity(instance).unwrap().stored[attr].clone()
}

/// The game's world, with these statuses on `hero`.
fn with_instances(instances: &[(&str, &[(&str, i64)])]) -> (Game<MemoryStorage>, World, EntityId) {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let mut w = game.world().clone();
    for (name, stored) in instances {
        put(&mut w, name, hero, stored);
    }
    (game, w, hero)
}

fn read(game: &Game<MemoryStorage>, w: &World, id: EntityId, attr: &str) -> Value {
    Eval::new(game.definition(), w)
        .attribute(None, id, attr)
        .unwrap()
}

#[test]
fn a_world_with_no_instances_reads_as_it_did() {
    let (game, w, hero) = with_instances(&[]);
    assert_eq!(read(&game, &w, hero, "STR"), Value::whole(4));
    assert_eq!(read(&game, &w, hero, "HIT"), Value::whole(5));
    assert_eq!(read(&game, &w, hero, "name"), Value::String("Hero".into()));
}

#[test]
fn a_status_replaces_and_stores_and_keeps() {
    let (game, w, hero) = with_instances(&[("sheep", &[("LIF", 3)])]);
    assert_eq!(read(&game, &w, hero, "STR"), Value::whole(1));
    assert_eq!(read(&game, &w, hero, "LIF"), Value::whole(3));
    assert_eq!(read(&game, &w, hero, "INT"), Value::whole(7));
    assert_eq!(
        read(&game, &w, hero, "description"),
        Value::String("Woolly.".into())
    );
}

#[test]
fn the_entity_underneath_is_not_touched() {
    let (game, w, hero) = with_instances(&[("sheep", &[("LIF", 3)])]);
    let entity = w.entity(hero).unwrap();
    assert_eq!(entity.stored["STR"], Value::whole(4));
    assert_eq!(entity.stored["LIF"], Value::whole(5));
    assert_eq!(game.world().entity(hero), Some(entity));
}

#[test]
fn a_status_is_only_on_its_own_entity() {
    let (game, w, _) = with_instances(&[("sheep", &[("LIF", 3)])]);
    let other = id(&game, "other");
    assert_eq!(read(&game, &w, other, "STR"), Value::whole(2));
    assert_eq!(read(&game, &w, other, "LIF"), Value::whole(5));
}

#[test]
fn a_derived_attribute_follows_its_inputs() {
    let (game, w, hero) = with_instances(&[("sheep", &[("LIF", 3)])]);
    assert_eq!(read(&game, &w, hero, "HIT"), Value::whole(2));
}

#[test]
fn a_name_is_built_on_the_name_below() {
    let (game, w, hero) = with_instances(&[("sheep", &[]), ("blessed", &[])]);
    let eval = Eval::new(game.definition(), &w);
    assert_eq!(eval.name(hero).unwrap(), "Holy Hero, a sheep");
}

#[test]
fn statuses_apply_in_the_order_they_started() {
    // A status has no `order`: the later is on top (see Rules and watchers in docs/dsl/rules.md). first doubles 4, sheep then replaces it with
    // 1, and blessed adds 10.
    let (game, w, hero) = with_instances(&[("first", &[]), ("sheep", &[]), ("blessed", &[])]);
    assert_eq!(read(&game, &w, hero, "STR"), Value::whole(11));
    // blessed makes 14, sheep 1, and first doubles that.
    let (game, w, hero) = with_instances(&[("blessed", &[]), ("sheep", &[]), ("first", &[])]);
    assert_eq!(read(&game, &w, hero, "STR"), Value::whole(2));
}

#[test]
fn under_reads_a_derived_attribute_as_it_is_below() {
    // HIT below blessed is the sheep's STR of 1, plus 1, and not 11 plus 1.
    let (game, w, hero) = with_instances(&[("sheep", &[]), ("blessed", &[])]);
    assert_eq!(read(&game, &w, hero, "INT"), Value::whole(2));
    assert_eq!(read(&game, &w, hero, "HIT"), Value::whole(12));
}

#[test]
fn underlying_reads_beneath_every_status() {
    let (game, w, hero) = with_instances(&[("sheep", &[("LIF", 3)]), ("blessed", &[])]);
    assert_eq!(read(&game, &w, hero, "OWN_STR"), Value::whole(4));
    assert_eq!(read(&game, &w, hero, "OWN_LIF"), Value::whole(5));
    assert_eq!(read(&game, &w, hero, "OWN_HIT"), Value::whole(5));
    assert_eq!(
        read(&game, &w, hero, "OWN_NAME"),
        Value::String("Hero".into())
    );
    // And only for that read: 4 beneath, and 11 on top.
    assert_eq!(read(&game, &w, hero, "BOTH_STR"), Value::whole(15));
}

#[test]
fn has_status_says_what_is_running() {
    let (game, w, hero) = with_instances(&[("sheep", &[])]);
    let other = id(&game, "other");
    assert_eq!(read(&game, &w, hero, "SHEEP"), Value::Bool(true));
    assert_eq!(read(&game, &w, hero, "BLESSED"), Value::Bool(false));
    assert_eq!(read(&game, &w, other, "SHEEP"), Value::Bool(false));
}

#[test]
fn a_status_whose_block_has_gone_counts_for_nothing() {
    let (game, w, hero) = with_instances(&[("gone", &[("LIF", 1)])]);
    assert_eq!(read(&game, &w, hero, "LIF"), Value::whole(5));
}

#[test]
fn a_world_from_before_statuses_has_none() {
    let (_, w, _) = with_instances(&[]);
    let mut stored = serde_json::to_value(&w).unwrap();
    stored.as_object_mut().unwrap().remove("instances");
    let read: World = serde_json::from_value(stored).unwrap();
    assert!(read.instances.is_empty());
    // The name stored values go by has not changed.
    let stored = serde_json::to_value(&w).unwrap();
    assert!(stored["entities"][0].get("attributes").is_some());
}

#[test]
fn the_sheet_shows_what_a_value_reads_as() {
    let (game, w, _) = with_instances(&[("sheep", &[("LIF", 3)])]);
    let mut storage = game.storage().clone();
    storage.commit(&w, &[]).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    let view = game.view("sheet", game.player()).unwrap();
    let text = format!("{view:?}");
    assert!(text.contains(r#"label: "STR", value: "1""#), "{text}");
    assert!(text.contains(r#"label: "LIF", value: "3""#), "{text}");
    assert!(text.contains(r#"label: "INT", value: "7""#), "{text}");
    assert!(text.contains(r#"label: "HIT", value: "2""#), "{text}");
}

/// GAME, with actions which start, end and change things.
fn played() -> Game<MemoryStorage> {
    let actions = r#"
action "curse" {
  label = "Curse"
  actor = being
  effect "status" {
    status = sheep
    target  = self
  }
}
action "bless" {
  label = "Bless"
  actor = being
  effect "status" {
    status = blessed
    target  = self
  }
}
action "lift" {
  label = "Lift"
  actor = being
  effect "end_status" {
    status = sheep
    target  = self
  }
}
action "hurt" {
  label = "Hurt"
  actor = being
  effect "change" {
    attribute = self.LIF
    by        = -2
  }
}
action "fall" {
  label = "Fall"
  actor = being
  effect "set" {
    attribute = self.LIF
    value     = 1
  }
}
action "wise" {
  label = "Grow wise"
  actor = being
  effect "change" {
    attribute = self.INT
    by        = 1
  }
}
action "strong" {
  label = "Grow strong"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 1
  }
}
action "boast" {
  label = "Boast"
  actor = being
  effect "set" {
    attribute = self.MARK
    value     = "${self.name} is here"
  }
}
action "shelve" {
  label = "Shelve the curse"
  actor = being
  effect "move" {
    entity = default(statuses(self)[0], self)
    to     = self.location
  }
}
action "discard" {
  label = "Discard the curse"
  actor = being
  effect "remove" {
    entity = default(statuses(self)[0], self)
  }
}
"#;
    let text = GAME
        .replace(
            "  derived \"HIT\" {",
            "  attribute \"MARK\" {\n    type    = string\n    default = \"\"\n  }\n  derived \"HIT\" {",
        )
        .replace("scenario \"sc\" {", &format!("{actions}\nscenario \"sc\" {{"));
    world(&text, 1)
}

fn reads(game: &Game<MemoryStorage>, attr: &str) -> Value {
    let hero = id(game, "hero");
    read(game, game.world(), hero, attr)
}

fn own(game: &Game<MemoryStorage>, attr: &str) -> Value {
    let hero = id(game, "hero");
    game.world().entity(hero).unwrap().stored[attr].clone()
}

#[test]
fn an_action_starts_a_status_and_another_ends_it() {
    let mut game = played();
    assert!(matches!(act(&mut game, "curse"), Outcome::Accepted { .. }));
    assert_eq!(reads(&game, "STR"), Value::whole(1));
    assert_eq!(reads(&game, "LIF"), Value::whole(3));

    act(&mut game, "lift");
    assert!(game.world().instances.is_empty());
    assert_eq!(reads(&game, "STR"), Value::whole(4));
    assert_eq!(reads(&game, "LIF"), Value::whole(5));
}

#[test]
fn a_change_lands_on_the_status_which_stores_it() {
    let mut game = played();
    act(&mut game, "curse");
    act(&mut game, "hurt");
    assert_eq!(reads(&game, "LIF"), Value::whole(1));
    assert_eq!(own(&game, "LIF"), Value::whole(5));
    act(&mut game, "fall");
    assert_eq!(held(&game, "LIF"), Value::whole(1));
    assert_eq!(own(&game, "LIF"), Value::whole(5));
    // It goes with the status.
    act(&mut game, "lift");
    assert_eq!(reads(&game, "LIF"), Value::whole(5));
}

#[test]
fn a_change_to_what_a_status_keeps_lands_underneath() {
    let mut game = played();
    act(&mut game, "curse");
    act(&mut game, "wise");
    assert_eq!(reads(&game, "INT"), Value::whole(8));
    act(&mut game, "lift");
    assert_eq!(reads(&game, "INT"), Value::whole(8));
}

#[test]
fn a_change_to_what_a_status_replaces_is_refused_and_recorded() {
    let mut game = played();
    act(&mut game, "curse");
    let outcome = act(&mut game, "strong");
    assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(own(&game, "STR"), Value::whole(4));
    let halted = game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::Halted { reason } if reason.contains("replaces `STR`")),
    );
    assert!(halted, "{:?}", game.timeline().unwrap().last());
}

#[test]
fn a_stored_value_is_found_through_a_status_which_keeps_it() {
    // blessed is on top and keeps LIF, which sheep below it stores.
    let mut game = played();
    act(&mut game, "curse");
    act(&mut game, "bless");
    act(&mut game, "hurt");
    assert_eq!(held(&game, "LIF"), Value::whole(1));
    assert_eq!(own(&game, "LIF"), Value::whole(5));
}

#[test]
fn the_same_status_again_starts_afresh() {
    let mut game = played();
    act(&mut game, "curse");
    act(&mut game, "hurt");
    act(&mut game, "curse");
    assert_eq!(game.world().instances.len(), 1);
    assert_eq!(reads(&game, "LIF"), Value::whole(3));
    let replaced = game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::StatusEnded { how, .. } if *how == StatusEnd::Replaced),
    );
    assert!(replaced);
}

#[test]
fn ending_what_is_not_there_changes_nothing() {
    let mut game = played();
    let before = game.world().clone();
    assert!(matches!(act(&mut game, "lift"), Outcome::Accepted { .. }));
    assert_eq!(game.world().instances, before.instances);
    let ended = game
        .timeline()
        .unwrap()
        .iter()
        .any(|e| matches!(e.kind, EntryKind::StatusEnded { .. }));
    assert!(!ended);
}

#[test]
fn the_timeline_says_what_started_changed_and_ended() {
    let mut game = played();
    act(&mut game, "curse");
    act(&mut game, "hurt");
    act(&mut game, "lift");
    let timeline = game.timeline().unwrap();
    let started = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::StatusStarted { .. }))
        .unwrap();
    assert!(started.cause.is_some());
    let EntryKind::StatusStarted { instance, .. } = started.kind else {
        unreachable!()
    };
    // A value the instance stores is the instance's own, so the change is to it.
    let changed = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "LIF")
            && e.target == Some(instance)
    });
    assert!(changed);
    let ended = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::StatusEnded {
            instance,
            how,
            stored,
            ..
        } => Some((*instance, *how, stored["LIF"].clone())),
        _ => None,
    });
    assert_eq!(ended, Some((instance, StatusEnd::Effect, Value::whole(1))));
    let words: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .map(|e| game.entry_text(e, false))
        .collect();
    let all = words.join("\n");
    assert!(all.contains("sheep (LIF = 3)"), "{all}");
    assert!(all.contains("LIF 3 -> 1 [Hero (Sheep)]"), "{all}");
    assert!(
        all.contains(&format!("sheep {} ended (LIF = 1)", instance.0)),
        "{all}"
    );
}

#[test]
fn stores_can_read_the_statuses_below() {
    let text = GAME.replace("    LIF = 3\n", "    LIF = under.LIF - 1\n");
    let text = text.replace(
        "scenario \"sc\" {",
        "action \"curse\" {\n  label = \"Curse\"\n  actor = being\n  effect \"status\" {\n    status = sheep\n    target  = self\n  }\n}\nscenario \"sc\" {",
    );
    let mut game = world(&text, 1);
    act(&mut game, "curse");
    assert_eq!(reads(&game, "LIF"), Value::whole(4));
}

#[test]
fn a_wrong_starting_value_stops_the_tick() {
    // What is in a list is not known until it runs, so only play finds this.
    let text = GAME
        .replace("    LIF = 3\n", "    LIF = [under.name][0]\n")
        .replace(
            "scenario \"sc\" {",
            "action \"curse\" {\n  label = \"Curse\"\n  actor = being\n  effect \"status\" {\n    status = sheep\n    target  = self\n  }\n}\nscenario \"sc\" {",
        );
    let mut game = world(&text, 1);
    assert!(!matches!(act(&mut game, "curse"), Outcome::Accepted { .. }));
    assert!(game.world().instances.is_empty());
    let halted = game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::Halted { reason } if reason.contains("`LIF` is a number")),
    );
    assert!(halted, "{:?}", game.timeline().unwrap().last());
}

#[test]
fn a_becomes_rule_sees_a_change_of_form() {
    // Going down as the sheep starts, with a form of 0 Life.
    let text = GAME
        .replace("    LIF = 3\n", "    LIF = 0\n")
        .replace(
            "scenario \"sc\" {",
            "action \"curse\" {\n  label = \"Curse\"\n  actor = being\n  effect \"status\" {\n    status = sheep\n    target  = self\n  }\n}\nrule \"down\" {\n  applies_to = being\n  becomes    = self.LIF <= 0\n  effect \"set\" {\n    attribute = self.INT\n    value     = 0\n  }\n}\nscenario \"sc\" {",
        );
    let mut game = world(&text, 1);
    act(&mut game, "curse");
    assert_eq!(reads(&game, "INT"), Value::whole(0));
}

#[test]
fn removing_an_entity_ends_what_is_on_it() {
    let mut game = played();
    let other = id(&game, "other");
    let mut w = game.world().clone();
    put(&mut w, "sheep", other, &[("LIF", 3)]);
    let mut storage = game.storage().clone();
    storage.commit(&w, &[]).unwrap();
    game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();

    game.edit(Edit::Remove { entity: other }, None).unwrap();
    assert!(game.world().instances.is_empty());
    let removed = game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::StatusEnded { how, .. } if *how == StatusEnd::Removed),
    );
    assert!(removed);
}

#[test]
fn a_restart_ends_every_status() {
    let mut game = played();
    act(&mut game, "curse");
    game.restart().unwrap();
    assert!(game.world().instances.is_empty());
    assert_eq!(reads(&game, "STR"), Value::whole(4));
}

#[test]
fn a_name_in_a_message_is_the_forms() {
    let mut game = played();
    act(&mut game, "curse");
    act(&mut game, "boast");
    assert_eq!(
        reads(&game, "MARK"),
        Value::String("Hero, a sheep is here".into())
    );
}

/// A game with time and two forms of one group, for what happens as they
/// start and end.
const FORMS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  time {
    unit  = "round"
    event = round_passed
  }
}
event "round_passed" {}
entity_type "place" {}
entity_type "item" {}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 5
  }
  attribute "NOTE" {
    type    = string
    default = ""
  }
  attribute "STARTS" {
    type    = number
    default = 0
  }
  attribute "ENDS" {
    type    = number
    default = 0
  }
  attribute "DOWN" {
    type    = bool
    default = false
  }
  derived "TWICE" {
    value = self.LIF * 2
  }
  slot "hand" {
    holds = item
  }
  container "pack" {
    holds = item
  }
}
roll_tag "hit" {}
group "form" {}
roll_modifier "sharp" {
  applies_to = item
  rolls      = [hit]
  add        = 5
}
status "sheep" {
  applies_to = being
  label      = "Sheep"
  group      = form

  stores {
    LIF = 3
  }

  on_start {
    message = "Baa."

    effect "change" {
      attribute = self.STARTS
      by        = 1
    }
    effect "move" {
      entity = underlying(self).hand
      to     = entity.home
      when   = underlying(self).hand != null
    }
  }

  on_end {
    message = "Back."

    effect "change" {
      attribute = self.ENDS
      by        = 1
    }
    effect "change" {
      attribute = self.LIF
      by        = min(instance.LIF, 0)
    }
    effect "set" {
      attribute = self.NOTE
      value     = "${instance.TWICE}"
    }
  }
}
status "bear" {
  applies_to = being
  label      = "Bear"
  group      = form

  stores {
    LIF = 20
  }
}
status "ring" {
  applies_to = being
  label      = "Ring"
}
status "mitten" {
  applies_to = being
  label      = "Mitten"
  closes     = [hand, pack]
  removes    = [rest_up, grab]
  adds       = [wave]
}
status "bigger" {
  applies_to = being
  label      = "Bigger"
  adds       = [rest_up]
  removes    = [wave]
}
panel "attributes" {
  kind = "attributes"
}
view "sheet" {
  subject_type = being
  panels       = [attributes]
}
action "curse" {
  label = "Curse"
  actor = being
  effect "status" {
    status = sheep
    target  = self
    lasts   = 3
  }
}
action "maul" {
  label = "Bear"
  actor = being
  effect "status" {
    status = bear
    target  = self
  }
}
action "ring" {
  label = "Ring"
  actor = being
  effect "status" {
    status = ring
    target  = self
    lasts   = 2
  }
}
action "lift" {
  label = "Lift"
  actor = being
  effect "end_status" {
    status = sheep
    target  = self
  }
}
action "bonk_lightly" {
  label = "Tap"
  actor = being
  effect "change" {
    attribute = self.LIF
    by        = -1
  }
}
action "bonk" {
  label = "Bonk"
  actor = being
  effect "change" {
    attribute = self.LIF
    by        = -4
  }
}
action "grab" {
  label = "Grab"
  actor = being
  effect "move" {
    entity = entity.stick
    to     = self.hand
  }
}
action "mitten" {
  label = "Mitten"
  actor = being
  effect "status" {
    status = mitten
    target  = self
  }
}
action "bigger" {
  label = "Bigger"
  actor = being
  effect "status" {
    status = bigger
    target  = self
  }
}
action "off" {
  label = "Off"
  actor = being
  effect "end_status" {
    status = mitten
    target  = self
  }
}
action "wave" {
  label = "Wave"
  actor = being
}
action "rest_up" {
  label = "Rest up"
  actor = being
}
action "stash" {
  label = "Stash"
  actor = being
  effect "move" {
    entity = entity.twig
    to     = self.pack
  }
}
action "swing" {
  label = "Swing"
  actor = being
  roll "hit" {
    dice = "1d20"
    tags = [hit]
  }
}
action "rest" {
  label = "Rest"
  actor = being
  takes = 1
}
rule "sheep_bonked" {
  applies_to = being
  when       = has_status(self, status.sheep)
  becomes    = self.LIF <= 0
  effect "end_status" {
    status = sheep
    target  = self
  }
}
rule "down" {
  applies_to = being
  becomes    = underlying(self).LIF <= 0
  effect "set" {
    attribute = self.DOWN
    value     = true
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
  LIF      = 2
}
entity "stick" {
  type     = item
  location = home
}
entity "twig" {
  type     = item
  location = home
}
"#;

fn forms() -> Game<MemoryStorage> {
    world(FORMS, 1)
}

fn ended(game: &Game<MemoryStorage>) -> Vec<(String, StatusEnd)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::StatusEnded { status, how, .. } => Some((status.clone(), *how)),
            _ => None,
        })
        .collect()
}

fn rest(game: &mut Game<MemoryStorage>, rounds: usize) {
    for _ in 0..rounds {
        assert!(matches!(act(game, "rest"), Outcome::Accepted { .. }));
    }
}

#[test]
fn on_start_runs_with_the_status_on() {
    let mut game = forms();
    act(&mut game, "grab");
    assert_eq!(reads(&game, "hand"), Value::Entity(id(&game, "stick")));
    act(&mut game, "curse");
    assert_eq!(reads(&game, "STARTS"), Value::whole(1));
    assert_eq!(reads(&game, "hand"), Value::Null);
    let stick = id(&game, "stick");
    let at = game
        .world()
        .entity(stick)
        .unwrap()
        .location
        .clone()
        .unwrap();
    assert_eq!(at.parent(), id(&game, "home"));
    assert!(
        game.event_log().iter().any(|l| l.contains("Baa.")),
        "{:?}",
        game.event_log()
    );
}

#[test]
fn on_end_lands_underneath_and_reads_the_form() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "lift");
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
    assert_eq!(reads(&game, "NOTE"), Value::String("6".into()));
    assert_eq!(reads(&game, "LIF"), Value::whole(2));
    assert!(game.event_log().iter().any(|l| l.contains("Back.")));
}

#[test]
fn what_goes_beyond_a_form_carries_over_and_can_bring_the_entity_down() {
    // The sheep's 3 less 4 is -1, off the character's 2. Then again.
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "bonk");
    assert!(game.world().instances.is_empty());
    assert_eq!(reads(&game, "LIF"), Value::whole(1));
    assert_eq!(reads(&game, "DOWN"), Value::Bool(false));
    act(&mut game, "curse");
    act(&mut game, "bonk");
    assert_eq!(reads(&game, "LIF"), Value::whole(0));
    assert_eq!(reads(&game, "DOWN"), Value::Bool(true));
}

#[test]
fn a_status_ends_when_its_time_is_up() {
    let mut game = forms();
    act(&mut game, "curse");
    rest(&mut game, 2);
    assert_eq!(game.world().instances.len(), 1);
    rest(&mut game, 1);
    assert!(game.world().instances.is_empty());
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Lasts)]);
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
}

#[test]
fn time_running_out_on_an_old_form_leaves_a_new_one_alone() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "lift");
    rest(&mut game, 1);
    act(&mut game, "curse");
    // The first would have ended now, and the second lasts 2 more.
    rest(&mut game, 2);
    assert_eq!(game.world().instances.len(), 1);
    rest(&mut game, 1);
    assert!(game.world().instances.is_empty());
}

#[test]
fn a_new_form_ends_the_last_in_its_group_first() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "maul");
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Group)]);
    assert_eq!(reads(&game, "LIF"), Value::whole(20));
    // The sheep's ending landed on the character, not on the bear.
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
    let timeline = game.timeline().unwrap();
    let order: Vec<&str> = timeline
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::StatusStarted { status, .. } => Some(status.as_str()),
            EntryKind::StatusEnded { .. } => Some("ended"),
            EntryKind::AttributeChanged { attribute, .. } if attribute == "ENDS" => Some("on_end"),
            _ => None,
        })
        .collect();
    assert_eq!(order, ["sheep", "ended", "on_end", "bear"]);
}

#[test]
fn starting_again_runs_on_end_and_on_start() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "curse");
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Replaced)]);
    assert_eq!(reads(&game, "STARTS"), Value::whole(2));
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
}

#[test]
fn statuses_with_no_group_stack() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "ring");
    assert_eq!(game.world().instances.len(), 2);
}

#[test]
fn statuses_which_set_each_other_off_are_refused_when_loaded() {
    let extra = r#"
status "tick_tock" {
  applies_to = being
  label      = "Tick"

  on_start {
    effect "tick" {}
  }
}
procedure "tick" {
  effect "status" {
    status = tock
    target = entity.hero
  }
}
status "tock" {
  applies_to = being
  label      = "Tock"

  on_end {
    effect "end_status" {
      status = tick_tock
      target = self
    }
  }
}
"#;
    let out = match charming_rpg_dsl::load_sources(
        &[("game.charmrpg", &format!("{FORMS}{extra}"))],
        true,
    ) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains("status `tick_tock` sets itself off: tick_tock -> tock -> tick_tock"),
        "{out}"
    );
}

#[test]
fn ending_a_sustain_in_a_hook_is_followed_to_what_it_keeps_up() {
    // `steady` ending the guard it keeps up ends `steady` itself, as an
    // action starts `steady` under that sustain.
    let extra = r#"
sustain "guard" {
  applies_to = being
  label      = "Guarding"
}
status "steady" {
  applies_to = being
  label      = "Steady"

  on_end {
    effect "end_sustain" {
      sustain = guard
    }
  }
}
action "steady" {
  label = "Steady"
  actor = being
  effect "status" {
    status  = steady
    target  = self
    sustain = guard
  }
}
"#;
    let out = match charming_rpg_dsl::load_sources(
        &[("game.charmrpg", &format!("{FORMS}{extra}"))],
        true,
    ) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains("status `steady` sets itself off: steady -> steady"),
        "{out}"
    );
}

/// `n` statuses, each of which starts the next as it starts.
fn chain(n: usize) -> String {
    let mut text = String::new();
    for i in 0..n {
        let next = if i + 1 < n {
            format!(
                "  on_start {{\n    effect \"status\" {{\n      status = s{}\n      target = self\n    }}\n  }}\n",
                i + 1
            )
        } else {
            String::new()
        };
        text.push_str(&format!(
            "status \"s{i}\" {{\n  applies_to = being\n  label      = \"S{i}\"\n{next}}}\n"
        ));
    }
    text
}

#[test]
fn a_chain_of_statuses_deeper_than_the_guard_is_stopped() {
    let start = "action \"begin\" {\n  label = \"Begin\"\n  actor = being\n  effect \"status\" {\n    status = s0\n    target = self\n  }\n}\n";
    let mut game = world(&format!("{FORMS}{}{start}", chain(102)), 1);
    let outcome = act(&mut game, "begin");
    assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.world().instances.is_empty());
    let halted = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, EntryKind::Halted { reason } if reason.contains("more than 100 deep"))
    });
    assert!(halted);
}

#[test]
fn many_statuses_started_at_once_are_not_a_chain() {
    // MVP 11 counted every start in a tick, so this stopped at 100.
    let mut effects = String::new();
    for i in 0..120 {
        effects.push_str(&format!(
            "  effect \"status\" {{\n    status = s{i}\n    target = self\n  }}\n"
        ));
    }
    let mut statuses = String::new();
    for i in 0..120 {
        statuses.push_str(&format!(
            "status \"s{i}\" {{\n  applies_to = being\n  label      = \"S{i}\"\n}}\n"
        ));
    }
    let start = format!("action \"begin\" {{\n  label = \"Begin\"\n  actor = being\n{effects}}}\n");
    let mut game = world(&format!("{FORMS}{statuses}{start}"), 1);
    let outcome = act(&mut game, "begin");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().instances.len(), 120);
}

#[test]
fn the_time_it_ends_is_on_the_timeline() {
    let mut game = forms();
    act(&mut game, "curse");
    let words: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .map(|e| game.entry_text(e, false))
        .collect();
    assert!(
        words.join("\n").contains("sheep (LIF = 3) until 3"),
        "{words:?}"
    );
}

fn offered(game: &Game<MemoryStorage>) -> Vec<String> {
    game.actions().into_iter().map(|o| o.action).collect()
}

fn additions(game: &Game<MemoryStorage>) -> Vec<Decimal> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => record.total.checked_sub(record.natural),
            _ => None,
        })
        .collect()
}

#[test]
fn a_closed_slot_reads_as_empty_and_keeps_what_is_in_it() {
    let mut game = forms();
    let stick = id(&game, "stick");
    act(&mut game, "grab");
    act(&mut game, "stash");
    act(&mut game, "mitten");
    assert_eq!(reads(&game, "hand"), Value::Null);
    assert_eq!(reads(&game, "pack"), Value::List(Vec::new()));
    let at = game
        .world()
        .entity(stick)
        .unwrap()
        .location
        .clone()
        .unwrap();
    assert_eq!(at.holder(), Some("hand"));
    act(&mut game, "off");
    assert_eq!(reads(&game, "hand"), Value::Entity(stick));
    let twig = Value::Entity(id(&game, "twig"));
    assert_eq!(reads(&game, "pack"), Value::List(vec![twig]));
}

#[test]
fn nothing_can_go_into_what_is_closed() {
    let mut game = forms();
    act(&mut game, "mitten");
    let outcome = act(&mut game, "stash");
    assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let halted = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, EntryKind::Halted { reason } if reason.contains("closed by a status"))
    });
    assert!(halted);
}

#[test]
fn what_is_closed_gives_no_roll_modifiers() {
    let mut game = forms();
    act(&mut game, "grab");
    act(&mut game, "swing");
    act(&mut game, "mitten");
    act(&mut game, "swing");
    act(&mut game, "off");
    act(&mut game, "swing");
    let five = Decimal::from_int(5).unwrap();
    assert_eq!(additions(&game), [five, Decimal::ZERO, five]);
}

#[test]
fn removes_takes_an_action_away_until_the_status_goes() {
    let mut game = forms();
    assert!(offered(&game).contains(&"grab".to_string()));
    act(&mut game, "mitten");
    assert!(!offered(&game).contains(&"grab".to_string()));
    act(&mut game, "off");
    assert!(offered(&game).contains(&"grab".to_string()));
}

#[test]
fn an_added_action_is_only_there_with_its_status() {
    let mut game = forms();
    assert!(!offered(&game).contains(&"wave".to_string()));
    act(&mut game, "mitten");
    assert!(offered(&game).contains(&"wave".to_string()));
    act(&mut game, "off");
    assert!(!offered(&game).contains(&"wave".to_string()));
}

#[test]
fn an_action_sent_anyway_is_refused_and_recorded() {
    let mut game = forms();
    assert!(!matches!(act(&mut game, "wave"), Outcome::Accepted { .. }));
    act(&mut game, "mitten");
    assert!(!matches!(
        act(&mut game, "rest_up"),
        Outcome::Accepted { .. }
    ));
    let refused = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::RejectedAction { .. }))
        .count();
    assert_eq!(refused, 2);
}

#[test]
fn the_top_status_decides_an_action() {
    let mut game = forms();
    act(&mut game, "mitten");
    act(&mut game, "bigger");
    assert!(offered(&game).contains(&"rest_up".to_string()));
    assert!(!offered(&game).contains(&"wave".to_string()));
}

#[test]
fn the_log_says_the_same_thing_as_forms_come_and_go() {
    let text = FORMS.replace(
        "  attribute \"LIF\" {\n    type    = number\n    default = 5\n  }",
        "  attribute \"LIF\" {\n    type    = number\n    default = 5\n    label   = \"Life\"\n    logged  = true\n  }",
    );
    let mut game = world(&text, 1);
    act(&mut game, "bonk_lightly");
    act(&mut game, "curse");
    act(&mut game, "bonk_lightly");
    let log = game.event_log();
    assert!(
        log.contains(&"Hero's life went from 2 to 1.".to_string()),
        "{log:?}"
    );
    assert!(
        log.contains(&"Hero (Sheep)'s life went from 3 to 2.".to_string()),
        "{log:?}"
    );
    act(&mut game, "lift");
    let after = game.event_log();
    assert!(
        after.contains(&"Hero's life went from 2 to 1.".to_string()),
        "{after:?}"
    );
    assert!(
        after.contains(&"Hero (Sheep)'s life went from 3 to 2.".to_string()),
        "{after:?}"
    );
}

/// FORMS with no sheep, as a next chapter's definitions would be. The system
/// and scenario keep their names, and the bonked rule goes with the sheep.
fn without_sheep() -> charming_rpg_dsl::model::GameDefinition {
    let mut defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", FORMS)], true).unwrap();
    defs.statuses.retain(|o| o.name != "sheep");
    defs.rules.retain(|r| r.name != "sheep_bonked");
    defs
}

#[test]
fn a_chapter_ends_a_status_it_does_not_have_while_the_old_one_is_there() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "bonk_lightly");
    let preview = game.check_scenario(without_sheep());
    assert_eq!(preview.statuses_ended, ["Hero stops being Sheep"]);
    assert!(
        preview.gone.contains(&"status sheep".to_string()),
        "{preview:?}"
    );
    assert_eq!(game.world().instances.len(), 1, "a preview changes nothing");

    let report = game.start_scenario(without_sheep()).unwrap();
    assert_eq!(report.statuses_ended, ["Hero stops being Sheep"]);
    assert!(game.world().instances.is_empty());
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Chapter)]);
}

#[test]
fn a_chapter_keeps_a_status_it_has() {
    let mut game = forms();
    act(&mut game, "curse");
    let same = charming_rpg_dsl::load_sources(&[("game.charmrpg", FORMS)], true).unwrap();
    let report = game.start_scenario(same).unwrap();
    assert!(report.statuses_ended.is_empty());
    assert_eq!(game.world().instances.len(), 1);
    assert_eq!(reads(&game, "LIF"), Value::whole(3));
}

#[test]
fn a_chapter_which_cannot_start_leaves_statuses_alone() {
    let mut game = forms();
    act(&mut game, "curse");
    let text = FORMS.replace("system \"s\" {", "system \"t\" {");
    let text = text.replace("system = s", "system = t");
    let other = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true).unwrap();
    assert!(game.start_scenario(other).is_err());
    assert_eq!(game.world().instances.len(), 1);
    assert!(ended(&game).is_empty());
}

#[test]
fn a_chapter_can_follow_a_scenario_which_ended_under_a_status() {
    let text = FORMS.replace(
        "action \"rest\" {",
        "action \"finish\" {\n  label = \"Finish\"\n  actor = being\n  effect \"end_scenario\" {\n    message = \"Done\"\n  }\n}\naction \"rest\" {",
    );
    let mut game = world(&text, 1);
    act(&mut game, "curse");
    act(&mut game, "finish");
    assert!(game.world().ended.is_some());
    let mut next = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true).unwrap();
    next.statuses.retain(|o| o.name != "sheep");
    next.rules.retain(|r| r.name != "sheep_bonked");
    game.start_scenario(next).unwrap();
    assert!(game.world().instances.is_empty());
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
}

#[test]
fn a_library_gets_the_character_underneath() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "bonk_lightly");
    let hero = id(&game, "hero");
    let preview = game.returned_character(hero);
    assert_eq!(preview.ending, ["Sheep"]);
    assert_eq!(preview.name, "Hero");
    assert_eq!(game.world().instances.len(), 1, "a preview changes nothing");

    let outcome = game.end_statuses_of(hero).unwrap();
    assert!(
        matches!(outcome, Some(Outcome::Accepted { .. })),
        "{outcome:?}"
    );
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Library)]);
    let back = game.returned_character(hero);
    assert!(back.ending.is_empty());
    assert_eq!(back.attributes["LIF"], Value::whole(2));
    assert_eq!(back.attributes["ENDS"], Value::whole(1));
}

#[test]
fn what_a_status_carries_over_goes_to_the_library() {
    // The sheep's 3 less 4 stops at -1, which comes off the character's 2.
    let text = FORMS.replace(
        "  becomes    = self.LIF <= 0\n  effect \"end_status\"",
        "  becomes    = self.LIF <= -9\n  effect \"end_status\"",
    );
    let mut game = world(&text, 1);
    act(&mut game, "curse");
    act(&mut game, "bonk");
    let hero = id(&game, "hero");
    game.end_statuses_of(hero).unwrap();
    assert_eq!(
        game.returned_character(hero).attributes["LIF"],
        Value::whole(1)
    );
}

#[test]
fn a_character_with_no_statuses_goes_back_with_no_tick() {
    let mut game = forms();
    let hero = id(&game, "hero");
    let tick = game.world().tick;
    assert!(game.end_statuses_of(hero).unwrap().is_none());
    assert_eq!(game.world().tick, tick);
}

#[test]
fn the_sheet_says_what_is_on_a_character_and_what_is_beneath_it() {
    let mut game = forms();
    act(&mut game, "curse");
    let hero = id(&game, "hero");
    let view = game.view("sheet", Some(hero)).unwrap();
    let PanelModel::Attributes { effects, rows, .. } = &view.panels[0] else {
        panic!("{view:?}");
    };
    assert_eq!(effects[0].label, "Sheep");
    assert_eq!(effects[0].left, Some(3));
    assert_eq!(effects[0].unit.as_deref(), Some("round"));
    let life = rows.iter().find(|r| r.label == "LIF").unwrap();
    assert_eq!(life.value, "3");
    assert_eq!(life.underlying.as_deref(), Some("2"));
    let note = rows.iter().find(|r| r.label == "NOTE").unwrap();
    assert_eq!(note.underlying, None);
}

#[test]
fn someone_else_sees_the_form_and_not_what_is_beneath_it() {
    let mut game = forms();
    act(&mut game, "curse");
    let hero = id(&game, "hero");
    let stranger = Viewer::player(Some(id(&game, "stick")));
    let view = game.view_for("sheet", Some(hero), stranger).unwrap();
    let PanelModel::Attributes { effects, rows, .. } = &view.panels[0] else {
        panic!("{view:?}");
    };
    assert_eq!(effects.len(), 1);
    let life = rows.iter().find(|r| r.label == "LIF").unwrap();
    assert_eq!((life.value.as_str(), life.underlying.clone()), ("3", None));
}

#[test]
fn an_edit_starts_and_ends_a_status_and_sets_nothing_off() {
    let mut game = forms();
    let hero = id(&game, "hero");
    let start = Edit::StartStatus {
        until: None,
        entity: hero,
        status: "sheep".into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    game.edit(start, None).unwrap();
    assert_eq!(reads(&game, "LIF"), Value::whole(3));
    assert_eq!(reads(&game, "STARTS"), Value::whole(0));
    let end = Edit::EndStatus {
        entity: hero,
        status: "sheep".into(),
    };
    game.edit(end.clone(), None).unwrap();
    assert_eq!(reads(&game, "ENDS"), Value::whole(0));
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Gm)]);
    let outcome = game.edit(end, None).unwrap();
    assert!(
        matches!(outcome, Outcome::Rejected { .. } | Outcome::Halted { .. }),
        "{outcome:?}"
    );
}

#[test]
fn an_edit_keeps_to_a_group() {
    let mut game = forms();
    let hero = id(&game, "hero");
    for status in ["sheep", "bear"] {
        let start = Edit::StartStatus {
            until: None,
            entity: hero,
            status: status.into(),
            lasts: None,
            anyway: false,
            source: None,
        };
        game.edit(start, None).unwrap();
    }
    assert_eq!(game.world().instances.len(), 1);
    assert_eq!(ended(&game), [("sheep".to_string(), StatusEnd::Group)]);
}

/// A status whose ending rolls, and a reaction which asks about the roll.
fn asking() -> Game<MemoryStorage> {
    let text = FORMS
        .replace(
            "    message = \"Back.\"\n",
            "    message = \"Back.\"\n\n    effect \"fate\" {}\n",
        )
        .replace(
            "status \"sheep\" {",
            "roll_tag \"fate\" {}\nprocedure \"fate\" {\n  roll \"r\" {\n    dice = \"1d6\"\n    tags = [fate]\n  }\n}\nreaction \"bless\" {\n  actor = being\n  on    = engine.roll_made\n  when  = contains(trigger.roll.tags, roll_tag.fate)\n  label = \"Bless?\"\n}\nstatus \"sheep\" {",
        );
    world(&text, 1)
}

#[test]
fn an_ending_can_stop_at_a_prompt() {
    let mut game = asking();
    act(&mut game, "curse");
    assert!(matches!(act(&mut game, "lift"), Outcome::Waiting { .. }));
    assert_eq!(game.world().instances.len(), 1, "nothing is committed yet");
    let outcome = game.answer(true, Answerer::Player).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.world().instances.is_empty());
    assert_eq!(reads(&game, "ENDS"), Value::whole(1));
    assert_eq!(ended(&game).len(), 1, "ended once, though run twice");
}

#[test]
fn an_ending_for_a_library_can_stop_at_a_prompt() {
    let mut game = asking();
    act(&mut game, "curse");
    let hero = id(&game, "hero");
    let outcome = game.end_statuses_of(hero).unwrap();
    assert!(
        matches!(outcome, Some(Outcome::Waiting { .. })),
        "{outcome:?}"
    );
    game.answer(false, Answerer::Player).unwrap();
    assert!(game.world().instances.is_empty());
    assert!(game.end_statuses_of(hero).unwrap().is_none());
}

/// Dicey's yard, as a second game with its own idea of a form: no time, and a
/// mind which stays.
fn yard(seed: u64) -> (Game<MemoryStorage>, EntityId) {
    let defs = charming_rpg_dsl::load_game(
        &support::content("systems/dicey"),
        &support::content("scenarios/dicey_start"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    let hero = id(&game, "first_hero");
    (game, hero)
}

fn offered_to(game: &Game<MemoryStorage>, who: EntityId) -> Vec<String> {
    game.actions_for(who)
        .into_iter()
        .map(|o| o.action)
        .collect()
}

fn take(game: &mut Game<MemoryStorage>, who: EntityId, action: &str) -> Outcome {
    let by = charming_rpg_engine::timeline::Answerer::Player;
    let option = game
        .actions_for(who)
        .into_iter()
        .find(|o| o.action == action)
        .unwrap_or_else(|| panic!("no action {action}"));
    game.submit_as(Some(who), action, &option.inputs, by)
        .unwrap()
}

fn value(game: &Game<MemoryStorage>, who: EntityId, attr: &str) -> Value {
    read(game, game.world(), who, attr)
}

#[test]
fn a_bear_keeps_the_mind_and_replaces_the_body() {
    let (mut game, hero) = yard(1);
    assert_eq!(value(&game, hero, "GUARD"), Value::whole(9));
    take(&mut game, hero, "take_bear_form");

    // The body is the bear's, and what is worked out from it follows.
    assert_eq!(value(&game, hero, "BRAWN"), Value::whole(5));
    assert_eq!(value(&game, hero, "CARRY"), Value::whole(20));
    assert_eq!(value(&game, hero, "LIFE"), Value::whole(13));
    // The mind is the hero's.
    assert_eq!(value(&game, hero, "WITS"), Value::whole(1));
    assert_eq!(value(&game, hero, "RESOLVE"), Value::whole(9));

    let actions = offered_to(&game, hero);
    assert!(actions.contains(&"swipe".to_string()), "{actions:?}");
    assert!(actions.contains(&"recall".to_string()), "{actions:?}");
    assert!(!actions.contains(&"prowl".to_string()), "{actions:?}");
    assert!(!actions.contains(&"take_bear_form".to_string()));

    // Nobody else is touched, and has no claws.
    let other = id(&game, "second_hero");
    assert_eq!(value(&game, other, "BRAWN"), Value::whole(1));
    assert!(!offered_to(&game, other).contains(&"swipe".to_string()));
}

#[test]
fn a_form_with_no_time_lasts_until_it_is_shed() {
    let (mut game, hero) = yard(1);
    take(&mut game, hero, "take_bear_form");
    assert_eq!(game.world().instances[0].due, None);
    take(&mut game, hero, "shed_bear_form");
    assert_eq!(value(&game, hero, "BRAWN"), Value::whole(1));
    assert_eq!(value(&game, hero, "LIFE"), Value::whole(10));
    let actions = offered_to(&game, hero);
    assert!(actions.contains(&"prowl".to_string()));
    assert!(!actions.contains(&"swipe".to_string()));
}

#[test]
fn a_bear_sent_past_its_life_hurts_the_hero() {
    let (mut game, hero) = yard(1);
    take(&mut game, hero, "take_bear_form");
    let set = Edit::Set {
        entity: hero,
        attribute: "LIFE".into(),
        value: Value::whole(-2),
    };
    game.edit(set, None).unwrap();
    assert_eq!(
        game.world().entity(hero).unwrap().stored["LIFE"],
        Value::whole(10)
    );
    take(&mut game, hero, "shed_bear_form");
    assert_eq!(value(&game, hero, "LIFE"), Value::whole(8));
}

#[test]
fn a_felled_bear_is_the_hero_again() {
    let (mut game, hero) = yard(1);
    take(&mut game, hero, "take_bear_form");
    let set = Edit::Set {
        entity: hero,
        attribute: "LIFE".into(),
        value: Value::whole(1),
    };
    game.edit(set, None).unwrap();
    for _ in 0..40 {
        if game.world().instances.is_empty() {
            break;
        }
        take(&mut game, hero, "take_a_blow");
    }
    assert!(game.world().instances.is_empty(), "no blow landed");
    assert_eq!(value(&game, hero, "LIFE"), Value::whole(10));
}

fn holding(game: &Game<MemoryStorage>, who: EntityId) -> Vec<String> {
    game.world()
        .instances
        .iter()
        .filter(|i| i.target == who)
        .map(|i| i.status.clone())
        .collect()
}

#[test]
fn dicey_stances_take_focus_and_cover_does_not_add_up() {
    // A third game's idea of sustaining (see Sustaining in docs/dsl/statuses.md): two
    // stances at once, the hero choosing which to drop for a third.
    let (mut game, hero) = yard(1);
    take(&mut game, hero, "brace");
    assert_eq!(value(&game, hero, "GUARD"), Value::whole(11));
    take(&mut game, hero, "duck");
    // Only the best cover counts.
    assert_eq!(value(&game, hero, "GUARD"), Value::whole(11));
    take(&mut game, hero, "watch_the_blade");
    let prompt = game.prompt().unwrap();
    assert_eq!(prompt.key.actor, hero);
    let question = game.render(&prompt.question);
    assert!(
        question.starts_with("Focus is full. End Braced on "),
        "{question}"
    );
    game.answer(true, Answerer::Player).unwrap();
    assert_eq!(holding(&game, hero), ["ducking", "keen"]);
    assert_eq!(value(&game, hero, "GUARD"), Value::whole(10));

    take(&mut game, hero, "relax");
    assert!(holding(&game, hero).is_empty());

    // A hero who falls drops every stance, at the end of the next Pass, as
    // a GM's edit sets nothing off.
    take(&mut game, hero, "brace");
    let set = Edit::Set {
        entity: hero,
        attribute: "LIFE".into(),
        value: Value::whole(0),
    };
    game.edit(set, None).unwrap();
    assert_eq!(holding(&game, hero), ["braced"]);
    take(&mut game, hero, "recall");
    assert!(holding(&game, hero).is_empty());
}

#[test]
fn dicey_shaken_lasts_until_the_hero_takes_bear_form() {
    let (mut game, hero) = yard(1);
    for _ in 0..40 {
        if holding(&game, hero).contains(&"shaken".to_string()) {
            break;
        }
        take(&mut game, hero, "take_a_blow");
    }
    assert_eq!(holding(&game, hero), ["shaken"], "no blow landed");
    take(&mut game, hero, "take_bear_form");
    assert_eq!(holding(&game, hero), ["bear"]);
}

#[test]
fn an_instance_is_an_entity_met_only_by_asking_for_it() {
    // A status's instance is an entity on what it affects, in no place
    // anything is in (see Instances in docs/engine/statuses.md).
    let mut game = played();
    act(&mut game, "curse");
    let hero = id(&game, "hero");
    let instance = game.world().instances[0].id;
    let entity = game.world().entity(instance).unwrap();
    assert_eq!(entity.entity_type, "sheep");
    assert_eq!(entity.location, Some(Location::On { target: hero }));
    assert!(!game.world().contents(hero).any(|e| e.id == instance));
    assert!(!game.world().things().any(|e| e.id == instance));
    assert!(!game.nearby_for(hero).contains(&instance));
    assert_eq!(game.world().position(instance), None);
    // It goes with the status.
    act(&mut game, "lift");
    assert!(game.world().entity(instance).is_none());
}

#[test]
fn the_checker_refuses_an_instance_where_a_thing_goes() {
    // A status is in no place and holds nothing, so naming one where a
    // thing goes is refused as the game loads (see Instances in docs/engine/statuses.md).
    let errors = |effect: &str| {
        let action = format!(
            "action \"misuse\" {{\n  label = \"Misuse\"\n  actor = being\n{effect}\n}}\nscenario \"sc\" {{"
        );
        let text = GAME.replace("scenario \"sc\" {", &action);
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    for (effect, said) in [
        (
            "  effect \"move\" {\n    entity = statuses(self)[0]\n    to     = self.location\n  }",
            "`move` cannot act on a status, which is in no place",
        ),
        (
            "  effect \"remove\" {\n    entity = [for s in statuses(self) : s][0]\n  }",
            "`remove` cannot act on a status, which is in no place",
        ),
        (
            "  effect \"face\" {\n    entity  = statuses(self)[0]\n    degrees = 90\n  }",
            "`face` cannot act on a status, which is in no place",
        ),
        (
            "  effect \"status\" {\n    status = sheep\n    target = statuses(self)[0]\n  }",
            "status `sheep` applies to `being`, but this is a status",
        ),
    ] {
        let out = errors(effect);
        assert!(out.contains(said), "{effect}\n{out}");
    }
    // In a status's own rule, `instance` names it.
    let text = GAME.replace(
        "status \"first\" {",
        "event \"poke\" {}\nstatus \"stray\" {\n  applies_to = being\n  label      = \"Stray\"\n  rule \"wander\" {\n    on = poke\n    effect \"move\" {\n      entity = self\n      to     = instance.pen\n    }\n  }\n}\nstatus \"first\" {",
    );
    let out = match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains(
            "`to` must name a place, slot or container, but a `stray` status holds nothing"
        ),
        "{out}"
    );
    // What the instance is on is a thing, and may be moved.
    let out = errors(
        "  effect \"move\" {\n    entity = statuses(self)[0].target\n    to     = self.location\n  }",
    );
    assert_eq!(out, "");
}

#[test]
fn an_instance_cannot_be_moved_or_removed_as_a_thing() {
    // It is in no place, and ends only as a status does (see Language limits in docs/dsl/language-rules.md). The checker refuses a plain `statuses(self)[0]`, so
    // these reach one through `default`, which it cannot see into.
    let mut game = played();
    act(&mut game, "curse");
    let hero = id(&game, "hero");
    let instance = game.world().instances[0].id;
    for action in ["shelve", "discard"] {
        let outcome = act(&mut game, action);
        assert!(
            matches!(&outcome, Outcome::Halted { reason, .. } if reason.contains("cannot act on a status")),
            "{action}: {outcome:?}"
        );
    }
    let home = game
        .world()
        .entity(hero)
        .unwrap()
        .location
        .clone()
        .unwrap()
        .parent();
    for edit in [
        Edit::Remove { entity: instance },
        Edit::Move {
            entity: instance,
            to: home,
            holder: None,
        },
    ] {
        let outcome = game.edit(edit, None).unwrap();
        assert!(
            matches!(&outcome, Outcome::Halted { reason, .. } if reason.contains("is a status")),
            "{outcome:?}"
        );
    }
    assert_eq!(game.world().instances.len(), 1);
    let entity = game.world().entity(instance).unwrap();
    assert_eq!(entity.location, Some(Location::On { target: hero }));
}

/// A game whose Fiery passes its source on to Burnt as it ends, and whose
/// Fiery needs a source to be put on by a rule.
const PASSED_ON: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  time {
    unit  = "round"
    event = round_passes
  }
}
event "round_passes" {}
entity_type "place" {}
entity_type "being" {}
status "burnt" {
  applies_to = being
  label      = "Burnt"
}
status "fiery" {
  applies_to = being
  label      = "Fiery"
  on_end {
    effect "status" {
      status = burnt
      target = self
      source = source
    }
  }
}
status "named" {
  applies_to = being
  label      = "Named"
  on_end {
    effect "status" {
      status = burnt
      target = self
      source = default(source, null)
    }
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = red
}
entity "room" {
  type = place
  name = "Room"
}
entity "red" {
  type     = being
  name     = "Red"
  location = room
}
entity "blue" {
  type     = being
  name     = "Blue"
  location = room
}
"#;

fn started_from(status: &str, source: Option<&str>) -> Game<MemoryStorage> {
    let mut game = world(PASSED_ON, 1);
    let edit = Edit::StartStatus {
        entity: id(&game, "red"),
        status: status.into(),
        lasts: Some(1),
        anyway: false,
        until: None,
        source: source.map(|s| id(&game, s)),
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    game
}

/// The GM says who a status they start is from, as an effect's `source` does
/// (see How long a status has left in docs/engine/statuses.md).
#[test]
fn the_gm_says_who_a_status_is_from() {
    let held = |game: &Game<MemoryStorage>| {
        let i = &game.world().instances[0];
        (i.status.clone(), i.source, i.source_name.clone())
    };
    let mut game = started_from("fiery", Some("blue"));
    let blue = Some(id(&game, "blue"));
    assert_eq!(held(&game), ("fiery".into(), blue, "Blue".into()));
    // What it leaves is from the same one
    game.advance_time(1).unwrap();
    assert_eq!(held(&game), ("burnt".into(), blue, "Blue".into()));

    // From nobody, as before, and what it leaves is from nobody too, where
    // that halted the time passing
    let mut game = started_from("fiery", None);
    assert_eq!(held(&game), ("fiery".into(), None, String::new()));
    let outcome = game.advance_time(1).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(held(&game), ("burnt".into(), None, String::new()));

    // Only a status's own `source`: anything else which gives nothing is a
    // mistake, as it was
    let mut game = started_from("named", None);
    let outcome = game.advance_time(1).unwrap();
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("`source` must be an entity"), "{reason}");

    // Nobody who is not in the world
    let mut game = world(PASSED_ON, 1);
    let edit = Edit::StartStatus {
        entity: id(&game, "red"),
        status: "fiery".into(),
        lasts: None,
        anyway: false,
        until: None,
        source: Some(EntityId(9999)),
    };
    let outcome = game.edit(edit, None).unwrap();
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("not in this world"), "{reason}");
}

/// The Log's lines, as the GM reads them, which say a status ended.
fn ending_lines(game: &Game<MemoryStorage>) -> Vec<String> {
    game.event_log()
        .into_iter()
        .filter(|l| l.contains(" ends on "))
        .collect()
}

#[test]
fn a_status_which_ran_out_is_said_in_the_log() {
    let mut game = forms();
    act(&mut game, "curse");
    assert!(ending_lines(&game).is_empty());
    rest(&mut game, 3);
    let lines = ending_lines(&game);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("Sheep ends on "), "{lines:?}");
    assert!(lines[0].ends_with(": it runs out."), "{lines:?}");
}

#[test]
fn a_status_started_again_or_replaced_in_its_group_is_said_in_the_log() {
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "curse");
    let lines = ending_lines(&game);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with(": it started again."), "{lines:?}");
    let mut game = forms();
    act(&mut game, "curse");
    act(&mut game, "maul");
    let lines = ending_lines(&game);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("Sheep ends on "), "{lines:?}");
    assert!(
        lines[0].ends_with(": another in its group replaced it."),
        "{lines:?}"
    );
}
