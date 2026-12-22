//! Companions: a hireling, a familiar or a steed which a character is made
//! with, goes with it into a seat and back to its library, and into the
//! next chapter (see Companions in docs/engine/characters.md), in a small
//! game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::Game;
use charming_rpg_engine::draft::{self, Draft, Finished, HeldItem, Request};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::{Edit, EntityId, Value};

mod support;
use support::{accepted, id};

const SYSTEM: &str = r#"
system "retinue" {
  name    = "Retinue"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "thing" {}
entity_type "hero" {
  container "pack" {
    holds = thing
  }
}
# Goes with whoever hired it
entity_type "hireling" {
  companion    = true
  commanded_by = self.BOSS
  attribute "BOSS" {
    type    = hero
    default = null
  }
  attribute "STR" {
    type    = number
    default = 0
  }
  attribute "HP" {
    type    = number
    default = 0
    max     = self.MOST_HP
  }
  attribute "MOST_HP" {
    type    = number
    default = 0
  }
  attribute "WAGE" {
    type    = number
    default = 0
  }
  container "pack" {
    holds = thing
  }
}
# Commanded, but not kept: it comes and goes in play
entity_type "steed" {
  commanded_by = self.BOSS
  attribute "BOSS" {
    type    = hero
    default = null
  }
}
definition "porter" {
  type        = hireling
  name        = "Porter"
  description = "Carries the pack."
  WAGE        = 2
}
definition "guard" {
  type        = hireling
  name        = "Guard"
  description = "Watches the door."
  WAGE        = 5
  holds {
    pack = [spear]
  }
}
definition "spear" {
  type        = thing
  name        = "Spear"
  description = "Pointed."
}
definition "torch" {
  type        = thing
  name        = "Torch"
  description = "Bright."
}
definition "horse" {
  type = steed
  name = "Horse"
}
panel "sheet" {
  kind  = "attributes"
  title = "Sheet"
}
view "hero_view" {
  subject = viewer
  panels  = [sheet]
}
action "hire" {
  label = "Hire a porter"
  actor = hero
  effect "create" {
    definition = definition.porter
    to         = self.location
    values {
      BOSS = self
    }
  }
}
choice_process "making" {
  label   = "Make a hero"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "hire" {
    kind      = "choose"
    label     = "Hireling"
    from      = hireling
    companion = true
    min       = 0
    max       = 1
  }
  step "strength" {
    kind      = "roll"
    label     = "Strength"
    on        = "hire"
    dice      = "2d6"
    attribute = self.STR
  }
  step "hit_points" {
    kind      = "roll"
    label     = "Hit points"
    on        = "hire"
    dice      = "1d6"
    attribute = self.HP
    also      = [self.MOST_HP]
  }
}
"#;

const SCENARIO: &str = r#"
scenario "first" {
  name    = "First"
  version = "1"
  system  = retinue
  players = [hero]
}
map "den" {
  type    = place
  name    = "Den"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "hero" {
  type     = hero
  name     = "Hero"
  location = den
  at       = point(2, 2)
}
entity "porter" {
  definition = porter
  location   = den
  at         = point(3, 2)
  BOSS       = hero
  STR        = 7
}
entity "torch" {
  definition = torch
  location   = porter
  holder     = "pack"
}
entity "horse" {
  definition = horse
  location   = den
  at         = point(4, 2)
  BOSS       = hero
}
"#;

/// A second chapter: the hero is in another place.
const NEXT: &str = r#"
scenario "second" {
  name    = "Second"
  version = "1"
  system  = retinue
  players = [hero]
}
map "burrow" {
  type    = place
  name    = "Burrow"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "hero" {
  type     = hero
  name     = "Hero"
  location = burrow
  at       = point(6, 6)
}
"#;

/// A second seat for a library character to take, in an empty world.
const EMPTY: &str = r#"
scenario "empty" {
  name    = "Empty"
  version = "1"
  system  = retinue
  players = [spare]
}
map "den" {
  type    = place
  name    = "Den"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "spare" {
  type     = hero
  name     = "Spare"
  location = den
  at       = point(5, 5)
}
"#;

fn load(scenario: &str) -> GameDefinition {
    draft::checked(charming_rpg_dsl::load_sources(
        &[("system.charmrpg", SYSTEM), ("scenario.charmrpg", scenario)],
        true,
    ))
    .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn world(scenario: &str) -> Game<MemoryStorage> {
    Game::create_seeded(
        load(scenario),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        1,
    )
    .unwrap()
}

fn picked(d: &mut Draft, game: &GameDefinition, step: &str, what: &[&str]) {
    let chosen = what.iter().map(|s| s.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen }).unwrap();
}

/// A hero named Wren, with a guard to follow, its dice rolled.
fn made(game: &GameDefinition) -> (Draft, Finished) {
    let mut d = draft::new_draft(game, 7).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    picked(&mut d, game, "hire", &["guard"]);
    draft::roll(game, &mut d, "strength", false).unwrap();
    draft::roll(game, &mut d, "hit_points", false).unwrap();
    let finished = draft::finish(game, &d).unwrap();
    (d, finished)
}

fn number(value: &Value) -> i64 {
    match value {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{other:?}"),
    }
}

/// What a seat commands, by definition.
fn commands(game: &Game<MemoryStorage>, seat: EntityId) -> Vec<(EntityId, String)> {
    game.world()
        .things()
        .filter(|e| e.stored.get("BOSS") == Some(&Value::Entity(seat)))
        .map(|e| (e.id, e.definition.clone().unwrap_or_default()))
        .collect()
}

fn companion_of(items: &[HeldItem]) -> &HeldItem {
    items.iter().find(|i| i.companion).unwrap()
}

#[test]
fn a_step_makes_a_companion_with_its_own_rolled_values() {
    let system = load(SCENARIO);
    let (d, finished) = made(&system);
    let guard = companion_of(&finished.items);
    assert_eq!(guard.definition, "guard");
    // Held nowhere: it goes beside its character, not in a slot of it
    assert_eq!(guard.holder, "");
    assert_eq!(guard.of_holder, ["BOSS"]);
    // Its stats are its own rolls, and its definition's values are not kept
    assert!((2..=12).contains(&number(&guard.values["STR"])));
    assert!((1..=6).contains(&number(&guard.values["HP"])));
    assert!(!guard.values.contains_key("WAGE"));
    // What its definition says it holds goes with it
    assert_eq!(guard.inside.len(), 1);
    assert_eq!(guard.inside[0].definition, "spear");
    assert_eq!(guard.inside[0].holder, "pack");
    // The draft's sheet has it commanded by the character
    assert_eq!(d.rolls.len(), 2);
}

#[test]
fn its_rolls_are_owed_until_it_is_chosen_and_then_until_rolled() {
    let system = load(SCENARIO);
    let mut d = draft::new_draft(&system, 7).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(&system, &mut d, "name", &name).unwrap();
    // No companion: nothing to roll, and nothing wrong
    assert!(draft::roll(&system, &mut d, "strength", false).is_err());
    assert!(draft::finish(&system, &d).is_ok());
    let view = draft::view(&system, &d).unwrap();
    assert!(view.steps.iter().all(|s| s.id != "strength"));
    // Chosen: the rolls are owed
    picked(&mut d, &system, "hire", &["porter"]);
    let refused = draft::finish(&system, &d).unwrap_err().to_string();
    assert!(refused.contains("Not rolled yet"), "{refused}");
    draft::roll(&system, &mut d, "strength", false).unwrap();
    draft::roll(&system, &mut d, "hit_points", false).unwrap();
    assert!(draft::finish(&system, &d).is_ok());
    // Chosen none again: the roll goes, and the companion
    picked(&mut d, &system, "hire", &[]);
    let finished = draft::finish(&system, &d).unwrap();
    assert!(finished.items.iter().all(|i| !i.companion));
}

#[test]
fn seating_a_library_character_makes_its_companions_beside_it() {
    let system = load(EMPTY);
    let (d, finished) = made(&system);
    let mut g = world(EMPTY);
    let spare = id(&g, "spare");
    accepted(
        g.seat_character(
            spare,
            &finished.name,
            &finished.attributes,
            &finished.items,
            Some(&d),
            &[],
        )
        .unwrap(),
    );
    let mine = commands(&g, spare);
    assert_eq!(mine.len(), 1);
    let (guard, definition) = &mine[0];
    assert_eq!(definition, "guard");
    let e = g.world().entity(*guard).unwrap();
    assert_eq!(e.stored["STR"], companion_of(&finished.items).values["STR"]);
    // Its definition's own values stand where it has none of its own
    assert_eq!(number(&e.stored["WAGE"]), 5);
    // Commanded by the character, and standing beside it
    assert_eq!(g.attribute(*guard, "BOSS").unwrap(), Value::Entity(spare));
    let (map, at) = (
        g.world().map_of(g.definition(), *guard),
        g.world().position(*guard),
    );
    assert_eq!(map, g.world().map_of(g.definition(), spare));
    assert_ne!(at, g.world().position(spare));
    assert!(at.is_some());
    // What it held came with it
    let held: Vec<_> = g
        .world()
        .held(*guard, "pack")
        .map(|e| e.definition.clone().unwrap())
        .collect();
    assert_eq!(held, ["spear"]);
}

#[test]
fn seating_another_character_lets_the_seats_companions_go() {
    let system = load(EMPTY);
    let (d, finished) = made(&system);
    let mut g = world(EMPTY);
    let spare = id(&g, "spare");
    let seat = |g: &mut Game<MemoryStorage>, f: &Finished| {
        g.seat_character(spare, &f.name, &f.attributes, &f.items, Some(&d), &[])
            .unwrap()
    };
    accepted(seat(&mut g, &finished));
    assert_eq!(commands(&g, spare).len(), 1);
    let fit = g.fit_character(spare, &finished.attributes, &finished.items);
    assert_eq!(fit.items.len(), 1);
    // The next one has none: the old companion is not left to follow it
    let plain = Finished {
        items: Vec::new(),
        ..finished
    };
    let fit = g.fit_character(spare, &plain.attributes, &plain.items);
    assert!(
        fit.replaced
            .iter()
            .any(|r| r.contains("companions go: Guard")),
        "{:?}",
        fit.replaced
    );
    accepted(seat(&mut g, &plain));
    assert!(commands(&g, spare).is_empty());
    assert!(
        g.world()
            .things()
            .all(|e| e.definition.as_deref() != Some("guard"))
    );
}

#[test]
fn what_a_seat_commands_goes_back_to_its_library_with_its_values_and_holdings() {
    let g = world(SCENARIO);
    let hero = id(&g, "hero");
    let back = g.returned_character(hero);
    // The hired porter, with the rolled strength it has now and what it
    // carries; the horse is commanded, but not kept
    let porter = companion_of(&back.items);
    assert_eq!(porter.definition, "porter");
    assert_eq!(porter.values["STR"], Value::whole(7));
    assert_eq!(porter.of_holder, ["BOSS"]);
    assert_eq!(porter.inside.len(), 1);
    assert_eq!(porter.inside[0].definition, "torch");
    assert_eq!(back.items.iter().filter(|i| i.companion).count(), 1);
    assert!(back.left_behind.is_empty(), "{:?}", back.left_behind);
}

#[test]
fn a_companion_goes_back_and_into_another_world_as_it_was() {
    let back = world(SCENARIO).returned_character(id(&world(SCENARIO), "hero"));
    let mut g = world(EMPTY);
    let spare = id(&g, "spare");
    let fit = g.fit_character(spare, &back.attributes, &back.items);
    assert_eq!(fit.items.len(), 1, "{:?}", fit.left_out);
    accepted(
        g.seat_character(spare, &back.name, &back.attributes, &back.items, None, &[])
            .unwrap(),
    );
    let (porter, _) = commands(&g, spare)[0].clone();
    assert_eq!(
        g.world().entity(porter).unwrap().stored["STR"],
        Value::whole(7)
    );
    let held: Vec<_> = g
        .world()
        .held(porter, "pack")
        .map(|e| e.definition.clone().unwrap())
        .collect();
    assert_eq!(held, ["torch"]);
    // The same again from there
    let again = g.returned_character(spare);
    assert_eq!(companion_of(&again.items).values["STR"], Value::whole(7));
}

#[test]
fn a_hireling_hired_in_play_is_kept_and_one_let_go_is_not() {
    let mut g = world(EMPTY);
    let spare = id(&g, "spare");
    let hire = |g: &mut Game<MemoryStorage>| {
        let option = g
            .actions()
            .into_iter()
            .find(|o| o.action == "hire")
            .unwrap();
        g.submit(&option.action, &option.inputs).unwrap()
    };
    accepted(hire(&mut g));
    accepted(hire(&mut g));
    let kept = g.returned_character(spare);
    assert_eq!(kept.items.iter().filter(|i| i.companion).count(), 2);
    // The GM lets one go
    let (first, _) = commands(&g, spare)[0].clone();
    g.edit(Edit::Remove { entity: first }, None).unwrap();
    let kept = g.returned_character(spare);
    assert_eq!(kept.items.iter().filter(|i| i.companion).count(), 1);
}

#[test]
fn the_next_chapter_keeps_a_companion_with_its_character() {
    let mut g = world(SCENARIO);
    let (hero, porter) = (id(&g, "hero"), id(&g, "porter"));
    g.start_scenario(load(NEXT))
        .unwrap_or_else(|e| panic!("{e:?}"));
    // Both moved to the burrow: the hero where the scenario says, the
    // porter beside it, the same porter
    let burrow = id(&g, "burrow");
    let world = g.world();
    assert_eq!(world.map_of(g.definition(), hero), Some(burrow));
    assert_eq!(world.map_of(g.definition(), porter), Some(burrow));
    assert_ne!(world.position(porter), world.position(hero));
    assert_eq!(g.attribute(porter, "BOSS").unwrap(), Value::Entity(hero));
    assert_eq!(world.entity(porter).unwrap().stored["STR"], Value::whole(7));
    // What it carried is still with it
    assert_eq!(world.held(porter, "pack").count(), 1);
    // A commanded creature which is no companion stays where it was
    let horse = id(&g, "horse");
    assert_ne!(g.world().map_of(g.definition(), horse), Some(burrow));
}

#[test]
fn a_scenario_can_write_a_character_with_a_companion() {
    let scenario = format!(
        r#"{SCENARIO}
entity "pip" {{
  location = den
  choices {{
    version = "1"
    step "name" {{ text = "Pip" }}
    step "hire" {{ chosen = [guard] }}
    step "strength" {{ rolled = [9] }}
    step "hit_points" {{ rolled = [4] }}
  }}
}}
"#
    );
    let scenario = scenario.replace("players = [hero]", "players = [hero, pip]");
    let g = world(&scenario);
    let pip = id(&g, "pip");
    let guard = commands(&g, pip);
    assert_eq!(guard.len(), 1, "{guard:?}");
    let e = g.world().entity(guard[0].0).unwrap();
    assert_eq!(e.stored["STR"], Value::whole(9));
    assert_eq!(e.stored["HP"], Value::whole(4));
    assert_eq!(g.world().held(guard[0].0, "pack").count(), 1);
}

#[test]
fn a_roll_sets_the_attributes_it_also_names_to_the_same_total() {
    // One roll of hit points is the companion's hit points and its most
    let system = load(SCENARIO);
    for seed in 1..20 {
        let mut d = draft::new_draft(&system, seed).unwrap();
        let name = Request::Text {
            text: "Wren".into(),
        };
        draft::choose(&system, &mut d, "name", &name).unwrap();
        picked(&mut d, &system, "hire", &["guard"]);
        draft::roll(&system, &mut d, "strength", false).unwrap();
        draft::roll(&system, &mut d, "hit_points", false).unwrap();
        let finished = draft::finish(&system, &d).unwrap();
        let guard = companion_of(&finished.items);
        let rolled = d.rolls["hit_points"].total.to_int().unwrap();
        assert_eq!(number(&guard.values["HP"]), rolled);
        assert_eq!(number(&guard.values["MOST_HP"]), rolled);
    }
}

#[test]
fn an_also_must_name_attributes_of_the_right_type() {
    let wrong = SYSTEM.replace("also      = [self.MOST_HP]", "also      = [self.BOSS]");
    let e = charming_rpg_dsl::load_sources(&[("system.charmrpg", &wrong)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(e.contains("so this step cannot set it"), "{e}");
    let missing = SYSTEM.replace("also      = [self.MOST_HP]", "also      = [self.NOPE]");
    let e = charming_rpg_dsl::load_sources(&[("system.charmrpg", &missing)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(e.contains("has no attribute `NOPE`"), "{e}");
    let loose = SYSTEM.replace("also      = [self.MOST_HP]", "also      = self.MOST_HP");
    let e = charming_rpg_dsl::load_sources(&[("system.charmrpg", &loose)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(e.contains("`also` is a list"), "{e}");
}
