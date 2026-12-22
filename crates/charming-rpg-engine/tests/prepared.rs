//! Prepared encounters (see The `encounter` block in MVP44.md): started by
//! the GM, with the creatures ticked, or by a rule, each creature made or
//! moved to its point, or the nearest free cell, and the Encounter started
//! with them.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::world::{EntityId, Location};
use charming_rpg_engine::{Game, StandIn, Tier, Weighed};

mod support;
use support::{accepted, act, id, p, rejected, world};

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
    mode       = "encounter"
    from       = being
    difficulty = danger
    party {
      definition = definition.adventurer
      vary       = ["THREAT"]
    }
    worth {
      value  = "THREAT"
      rating = "RANK"
      budget = allowance
      tiers  = ["Easy", "Hard"]
    }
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
  attribute "THREAT" {
    type    = number
    default = 0
  }
  attribute "RANK" {
    type    = string
    default = "minion"
  }
}
definition "skeleton" {
  type = being
  name   = "Skeleton"
  THREAT = 1
}
definition "adventurer" {
  type = being
  name = "Adventurer"
}
function "allowance" {
  param "party" {}
  value = [length(param.party) * 2, length(param.party) * 4]
}
function "danger" {
  param "with" {}
  value = "${sum([for e in param.with : e.THREAT])} threat"
}
encounter "hall_of_bones" {
  label = "The Hall of Bones"
  place = entity.crypt
  notes = "The warden waits behind the sarcophagus."

  creature "skeletons" {
    definition = definition.skeleton
    at         = [point(4, 5), point(5, 5), point(6, 5)]
    group      = true
  }
  creature "warden" {
    entity = entity.warden
    at     = point(2, 2)
    facing = 180
  }
}
action "spring" {
  label = "Spring the trap"
  actor = being
  effect "start_encounter" {
    encounter = encounter.hall_of_bones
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
entity "yard" {
  type = place
}
entity "hero" {
  type     = being
  location = crypt
  at       = point(5, 5)
}
entity "warden" {
  type     = being
  location = yard
  THREAT   = 3
}
entity "villager" {
  type     = being
  location = crypt
  at       = point(8, 8)
}
"#;

fn skeletons(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    game.world()
        .entities
        .iter()
        .filter(|e| e.definition.as_deref() == Some("skeleton"))
        .map(|e| e.id)
        .collect()
}

fn on(game: &Game<MemoryStorage>, who: EntityId) -> Option<EntityId> {
    match game.world().entity(who)?.location.as_ref()? {
        Location::Map { map, .. } => Some(*map),
        _ => None,
    }
}

#[test]
fn the_gm_sees_each_prepared_encounter_and_how_hard_it_is() {
    let game = world(GAME, 1);
    let listed = game.prepared();
    assert_eq!(listed.len(), 1);
    let hall = &listed[0];
    assert_eq!(hall.label, "The Hall of Bones");
    assert_eq!(hall.place, Some(id(&game, "crypt")));
    assert!(!hall.started);
    let counts: Vec<(&str, usize)> = hall
        .creatures
        .iter()
        .map(|c| (c.label.as_str(), c.count))
        .collect();
    assert_eq!(counts, [("Skeleton", 3), ("warden", 1)]);
    // Three skeletons and the warden, beside the hero: worked out with
    // nothing made
    let hero = id(&game, "hero");
    assert_eq!(
        game.prepared_difficulty("hall_of_bones", &[hero], &[], &Default::default()),
        Some("6 threat".into())
    );
    assert_eq!(
        game.prepared_difficulty(
            "hall_of_bones",
            &[hero],
            &["warden".into()],
            &Default::default()
        ),
        Some("3 threat".into())
    );
    assert!(skeletons(&game).is_empty());
}

#[test]
fn the_gm_starts_it_and_its_creatures_are_made_and_placed() {
    let mut game = world(GAME, 1);
    let (hero, warden, crypt) = (id(&game, "hero"), id(&game, "warden"), id(&game, "crypt"));
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    let made = skeletons(&game);
    assert_eq!(made.len(), 3);
    let at: Vec<_> = made
        .iter()
        .map(|s| game.world().position(*s).unwrap())
        .collect();
    // The hero stands at (5, 5), so the second goes to the nearest free cell
    assert_eq!(at[0], p(4, 5));
    assert_ne!(at[1], p(5, 5));
    assert_eq!(at[2], p(6, 5));
    assert!(made.iter().all(|s| on(&game, *s) == Some(crypt)));
    // The warden moves in, facing as it says
    assert_eq!(on(&game, warden), Some(crypt));
    assert_eq!(game.world().position(warden), Some(p(2, 2)));
    assert_eq!(game.world().facing(warden), Some(180));

    // All of them take part, with the hero
    let turns = game.world().time.turns.as_ref().unwrap();
    let taking: Vec<EntityId> = turns.participants.iter().map(|(e, _)| *e).collect();
    for e in made.iter().chain([&hero, &warden]) {
        assert!(taking.contains(e), "{e:?} is not taking part");
    }
    // The skeletons share one roll
    let totals: Vec<_> = turns
        .slots
        .iter()
        .filter(|s| made.contains(&s.rolled_by))
        .map(|s| s.total)
        .collect();
    assert!(totals.iter().all(|t| *t == totals[0]), "{totals:?}");

    // Each is made by the encounter, as the Timeline says
    let by_it = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| e.actor == "encounter hall_of_bones")
        .count();
    assert!(by_it >= 4, "{by_it}");
    assert!(game.prepared()[0].started);
}

/// Started while a fight runs, as the dead come for the door in the middle
/// of another, its creatures are made and placed, and join that fight, each
/// rolling for a slot, the skeletons sharing one; the fight goes on, at the
/// same turn.
#[test]
fn started_during_a_fight_its_creatures_join_it() {
    let mut game = world(GAME, 1);
    let (hero, warden) = (id(&game, "hero"), id(&game, "warden"));
    accepted(game.set_encounter(true, Some(vec![hero])).unwrap());
    accepted(
        game.start_prepared("hall_of_bones", None, Vec::new(), Default::default())
            .unwrap(),
    );
    let made = skeletons(&game);
    assert_eq!(made.len(), 3);
    let turns = game.world().time.turns.as_ref().unwrap();
    let taking: Vec<EntityId> = turns.participants.iter().map(|(e, _)| *e).collect();
    for e in made.iter().chain([&hero, &warden]) {
        assert!(taking.contains(e), "{e:?} is not taking part");
    }
    let current = &turns.slots[turns.current];
    assert_eq!(current.rolled_by, hero);
    let totals: Vec<_> = turns
        .slots
        .iter()
        .filter(|s| made.contains(&s.rolled_by))
        .map(|s| s.total)
        .collect();
    assert!(totals.iter().all(|t| *t == totals[0]), "{totals:?}");
    assert!(game.prepared()[0].started);
}

#[test]
fn a_creature_left_out_is_not_made_nor_moved() {
    let mut game = world(GAME, 1);
    let (hero, warden, yard) = (id(&game, "hero"), id(&game, "warden"), id(&game, "yard"));
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            vec!["warden".into()],
            Default::default(),
        )
        .unwrap(),
    );
    assert_eq!(skeletons(&game).len(), 3);
    // Still on the yard, where it was
    assert_eq!(on(&game, warden), Some(yard));
}

#[test]
fn a_rule_starts_it_with_those_on_its_map() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let outcome = act(&mut game, "spring");
    accepted(outcome);
    let made = skeletons(&game);
    assert_eq!(made.len(), 3);
    let taking: Vec<EntityId> = game
        .world()
        .time
        .turns
        .as_ref()
        .unwrap()
        .participants
        .iter()
        .map(|(e, _)| *e)
        .collect();
    // The hero is on the crypt's map, so is in it too
    assert!(taking.contains(&hero));
    assert!(made.iter().all(|s| taking.contains(s)));
}

/// A rule starting it shows the GM no Start dialog, so what is read aloud
/// waits for them as a note; the GM's own Start shows it already.
#[test]
fn a_rule_starting_it_leaves_its_read_aloud_for_the_gm() {
    let text = GAME.replace(
        "  notes = \"The warden",
        "  read_aloud = \"Bones rattle in the dark.\"\n  notes = \"The warden",
    );
    assert_ne!(text, GAME);
    let mut game = world(&text, 1);
    accepted(act(&mut game, "spring"));
    let notes = &game.world().reminders;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].title, "The Hall of Bones starts.");
    assert_eq!(notes[0].note, "Read aloud: Bones rattle in the dark.");

    let mut game = world(&text, 1);
    let outcome = game
        .start_prepared("hall_of_bones", None, Vec::new(), Default::default())
        .unwrap();
    accepted(outcome);
    assert!(game.world().reminders.is_empty());
}

/// What starts it is listed beside it, for the GM: a trigger on its map,
/// by when and where it fires, and a rule, by its name (see Prepared
/// encounters on the page in docs/page/gm-screen.md).
#[test]
fn what_starts_it_is_listed_with_it() {
    let source = GAME.replace(
        "  scale   = 5\n}\nentity \"yard\"",
        r#"  scale   = 5

  region "door" {
    label = "The door"
    cells = [point(1, 1)]
  }

  trigger "door_opens" {
    label = "The door opens"
    where = region.door
    on    = "enter"

    effect "start_encounter" {
      encounter = encounter.hall_of_bones
    }
  }
}
event "alarm" {}
rule "ambush" {
  applies_to = being
  on         = alarm

  effect "start_encounter" {
    encounter = encounter.hall_of_bones
  }
}
entity "yard""#,
    );
    assert_ne!(source, GAME, "the map's block was not found");
    let game = world(&source, 1);
    let starts = serde_json::to_value(&game.prepared()[0].starts).unwrap();
    assert_eq!(
        starts,
        serde_json::json!([
            {"kind": "trigger", "map": id(&game, "crypt"), "label": "The door opens", "on": "enter",
             "place": "The door", "spent": false, "enabled": true},
            {"kind": "rule", "name": "ambush"},
        ])
    );
    // One only the GM starts has none
    assert!(world(GAME, 1).prepared()[0].starts.is_empty());
}

/// A trigger with no label, as the page made them before it gave them one,
/// is named by the encounter it starts, not by its key, which an apostrophe
/// in the encounter's name had made an underscore ("Ovin s sermon starts").
#[test]
fn a_trigger_with_no_label_which_starts_it_is_named_by_it() {
    let source = GAME.replace(
        "  scale   = 5\n}\nentity \"yard\"",
        r#"  scale   = 5

  region "door" {
    label = "The door"
    cells = [point(1, 1)]
  }

  trigger "hall_s_bones_starts" {
    where = region.door
    on    = "enter"

    effect "start_encounter" {
      encounter = encounter.hall_of_bones
    }
  }
}
entity "yard""#,
    );
    assert_ne!(source, GAME, "the map's block was not found");
    let game = world(&source, 1);
    let starts = serde_json::to_value(&game.prepared()[0].starts).unwrap();
    assert_eq!(starts[0]["label"], "The Hall of Bones starts");
}

/// A rule which starts it while another fight runs, as a trigger at the
/// far wall does, adds its creatures to that fight, as the GM's Start does,
/// and the Event Log says so. A rule starts it once: firing again, as a
/// trigger does for each who enters, makes no second copy.
#[test]
fn a_rule_starting_it_during_a_fight_joins_it_once() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    accepted(game.set_encounter(true, Some(vec![hero])).unwrap());
    accepted(act(&mut game, "spring"));
    let made = skeletons(&game);
    assert_eq!(made.len(), 3);
    let turns = game.world().time.turns.as_ref().unwrap();
    let taking: Vec<EntityId> = turns.participants.iter().map(|(e, _)| *e).collect();
    assert!(made.iter().all(|s| taking.contains(s)));
    assert!(
        game.event_log()
            .iter()
            .any(|l| l == "The Hall of Bones: more creatures join the fight."),
        "{:?}",
        game.event_log()
    );
    accepted(act(&mut game, "spring"));
    assert_eq!(skeletons(&game).len(), 3, "not started again");
    // The GM may still start it again
    accepted(
        game.start_prepared("hall_of_bones", None, Vec::new(), Default::default())
            .unwrap(),
    );
    assert_eq!(skeletons(&game).len(), 6);
}

#[test]
fn undoing_it_takes_back_what_it_made() {
    let mut game = world(GAME, 1);
    let warden = id(&game, "warden");
    let tick = game.world().tick + 1;
    accepted(
        game.start_prepared("hall_of_bones", None, Vec::new(), Default::default())
            .unwrap(),
    );
    assert_eq!(skeletons(&game).len(), 3);
    accepted(game.undo(tick).unwrap());
    assert!(skeletons(&game).is_empty());
    assert!(game.world().time.turns.is_none());
    assert_eq!(on(&game, warden), Some(id(&game, "yard")));
    assert!(!game.prepared()[0].started);
    assert!(
        game.timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Undone { .. }))
    );
}

#[test]
fn a_fight_not_yet_written_is_weighed_against_a_party_or_a_stand_in() {
    let game = world(GAME, 1);
    let (hero, warden) = (id(&game, "hero"), id(&game, "warden"));
    // Two skeletons and the warden, beside the hero
    let weighed = Weighed {
        made: vec![("skeleton".into(), 2)],
        entities: vec![warden],
        party: vec![hero],
        stand_in: None,
    };
    assert_eq!(game.difficulty_of(&weighed), Some("5 threat".into()));
    // Beside three made from the game's `party`, each of threat 2
    let stood_in = Weighed {
        party: Vec::new(),
        stand_in: Some(StandIn {
            count: 3,
            set: [("THREAT".to_string(), Value::whole(2))].into(),
        }),
        ..weighed
    };
    assert_eq!(game.difficulty_of(&stood_in), Some("11 threat".into()));
    // Nothing was made
    assert!(skeletons(&game).is_empty());
    assert!(
        !game
            .world()
            .entities
            .iter()
            .any(|e| e.definition.as_deref() == Some("adventurer"))
    );
}

/// Each tier of a budget, by its label.
fn tiers(budget: &[Tier]) -> Vec<(Option<&str>, &str)> {
    budget
        .iter()
        .map(|t| (t.label.as_deref(), t.value.as_str()))
        .collect()
}

#[test]
fn what_a_fight_is_worth_is_weighed_against_the_partys_budget() {
    let game = world(GAME, 1);
    let (hero, warden) = (id(&game, "hero"), id(&game, "warden"));
    // Two skeletons of THREAT 1 and the warden of 3, beside the hero
    let weighed = Weighed {
        made: vec![("skeleton".into(), 2)],
        entities: vec![warden],
        party: vec![hero],
        stand_in: None,
    };
    let worth = game.worth_of(&weighed).unwrap();
    // THREAT has no label, so it is said in words
    assert_eq!(worth.label, "Threat");
    assert_eq!(worth.total, "5");
    assert_eq!(
        tiers(&worth.budget),
        [(Some("Easy"), "2"), (Some("Hard"), "4")]
    );
    assert_eq!(worth.error, None);
    // Three stand-ins: the party, not the creatures, so they count in the
    // budget and not the total
    let stood_in = Weighed {
        party: Vec::new(),
        stand_in: Some(StandIn {
            count: 3,
            set: [("THREAT".to_string(), Value::whole(2))].into(),
        }),
        ..weighed
    };
    let worth = game.worth_of(&stood_in).unwrap();
    assert_eq!(worth.total, "5");
    assert_eq!(
        tiers(&worth.budget),
        [(Some("Easy"), "6"), (Some("Hard"), "12")]
    );
    // A prepared encounter: three skeletons and the warden, or without him
    let worth = game
        .prepared_worth("hall_of_bones", &[hero], &[], &Default::default())
        .unwrap();
    assert_eq!(worth.total, "6");
    let worth = game
        .prepared_worth(
            "hall_of_bones",
            &[hero],
            &["warden".into()],
            &Default::default(),
        )
        .unwrap();
    assert_eq!(worth.total, "3");
    // Nothing was made
    assert!(skeletons(&game).is_empty());
}

/// The party in a fight which runs is the party of the next, wherever it
/// is: the hero is on another map than the hall, already taking part, and
/// the budget still counts the hero.
#[test]
fn the_budget_counts_the_party_in_the_fight_on_another_map() {
    let two_maps = GAME
        .replace(
            "entity \"hero\" {\n  type     = being\n  location = crypt",
            "map \"hollow\" {\n  type    = place\n  grid    = \"square\"\n  columns = 10\n  rows    = 10\n  scale   = 5\n}\nentity \"hero\" {\n  type     = being\n  location = hollow",
        );
    let mut game = world(&two_maps, 1);
    let hero = id(&game, "hero");
    assert_ne!(on(&game, hero), Some(id(&game, "crypt")));
    accepted(game.set_encounter(true, Some(vec![hero])).unwrap());
    // The page asks beside those offered, and the hero is not offered again
    let (could, ticked) = game.could_take_part_prepared();
    assert!(!could.contains(&hero) && !ticked.contains(&hero));
    let worth = game
        .prepared_worth("hall_of_bones", &ticked, &[], &Default::default())
        .unwrap();
    assert_eq!(
        tiers(&worth.budget),
        [(Some("Easy"), "2"), (Some("Hard"), "4")]
    );
}

/// Whose turn it is stands on another map than the viewer's: the GM is told
/// which, a player only that it is another, and nobody for their own map.
#[test]
fn a_turn_on_another_map_says_so() {
    let two_maps = GAME.replace(
        "entity \"villager\" {
  type     = being
  location = crypt
  at       = point(8, 8)",
        "map \"hollow\" {
  type    = place
  name    = \"Sesk's Hollow\"
  grid    = \"square\"
  columns = 10
  rows    = 10
  scale   = 5
}
entity \"villager\" {
  type     = being
  location = hollow
  at       = point(1, 1)",
    );
    let mut game = world(&two_maps, 1);
    let (hero, villager) = (id(&game, "hero"), id(&game, "villager"));
    accepted(
        game.set_encounter(true, Some(vec![hero, villager]))
            .unwrap(),
    );
    let place = |viewer: charming_rpg_engine::Viewer, who: EntityId| {
        let turns = game.summary_as(viewer).turns.unwrap();
        let at = turns.slots.iter().position(|s| *s == Some(who)).unwrap();
        turns.places.iter().find(|p| p.slot == at).cloned()
    };
    let hollow = id(&game, "hollow");
    // The GM: the hollow, by name, and the hero's own map too
    let there = place(charming_rpg_engine::Viewer::gm(None), villager);
    let there = there.unwrap();
    assert_eq!(
        (there.map, there.name.as_deref()),
        (hollow, Some("Sesk's Hollow"))
    );
    // The hero: told of the hollow, not its name, and of nothing for the crypt
    let player = charming_rpg_engine::Viewer::player(Some(hero));
    let (there, here) = (place(player, villager), place(player, hero));
    let there = there.unwrap();
    assert_eq!((there.map, there.name), (hollow, None));
    assert_eq!(here, None);
}

#[test]
fn a_budget_may_be_one_number_or_fail_and_say_why() {
    let one = GAME
        .replace(
            "value = [length(param.party) * 2, length(param.party) * 4]",
            "value = length(param.party) * 2",
        )
        .replace("      tiers  = [\"Easy\", \"Hard\"]\n", "");
    let game = world(&one, 1);
    let hero = id(&game, "hero");
    let worth = game
        .prepared_worth("hall_of_bones", &[hero], &[], &Default::default())
        .unwrap();
    assert_eq!(tiers(&worth.budget), [(None, "2")]);

    let failing = GAME.replace(
        "value = [length(param.party) * 2, length(param.party) * 4]",
        "value = [param.party[5].THREAT]",
    );
    let game = world(&failing, 1);
    let worth = game
        .prepared_worth("hall_of_bones", &[hero], &[], &Default::default())
        .unwrap();
    assert_eq!(worth.total, "6");
    assert!(worth.budget.is_empty());
    assert!(worth.error.is_some());
}

#[test]
fn a_game_system_without_worth_gives_none() {
    let none = GAME.replace("    worth {\n      value  = \"THREAT\"\n      rating = \"RANK\"\n      budget = allowance\n      tiers  = [\"Easy\", \"Hard\"]\n    }\n", "");
    assert_ne!(none, GAME);
    let none = none.replace("function \"allowance\"", "function \"unused_allowance\"");
    let game = world(&none, 1);
    let hero = id(&game, "hero");
    assert_eq!(
        game.prepared_worth("hall_of_bones", &[hero], &[], &Default::default()),
        None
    );
}

/// Starting a prepared encounter, those it names are listed by themselves,
/// so beside them only the seats' characters are ticked: a villager standing
/// by could take part, and is not ticked (REVIEW_TEMPLE.md, 19).
#[test]
fn beside_a_prepared_encounter_only_the_party_is_ticked() {
    let game = world(GAME, 1);
    let (hero, villager) = (id(&game, "hero"), id(&game, "villager"));
    let (could, ticked) = game.could_take_part_prepared();
    assert!(could.contains(&villager), "{could:?}");
    assert_eq!(ticked, [hero]);
}

/// Adding a prepared encounter to a fight which is running, those already
/// in the fight are not listed to take part again, though they stand beside
/// it (a goblin of another encounter, in a play-test of a fifth edition scenario).
#[test]
fn those_already_in_the_running_fight_are_not_offered_again() {
    let mut game = world(GAME, 1);
    let (hero, villager) = (id(&game, "hero"), id(&game, "villager"));
    game.set_encounter(true, Some(vec![hero, villager]))
        .unwrap();
    let (could, ticked) = game.could_take_part_prepared();
    assert!(
        !could.contains(&hero) && !could.contains(&villager),
        "{could:?}"
    );
    assert!(ticked.is_empty(), "{ticked:?}");
}

/// The Event Log says an Encounter began, by its label, and its order, as
/// the Timeline records it.
#[test]
fn the_log_says_the_encounter_began_and_in_what_order() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    let log = game.event_log();
    // The fight beginning is the first thing it says, before the dice for
    // Initiative, and the order after them
    let began = log
        .iter()
        .position(|l| l == "The Hall of Bones begins.")
        .unwrap_or_else(|| panic!("{log:?}"));
    let line = log
        .iter()
        .skip(began)
        .find(|l| l.starts_with("Initiative: "))
        .unwrap_or_else(|| panic!("{log:?}"));
    // Each slot is a name and its total, the hero among them
    assert!(line.contains("hero "), "{line}");
    assert!(line.ends_with('.'), "{line}");
    let turns = game.world().time.turns.as_ref().unwrap();
    assert_eq!(line.matches(", ").count() + 1, turns.slots.len(), "{line}");

    // One the GM starts with no label says so plainly
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    accepted(game.set_encounter(true, Some(vec![hero])).unwrap());
    let log = game.event_log();
    assert!(log.iter().any(|l| l == "The encounter begins."), "{log:?}");
    assert!(
        log.iter().any(|l| l.starts_with("Initiative: hero ")),
        "{log:?}"
    );
    // And its end is said, to a player too
    accepted(game.set_encounter(false, None).unwrap());
    assert!(
        game.event_log().iter().any(|l| l == "The encounter ends."),
        "{:?}",
        game.event_log()
    );
}

#[test]
fn an_encounter_with_nobody_is_refused_and_says_so() {
    let text = GAME.replace(
        "encounter \"hall_of_bones\" {",
        "encounter \"empty\" {\n  place = entity.crypt\n}\nencounter \"hall_of_bones\" {",
    );
    let mut game = world(&text, 1);
    let hero = id(&game, "hero");
    let said = format!(
        "{:?}",
        game.start_prepared("empty", Some(vec![hero]), Vec::new(), Default::default())
    );
    assert!(
        said.contains("has no creature, so it starts nothing"),
        "{said}"
    );
    // No fight began, and the others still start
    assert!(game.world().time.turns.is_none());
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    assert_eq!(skeletons(&game).len(), 3);
}

/// The Hall of Bones with its skeletons' `count` in place of their points:
/// at one point, the rest at the nearest free cells.
fn counted(count: &str) -> String {
    let from = "    at         = [point(4, 5), point(5, 5), point(6, 5)]\n";
    assert!(GAME.contains(from));
    GAME.replace(
        from,
        &format!("    at         = point(4, 5)\n    count      = {count}\n"),
    )
}

/// Where each skeleton stands.
fn spots(game: &Game<MemoryStorage>) -> Vec<charming_rpg_dsl::geometry::Point> {
    skeletons(game)
        .iter()
        .filter_map(|id| match game.world().entity(*id)?.location.as_ref()? {
            Location::Map { at: Some(at), .. } => Some(at.at),
            _ => None,
        })
        .collect()
}

/// The rolls for how many come, each as its dice and total.
fn count_rolls(game: &Game<MemoryStorage>) -> Vec<(String, i64)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } if record.tags.iter().any(|t| t == "count") => Some((
                record.parts.iter().map(|p| p.dice.clone()).collect(),
                record.total.to_int().unwrap(),
            )),
            _ => None,
        })
        .collect()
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

/// A creature whose `count` is dice: rolled as it starts, with the world's
/// generator, recorded as any roll is, and said in the Log; that many made,
/// the first at its point and the rest at the nearest free cells.
#[test]
fn a_count_of_dice_is_rolled_as_the_encounter_starts() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..=40 {
        let mut game = world(&counted("\"1d4\""), seed);
        let hero = id(&game, "hero");
        let listed = &game.prepared()[0].creatures[0];
        assert_eq!((listed.count, listed.dice.as_deref()), (0, Some("1d4")));
        accepted(
            game.start_prepared(
                "hall_of_bones",
                Some(vec![hero]),
                Vec::new(),
                Default::default(),
            )
            .unwrap(),
        );
        let rolls = count_rolls(&game);
        assert_eq!(rolls.len(), 1);
        let (dice, total) = rolls[0].clone();
        assert_eq!(dice, "1d4");
        assert!((1..=4).contains(&total), "{total}");
        assert_eq!(skeletons(&game).len() as i64, total);
        let line = format!("The Hall of Bones: 1d4 Skeleton: {total}.");
        assert!(said(&game).contains(&line), "{:?}", said(&game));
        let mut at = spots(&game);
        assert_eq!(at[0], p(4, 5));
        at.sort();
        at.dedup();
        assert_eq!(at.len() as i64, total, "each on a cell of its own");
        seen.insert(total);
        if seen.len() == 4 {
            return;
        }
    }
    panic!("only {seen:?} came up");
}

/// The GM's number stands in for the dice, and nothing is rolled; 0 makes
/// none. A number written makes that many, at its first points.
#[test]
fn the_gm_sets_how_many_come_and_a_number_is_kept_to() {
    let mut game = world(&counted("\"1d4\""), 1);
    let hero = id(&game, "hero");
    let counts = std::collections::BTreeMap::from([("skeletons".to_string(), 6)]);
    accepted(
        game.start_prepared("hall_of_bones", Some(vec![hero]), Vec::new(), counts)
            .unwrap(),
    );
    assert!(count_rolls(&game).is_empty());
    assert_eq!(skeletons(&game).len(), 6);

    let mut game = world(&counted("\"1d4\""), 1);
    let none = std::collections::BTreeMap::from([("skeletons".to_string(), 0)]);
    accepted(
        game.start_prepared("hall_of_bones", Some(vec![hero]), Vec::new(), none)
            .unwrap(),
    );
    assert!(skeletons(&game).is_empty());

    let two = GAME.replace(
        "    group      = true\n",
        "    group      = true\n    count      = 2\n",
    );
    let mut game = world(&two, 1);
    assert_eq!(game.prepared()[0].creatures[0].count, 2);
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    assert!(count_rolls(&game).is_empty());
    // The first two points; the hero stands on the second, so its skeleton
    // is at the nearest free cell, and none at the third
    let at = spots(&game);
    assert_eq!(at.len(), 2);
    assert!(
        at.contains(&p(4, 5)) && !at.contains(&p(5, 5)) && !at.contains(&p(6, 5)),
        "{at:?}"
    );
}

/// The GM's number is for a creature made from a definition, and at most
/// 100.
#[test]
fn the_gms_number_is_of_a_creature_made_and_not_too_many() {
    let mut game = world(&counted("\"1d4\""), 1);
    let mut start = |creature: &str, n: u32| {
        let counts = std::collections::BTreeMap::from([(creature.to_string(), n)]);
        rejected(
            game.start_prepared("hall_of_bones", None, Vec::new(), counts)
                .unwrap(),
        )
    };
    assert_eq!(
        start("warden", 2),
        "The Hall of Bones has no creature `warden` made from a definition, so there is no number of them to set."
    );
    assert!(start("wolves", 2).contains("no creature `wolves`"));
    assert_eq!(
        start("skeletons", 101),
        "101 is too many of `skeletons`: a creature of an encounter makes from 0 to 100."
    );
}

/// The same two refusals are the preview's, in the same words, and it
/// makes none of what it refuses.
#[test]
fn the_preview_refuses_what_starting_refuses() {
    let game = world(&counted("\"1d4\""), 1);
    let hero = id(&game, "hero");
    let counts =
        |creature: &str, n: u32| std::collections::BTreeMap::from([(creature.to_string(), n)]);
    assert_eq!(
        game.refuse_counts("hall_of_bones", &counts("skeletons", 4_000_000_000))
            .as_deref(),
        Some(
            "4000000000 is too many of `skeletons`: a creature of an encounter makes from 0 to 100."
        )
    );
    assert_eq!(
        game.refuse_counts("hall_of_bones", &counts("warden", 2))
            .as_deref(),
        Some(
            "The Hall of Bones has no creature `warden` made from a definition, so there is no number of them to set."
        )
    );
    assert_eq!(
        game.refuse_counts("hall_of_bones", &counts("skeletons", 100)),
        None
    );
    // Weighed, it is not worked out, so no copy of the world is made
    assert_eq!(
        game.prepared_difficulty(
            "hall_of_bones",
            &[hero],
            &[],
            &counts("skeletons", 4_000_000_000)
        ),
        None
    );
}

/// How hard it is, before it starts, weighs dice at their mean, rounded
/// half away from zero, or the GM's number: 1d4 is 2.5, so three
/// skeletons, beside the warden.
#[test]
fn a_count_of_dice_is_weighed_at_its_mean() {
    let game = world(&counted("\"1d4\""), 1);
    let hero = id(&game, "hero");
    assert_eq!(
        game.prepared_difficulty("hall_of_bones", &[hero], &[], &Default::default()),
        Some("6 threat".into())
    );
    let one = std::collections::BTreeMap::from([("skeletons".to_string(), 1)]);
    assert_eq!(
        game.prepared_difficulty("hall_of_bones", &[hero], &[], &one),
        Some("4 threat".into())
    );
}

/// A rule's start rolls the count too.
#[test]
fn a_rule_starting_it_rolls_the_count() {
    let mut game = world(&counted("\"1d4\""), 3);
    accepted(act(&mut game, "spring"));
    let rolls = count_rolls(&game);
    assert_eq!(rolls.len(), 1);
    assert_eq!(skeletons(&game).len() as i64, rolls[0].1);
}

/// A random table of wandering creatures: a row names an encounter, or none,
/// and a rule starts the one rolled (see Random tables in docs/dsl/tables.md).
fn wandering() -> String {
    let rule = "action \"spring\" {";
    assert!(GAME.contains(rule));
    GAME.replace(
        rule,
        r#"table "wandering" {
  dice  = "1d4"
  key   = "ROLL"
  label = "Wandering creatures"
  said  = "${row.WHAT}"
  rows = [
    { ROLL = "1-2", WHAT = "Nothing comes" },
    { ROLL = "3-4", WHAT = "The dead walk", COMES = encounter.hall_of_bones },
  ]
  column "ROLL" {
    type = range
  }
  column "WHAT" {
    type = string
  }
  column "COMES" {
    type    = encounter
    default = null
  }
}
action "wander" {
  label = "Listen in the dark"
  actor = being
  roll "who" {
    table = table.wandering
  }
  effect "start_encounter" {
    encounter = roll.who.row.COMES
  }
}
action "spring" {"#,
    )
}

#[test]
fn a_wandering_table_starts_the_encounter_its_row_names() {
    let text = wandering();
    let (mut came, mut quiet) = (false, false);
    for seed in 0..40 {
        let mut game = world(&text, seed);
        accepted(act(&mut game, "wander"));
        let rolled = game
            .timeline()
            .unwrap()
            .iter()
            .find_map(|e| match &e.kind {
                EntryKind::Roll { record, .. } => record.total.to_int(),
                _ => None,
            })
            .unwrap();
        // A row with no encounter starts none, and halts nothing
        if rolled <= 2 {
            quiet = true;
            assert!(skeletons(&game).is_empty(), "seed {seed}");
            assert!(!game.prepared()[0].started, "seed {seed}");
        } else {
            came = true;
            assert_eq!(skeletons(&game).len(), 3, "seed {seed}");
            assert!(game.prepared()[0].started, "seed {seed}");
        }
        if came && quiet {
            return;
        }
    }
    panic!("came {came}, quiet {quiet}");
}

#[test]
fn the_gms_roll_on_a_wandering_table_names_the_encounter_to_start() {
    let text = wandering();
    let (mut came, mut quiet) = (false, false);
    for seed in 0..40 {
        let mut game = world(&text, seed);
        let tick = match game.roll_table("wandering", false).unwrap() {
            charming_rpg_engine::Outcome::Accepted { tick } => tick,
            other => panic!("{other:?}"),
        };
        let rolled = game.table_rolled(tick).unwrap().unwrap();
        let named = game.row_encounters(rolled.table.as_ref().unwrap());
        // Nothing is started by the roll alone: the GM starts it
        assert!(skeletons(&game).is_empty(), "seed {seed}");
        if rolled.total.to_int().unwrap() <= 2 {
            quiet = true;
            assert!(named.is_empty(), "seed {seed}");
        } else {
            came = true;
            assert_eq!(named.len(), 1, "seed {seed}");
            assert_eq!(named[0].name, "hall_of_bones");
            assert_eq!(named[0].label, "The Hall of Bones");
        }
    }
    assert!(came && quiet, "came {came}, quiet {quiet}");
}

/// A creature with a `label` is called that in play, in place of its
/// definition's name, and so on the Timeline as it is made; a group is
/// numbered as any two alike are, the first keeping its name; the GM's list
/// says it. One without keeps its definition's name.
#[test]
fn a_creatures_label_is_its_name_in_play() {
    // Only what stands on a map is numbered, so `being` has a token
    let game_text = GAME.replace(
        "entity_type \"being\" {\n",
        "entity_type \"being\" {\n  token {\n    stops = [\"move\"]\n  }\n",
    );
    let labelled = game_text.replace(
        "  creature \"skeletons\" {\n",
        "  creature \"skeletons\" {\n    label      = \"Crypt guard\"\n",
    );
    assert_ne!(labelled, game_text);
    let mut game = world(&labelled, 1);
    assert_eq!(game.prepared()[0].creatures[0].label, "Crypt guard");
    accepted(
        game.start_prepared("hall_of_bones", None, Vec::new(), Default::default())
            .unwrap(),
    );
    let names: Vec<String> = skeletons(&game).iter().map(|s| game.name(*s)).collect();
    assert_eq!(names, ["Crypt guard", "Crypt guard 2", "Crypt guard 3"]);
    let said: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::EntityCreated { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert!(said.iter().any(|n| n == "Crypt guard 3"), "{said:?}");
    assert!(!said.iter().any(|n| n.starts_with("Skeleton")), "{said:?}");

    // Without it, the definition's name
    let mut plain = world(&game_text, 1);
    accepted(
        plain
            .start_prepared("hall_of_bones", None, Vec::new(), Default::default())
            .unwrap(),
    );
    let plain_names: Vec<String> = skeletons(&plain).iter().map(|s| plain.name(*s)).collect();
    assert_eq!(plain_names, ["Skeleton", "Skeleton 2", "Skeleton 3"]);
}

/// What a command starts from, the fight which ended last (see
/// `last_encounter_label` in docs/dsl/commands.md).
const AWARD: &str = r#"
command "award" {
  label = "Award"
  for   = being
  param "amount" {
    type    = number
    label   = "Threat"
    default = last_encounter_worth()
  }
  param "which" {
    type    = string
    label   = "Which"
    default = last_encounter_label()
  }
  effect "change" {
    attribute = self.THREAT
    by        = param.amount
  }
}
"#;

/// The defaults of the `award` command, as the GM's dialog is offered them.
fn started_with(game: &Game<MemoryStorage>) -> (Option<Value>, Option<Value>) {
    let offer = game
        .commands()
        .into_iter()
        .find(|c| c.command == "award")
        .unwrap();
    (
        offer.params[0].default.clone(),
        offer.params[1].default.clone(),
    )
}

fn text(s: &str) -> Option<Value> {
    Some(Value::String(s.into()))
}

#[test]
fn a_command_starts_from_the_fight_which_ended_and_what_it_was_worth() {
    let mut game = world(&format!("{GAME}{AWARD}"), 1);
    let hero = id(&game, "hero");
    // None has ended: no default, so the GM must give the value
    assert_eq!(started_with(&game), (None, None));
    let refused = game
        .run_command("award", &[hero], Default::default())
        .unwrap();
    assert!(
        matches!(&refused, charming_rpg_engine::Outcome::Rejected { reason } if reason.contains("needs a value")),
        "{refused:?}"
    );
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    // Still running: it has not ended
    assert_eq!(started_with(&game), (None, None));
    accepted(game.set_encounter(false, None).unwrap());
    // Three skeletons, 1 each, and the warden, 3
    assert_eq!(
        started_with(&game),
        (Some(Value::whole(6)), text("The Hall of Bones"))
    );
    assert_eq!(
        game.summary_as(charming_rpg_engine::Viewer::gm(None))
            .last_encounter
            .as_deref(),
        Some("The Hall of Bones")
    );
    assert_eq!(
        game.summary_as(charming_rpg_engine::Viewer::player(Some(hero)))
            .last_encounter,
        None,
        "the GM's"
    );
    // The default stands when the GM gives nothing
    accepted(
        game.run_command("award", &[hero], Default::default())
            .unwrap(),
    );
    // It is kept in the world as it is stored
    let kept: charming_rpg_engine::world::World =
        serde_json::from_value(serde_json::to_value(game.world()).unwrap()).unwrap();
    assert_eq!(kept.last_encounter, game.world().last_encounter);
    // A fight started by hand, and ended, is no prepared encounter
    accepted(game.set_encounter(true, Some(vec![hero])).unwrap());
    accepted(game.set_encounter(false, None).unwrap());
    assert_eq!(started_with(&game), (None, None));
}

/// The fight is worth the creatures which came: those the GM left out are
/// not, and a count of dice is the one rolled, not its mean.
#[test]
fn what_the_fight_was_worth_is_of_those_who_came() {
    let mut game = world(&format!("{GAME}{AWARD}"), 1);
    let hero = id(&game, "hero");
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            vec!["warden".into()],
            std::collections::BTreeMap::from([("skeletons".to_string(), 2)]),
        )
        .unwrap(),
    );
    accepted(game.set_encounter(false, None).unwrap());
    assert_eq!(started_with(&game).0, Some(Value::whole(2)));
    for seed in 1..=8 {
        let mut game = world(&format!("{}{AWARD}", counted("\"1d4\"")), seed);
        let hero = id(&game, "hero");
        accepted(
            game.start_prepared(
                "hall_of_bones",
                Some(vec![hero]),
                vec!["warden".into()],
                Default::default(),
            )
            .unwrap(),
        );
        let came = skeletons(&game).len() as i64;
        accepted(game.set_encounter(false, None).unwrap());
        assert_eq!(
            started_with(&game).0,
            Some(Value::whole(came)),
            "seed {seed}"
        );
    }
}

/// A prepared encounter which joins a fight is part of it: both are what
/// ended, and their worth is the two together.
#[test]
fn an_encounter_which_joined_the_fight_is_part_of_what_ended() {
    let mut game = world(&format!("{GAME}{AWARD}"), 1);
    let hero = id(&game, "hero");
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            vec!["warden".into()],
            Default::default(),
        )
        .unwrap(),
    );
    accepted(
        game.start_prepared(
            "hall_of_bones",
            None,
            vec!["skeletons".into()],
            Default::default(),
        )
        .unwrap(),
    );
    accepted(game.set_encounter(false, None).unwrap());
    // Three skeletons, and then the warden, which was moved
    assert_eq!(
        started_with(&game),
        (
            Some(Value::whole(6)),
            text("The Hall of Bones and The Hall of Bones")
        )
    );
}

#[test]
fn restarting_forgets_the_fight_which_ended() {
    let mut game = world(&format!("{GAME}{AWARD}"), 1);
    let hero = id(&game, "hero");
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    accepted(game.set_encounter(false, None).unwrap());
    assert!(started_with(&game).0.is_some());
    game.restart().unwrap();
    assert_eq!(started_with(&game), (None, None));
}

/// A fight which ended in a world played again from its Timeline gives the
/// same: it is what the ticks made.
#[test]
fn undoing_the_end_of_a_fight_gives_back_the_one_before() {
    let mut game = world(&format!("{GAME}{AWARD}"), 1);
    let hero = id(&game, "hero");
    accepted(
        game.start_prepared(
            "hall_of_bones",
            Some(vec![hero]),
            Vec::new(),
            Default::default(),
        )
        .unwrap(),
    );
    let before = game.world().tick;
    accepted(game.set_encounter(false, None).unwrap());
    assert!(started_with(&game).0.is_some());
    accepted(game.undo(*before).unwrap());
    assert_eq!(started_with(&game), (None, None));
}

/// What is read aloud names a character as it is now, whether the GM is
/// shown it as they start the fight or a rule leaves it as a note, and a
/// part which fails reads `ERROR`, with what went wrong said (see Words read
/// as they are shown in docs/dsl/text-templates.md).
#[test]
fn what_is_read_aloud_names_a_renamed_character_as_it_is_now() {
    use charming_rpg_engine::world::Edit;
    let text = GAME.replace(
        "  notes = \"The warden",
        "  read_aloud = \"Bones rattle round ${entity.hero.name}.\"\n  treasure = \"${entity.hero.name}'s share, after ${1 / entity.hero.THREAT}.\"\n  notes = \"The warden",
    );
    let mut game = world(&text, 1);
    let hero = id(&game, "hero");
    let before = game.prepared();
    assert!(
        before[0]
            .read_aloud
            .as_deref()
            .unwrap()
            .starts_with("Bones rattle round "),
        "{before:?}"
    );
    accepted(
        game.edit(
            Edit::Rename {
                entity: hero,
                name: "Hedda".into(),
            },
            None,
        )
        .unwrap(),
    );
    let after = game.prepared();
    assert_eq!(
        after[0].read_aloud.as_deref(),
        Some("Bones rattle round Hedda.")
    );
    // What cannot be worked out reads ERROR, the rest as written, and says why
    assert_eq!(
        after[0].treasure.as_deref(),
        Some("Hedda's share, after ERROR.")
    );
    assert_eq!(after[0].problems.len(), 1, "{:?}", after[0].problems);
    assert!(
        after[0].problems[0].contains("divides by 0"),
        "{:?}",
        after[0].problems
    );

    // A rule starts it: the GM's note names the hero as it is now
    accepted(act(&mut game, "spring"));
    let notes = &game.world().reminders;
    assert_eq!(notes[0].note, "Read aloud: Bones rattle round Hedda.");
}

/// A fight tried in a test world has the party in it: a seat's character on
/// no map, or on another, is brought to the encounter's map and takes a turn.
#[test]
fn started_with_the_party_brings_them_to_its_map() {
    let mut game = world(GAME, 1);
    let (hero, yard, crypt) = (id(&game, "hero"), id(&game, "yard"), id(&game, "crypt"));
    accepted(
        game.edit(
            charming_rpg_engine::world::Edit::Bring {
                map: yard,
                leave_out: Vec::new(),
            },
            None,
        )
        .unwrap(),
    );
    assert_eq!(on(&game, hero), Some(yard));
    accepted(game.start_prepared_with_party("hall_of_bones").unwrap());
    assert_eq!(on(&game, hero), Some(crypt));
    let turns = game.world().time.turns.as_ref().unwrap();
    assert!(turns.participants.iter().any(|(e, _)| *e == hero));
    assert!(turns.slots.iter().any(|s| s.rolled_by == hero));
    // The villager, who is not a seat's character, stays out, and where he was
    let villager = id(&game, "villager");
    assert!(!turns.participants.iter().any(|(e, _)| *e == villager));
}

/// Bringing the party to a map leaves out whom the GM says: a seat's
/// character who went on alone stays where it is.
#[test]
fn bringing_the_party_leaves_out_whom_the_gm_says() {
    let mut game = world(GAME, 1);
    let (hero, yard, crypt) = (id(&game, "hero"), id(&game, "yard"), id(&game, "crypt"));
    let bring = |game: &mut charming_rpg_engine::Game<_>, map, leave_out| {
        accepted(
            game.edit(
                charming_rpg_engine::world::Edit::Bring { map, leave_out },
                None,
            )
            .unwrap(),
        )
    };
    bring(&mut game, yard, Vec::new());
    bring(&mut game, crypt, vec![hero]);
    assert_eq!(on(&game, hero), Some(yard));
    bring(&mut game, crypt, Vec::new());
    assert_eq!(on(&game, hero), Some(crypt));
}

/// A map with no `entry` takes the party on free cells near what already
/// stands there: the fight, not the tray (see Placing on a map in docs/engine/maps.md).
#[test]
fn bringing_the_party_to_a_map_with_no_entry_places_it_near_the_fight() {
    let mut game = world(GAME, 1);
    let (hero, yard, crypt) = (id(&game, "hero"), id(&game, "yard"), id(&game, "crypt"));
    let villager = id(&game, "villager");
    // Out of the crypt, then back: the crypt has no entry
    accepted(
        game.edit(
            charming_rpg_engine::world::Edit::Bring {
                map: yard,
                leave_out: Vec::new(),
            },
            None,
        )
        .unwrap(),
    );
    accepted(game.start_prepared_with_party("hall_of_bones").unwrap());
    assert_eq!(on(&game, hero), Some(crypt));
    let at = game
        .world()
        .position(hero)
        .expect("placed, not in the tray");
    // Next to the villager, who is the one thing standing there
    let spot = game.world().position(villager).unwrap();
    let apart = |a: charming_rpg_dsl::geometry::Point, b: charming_rpg_dsl::geometry::Point| {
        (a.x.to_int().unwrap() - b.x.to_int().unwrap())
            .abs()
            .max((a.y.to_int().unwrap() - b.y.to_int().unwrap()).abs())
    };
    assert_ne!(at, spot);
    assert!(apart(at, spot) <= 2, "{at:?} near {spot:?}");
    // The same again gives the same cell
    let mut again = world(GAME, 1);
    let yard = id(&again, "yard");
    accepted(
        again
            .edit(
                charming_rpg_engine::world::Edit::Bring {
                    map: yard,
                    leave_out: Vec::new(),
                },
                None,
            )
            .unwrap(),
    );
    accepted(again.start_prepared_with_party("hall_of_bones").unwrap());
    assert_eq!(again.world().position(id(&again, "hero")), Some(at));
}

/// With nothing standing on a map with no `entry`, the party is brought to
/// its middle.
#[test]
fn bringing_the_party_to_an_empty_map_with_no_entry_places_it_in_the_middle() {
    let text = GAME.replace(
        "entity \"yard\" {",
        "map \"cellar\" {\n  type    = place\n  grid    = \"square\"\n  columns = 6\n  rows    = 6\n  scale   = 5\n}\nentity \"yard\" {",
    );
    let mut game = world(&text, 1);
    let (hero, cellar) = (id(&game, "hero"), id(&game, "cellar"));
    accepted(
        game.edit(
            charming_rpg_engine::world::Edit::Bring {
                map: cellar,
                leave_out: Vec::new(),
            },
            None,
        )
        .unwrap(),
    );
    assert_eq!(on(&game, hero), Some(cellar));
    let at = game
        .world()
        .position(hero)
        .expect("placed, not in the tray");
    assert_eq!(at, charming_rpg_dsl::geometry::Point::whole(3, 3).unwrap());
}
