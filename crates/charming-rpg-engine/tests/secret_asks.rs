//! Secret asks and commands: the GM runs one secretly, nobody is asked, no
//! seat is offered a reaction, and what it worked out is the GM's alone,
//! while what it changed is seen as ever (see Secret rolls in docs/engine/visibility.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "TRIED" {
    type    = string
    default = ""
  }
  attribute "WET" {
    type    = number
    default = 0
    logged  = true
  }
  attribute "HOW" {
    type    = string
    default = ""
  }
}

roll_tag "watched" {}

ask "spot" {
  label    = "Spot"
  for      = being
  question = "What do you notice?"
  secret   = true

  input "with" {
    options = ["Eyes", "Ears"]
  }

  roll "spot" {
    dice     = "1d20"
    tags     = [roll_tag.watched]
    succeeds = this.total >= 10
  }

  message = "${self.name} looks with ${input.with}."

  effect "set" {
    attribute = self.TRIED
    value     = input.with
  }

  result {
    seen = roll.spot.succeeded
  }

  together {
    message = "Asked: ${join([for a in answers : a.asked.name], ", ")}."
  }
}

ask "glance" {
  label    = "Glance"
  for      = being
  question = "Glance about"

  roll "glance" {
    dice = "1d20"
  }

  message = "${self.name} glances: ${roll.glance.total}."
}

command "soak" {
  label = "Soak"
  for   = being

  roll "soak" {
    dice = "1d20"
    tags = [roll_tag.watched]
  }

  message = "${self.name} is soaked on a ${roll.soak.total}."

  effect "change" {
    attribute = self.WET
    by        = 1
  }
}

# Offered to the one who rolled, which a seat plays
reaction "steady" {
  actor = being
  on    = engine.roll_resolved
  rolls = [watched]
  when  = trigger.roll.roller == self
  label = "Steady yourself?"

  effect "set" {
    attribute = self.HOW
    value     = "steady"
  }
}

# Taken by the rules for one nobody plays
reaction "watch" {
  actor    = being
  on       = engine.roll_resolved
  rolls    = [watched]
  when     = trigger.roll.roller != self
  unplayed = true
  label    = "Watch?"
  message  = "${self.name} watches."

  effect "set" {
    attribute = self.HOW
    value     = "watched"
  }
}

scenario "t" {
  name    = "T"
  system  = s
  players = [ann, bob]
}
entity "deck" {
  type = place
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = deck
}
entity "bob" {
  type     = being
  name     = "Bob"
  location = deck
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = deck
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn with(what: &str) -> Inputs {
    Inputs::from([(
        "with".to_string(),
        Input::Value {
            value: Value::String(what.into()),
        },
    )])
}

fn read(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> Value {
    game.attribute(who, attribute).unwrap()
}

/// What a player is told of the world: their Event Log, and the numbers of
/// the tick and the last entry.
fn told(game: &Game<MemoryStorage>, viewer: Viewer) -> (Vec<String>, u64, u64) {
    let summary = game.summary_as(viewer);
    (
        game.event_log_after_for(0, viewer),
        summary.tick,
        summary.last_entry,
    )
}

#[test]
fn a_secret_ask_is_answered_at_once_and_nobody_is_asked() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let chosen = BTreeMap::from([(ann, with("Ears"))]);
    accepted(
        game.ask_secretly("spot", &[ann, bob], BTreeMap::new(), &chosen)
            .unwrap(),
    );

    // Nobody waits: Ann's inputs are the GM's, and Bob's the first options.
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
    assert_eq!(read(&game, ann, "TRIED"), Value::String("Ears".into()));
    assert_eq!(read(&game, bob, "TRIED"), Value::String("Eyes".into()));
    let by: Vec<(Option<EntityId>, Answerer)> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match e.kind {
            EntryKind::AskAnswered { by, .. } => Some((e.target, by)),
            _ => None,
        })
        .collect();
    assert_eq!(
        by,
        [(Some(ann), Answerer::Gm), (Some(bob), Answerer::Rules)]
    );

    // `together` ran, as nobody was left to answer, and the GM reads it.
    let gm = game.event_log_after_for(0, Viewer::gm(None));
    assert!(gm.iter().any(|l| l == "Asked: Ann, Bob."), "{gm:?}");
    assert!(gm.iter().any(|l| l == "Ann looks with Ears."), "{gm:?}");

    // Ann reads none of it.
    let anns = game.event_log_after_for(0, Viewer::player(Some(ann)));
    assert!(
        !anns
            .iter()
            .any(|l| l.contains("Asked") || l.contains("looks") || l.contains("asks")),
        "{anns:?}"
    );
}

#[test]
fn the_gms_inputs_for_a_secret_ask_are_checked_before_anything_runs() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let before = game.timeline().unwrap().len();
    let wrong = BTreeMap::from([(ann, with("Nose"))]);
    rejected(
        game.ask_secretly("spot", &[ann], BTreeMap::new(), &wrong)
            .unwrap(),
    );
    let elsewhere = BTreeMap::from([(bob, with("Eyes"))]);
    let outcome = game
        .ask_secretly("spot", &[ann], BTreeMap::new(), &elsewhere)
        .unwrap();
    assert_eq!(
        outcome,
        Outcome::Rejected {
            reason: "Spot is not asked of Bob.".into()
        }
    );
    assert_eq!(game.timeline().unwrap().len(), before);
}

#[test]
fn a_secret_ask_which_changes_nothing_tells_a_player_nothing() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(game.ask("glance", &[bob], BTreeMap::new()).unwrap());
    let player = Viewer::player(Some(ann));
    let before = told(&game, player);
    let gm_before = told(&game, Viewer::gm(None));

    accepted(
        game.ask_secretly("glance", &[ann, bob], BTreeMap::new(), &BTreeMap::new())
            .unwrap(),
    );
    assert_eq!(told(&game, player), before);
    assert!(game.open_asks(player).is_empty());

    // The GM is told all of it.
    let gm = told(&game, Viewer::gm(None));
    assert!(gm.1 > gm_before.1 && gm.2 > gm_before.2);
    assert!(
        gm.0.iter().any(|l| l.starts_with("Ann glances: ")),
        "{:?}",
        gm.0
    );
    let timeline = game.timeline().unwrap();
    let last = timeline.last().unwrap();
    assert!(game.secret_entry(last.id));
    assert!(
        game.timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Asked { secret: true, .. }))
    );

    // What came after is numbered for the player as if it had not happened.
    accepted(game.ask("glance", &[bob], BTreeMap::new()).unwrap());
    let after = told(&game, player);
    assert_eq!(after.1, before.1 + 1);
}

#[test]
fn a_secret_command_offers_no_seat_a_reaction() {
    // Run openly, Ann is offered a reaction to her roll.
    let mut open = game();
    let ann = id(&open, "ann");
    let outcome = open.run_command("soak", &[ann], BTreeMap::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");

    // Run secretly, she is not, and the rules still take the goblin's.
    let mut game = game();
    let [ann, goblin] = ["ann", "goblin"].map(|k| id(&game, k));
    accepted(
        game.run_command_secretly("soak", &[ann], BTreeMap::new())
            .unwrap(),
    );
    assert_eq!(read(&game, ann, "HOW"), Value::String("".into()));
    assert_eq!(read(&game, goblin, "HOW"), Value::String("watched".into()));
    let timeline = game.timeline().unwrap();
    let reaction = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Reaction { .. }))
        .unwrap();
    assert!(game.secret_entry(reaction.id), "{reaction:?}");
    let gm = game.event_log_after_for(0, Viewer::gm(None));
    assert!(gm.iter().any(|l| l == "Goblin watches."), "{gm:?}");
}

#[test]
fn what_a_secret_command_changed_is_seen_and_said_to_be_the_gms() {
    let mut game = game();
    let ann = id(&game, "ann");
    accepted(
        game.run_command_secretly("soak", &[ann], BTreeMap::new())
            .unwrap(),
    );
    assert_eq!(read(&game, ann, "WET"), Value::whole(1));
    let player = Viewer::player(Some(ann));

    // The change is in her Event Log, and the roll and message are not.
    let log = game.event_log_after_for(0, player);
    assert!(
        log.iter().any(|l| l == "Ann's WET went from 0 to 1."),
        "{log:?}"
    );
    assert!(!log.iter().any(|l| l.contains("soaked")), "{log:?}");
    let gm = game.event_log_after_for(0, Viewer::gm(None));
    assert!(gm.iter().any(|l| l.contains("is soaked on a")), "{gm:?}");

    // Explain says the GM changed it, and no more.
    let history = game.history(ann, "WET", player, None).unwrap();
    assert_eq!(history.changes[0].cause, "the GM");
    let history = game.history(ann, "WET", Viewer::gm(None), None).unwrap();
    assert_eq!(history.changes[0].cause, "Soak, by the GM");
}

#[test]
fn undoing_a_secret_command_is_not_said_to_a_player() {
    let mut game = game();
    let ann = id(&game, "ann");
    let tick = game.world().tick + 1;
    accepted(
        game.run_command_secretly("soak", &[ann], BTreeMap::new())
            .unwrap(),
    );
    accepted(game.undo(tick).unwrap());
    assert_eq!(read(&game, ann, "WET"), Value::whole(0));
    let gm = game.event_log_after_for(0, Viewer::gm(None));
    assert!(
        gm.iter().any(|l| l == "(The GM undid Soak, by the GM.)"),
        "{gm:?}"
    );
    let log = game.event_log_after_for(0, Viewer::player(Some(ann)));
    assert!(!log.iter().any(|l| l.contains("undid")), "{log:?}");
}

#[test]
fn undoing_a_secret_ask_which_changed_nothing_is_unseen() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let player = Viewer::player(Some(ann));
    let before = told(&game, player);
    let tick = game.world().tick + 1;
    accepted(
        game.ask_secretly("glance", &[ann, bob], BTreeMap::new(), &BTreeMap::new())
            .unwrap(),
    );
    accepted(game.undo(tick).unwrap());
    let timeline = game.timeline().unwrap();
    let undone = timeline.last().unwrap();
    assert!(
        matches!(undone.kind, EntryKind::Undone { .. }),
        "{undone:?}"
    );
    assert!(game.secret_entry(undone.id), "{undone:?}");
    assert_eq!(told(&game, player), before);

    // An undo of what a player saw change is theirs to know of.
    let tick = game.world().tick + 1;
    accepted(
        game.run_command_secretly("soak", &[ann], BTreeMap::new())
            .unwrap(),
    );
    accepted(game.undo(tick).unwrap());
    let timeline = game.timeline().unwrap();
    let undone = timeline.last().unwrap();
    assert!(!game.secret_entry(undone.id), "{undone:?}");
}
