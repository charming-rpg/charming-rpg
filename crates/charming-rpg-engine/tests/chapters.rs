//! A world going on after its scenario (see Chapters in docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::model::{GameDefinition, GmMode};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{EntryKind, Lifecycle};
use charming_rpg_engine::world::{Edit, SeatChange, Value};
use charming_rpg_engine::{Game, GameError, Outcome};

mod support;
use support::{content, id, read, seeded};

fn scenario(name: &str) -> GameDefinition {
    charming_rpg_dsl::load_game(
        &content("systems/uugh"),
        &content(&format!("scenarios/{name}")),
    )
    .unwrap()
}

#[test]
fn the_gms_choice_of_free_move_lasts_through_a_chapter() {
    let mut game = seeded(1);
    game.edit(Edit::FreeMove { on: Some(true) }, None).unwrap();
    assert_eq!(game.free_move_is().set_by, "gm");
    let mut game = finish_for_chapter(game);
    game.start_scenario(scenario("next_morning")).unwrap();
    assert!(game.free_move_is().on);
    assert_eq!(game.free_move_is().set_by, "gm");
}

/// Takes the first action of this name whose label has these words.
fn take(game: &mut Game<MemoryStorage>, action: &str, words: &str) -> Outcome {
    let option = game
        .actions()
        .into_iter()
        .find(|o| o.action == action && o.label.contains(words))
        .unwrap_or_else(|| panic!("no {action} {words}: {:?}", game.actions()));
    game.submit(&option.action, &option.inputs).unwrap()
}

/// Plays on to the end, keeping what was set first.
fn finish_for_chapter(mut game: Game<MemoryStorage>) -> Game<MemoryStorage> {
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    while game.ended().is_none() {
        take(&mut game, "pick_up", "Stone");
        take(&mut game, "throw", "Rabbit");
    }
    game
}

/// Morning Bonk with the Stone thrown until it is over.
fn finished_morning(seed: u64) -> Game<MemoryStorage> {
    let mut game = seeded(seed);
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    while game.ended().is_none() {
        take(&mut game, "pick_up", "Stone");
        take(&mut game, "throw", "Rabbit");
    }
    game
}

fn throw(game: &Game<MemoryStorage>) -> Value {
    game.attribute(id(game, "uugh"), "THROW").unwrap()
}

#[test]
fn what_a_character_earned_carries_into_the_next_chapter() {
    let mut game = (1..)
        .map(finished_morning)
        .find(|g| throw(g) != Value::whole(40))
        .unwrap();
    let earned = throw(&game);
    let uugh = id(&game, "uugh");
    let rabbit = id(&game, "rabbit");
    let stone = id(&game, "stone");

    let report = game.start_scenario(scenario("next_morning")).unwrap();

    assert_eq!(report.chapter, 2);
    assert_eq!(game.world().chapter, 2);
    assert_eq!(game.ended(), None);
    assert_eq!(game.definition().scenario.id, "next_morning");
    assert_eq!(id(&game, "uugh"), uugh, "ids do not change");
    assert_eq!(throw(&game), earned, "the scenario's THROW = 40 is ignored");
    assert_eq!(id(&game, "rabbit"), rabbit, "yesterday's Rabbit stays");
    assert_eq!(id(&game, "stone"), stone, "and so does the Stone");
    assert_eq!(report.new, ["second_rabbit"]);
    assert!(report.carried.contains(&"uugh".to_string()));
    assert!(report.unmentioned.contains(&"rabbit".to_string()));
    assert!(report.gone.contains(&"rule rabbit_bonked".to_string()));
    assert!(id(&game, "second_rabbit").0 > rabbit.0);
    // What a page shows in place of a key: the name of what is new, and of
    // what is carried
    assert_eq!(report.names["second_rabbit"], "Other Rabbit");
    assert_eq!(report.names["uugh"], "Uugh");
}

#[test]
fn the_next_chapter_can_be_played_to_its_end() {
    let mut game = finished_morning(3);
    game.start_scenario(scenario("next_morning")).unwrap();
    assert_eq!(game.player(), Some(id(&game, "uugh")));
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    // Few throws are needed, so running out means the chapter cannot end.
    for _ in 0..20 {
        if game.ended().is_some() {
            break;
        }
        take(&mut game, "pick_up", "Stone");
        take(&mut game, "throw", "Other Rabbit");
    }
    assert!(game.ended().is_some(), "{:?}", game.event_log());
}

#[test]
fn a_seat_goes_where_the_scenario_says_and_keeps_what_it_holds() {
    let mut game = finished_morning(3);
    let uugh = id(&game, "uugh");
    let stone = id(&game, "stone");
    game.edit(
        Edit::Move {
            entity: stone,
            to: uugh,
            holder: Some("hand".into()),
        },
        None,
    )
    .unwrap();
    assert_eq!(
        game.world()
            .entity(uugh)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        id(&game, "outside")
    );
    let report = game.start_scenario(scenario("next_morning")).unwrap();
    assert_eq!(report.moved, ["Uugh moves to Cave"]);
    let world = game.world();
    let cave = id(&game, "cave");
    assert_eq!(
        world
            .entity(uugh)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        cave
    );
    assert_eq!(
        world
            .entity(stone)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        uugh
    );
    assert_eq!(
        world
            .entity(id(&game, "rabbit"))
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        id(&game, "burrow"),
        "what is not a seat stays"
    );
}

#[test]
fn checking_changes_nothing_and_says_what_starting_does() {
    let mut game = finished_morning(3);
    let world = game.world().clone();
    let timeline = game.timeline().unwrap().len();
    let check = game.check_scenario(scenario("next_morning"));
    assert_eq!(game.world(), &world);
    assert_eq!(game.timeline().unwrap().len(), timeline);
    let mut started = game.start_scenario(scenario("next_morning")).unwrap();
    assert!(
        started.event_ran.take().is_some(),
        "only starting runs rules"
    );
    assert_eq!(started, check);
}

#[test]
fn the_timeline_says_what_a_chapter_did() {
    let mut game = finished_morning(3);
    let before = game.timeline().unwrap().len();
    game.start_scenario(scenario("next_morning")).unwrap();
    let entries = &game.timeline().unwrap()[before..];
    let tick = entries[0].tick;
    let entries: Vec<_> = entries.iter().take_while(|e| e.tick == tick).collect();
    let EntryKind::ChapterStarted {
        chapter, scenario, ..
    } = &entries[0].kind
    else {
        panic!("{:?}", entries[0]);
    };
    assert_eq!((*chapter, scenario.as_str()), (2, "next_morning"));
    assert!(entries[1..].iter().all(|e| e.cause == Some(entries[0].id)));
    assert!(entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::EntityCreated { name, .. } if name == "Other Rabbit"
    )));
    assert!(entries.windows(2).all(|w| w[1].id == w[0].id + 1));
    assert_eq!(
        game.event_log()
            .iter()
            .filter(|l| l.contains("Chapter 2"))
            .count(),
        1
    );
}

#[test]
fn a_rabbit_which_ran_away_is_not_there_the_next_morning() {
    let mut game = finished_morning(3);
    assert!(game.ended().unwrap().contains("hungry"), "it ran away");
    let rabbit = id(&game, "rabbit");
    let burrow = id(&game, "burrow");
    let report = game.start_scenario(scenario("next_morning")).unwrap();
    assert!(report.carried.contains(&"burrow".to_string()));
    let location = game.world().entity(rabbit).unwrap().location.as_ref();
    assert_eq!(location.unwrap().parent(), burrow);
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(
        labels.iter().any(|l| l.contains("Other Rabbit")),
        "{labels:?}"
    );
    assert!(
        !labels
            .iter()
            .any(|l| l.contains(" Rabbit") && !l.contains("Other Rabbit")),
        "{labels:?}"
    );
}

#[test]
fn nobody_sees_a_rabbit_calm_down_in_its_burrow() {
    let mut game = finished_morning(3);
    let rabbit = id(&game, "rabbit");
    let startled = game.attribute(rabbit, "STARTLED").unwrap();
    assert_eq!(startled, Value::whole(2));
    game.start_scenario(scenario("next_morning")).unwrap();
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    assert_eq!(
        game.attribute(rabbit, "STARTLED").unwrap(),
        Value::whole(0),
        "it calms down all the same"
    );
    let log = game.event_log();
    let start = log.iter().position(|l| l.contains("Chapter 2")).unwrap();
    assert!(
        !log[start..].iter().any(|l| l.contains("calm down")),
        "{log:?}"
    );
}

#[test]
fn a_bonked_rabbit_cannot_be_hit_or_thrown_at() {
    let mut game = (1..)
        .map(finished_morning)
        .find(|g| g.ended().unwrap().contains("eat"))
        .unwrap();
    game.start_scenario(scenario("next_morning")).unwrap();
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(
        labels.iter().any(|l| l.contains("Other Rabbit")),
        "{labels:?}"
    );
    assert!(
        !labels
            .iter()
            .any(|l| l.contains(" Rabbit") && !l.contains("Other Rabbit")),
        "{labels:?}"
    );
}

#[test]
fn a_chapter_can_start_before_the_scenario_ends() {
    let mut game = seeded(1);
    take(&mut game, "wake_up", "");
    let before = game.timeline().unwrap().len();
    game.start_scenario(scenario("next_morning")).unwrap();
    assert!(game.timeline().unwrap()[before..].iter().any(|e| {
        e.actor == "GM"
            && matches!(
                e.kind,
                EntryKind::Lifecycle {
                    what: Lifecycle::ScenarioEnded
                }
            )
    }));
}

#[test]
fn game_time_and_the_generator_carry_on() {
    let mut game = finished_morning(3);
    let (now, rng) = (game.world().time.now, game.world().rng);
    assert!(now > 0);
    game.start_scenario(scenario("next_morning")).unwrap();
    assert_eq!(game.world().time.now, now + NIGHT, "the night passes");
    assert_eq!(game.world().rng, rng, "and rolled nothing");
}

/// The rounds of the night in Next Morning.
const NIGHT: u64 = 8;

/// Next Morning, as one with a GM who chooses when things happen.
fn next_morning_with_a_gm() -> GameDefinition {
    let mut next = scenario("next_morning");
    next.scenario.gm = GmMode::Manual;
    next
}

fn awake(game: &Game<MemoryStorage>) -> Value {
    game.attribute(id(game, "uugh"), "AWAKE").unwrap()
}

fn says(game: &Game<MemoryStorage>, words: &str) -> usize {
    game.event_log()
        .iter()
        .filter(|l| l.contains(words))
        .count()
}

#[test]
fn uugh_sleeps_through_the_night_and_wakes_up() {
    let mut game = finished_morning(3);
    assert_eq!(awake(&game), Value::Bool(true));

    let report = game.start_scenario(scenario("next_morning")).unwrap();

    assert!(matches!(report.event_ran, Some(Outcome::Accepted { .. })));
    assert!(!report.event_waits);
    assert!(!game.chapter_event_waiting());
    assert_eq!(awake(&game), Value::Bool(false));
    assert_eq!(game.time_request(), None, "the automatic GM let it pass");
    assert_eq!(says(&game, "Night come"), 1);
    assert!(game.actions().iter().all(|o| o.action != "go_to"));
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
}

#[test]
fn what_was_due_overnight_happens_in_the_night() {
    let mut game = finished_morning(3);
    game.start_scenario(scenario("next_morning")).unwrap();
    let now = game.world().time.now;
    assert!(game.world().time.queue.iter().all(|s| s.due > *now));
    let rabbit = id(&game, "rabbit");
    let bonked = game.attribute(rabbit, "BONKED").unwrap() == Value::Bool(true);
    let startled = game.attribute(rabbit, "STARTLED").unwrap();
    assert!(bonked || startled == Value::whole(0), "{startled:?}");
}

#[test]
fn a_gm_chooses_when_the_night_comes() {
    let mut game = finished_morning(3);
    let now = game.world().time.now;

    let report = game.start_scenario(next_morning_with_a_gm()).unwrap();

    assert!(report.event_waits);
    assert_eq!(report.event_ran, None);
    assert!(game.chapter_event_waiting());
    assert_eq!(awake(&game), Value::Bool(true), "the GM has not chosen yet");
    assert_eq!(game.world().time.now, now);

    let ran = game.run_chapter_event().unwrap();

    assert!(matches!(ran, Outcome::Accepted { .. }));
    assert!(!game.chapter_event_waiting());
    assert_eq!(awake(&game), Value::Bool(false));
    assert_eq!(
        game.world().time.now,
        now,
        "and the night still needs a yes"
    );
    assert_eq!(game.time_request().unwrap().amount, NIGHT);
    game.approve_time().unwrap();
    assert_eq!(game.world().time.now, now + NIGHT);
}

#[test]
fn a_chapter_runs_its_start_only_once() {
    let mut game = finished_morning(3);
    game.start_scenario(next_morning_with_a_gm()).unwrap();
    game.run_chapter_event().unwrap();
    assert!(matches!(
        game.run_chapter_event().unwrap(),
        Outcome::Rejected { .. }
    ));
    assert_eq!(says(&game, "Night come"), 1);
}

#[test]
fn restarting_a_chapter_runs_its_start_again() {
    let mut game = finished_morning(3);
    game.start_scenario(scenario("next_morning")).unwrap();
    take(&mut game, "wake_up", "");
    game.restart().unwrap();
    assert_eq!(awake(&game), Value::Bool(false));

    let mut game = finished_morning(3);
    game.start_scenario(next_morning_with_a_gm()).unwrap();
    game.run_chapter_event().unwrap();
    game.restart().unwrap();
    assert!(game.chapter_event_waiting(), "the GM chooses again");
    assert_eq!(awake(&game), Value::Bool(true));
}

#[test]
fn a_library_character_fills_a_seat_with_what_fits() {
    let mut game = seeded_next_morning();
    let uugh = id(&game, "uugh");
    let given = BTreeMap::from([
        ("THROW".to_string(), Value::whole(77)),
        ("MADE_UP".to_string(), Value::whole(1)),
        ("LIF".to_string(), Value::String("lots".into())),
    ]);

    let fit = game.fit_character(uugh, &given, &[]);
    assert_eq!(fit.used.keys().collect::<Vec<_>>(), ["THROW"]);
    assert_eq!(fit.left_out.len(), 2, "{:?}", fit.left_out);
    assert!(fit.left_out.iter().any(|w| w.contains("MADE_UP")));
    assert!(fit.left_out.iter().any(|w| w.contains("LIF")));
    // The GM is told so before accepting
    assert_eq!(
        fit.replaced,
        ["Back to their defaults, as the character has none: Sneak 30 \u{2192} 1"]
    );

    let before = game.world().becomes.clone();
    let filled = game
        .seat_character(uugh, "Grok", &given, &[], None, &[])
        .unwrap();

    assert!(matches!(filled, Outcome::Accepted { .. }));
    assert_eq!(game.name(uugh), "Grok");
    assert_eq!(game.by_key("uugh"), Some(uugh), "the seat keeps its key");
    assert_eq!(throw(&game), Value::whole(77));
    // Grok replaces Uugh whole: what Grok has not is as a new character's,
    // the type's default, and not the scenario's for Uugh, Sneak 30. Life
    // has no default, so the scenario must write one, and Uugh's stays
    assert_eq!(game.attribute(uugh, "SNEAK").unwrap(), Value::whole(1));
    assert_eq!(game.attribute(uugh, "LIF").unwrap(), Value::whole(5));
    assert_eq!(game.attribute(uugh, "STR").unwrap(), Value::whole(3));
    assert_eq!(game.world().becomes, before, "it sets nothing off");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::Renamed { before, after } if before == "Uugh" && after == "Grok"
    )));
}

/// A library character replaces the seat's own whole: what the seat held
/// from a definition goes from the world, and Grok brings his own; a thing
/// of the world's own, which a library could not hold, stays with the seat,
/// as it would when Grok goes back.
#[test]
fn a_library_character_takes_nothing_of_the_seats_own_things() {
    let mut game = seeded_next_morning();
    let uugh = id(&game, "uugh");
    let stone = id(&game, "stone");
    let edit = |game: &mut Game<MemoryStorage>, edit| {
        assert!(matches!(
            game.edit(edit, None),
            Ok(Outcome::Accepted { .. })
        ));
    };
    edit(
        &mut game,
        Edit::Move {
            entity: stone,
            to: uugh,
            holder: Some("hand".into()),
        },
    );
    edit(
        &mut game,
        Edit::Create {
            description: None,
            key: Some("tooth".into()),
            name: "Lucky tooth".into(),
            entity_type: Some("item".into()),
            definition: None,
            location: Some(uugh),
            holder: Some("inventory".into()),
            values: BTreeMap::new(),
        },
    );
    let tooth = id(&game, "tooth");
    let given = [charming_rpg_engine::draft::HeldItem {
        definition: "stone".into(),
        holder: "inventory".into(),
        ..Default::default()
    }];

    let fit = game.fit_character(uugh, &BTreeMap::new(), &given);
    assert!(fit.left_out.is_empty(), "{:?}", fit.left_out);
    assert!(
        fit.replaced
            .contains(&"Uugh's things go: Stone".to_string()),
        "{:?}",
        fit.replaced
    );
    game.seat_character(uugh, "Grok", &BTreeMap::new(), &given, None, &[])
        .unwrap();

    assert_eq!(game.by_key("stone"), None, "Uugh's stone went");
    let held: Vec<(String, Option<String>)> = game
        .world()
        .contents(uugh)
        .map(|e| (game.name(e.id), e.definition.clone()))
        .collect();
    assert_eq!(
        held,
        [
            ("Lucky tooth".to_string(), None),
            ("Stone".to_string(), Some("stone".to_string()))
        ]
    );
    assert_eq!(game.by_key("tooth"), Some(tooth));
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::EntityRemoved { held_by: Some(by), .. } if *by == uugh
    )));
}

#[test]
fn a_seat_keeps_which_library_character_is_in_it() {
    let mut game = seeded_next_morning();
    let uugh = id(&game, "uugh");
    let kept = |g: &Game<MemoryStorage>| g.library_seats().get(&uugh).cloned();
    assert_eq!(kept(&game), None);
    game.seat_library_character(
        uugh,
        "GM",
        "grok-1",
        "Grok",
        &BTreeMap::new(),
        &[],
        None,
        None,
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(kept(&game).as_deref(), Some("grok-1"));
    let seated = game.world().tick;

    // It goes back, said on the Timeline, and the entity stays.
    let released = game.release_library_seat(uugh, "Grok goes back to its library");
    assert!(matches!(released, Ok(Some(Outcome::Accepted { .. }))));
    assert_eq!(kept(&game), None);
    assert_eq!(game.name(uugh), "Grok");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::Edited { reason: Some(r), .. } if r == "Grok goes back to its library"
    )));
    assert!(matches!(game.release_library_seat(uugh, "again"), Ok(None)));

    // An undo puts it back, as the world was.
    assert!(matches!(
        game.undo(seated + 1),
        Ok(Outcome::Accepted { .. })
    ));
    assert_eq!(kept(&game).as_deref(), Some("grok-1"));

    // A character seated by hand is no library's.
    game.seat_character(uugh, "Ook", &BTreeMap::new(), &[], None, &[])
        .unwrap();
    assert_eq!(kept(&game), None);
}

#[test]
fn a_seat_gives_back_what_a_library_can_hold() {
    let mut game = seeded_next_morning();
    let uugh = id(&game, "uugh");
    let given = BTreeMap::from([("THROW".to_string(), Value::whole(40))]);
    game.seat_character(uugh, "Grok", &given, &[], None, &[])
        .unwrap();
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    take(&mut game, "pick_up", "Stone");

    let back = game.returned_character(uugh);

    assert_eq!(back.name, "Grok");
    assert_eq!(back.attributes["THROW"], Value::whole(40));
    assert_eq!(back.system_version, game.definition().system.version);
    // An item from a definition is the server's to keep or leave, by whether
    // the game system has it
    assert_eq!(back.items[0].definition, "stone");
    assert_eq!(back.left_behind, Vec::<String>::new());
    assert_eq!(id(&game, "uugh"), uugh, "and so does the entity");
}

#[test]
fn an_item_keeps_its_own_values_as_it_goes_back_and_comes_in_again() {
    // The engine knows no game: Uugh's stone, with a Bonk of its own
    let mut game = seeded_next_morning();
    let uugh = id(&game, "uugh");
    game.seat_character(uugh, "Grok", &BTreeMap::new(), &[], None, &[])
        .unwrap();
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    take(&mut game, "pick_up", "Stone");
    let stone = game.by_key("stone").unwrap();
    let set = Edit::Set {
        entity: stone,
        attribute: "BONK".into(),
        value: Value::whole(7),
    };
    assert!(matches!(
        game.edit(set, None).unwrap(),
        Outcome::Accepted { .. }
    ));

    let back = game.returned_character(uugh);
    let item = &back.items[0];
    assert_eq!(
        item.values,
        BTreeMap::from([("BONK".into(), Value::whole(7))])
    );
    // Only what differs from a new stone, and nothing which names an entity
    assert_eq!(back.left_behind, Vec::<String>::new());

    // As a library stores it, and into a seat of a world made again
    let stored: Vec<charming_rpg_engine::draft::HeldItem> =
        serde_json::from_str(&serde_json::to_string(&back.items).unwrap()).unwrap();
    let mut game = seeded_next_morning();
    let uugh = id(&game, "uugh");
    game.seat_character(uugh, "Grok", &BTreeMap::new(), &stored, None, &[])
        .unwrap();
    let held = game
        .world()
        .contents(uugh)
        .find(|e| e.definition.as_deref() == Some("stone"));
    let held = held.expect("the stone is held");
    assert_eq!(held.stored["BONK"], Value::whole(7));

    // A value its type has not, or cannot hold, is left out, in words
    let mut odd = stored[0].clone();
    odd.values.insert("NOT_THERE".into(), Value::whole(1));
    odd.values.insert("BONK".into(), Value::Bool(true));
    let fit = game.fit_character(uugh, &BTreeMap::new(), &[odd]);
    assert!(fit.items[0].values.is_empty(), "{:?}", fit.items);
    assert_eq!(fit.left_out.len(), 2, "{:?}", fit.left_out);
}

#[test]
fn a_value_naming_an_entity_is_left_behind() {
    let game = seeded_next_morning();
    let back = game.returned_character(id(&game, "cave"));
    assert!(!back.attributes.contains_key("EXITS"));
    let named = back.left_behind.iter().filter(|w| w.starts_with("EXITS"));
    assert_eq!(named.count(), 1, "{:?}", back.left_behind);
}

#[test]
fn nothing_runs_when_a_scenario_is_played_alone() {
    let game = seeded_next_morning();
    assert!(!game.chapter_event_waiting());
    assert_eq!(game.world().time.now, 0);
    assert_eq!(says(&game, "Night come"), 0);
}

fn seeded_next_morning() -> Game<MemoryStorage> {
    Game::create_seeded(
        scenario("next_morning"),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        1,
    )
    .unwrap()
}

#[test]
fn a_scenario_with_nothing_to_run_leaves_the_gm_nothing_to_do() {
    let mut game = small_world();
    let mut next = game_of(&small_system("1.0.0", ""), SCENARIO);
    next.scenario.gm = GmMode::Manual;
    let report = game.start_scenario(next).unwrap();
    assert!(!report.event_waits);
    assert!(matches!(
        game.run_chapter_event().unwrap(),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn the_timeline_says_who_ran_a_chapters_start() {
    let mut game = finished_morning(3);
    game.start_scenario(next_morning_with_a_gm()).unwrap();
    game.run_chapter_event().unwrap();
    let began = game
        .timeline()
        .unwrap()
        .iter()
        .find(|e| matches!(e.kind, EntryKind::ChapterStarted { .. }))
        .unwrap()
        .id;
    let timeline = game.timeline().unwrap();
    let ran = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::ChapterEvent { chapter: 2 }))
        .unwrap();
    assert_eq!((ran.actor.as_str(), ran.cause), ("GM", Some(began)));
}

#[test]
fn a_seeded_campaign_repeats_exactly() {
    let play = || {
        let mut game = finished_morning(3);
        game.start_scenario(scenario("next_morning")).unwrap();
        take(&mut game, "wake_up", "");
        take(&mut game, "go_to", "Outside");
        game.world().clone()
    };
    assert_eq!(play(), play());
}

#[test]
fn restarting_keeps_earlier_chapters() {
    let mut game = finished_morning(3);
    game.start_scenario(scenario("next_morning")).unwrap();
    let earned = throw(&game);
    let start = game.world().clone();
    take(&mut game, "wake_up", "");
    take(&mut game, "go_to", "Outside");
    game.edit(
        Edit::Set {
            entity: id(&game, "uugh"),
            attribute: "THROW".into(),
            value: Value::whole(99),
        },
        None,
    )
    .unwrap();

    game.restart().unwrap();
    assert_eq!(game.world().chapter, 2);
    assert_eq!(
        throw(&game),
        earned,
        "chapter 1's gain stays, chapter 2's goes"
    );
    assert_eq!(
        game.world().rng,
        start.rng,
        "the same rolls, with a chosen seed"
    );
    assert_eq!(game.world().entities, start.entities);
}

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "VERSION"
}
entity_type "place" {}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 5
  }
  attribute "EXTRA"
}
entity_type "thing" {}
"#;

const SCENARIO: &str = r#"
scenario "one" {
  name   = "One"
  system = s
  player = hero
}
entity "room" {
  type = place
  name = "Room"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = room
}
"#;

fn game_of(system: &str, scenario: &str) -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("s.charmrpg", system), ("c.charmrpg", scenario)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn small_world() -> Game<MemoryStorage> {
    let system = small_system(
        "1.0.0",
        "attribute \"OLD\" {\n type = number\n default = 3\n}",
    );
    Game::create_seeded(
        game_of(&system, SCENARIO),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        1,
    )
    .unwrap()
}

/// The small system at a version, with this in place of `EXTRA`.
fn small_system(version: &str, extra: &str) -> String {
    SYSTEM
        .replace("VERSION", version)
        .replace("attribute \"EXTRA\"", extra)
}

#[test]
fn a_new_attribute_takes_its_default_and_a_gone_one_is_recorded() {
    let mut game = small_world();
    let hero = id(&game, "hero");
    let system = small_system(
        "1.1.0",
        "attribute \"NEW\" {\n type = number\n default = 7\n}",
    );
    let report = game.start_scenario(game_of(&system, SCENARIO)).unwrap();
    assert_eq!(report.added, ["Hero's NEW is added, as 7"]);
    assert_eq!(report.dropped, ["Hero's OLD is dropped, which was 3"]);
    assert_eq!(game.attribute(hero, "NEW").unwrap(), Value::whole(7));
    let attributes = &game.world().entity(hero).unwrap().stored;
    assert!(!attributes.contains_key("OLD"));
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::AttributeChanged { attribute, before, after: Value::Null, .. }
            if attribute == "OLD" && *before == Value::whole(3)
    )));
}

#[test]
fn every_reason_not_to_start_is_given_and_nothing_changes() {
    let mut game = small_world();
    let world = game.world().clone();
    let timeline = game.timeline().unwrap().len();
    // OLD is now text, `hero` is now a thing, and the system is older.
    let system = small_system(
        "0.9.0",
        "attribute \"OLD\" {\n type = string\n default = \"x\"\n}",
    );
    let scenario = SCENARIO.replace("type     = being", "type     = thing");
    let next = game_of(&system, &scenario);
    let problems = game.check_scenario(next.clone()).problems;
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(
        problems[0].contains("uses S 1.0.0, and the server has 0.9.0"),
        "{problems:?}"
    );
    assert!(
        problems[1].contains("`hero` is a being in this world, and a thing"),
        "{problems:?}"
    );
    assert!(problems[2].contains("Hero's OLD is now"), "{problems:?}");
    assert!(matches!(
        game.start_scenario(next),
        Err(GameError::Chapter(_))
    ));
    assert_eq!(game.world(), &world);
    assert_eq!(game.timeline().unwrap().len(), timeline);
}

#[test]
fn a_type_which_has_gone_stops_a_chapter() {
    let game = small_world();
    let system = small_system(
        "1.0.0",
        "attribute \"OLD\" {\n type = number\n default = 3\n}",
    )
    .replace("entity_type \"being\"", "entity_type \"person\"");
    let scenario = SCENARIO
        .replace("type     = being", "type     = person")
        .replace("entity \"hero\"", "entity \"other\"")
        .replace("player = hero", "player = other")
        .replace("name     = \"Hero\"", "name     = \"Other\"");
    let problems = game.check_scenario(game_of(&system, &scenario)).problems;
    assert_eq!(problems, ["Hero is a being, which S does not have."]);
}

#[test]
fn a_custom_item_keeps_its_definition() {
    let mut game = small_world();
    let hero = id(&game, "hero");
    let custom = format!(
        "{SCENARIO}\ndefinition \"sword\" {{\n type = thing\n name = \"Sword\"\n}}\nentity \"blade\" {{\n definition = sword\n location = hero\n}}\n"
    );
    let system = small_system(
        "1.0.0",
        "attribute \"OLD\" {\n type = number\n default = 3\n}",
    );
    game.start_scenario(game_of(&system, &custom)).unwrap();
    let blade = id(&game, "blade");
    let report = game.start_scenario(game_of(&system, SCENARIO)).unwrap();
    assert_eq!(report.definitions_kept, ["sword"]);
    assert_eq!(report.unmentioned, ["blade"]);
    assert_eq!(game.name(blade), "Sword");
    assert_eq!(
        game.world()
            .entity(blade)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        hero
    );
    assert!(game.definition().definition("sword").is_some());
}

#[test]
fn a_world_for_another_game_system_is_refused() {
    let game = small_world();
    let problems = game.check_scenario(scenario("next_morning")).problems;
    assert!(problems[0].contains("This world plays S"), "{problems:?}");
}

#[test]
fn a_chapter_ends_every_play() {
    let mut game = seeded(1);
    let uugh = game.by_key("uugh").unwrap();
    let edit = Edit::Play {
        seat: uugh,
        entity: None,
        lasts: None,
    };
    game.edit(edit, None).unwrap();
    assert_eq!(game.playing(uugh), None);
    game.start_scenario(scenario("next_morning")).unwrap();
    assert_eq!(game.playing(uugh), Some(uugh));
    assert!(game.world().plays.is_empty());
}

/// A restart makes the world again, and the seats the GM added in play are
/// still there, by the key their players hold them by; a chapter's restart
/// too, with the seats it began with (see A seat added in play in docs/engine/seats.md).
#[test]
fn a_seat_added_in_play_is_kept_by_a_restart() {
    let mut game = seeded(1);
    let uugh = id(&game, "uugh");
    let made = Edit::NewSeat {
        name: "Ogg".into(),
        key: None,
    };
    assert!(matches!(
        game.edit(made, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    game.restart().unwrap();
    let ogg = id(&game, "ogg");
    assert_eq!(game.all_seats(), [uugh, ogg]);
    assert_eq!(game.name(ogg), "Ogg");
    assert_eq!(read(&game, "ogg", "STR"), read(&game, "uugh", "STR"));
    // Said on the Timeline, as the GM adding it is
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::SeatChanged {
            change: SeatChange::Add
        }
    )));
    // Again, with nothing to add twice
    game.restart().unwrap();
    assert_eq!(game.all_seats(), [uugh, id(&game, "ogg")]);

    // In a chapter after the first, which began with its own seats
    let mut game = finish_for_chapter(seeded(1));
    game.start_scenario(scenario("next_morning")).unwrap();
    let began = game.all_seats();
    let made = Edit::NewSeat {
        name: "Ugg".into(),
        key: None,
    };
    game.edit(made, None).unwrap();
    game.restart().unwrap();
    let ugg = id(&game, "ugg");
    assert_eq!(game.all_seats().len(), began.len() + 1);
    assert_eq!(game.all_seats().last(), Some(&ugg));
}

/// A seat the GM added in play is kept by the next chapter, after the
/// seats its scenario names, as a carried seat is; one set aside stays so
/// (see Seats in docs/engine/seats.md).
#[test]
fn a_seat_added_in_play_is_kept_by_the_next_chapter() {
    let mut game = seeded(1);
    // A seat added in play, made like the first, Uugh
    let made = Edit::NewSeat {
        name: "Ogg".into(),
        key: None,
    };
    let made = game.edit(made, None).unwrap();
    assert!(matches!(made, Outcome::Accepted { .. }), "{made:?}");
    let (uugh, ogg) = (id(&game, "uugh"), id(&game, "ogg"));
    assert_eq!(read(&game, "ogg", "STR"), read(&game, "uugh", "STR"));
    let aside = Edit::Seat {
        entity: ogg,
        change: SeatChange::Aside,
    };
    assert!(matches!(
        game.edit(aside, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let mut game = finish_for_chapter(game);
    game.start_scenario(scenario("next_morning")).unwrap();
    assert_eq!(game.all_seats(), [uugh, ogg]);
    assert_eq!(game.seats(), [uugh], "Ogg is still set aside");
    assert!(game.world().entity(ogg).unwrap().location.is_none());
}
