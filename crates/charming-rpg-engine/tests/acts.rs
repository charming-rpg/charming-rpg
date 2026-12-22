//! Who cannot act at all, said once: `acts` on an entity type, and `unable`
//! on an action or reaction (see Who cannot act in docs/dsl/entity-types.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  acts = !self.DAZED
  attribute "DAZED" {
    type    = bool
    default = false
  }
  attribute "MASTER" {
    type    = being
    default = null
  }
  attribute "WAVES" {
    type    = number
    default = 0
  }
  attribute "HOW" {
    type    = string
    default = ""
  }
}
# Says why a being cannot act (`stops_acting`), with a one-line description and a long one
status "winded" {
  applies_to   = being
  label        = "Winded"
  stops_acting = true
  description  = "Out of breath. It ends with a rest."
}
status "dreaming" {
  applies_to   = being
  label        = "Dreaming"
  stops_acting = true
  description  = <<-EOT
    First paragraph.

    Second paragraph.
  EOT
}
# Inherits what being says
entity_type "brute" {
  extends = being
}
# Says its own: it is never too dazed to act
entity_type "sprite" {
  extends = being
  acts    = true
}
# Is its master's to command
entity_type "wolf" {
  extends      = being
  commanded_by = self.MASTER
}
roll_tag "poke" {}
procedure "attempt" {
  roll "check" {
    dice     = "1d100"
    tags     = [roll_tag.poke]
    succeeds = this.total <= 50
  }
}
action "wave" {
  label = "Wave"
  actor = being
  effect "change" {
    attribute = self.WAVES
    by        = 1
  }
}
action "cry" {
  label  = "Cry out"
  actor  = being
  unable = true
  effect "change" {
    attribute = self.WAVES
    by        = 10
  }
}
action "poke" {
  label = "Poke"
  actor = being
  unable = true
  effect "attempt" {}
}
reaction "flinch" {
  actor = being
  on    = engine.roll_resolved
  rolls = [poke]
  when  = trigger.roll.roller == self
  label = "Flinch?"
  effect "set" {
    attribute = self.HOW
    value     = "flinched"
  }
}
reaction "grit" {
  actor  = being
  on     = engine.roll_resolved
  rolls  = [poke]
  when   = trigger.roll.roller == self
  unable = true
  label  = "Grit your teeth?"
  effect "set" {
    attribute = self.HOW
    value     = "gritted"
  }
}
command "rouse" {
  label = "Rouse"
  for   = being
  effect "change" {
    attribute = self.WAVES
    by        = 100
  }
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [hero]
  gm      = "auto"
}
entity "home" {
  type = place
}
entity "hero" {
  type     = brute
  name     = "Hero"
  location = home
}
entity "imp" {
  type     = sprite
  name     = "Imp"
  location = home
}
entity "fido" {
  type     = wolf
  name     = "Fido"
  location = home
  MASTER   = entity.hero
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 0)
}

fn daze(g: &mut Game<MemoryStorage>, key: &str) {
    let set = Edit::Set {
        entity: id(g, key),
        attribute: "DAZED".into(),
        value: Value::Bool(true),
    };
    accepted(g.edit(set, None).unwrap());
}

fn option(g: &Game<MemoryStorage>, who: EntityId, action: &str) -> Option<String> {
    let found = g
        .actions_for(who)
        .into_iter()
        .find(|o| o.action == action)
        .unwrap_or_else(|| panic!("{action} is not listed"));
    found.unavailable
}

fn take(g: &mut Game<MemoryStorage>, who: EntityId, action: &str) -> Outcome {
    g.submit_as(Some(who), action, &BTreeMap::new(), Answerer::Player)
        .unwrap()
}

#[test]
fn one_who_can_act_has_every_action_available() {
    let g = game();
    let hero = id(&g, "hero");
    assert_eq!(option(&g, hero, "wave"), None);
    assert_eq!(option(&g, hero, "cry"), None);
}

#[test]
fn an_action_is_listed_unavailable_with_one_reason_and_refused() {
    let mut g = game();
    daze(&mut g, "hero");
    let hero = id(&g, "hero");
    assert_eq!(
        option(&g, hero, "wave").as_deref(),
        Some("Hero cannot act now")
    );
    let reason = rejected(take(&mut g, hero, "wave"));
    assert_eq!(reason, "Hero cannot act now");
    assert_eq!(g.attribute(hero, "WAVES").unwrap(), Value::whole(0));
    // Recorded as every refused action is, with the reason.
    let refused =
        g.timeline().unwrap().iter().any(
            |e| matches!(&e.kind, EntryKind::RejectedAction { action, .. } if action == "wave"),
        );
    assert!(refused);
}

#[test]
fn an_unable_action_is_still_listed_and_taken() {
    let mut g = game();
    daze(&mut g, "hero");
    let hero = id(&g, "hero");
    assert_eq!(option(&g, hero, "cry"), None);
    accepted(take(&mut g, hero, "cry"));
    assert_eq!(g.attribute(hero, "WAVES").unwrap(), Value::whole(10));
}

#[test]
fn a_reaction_of_one_who_cannot_act_is_not_offered_unless_unable() {
    let mut g = game();
    let hero = id(&g, "hero");
    // Able, the hero is asked of both, the first written first.
    assert!(matches!(
        take(&mut g, hero, "poke"),
        Outcome::Waiting { .. }
    ));
    assert_eq!(g.prompt().unwrap().key.reaction, "flinch");
    let next = g.answer(false, Answerer::Player).unwrap();
    assert!(matches!(next, Outcome::Waiting { .. }), "{next:?}");
    assert_eq!(g.prompt().unwrap().key.reaction, "grit");
    accepted(g.answer(false, Answerer::Player).unwrap());

    daze(&mut g, "hero");
    assert!(matches!(
        take(&mut g, hero, "poke"),
        Outcome::Waiting { .. }
    ));
    // Only the one open to one who cannot act is asked.
    assert_eq!(g.prompt().unwrap().key.reaction, "grit");
    accepted(g.answer(true, Answerer::Player).unwrap());
    assert_eq!(
        g.attribute(hero, "HOW").unwrap(),
        Value::String("gritted".into())
    );
    assert!(g.prompt().is_none());
}

#[test]
fn a_subtype_inherits_acts_and_may_give_its_own() {
    let mut g = game();
    daze(&mut g, "hero");
    daze(&mut g, "imp");
    // The brute inherits being's; the sprite says it can always act.
    assert!(option(&g, id(&g, "hero"), "wave").is_some());
    assert_eq!(option(&g, id(&g, "imp"), "wave"), None);
    let imp = id(&g, "imp");
    accepted(take(&mut g, imp, "wave"));
}

#[test]
fn a_commanded_creature_answers_to_its_own_acts_not_its_commanders() {
    let mut g = game();
    let (hero, fido) = (id(&g, "hero"), id(&g, "fido"));
    // The hero is dazed, the wolf is not: it can act, for its seat.
    daze(&mut g, "hero");
    let wave = |g: &Game<MemoryStorage>| {
        g.seat_actions(hero)
            .into_iter()
            .find(|o| o.action == "wave" && o.actor == Some(fido))
            .unwrap()
            .unavailable
    };
    assert_eq!(wave(&g), None);
    accepted(take(&mut g, fido, "wave"));
    assert_eq!(g.attribute(fido, "WAVES").unwrap(), Value::whole(1));
    // Dazed itself, it cannot.
    daze(&mut g, "fido");
    assert_eq!(wave(&g).as_deref(), Some("Fido cannot act now"));
    assert_eq!(rejected(take(&mut g, fido, "wave")), "Fido cannot act now");
}

#[test]
fn the_gm_acting_for_a_character_is_held_to_it() {
    let mut g = game();
    daze(&mut g, "hero");
    let hero = id(&g, "hero");
    let out = g
        .submit_as(Some(hero), "wave", &BTreeMap::new(), Answerer::Gm)
        .unwrap();
    assert_eq!(rejected(out), "Hero cannot act now");
}

#[test]
fn the_gms_commands_are_not_refused() {
    let mut g = game();
    daze(&mut g, "hero");
    let hero = id(&g, "hero");
    accepted(g.run_command("rouse", &[hero], BTreeMap::new()).unwrap());
    assert_eq!(g.attribute(hero, "WAVES").unwrap(), Value::whole(100));
}

#[test]
fn the_checker_holds_acts_to_a_condition() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert_eq!(load(GAME), "");
    let wrong = GAME.replace("acts = !self.DAZED", "acts = self.WAVES + 1");
    assert!(load(&wrong).contains("`acts`"), "{}", load(&wrong));
}

#[test]
fn a_status_which_stops_acting_is_the_reason_for_it_in_its_own_words() {
    let mut g = game();
    let hero = id(&g, "hero");
    let imp = id(&g, "imp");
    for (who, status) in [(hero, "winded"), (imp, "dreaming")] {
        let put = Edit::StartStatus {
            entity: who,
            status: status.into(),
            lasts: None,
            until: None,
            anyway: false,
            source: None,
        };
        accepted(g.edit(put, None).unwrap());
    }
    // A one-line description follows the label, and a long one is left to the status
    assert_eq!(
        option(&g, hero, "wave").as_deref(),
        Some("Hero cannot act now: Winded. Out of breath. It ends with a rest.")
    );
    // The sprite's `acts` is true, and the status stops it all the same
    assert_eq!(
        option(&g, imp, "wave").as_deref(),
        Some("Imp cannot act now: Dreaming.")
    );
    // What `unable` allows is still allowed
    assert_eq!(option(&g, hero, "cry"), None);
    // Rid of it, one acts again
    let end = Edit::EndStatus {
        entity: hero,
        status: "winded".into(),
    };
    accepted(g.edit(end, None).unwrap());
    assert_eq!(option(&g, hero, "wave"), None);
}
