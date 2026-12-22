//! Several inputs on an action, several from one input, values as options,
//! and inputs reading those before them (see Several inputs in docs/dsl/actions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{EntityId, Input, Inputs, Value};
use charming_rpg_engine::{ActionOption, Game, Outcome};

mod support;
use support::{field_game, id, read, world};

/// What the engine plays of the game: the shared start, actions of its own,
/// and the shared scenario.
fn game_text() -> String {
    format!(
        "{}{MIDDLE}{}",
        field_game::SYSTEM_START,
        field_game::SCENARIO
    )
}

const MIDDLE: &str = r#"
action "shot" {
  label = "Shoot ${input.target.name}"
  actor = being
  input "target" {
    options = [for e in contents(self.location) : e if e.SIDE == "foe"]
  }
  input "boost" {
    options = [for b in ["sharp"] : b if self.MANA > 3]
    min     = 0
    max     = 1
  }
  effect "set" {
    attribute = self.HOW
    value     = length(input.boost) > 0 ? input.boost[0] : "plain"
  }
}
action "poke" {
  label = "Poke ${input.target.name}"
  actor = being
  input "target" {
    options     = [for e in contents(self.location) : e if e != self]
    option_note = each.SIDE == self.SIDE ? "Ally" : ""
    option_ask  = each.SIDE == self.SIDE ? "${each.name} is your friend. Poke anyway?" : ""
  }
  input "then" {
    options     = [for e in contents(self.location) : e if e != input.target && e != self]
    option_note = each.SIDE == self.SIDE ? "Ally" : null
    option_ask  = each.SIDE == self.SIDE ? "${each.name} is your friend. Poke anyway?" : null
  }
}
action "tidy" {
  label        = "Tidy"
  actor        = being
  housekeeping = true
}
action "whisper" {
  label = "Whisper"
  actor = being
  input "tablet" {
    options = ["slate"]
  }
  input "power" {
    options = [1, 2, 3]
  }
  input "who" {
    options = [for e in contents(self.location) : e if e != self]
    min     = 1
    max     = input.power
  }
}
action "cast_broken_spell" {
  label = "Broken spell"
  actor = being
  when  = [1, 2][5] > 1
}
action "wave" {
  label = "Wave"
  actor = being
}
command "yield" {
  label = "Yield"
  for   = being
  fight = true
}
command "rest" {
  label = "Rest"
  for   = being
  party = true
}
"#;

fn game() -> Game<MemoryStorage> {
    world(&game_text(), 1)
}

fn options(game: &Game<MemoryStorage>, action: &str) -> Vec<ActionOption> {
    let hero = id(game, "hero");
    game.actions_for(hero)
        .into_iter()
        .filter(|o| o.action == action)
        .collect()
}

fn number(n: i64) -> Input {
    Input::Value {
        value: Value::whole(n),
    }
}

fn text(t: &str) -> Input {
    Input::Value {
        value: Value::String(t.into()),
    }
}

fn list(ids: &[EntityId]) -> Input {
    Input::List(ids.iter().map(|i| Input::Entity(*i)).collect())
}

fn inputs(pairs: &[(&str, Input)]) -> Inputs {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

fn take(game: &mut Game<MemoryStorage>, action: &str, given: &Inputs) -> Outcome {
    let hero = id(game, "hero");
    game.submit_as(Some(hero), action, given, Answerer::Player)
        .unwrap()
}

fn refused(outcome: Outcome) -> String {
    match outcome {
        Outcome::Rejected { reason } => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_first_input_lists_the_action_and_the_rest_are_wanted() {
    let game = game();
    let missiles = options(&game, "missile");
    let labels: Vec<&str> = missiles.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Missile (level 1)",
            "Missile (level 2)",
            "Missile (level 3)"
        ]
    );
    assert_eq!(missiles[1].inputs, inputs(&[("level", number(2))]));
    let wanted: Vec<(&String, &str)> = missiles[1]
        .wants
        .iter()
        .map(|(k, w)| (k, w.kind.as_str()))
        .collect();
    assert_eq!(wanted, [(&"darts".to_string(), "choose")]);
    // An input choosing several is wanted, so Bless is listed once.
    let bless = options(&game, "bless");
    assert_eq!(bless.len(), 1);
    assert!(bless[0].inputs.is_empty());
    assert!(bless[0].wants.contains_key("who"));
}

#[test]
fn choosing_gives_the_next_input_and_its_options() {
    let game = game();
    let (hero, goblin, orc) = (id(&game, "hero"), id(&game, "goblin"), id(&game, "orc"));
    let choosing = game
        .choosing(
            hero,
            "missile",
            &inputs(&[("level", number(2))]),
            Answerer::Player,
        )
        .unwrap();
    assert_eq!(choosing.label, "Missile (level 2)");
    assert_eq!(choosing.unavailable, None);
    let next = choosing.next.unwrap();
    assert_eq!(next.name, "darts");
    assert_eq!(next.kind, "choose");
    assert_eq!(next.label, "Where do the darts go?");
    assert_eq!(next.count, Some(3));
    assert!(next.repeat);
    let offered: Vec<(&str, &Input)> = next
        .options
        .iter()
        .map(|o| (o.label.as_str(), &o.input))
        .collect();
    assert_eq!(
        offered,
        [
            ("Goblin", &Input::Entity(goblin)),
            ("Orc", &Input::Entity(orc))
        ]
    );
    // Once everything is chosen, nothing is next.
    let done = game
        .choosing(
            hero,
            "missile",
            &inputs(&[("level", number(1)), ("darts", list(&[orc, orc]))]),
            Answerer::Player,
        )
        .unwrap();
    assert_eq!(done.next, None);
    assert_eq!(done.unavailable, None);
}

#[test]
fn an_option_has_its_note_and_one_which_says_nothing_has_none() {
    let game = game();
    let (hero, goblin, ally) = (id(&game, "hero"), id(&game, "goblin"), id(&game, "ally"));
    // The first input lists the action, so each listing has its note.
    let pokes: Vec<(String, Option<String>)> = options(&game, "poke")
        .into_iter()
        .map(|o| (o.label, o.note))
        .collect();
    assert_eq!(
        pokes,
        [
            ("Poke Goblin".to_string(), None),
            ("Poke Orc".to_string(), None),
            ("Poke Ally".to_string(), Some("Ally".to_string())),
        ]
    );
    let next = game
        .choosing(
            hero,
            "poke",
            &inputs(&[("target", Input::Entity(goblin))]),
            Answerer::Player,
        )
        .unwrap()
        .next
        .unwrap();
    let notes: Vec<(&str, Option<&str>)> = next
        .options
        .iter()
        .map(|o| (o.label.as_str(), o.note.as_deref()))
        .collect();
    assert_eq!(notes, [("Orc", None), ("Ally", Some("Ally"))]);
    assert_eq!(next.options[1].input, Input::Entity(ally));
}

#[test]
fn an_input_reads_the_one_before_it() {
    let game = game();
    let (hero, goblin, orc) = (id(&game, "hero"), id(&game, "goblin"), id(&game, "orc"));
    let ways = |target: EntityId| -> Vec<String> {
        let given = inputs(&[("target", Input::Entity(target))]);
        let next = game
            .choosing(hero, "aim", &given, Answerer::Player)
            .unwrap()
            .next
            .unwrap();
        next.options.into_iter().map(|o| o.label).collect()
    };
    assert_eq!(ways(goblin), ["hard", "soft"]);
    assert_eq!(ways(orc), ["soft"]);
}

#[test]
fn several_from_one_input_with_repeats_in_the_order_of_the_options() {
    let mut game = game();
    let (goblin, orc) = (id(&game, "goblin"), id(&game, "orc"));
    let given = inputs(&[
        ("level", number(2)),
        ("darts", list(&[orc, goblin, goblin])),
    ]);
    let outcome = take(&mut game, "missile", &given);
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "goblin", "HP"), Value::whole(8));
    assert_eq!(read(&game, "orc", "HP"), Value::whole(2));
    assert_eq!(read(&game, "hero", "MANA"), Value::whole(1));
    // Recorded in the order of the options, however it was given.
    let recorded = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Action { action, inputs } if action == "missile" => Some(inputs.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        recorded,
        inputs(&[
            ("level", number(2)),
            ("darts", list(&[goblin, goblin, orc]))
        ])
    );
}

#[test]
fn a_choice_which_does_not_fit_is_refused_and_recorded() {
    let mut game = game();
    let (goblin, orc, ally) = (id(&game, "goblin"), id(&game, "orc"), id(&game, "ally"));
    let short = inputs(&[("level", number(2)), ("darts", list(&[goblin, orc]))]);
    assert_eq!(
        refused(take(&mut game, "missile", &short)),
        "Choose 3 for darts, not 2."
    );
    let wrong = inputs(&[("level", number(1)), ("darts", list(&[goblin, ally]))]);
    assert_eq!(
        refused(take(&mut game, "missile", &wrong)),
        "That cannot be chosen for darts."
    );
    let twice = inputs(&[("who", list(&[ally, ally]))]);
    assert_eq!(
        refused(take(&mut game, "bless", &twice)),
        "Each can be chosen only once for who."
    );
    let none = inputs(&[("level", number(1))]);
    assert_eq!(
        refused(take(&mut game, "missile", &none)),
        "Choose darts first."
    );
    let rejected = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::RejectedAction { .. }))
        .count();
    assert_eq!(rejected, 4);
    assert_eq!(read(&game, "goblin", "HP"), Value::whole(10));
}

#[test]
fn up_to_a_number_takes_fewer() {
    let mut game = game();
    let (hero, ally) = (id(&game, "hero"), id(&game, "ally"));
    let next = game
        .choosing(hero, "bless", &BTreeMap::new(), Answerer::Player)
        .unwrap()
        .next
        .unwrap();
    assert_eq!((next.min, next.max, next.count), (Some(1), Some(2), None));
    let outcome = take(&mut game, "bless", &inputs(&[("who", list(&[ally]))]));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "ally", "BLESSED"), Value::Bool(true));
    assert_eq!(read(&game, "hero", "BLESSED"), Value::Bool(false));
}

#[test]
fn a_requirement_waits_for_the_inputs_it_reads() {
    let mut game = game();
    let goblin = id(&game, "goblin");
    // Listed with `how` not chosen: the requirement reading it waits.
    let aim = options(&game, "aim");
    assert_eq!(aim[0].label, "Aim at Goblin");
    assert_eq!(aim[0].unavailable, None);
    let hard = inputs(&[
        ("target", Input::Entity(goblin)),
        (
            "how",
            Input::Value {
                value: Value::String("hard".into()),
            },
        ),
    ]);
    assert_eq!(
        refused(take(&mut game, "aim", &hard)),
        "Too tired to aim hard"
    );
    let soft = inputs(&[
        ("target", Input::Entity(goblin)),
        (
            "how",
            Input::Value {
                value: Value::String("soft".into()),
            },
        ),
    ]);
    let outcome = take(&mut game, "aim", &soft);
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "hero", "HOW"), Value::String("soft".into()));
}

#[test]
fn a_cost_reading_an_input_waits_and_is_judged_when_taken() {
    let mut game = game();
    let goblin = id(&game, "goblin");
    let given = inputs(&[("level", number(3)), ("darts", list(&[goblin; 4]))]);
    let outcome = take(&mut game, "missile", &given);
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "hero", "MANA"), Value::whole(0));
    // Nothing is left to pay for any level, so none is offered.
    assert!(options(&game, "missile").is_empty());
}

#[test]
fn too_few_options_lists_the_action_unavailable() {
    let game = game();
    let volley = &options(&game, "volley")[0];
    assert_eq!(volley.unavailable.as_deref(), Some("Needs 3 for at, has 2"));
    let rally = &options(&game, "rally")[0];
    assert_eq!(
        rally.unavailable.as_deref(),
        Some("Nothing to choose for who")
    );
    // Repeats can make up the number, so three darts at two foes will do.
    assert!(
        options(&game, "missile")
            .iter()
            .all(|o| o.unavailable.is_none())
    );
}

#[test]
fn an_input_which_may_be_empty_is_asked_only_with_something_to_choose() {
    let mut game = game();
    let (hero, goblin) = (id(&game, "hero"), id(&game, "goblin"));
    let at = inputs(&[("target", Input::Entity(goblin))]);
    // Nothing to boost with: not wanted, not asked, and empty
    let shots = options(&game, "shot");
    assert!(shots.iter().all(|o| o.wants.is_empty()), "{shots:?}");
    let choosing = game.choosing(hero, "shot", &at, Answerer::Player).unwrap();
    assert_eq!(choosing.next, None);
    let shot = take(&mut game, "shot", &at);
    assert!(matches!(shot, Outcome::Accepted { .. }), "{shot:?}");
    assert_eq!(read(&game, "hero", "HOW"), Value::String("plain".into()));
    // With something to choose, it is asked, and may still be left empty
    let mana = charming_rpg_engine::world::Edit::Set {
        entity: hero,
        attribute: "MANA".into(),
        value: Value::whole(5),
    };
    game.edit(mana, None).unwrap();
    assert!(
        options(&game, "shot")
            .iter()
            .all(|o| o.wants.contains_key("boost"))
    );
    let next = game
        .choosing(hero, "shot", &at, Answerer::Player)
        .unwrap()
        .next
        .unwrap();
    assert_eq!(
        (next.name.as_str(), next.min, next.max),
        ("boost", Some(0), Some(1))
    );
    let shot = take(&mut game, "shot", &at);
    assert!(matches!(shot, Outcome::Accepted { .. }), "{shot:?}");
    assert_eq!(read(&game, "hero", "HOW"), Value::String("plain".into()));
    let sharp = inputs(&[
        ("target", Input::Entity(goblin)),
        (
            "boost",
            Input::List(vec![Input::Value {
                value: Value::String("sharp".into()),
            }]),
        ),
    ]);
    assert!(matches!(
        take(&mut game, "shot", &sharp),
        Outcome::Accepted { .. }
    ));
    assert_eq!(read(&game, "hero", "HOW"), Value::String("sharp".into()));
}

#[test]
fn an_option_has_its_question_and_one_which_asks_nothing_has_none() {
    let game = game();
    let (hero, goblin) = (id(&game, "hero"), id(&game, "goblin"));
    let pokes: Vec<(String, Option<String>)> = options(&game, "poke")
        .into_iter()
        .map(|o| (o.label, o.ask))
        .collect();
    assert_eq!(
        pokes,
        [
            ("Poke Goblin".to_string(), None),
            ("Poke Orc".to_string(), None),
            (
                "Poke Ally".to_string(),
                Some("Ally is your friend. Poke anyway?".to_string())
            ),
        ]
    );
    // The same asked in a dialog, for an input chosen after the first
    let next = game
        .choosing(
            hero,
            "poke",
            &inputs(&[("target", Input::Entity(goblin))]),
            Answerer::Player,
        )
        .unwrap()
        .next
        .unwrap();
    let asks: Vec<Option<&str>> = next.options.iter().map(|o| o.ask.as_deref()).collect();
    assert_eq!(asks, [None, Some("Ally is your friend. Poke anyway?")]);
}

#[test]
fn an_action_is_housekeeping_where_the_game_says_so_and_a_command_is_for_a_fight() {
    let game = game();
    assert!(options(&game, "tidy").iter().all(|o| o.housekeeping));
    assert!(!options(&game, "tidy").is_empty());
    assert!(options(&game, "wave").iter().all(|o| !o.housekeeping));
    assert!(!options(&game, "wave").is_empty());
    let commands = game.commands();
    let flags: Vec<(&str, bool, bool)> = commands
        .iter()
        .map(|c| (c.command.as_str(), c.fight, c.party))
        .collect();
    assert!(flags.contains(&("yield", true, false)), "{flags:?}");
    assert!(flags.contains(&("rest", false, true)), "{flags:?}");
}

#[test]
fn an_inputs_bounds_wait_for_the_inputs_they_read() {
    // `max` reads `power`, which is chosen after the listing input, so while
    // listing the actions it is not known: the action is offered.
    let mut game = game();
    let whispers = options(&game, "whisper");
    assert_eq!(whispers.len(), 1);
    assert!(
        whispers.iter().all(|o| o.unavailable.is_none()),
        "{whispers:?}"
    );
    let (goblin, orc) = (id(&game, "goblin"), id(&game, "orc"));
    let two = inputs(&[
        ("tablet", text("slate")),
        ("power", number(2)),
        ("who", list(&[goblin, orc])),
    ]);
    assert!(matches!(
        take(&mut game, "whisper", &two),
        Outcome::Accepted { .. }
    ));
    let one = inputs(&[
        ("tablet", text("slate")),
        ("power", number(1)),
        ("who", list(&[goblin, orc])),
    ]);
    assert!(refused(take(&mut game, "whisper", &one)).contains("at most 1"));
}

#[test]
fn an_error_in_an_action_is_the_gms_to_read_and_a_player_is_told_to_ask() {
    let game = game();
    let mut broken = options(&game, "cast_broken_spell");
    assert_eq!(broken.len(), 1);
    // Called by its name, not its id; the reason names the file and line
    assert_eq!(broken[0].label, "Cast broken spell");
    let reason = broken[0].unavailable.clone().unwrap();
    assert!(
        reason.starts_with("Error: ") && reason.contains(".charmrpg"),
        "{reason}"
    );
    game.hide_errors_from_player(&mut broken);
    assert_eq!(
        broken[0].unavailable.as_deref(),
        Some("cannot be taken now: the game has an error; tell the GM")
    );
    // What is unavailable for a reason of the game's own is left as it is
    let mut rally = options(&game, "rally");
    game.hide_errors_from_player(&mut rally);
    assert_eq!(
        rally[0].unavailable.as_deref(),
        Some("Nothing to choose for who")
    );
}
