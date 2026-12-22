//! The `create` effect: the rules making entities in play (see Decks and making entities in docs/engine/decks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::BlockKind;
use charming_rpg_engine::eval::Eval;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, act_on, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "card" {
  attribute "POWER" {
    type    = number
    default = 1
  }
  attribute "MARKED" {
    type    = bool
    default = false
  }
  derived "LEAP" {
    value = is_a(self, definition.leap)
  }
}
entity_type "person" {
  attribute "SHOP" {
    type    = definition(card)
    default = definition.leap
  }
  attribute "PICK" {
    type    = definition
    default = definition.visitor
  }
  attribute "MADE" {
    type    = number
    default = 0
  }
  container "deck" {
    holds   = card
    ordered = true
  }
  container "hand" {
    holds    = card
    capacity = 1
  }
  container "people" {
    holds = person
  }
}
entity_type "room" {
}
definition "leap" {
  type  = card
  name  = "Leap"
  POWER = 2
}
definition "visitor" {
  type = person
  name = "Visitor"
}
event "card_made" {
  param "by" {}
}
event "again" {
}
action "buy" {
  label = "Buy"
  actor = person
  effect "create" {
    definition = definition.leap
    to         = self.deck
  }
}
action "buy_chosen" {
  label = "Buy what the shop has"
  actor = person
  effect "create" {
    definition = self.SHOP
    to         = self.deck
  }
}
action "buy_strong" {
  label = "Buy a strong one"
  actor = person
  effect "create" {
    definition = definition.leap
    to         = self.deck
    then       = card_made
    values {
      POWER = self.MADE + 5
    }
    args {
      by = self
    }
  }
}
action "into_hand" {
  label = "Buy into the hand"
  actor = person
  effect "create" {
    definition = definition.leap
    to         = self.hand
  }
}
action "on_the_floor" {
  label = "Leave one here"
  actor = person
  effect "create" {
    definition = definition.leap
    to         = self.location
  }
}
action "wrong_holder" {
  label = "A person in a deck"
  actor = person
  effect "create" {
    definition = self.PICK
    to         = self.deck
  }
}
action "no_such" {
  label = "From nothing"
  actor = person
  effect "create" {
    definition = ["nothing"][0]
    to         = self.deck
  }
}
action "runaway" {
  label = "Runaway"
  actor = person
  effect "emit" {
    event = again
  }
}
rule "marked" {
  applies_to = card
  on         = event.card_made
  effect "set" {
    attribute = self.MARKED
    value     = true
  }
  effect "change" {
    attribute = trigger.by.MADE
    by        = 1
  }
}
rule "fifty_times" {
  on = event.again
  effect "create" {
    definition = definition.leap
    to         = entity.hall
    then       = again
  }
}
# Which to make, chosen by its definition's name (see Zones in docs/dsl/maps.md)
action "make_one" {
  label = "Make ${input.what.name}"
  actor = person
  input "what" {
    options      = [definition.leap, definition.visitor]
    option_label = "${each.name}"
  }
}
scenario "shop" {
  name   = "Shop"
  system = s
  player = ann
}
entity "hall" {
  type = room
  name = "Hall"
}
entity "ann" {
  type     = person
  name     = "Ann"
  location = hall
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn deck(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let eval = Eval::new(game.definition(), game.world());
    let Value::List(items) = eval.attribute(None, id(game, "ann"), "deck").unwrap() else {
        panic!("no deck")
    };
    let ids = items.into_iter().map(|v| match v {
        Value::Entity(id) => id,
        other => panic!("{other:?}"),
    });
    ids.collect()
}

fn read(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> Value {
    let eval = Eval::new(game.definition(), game.world());
    eval.attribute(None, who, attribute).unwrap()
}

#[test]
fn a_new_card_comes_from_its_definition_and_goes_to_the_bottom() {
    let mut game = game();
    act(&mut game, "buy");
    act(&mut game, "buy");
    let cards = deck(&game);
    assert_eq!(cards.len(), 2);
    assert!(cards[0] < cards[1]);
    assert_eq!(read(&game, cards[0], "POWER"), Value::whole(2));
    assert_eq!(game.name(cards[0]), "Leap");
    assert_eq!(game.world().entity(cards[0]).unwrap().key, None);
}

#[test]
fn the_definition_can_be_worked_out() {
    let mut game = game();
    act(&mut game, "buy_chosen");
    assert_eq!(deck(&game).len(), 1);
}

#[test]
fn values_replace_the_definitions_and_then_finds_the_new_entity() {
    let mut game = game();
    act(&mut game, "buy_strong");
    let card = deck(&game)[0];
    assert_eq!(read(&game, card, "POWER"), Value::whole(5));
    assert_eq!(read(&game, card, "MARKED"), Value::Bool(true));
    assert_eq!(read(&game, id(&game, "ann"), "MADE"), Value::whole(1));
}

#[test]
fn it_is_on_the_timeline_with_what_it_came_from_and_what_made_it() {
    let mut game = game();
    act(&mut game, "buy_strong");
    let card = deck(&game)[0];
    let entries = game.timeline_after(0).unwrap();
    let created = entries
        .iter()
        .find(|e| e.target == Some(card) && e.kind.name() == "entity created")
        .unwrap();
    let EntryKind::EntityCreated {
        name,
        definition,
        values,
    } = &created.kind
    else {
        panic!()
    };
    assert_eq!(name, "Leap");
    assert_eq!(definition.as_deref(), Some("leap"));
    assert_eq!(values["POWER"], Value::whole(5));
    assert_ne!(created.actor, "GM");
    assert!(created.cause.is_some());
    assert!(game.entry_text(created, false).contains("from leap"));
    let moved = entries.iter().filter(|e| e.kind.name() == "moved");
    assert_eq!(moved.count(), 1);
}

#[test]
fn it_can_go_to_a_place() {
    let mut game = game();
    act(&mut game, "on_the_floor");
    let hall = id(&game, "hall");
    assert_eq!(game.world().contents(hall).count(), 2);
}

#[test]
fn what_stops_a_move_stops_a_create_and_nothing_is_left_behind() {
    let mut game = game();
    act(&mut game, "into_hand");
    let before = game.world().entities.len();
    let outcome = act(&mut game, "into_hand");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("holds at most 1"), "{reason}");
    assert_eq!(game.world().entities.len(), before);
    let outcome = act(&mut game, "wrong_holder");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("holds card entities"), "{reason}");
    assert_eq!(game.world().entities.len(), before);
}

#[test]
fn text_where_a_definition_goes_halts_the_tick() {
    // Only through something whose type is not known until the game runs, as
    // a definition is a value of its own, never its name as text (see
    // References to blocks in docs/dsl/language-rules.md).
    let mut game = game();
    let outcome = act(&mut game, "no_such");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(
        reason.contains("`definition` needs a definition, but this is text"),
        "{reason}"
    );
}

#[test]
fn new_entities_are_numbered_the_same_every_run() {
    let run = || {
        let mut game = game();
        act(&mut game, "buy");
        act(&mut game, "buy");
        deck(&game)
    };
    assert_eq!(run(), run());
}

#[test]
fn rules_which_go_on_creating_are_stopped() {
    let mut game = game();
    let before = game.world().entities.len();
    let outcome = act(&mut game, "runaway");
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(game.world().entities.len(), before);
}

#[test]
fn one_tick_can_only_make_so_many() {
    let one = "effect \"create\" {\n definition = definition.leap\n to = self.deck\n}\n";
    let text = format!(
        "{GAME}action \"flood\" {{\n label = \"Flood\"\n actor = person\n{}}}\n",
        one.repeat(1001)
    );
    let mut game = world(&text, 1);
    let outcome = act(&mut game, "flood");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("1000 entities"), "{reason}");
}

#[test]
fn an_emit_reaches_each_of_its_targets_in_turn() {
    let text = format!(
        "{GAME}event \"poked\" {{}}\nrule \"poked\" {{\n applies_to = person\n on = poked\n effect \"change\" {{\n attribute = self.MADE\n by = 1\n }}\n}}\naction \"poke_all\" {{\n label = \"Poke\"\n actor = person\n effect \"emit\" {{\n event = poked\n targets = [self, self]\n }}\n}}\n"
    );
    let mut game = world(&text, 1);
    act(&mut game, "poke_all");
    assert_eq!(read(&game, id(&game, "ann"), "MADE"), Value::whole(2));
}

#[test]
fn remove_takes_an_entity_out_and_refuses_what_something_refers_to() {
    let text = format!(
        "{GAME}action \"bin\" {{\n label = \"Bin\"\n actor = person\n effect \"remove\" {{\n entity = self.deck[0]\n }}\n}}\naction \"bin_room\" {{\n label = \"Bin the room\"\n actor = person\n effect \"remove\" {{\n entity = self.location\n }}\n}}\n"
    );
    let mut game = world(&text, 1);
    act(&mut game, "buy");
    act(&mut game, "buy");
    let (first, second) = (deck(&game)[0], deck(&game)[1]);
    act(&mut game, "bin");
    assert_eq!(deck(&game), vec![second]);
    assert!(game.world().entity(first).is_none());
    assert!(!game.world().places.contains_key(&first));
    let timeline = game.timeline_after(0).unwrap();
    let removed = timeline.iter().find(|e| e.kind.name() == "entity removed");
    assert_ne!(removed.unwrap().actor, "GM");
    let outcome = act(&mut game, "bin_room");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("holds"), "{reason}");
}

/// What an action took, and then removed, is still named by its entry's
/// inputs, as it was named, not "ERROR".
#[test]
fn an_entity_since_removed_is_named_in_the_inputs_of_the_entry_which_used_it() {
    let text = format!(
        "{GAME}action \"eat\" {{\n label = \"Eat ${{input.card.name}}\"\n actor = person\n input \"card\" {{\n options = self.deck\n }}\n effect \"remove\" {{\n entity = input.card\n }}\n}}\n"
    );
    let mut game = world(&text, 1);
    act(&mut game, "buy");
    let card = deck(&game)[0];
    act_on(&mut game, "eat", "Eat");
    assert!(game.world().entity(card).is_none());
    let entries = game.timeline_after(0).unwrap();
    let eaten = entries
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == "eat"))
        .unwrap();
    let said = game.entry_text(eaten, false);
    assert!(said.contains("card=Leap"), "{said}");
    assert!(!said.contains("ERROR"), "{said}");
    assert_eq!(game.name(card), "Leap");
}

#[test]
fn check_warns_of_an_emit_which_reaches_no_rule() {
    let warned = |emit: &str| {
        let text = format!(
            "{GAME}event \"poked\" {{}}\nrule \"poked\" {{\n applies_to = person\n on = poked\n}}\naction \"poke\" {{\n label = \"Poke\"\n actor = person\n effect \"emit\" {{\n event = poked\n {emit}\n }}\n}}\n"
        );
        let game =
            charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true).unwrap();
        charming_rpg_dsl::warnings(&game)
            .iter()
            .any(|w| w.message.contains("has no target"))
    };
    assert!(warned(""));
    assert!(!warned("target = self"));
    assert!(!warned("targets = [self]"));
}

#[test]
fn a_definitions_picture_is_a_plain_file_name() {
    let picture = |image: &str| {
        let text = format!(
            "{}definition \"art\" {{\n type = card\n image = \"{image}\"\n}}\n",
            GAME
        );
        charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true).is_ok()
    };
    assert!(picture("leap.webp"));
    assert!(picture("two-of_3.png"));
    assert!(!picture("../secrets.webp"));
    assert!(!picture("art/leap.webp"));
    assert!(!picture("leap.exe"));
    assert!(!picture("Leap.webp"));
}

#[test]
fn check_warns_of_a_map_no_view_shows() {
    let map = "map \"yard\" {\n type = room\n grid = \"square\"\n columns = 4\n rows = 4\n scale = 1\n}\n";
    let warned = |text: String| {
        let game =
            charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true).unwrap();
        charming_rpg_dsl::warnings(&game)
            .iter()
            .any(|w| w.message.contains("is in no view"))
    };
    let room = GAME.replace(
        "entity_type \"room\" {\n}",
        "entity_type \"room\" {\n  is_map = true\n}",
    );
    let room = room.replace("  at     = point(1, 1)\n", "");
    assert!(warned(format!("{room}{map}")));
    let panel = "panel \"scene\" {\n kind = \"map\"\n map = subject.map\n}\n";
    assert!(!warned(format!("{room}{map}{panel}")));
}

fn errors(effect: &str) -> String {
    let text = format!(
        "{GAME}\naction \"bad\" {{\n  label = \"Bad\"\n  actor = person\n  effect \"create\" {{\n{effect}\n  }}\n}}\n"
    );
    match charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn the_checker_reports_what_it_can() {
    let unknown = errors("definition = definition.nope\n to = self.deck");
    assert!(unknown.contains("nope"), "{unknown}");
    let not_text = errors("definition = 3\n to = self.deck");
    assert!(
        not_text.contains("`definition` must be a definition, but this is a number"),
        "{not_text}"
    );
    let text = errors("definition = \"leap\"\n to = self.deck");
    assert!(
        text.contains("`definition` must be a definition, but this is text"),
        "{text}"
    );
    let never = errors("definition = definition.visitor\n to = self.deck");
    assert!(
        never.contains("this makes a person, and `deck` holds a card, so it can never go there"),
        "{never}"
    );
    let nowhere = errors("definition = definition.leap\n to = 3");
    assert!(nowhere.contains("`to` must name a place"), "{nowhere}");
    let bad_value =
        errors("definition = definition.leap\n to = self.deck\n values {\n NOPE = 1\n }");
    assert!(bad_value.contains("no attribute `NOPE`"), "{bad_value}");
    let wrong_type =
        errors("definition = definition.leap\n to = self.deck\n values {\n POWER = \"x\"\n }");
    assert!(wrong_type.contains("POWER"), "{wrong_type}");
    let lost_args =
        errors("definition = definition.leap\n to = self.deck\n args {\n by = self\n }");
    assert!(lost_args.contains("there is none"), "{lost_args}");
    let bad_arg = errors(
        "definition = definition.leap\n to = self.deck\n then = card_made\n args {\n who = self\n }",
    );
    assert!(bad_arg.contains("no parameter `who`"), "{bad_arg}");
}

#[test]
fn an_entity_says_which_definition_it_came_from() {
    let mut game = game();
    act(&mut game, "buy");
    let card = deck(&game)[0];
    assert_eq!(
        read(&game, card, "definition"),
        Value::block(BlockKind::Definition, "leap")
    );
    assert_eq!(read(&game, card, "LEAP"), Value::Bool(true));
    // Ann was made from a type alone.
    assert_eq!(read(&game, id(&game, "ann"), "definition"), Value::Null);
}

#[test]
fn a_definitions_name_is_what_is_made_from_it_called() {
    let game = game();
    let labels: Vec<String> = game
        .actions()
        .into_iter()
        .filter(|o| o.action == "make_one")
        .map(|o| o.label)
        .collect();
    assert_eq!(labels, ["Make Leap", "Make Visitor"]);
}
