//! Commanded entities: a summon whose actions, turns and Prompts are its
//! commander's seat's (see Commanded entities in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, id, world};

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
entity_type "place" {}
entity_type "being" {
  attribute "HOWLS" {
    type    = number
    default = 0
  }
  attribute "WAGS" {
    type    = number
    default = 0
  }
  attribute "MASTER" {
    type    = being
    default = null
  }
}
# A wolf comes when called, and is its caller's to command
entity_type "wolf" {
  extends      = being
  commanded_by = self.MASTER
}
definition "wolf" {
  type = wolf
  name = "Wolf"
}
action "call" {
  label = "Call a wolf"
  actor = being
  when  = !is_a(self, entity_type.wolf) && length(commanding(self)) == 0
  effect "create" {
    definition = definition.wolf
    to         = self.location
    then       = summoned
    values {
      MASTER = self
    }
  }
}
rule "comes_to_heel" {
  applies_to = wolf
  on         = summoned
  when       = in_encounter(self.MASTER)
  effect "join_encounter" {
    entity = self
    after  = self.MASTER
  }
}
action "howl" {
  label = "Howl"
  actor = wolf
  effect "change" {
    attribute = self.HOWLS
    by        = 1
  }
}
action "fight" {
  label = "Fight"
  actor = being
  effect "start_encounter" {}
}
# A wolf which has howled wags as its master's turn starts, if its master's
# seat says so
reaction "wag" {
  actor = wolf
  on    = engine.turn_started
  when  = trigger.target == commanded_by(self) && self.HOWLS > 0
  label = "Wag?"
  effect "change" {
    attribute = self.WAGS
    by        = 1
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
  type     = being
  name     = "Hero"
  location = home
}
entity "rat" {
  type     = being
  name     = "Rat"
  location = home
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 3)
}

fn wolf(g: &Game<MemoryStorage>) -> EntityId {
    let wolves = |e: &&charming_rpg_engine::world::Entity| e.definition.as_deref() == Some("wolf");
    g.world().things().find(wolves).map(|e| e.id).unwrap()
}

fn act(g: &mut Game<MemoryStorage>, who: EntityId, action: &str) -> Outcome {
    g.submit_as(Some(who), action, &BTreeMap::new(), Answerer::Player)
        .unwrap()
}

#[test]
fn a_seat_has_its_commanded_entitys_actions_under_its_name() {
    let mut g = game();
    let hero = id(&g, "hero");
    accepted(act(&mut g, hero, "call"));
    let wolf = wolf(&g);
    assert_eq!(g.commanding(hero), [wolf]);
    assert!(g.may_act_for(hero, wolf));
    assert!(!g.may_act_for(id(&g, "rat"), wolf));
    let howl = g
        .seat_actions(hero)
        .into_iter()
        .find(|o| o.action == "howl")
        .unwrap();
    assert_eq!(howl.label, "Wolf: Howl");
    assert_eq!(howl.actor, Some(wolf));
    // The hero's own have no actor.
    assert!(
        g.seat_actions(hero)
            .iter()
            .any(|o| o.action == "fight" && o.actor.is_none())
    );
    // Taken for the wolf, it is the wolf's.
    accepted(act(&mut g, wolf, "howl"));
    assert_eq!(g.attribute(wolf, "HOWLS").unwrap(), Value::whole(1));
    // The summary says what the seat commands.
    assert_eq!(g.summary_for(Some(hero)).commands, [wolf]);
}

#[test]
fn a_summon_takes_its_turn_straight_after_its_commander_and_its_seat_takes_it() {
    let mut g = game();
    let (hero, rat) = (id(&g, "hero"), id(&g, "rat"));
    accepted(g.set_encounter(true, Some(vec![hero, rat])).unwrap());
    // The automatic GM takes the rat's turn; it is the hero's now.
    assert_eq!(g.turn_of(), [hero]);
    accepted(act(&mut g, hero, "call"));
    let wolf = wolf(&g);
    let turns = (*g.world().time.turns).clone().unwrap();
    let order: Vec<EntityId> = turns.slots.iter().map(|s| s.rolled_by).collect();
    let at = order.iter().position(|e| *e == hero).unwrap();
    assert_eq!(order[at + 1], wolf, "{order:?}");
    assert_eq!(turns.slots[at].total, turns.slots[at + 1].total);
    // The hero's turn ends, and the wolf's is next: the automatic GM leaves
    // it to the hero's seat, as it is the hero's to command.
    assert_eq!(g.turn_of(), [hero]);
    accepted(g.end_turn(Some(hero), Answerer::Player).unwrap());
    assert_eq!(g.turn_of(), [wolf]);
    // Howling brings the round back to the hero, and a wolf which has
    // howled asks whether to wag.
    let howled = act(&mut g, wolf, "howl");
    assert!(matches!(howled, Outcome::Waiting { .. }), "{howled:?}");
    accepted(g.answer(false, Answerer::Player).unwrap());
    assert_eq!(g.attribute(wolf, "HOWLS").unwrap(), Value::whole(1));
}

#[test]
fn a_commanded_entitys_reaction_is_asked_of_its_commanders_seat() {
    let mut g = game();
    let (hero, rat) = (id(&g, "hero"), id(&g, "rat"));
    accepted(act(&mut g, hero, "call"));
    let wolf = wolf(&g);
    accepted(act(&mut g, wolf, "howl"));
    g.set_encounter(true, Some(vec![hero, rat, wolf])).unwrap();
    // The hero's turn starts at some point, and the wolf is asked whether to
    // wag; the hero's seat answers.
    for _ in 0..6 {
        if g.prompt().is_some() {
            break;
        }
        let up = g.turn_of();
        let Some(who) = up.first().copied() else {
            break;
        };
        g.end_turn(Some(who), Answerer::Gm).unwrap();
    }
    let prompt = g.prompt().cloned().unwrap();
    assert_eq!(prompt.key.actor, wolf);
    accepted(g.answer(true, Answerer::Player).unwrap());
    assert_eq!(g.attribute(wolf, "WAGS").unwrap(), Value::whole(1));
}

#[test]
fn commanded_by_and_commanding_read_who_commands_whom() {
    let mut g = game();
    let hero = id(&g, "hero");
    accepted(act(&mut g, hero, "call"));
    // `call` reads `commanding(self)`, so is no longer on offer.
    let call = g
        .seat_actions(hero)
        .into_iter()
        .find(|o| o.action == "call");
    assert!(
        call.as_ref().is_none_or(|o| o.unavailable.is_some()),
        "{call:?}"
    );
}

#[test]
fn the_checker_holds_commanded_by_to_an_entity() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let wrong = GAME
        .replace(
            "  commanded_by = self.MASTER\n",
            "  commanded_by = self.HOWLS\n",
        )
        .replace("    after  = self.MASTER\n", "    after  = 3\n");
    let out = load(&wrong);
    assert!(out.contains("`commanded_by` must be an entity"), "{out}");
    assert!(out.contains("`after` must be an entity"), "{out}");
}
