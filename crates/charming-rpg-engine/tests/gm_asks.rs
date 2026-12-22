//! The GM's own asks: the GM asks a player for a die, any the game can
//! roll, or a roll on a random table, with a reason, and the player answers
//! as they answer any ask, with the computer's dice or their own; who sees
//! what came of it is the ask's to say (see The GM's own asks in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
use charming_rpg_engine::world::{EntityId, Inputs};
use charming_rpg_engine::{AskFor, Game, Outcome, SeenBy, Viewer};

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
die "fate" {
  faces = [-1, -1, 0, 0, 1, 1]
}
entity_type "place" {}
entity_type "being" {}
table "fate" {
  dice  = "1d12"
  key   = "ROLL"
  label = "Fate"
  said  = "${row.WHAT}"
  rows = [
    { ROLL = "1-4", WHAT = "Ill met." },
    { ROLL = "5-8", WHAT = "An omen, neither good nor bad" },
    { ROLL = "9-12", WHAT = "Well met!" },
  ]
  column "ROLL" {
    type = range
  }
  column "WHAT" {
    type = string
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

const REASON: &str = "Fate: how does the ferryman take you?";

fn dice(d: &str) -> AskFor {
    AskFor::Dice { dice: d.into() }
}

fn fate() -> AskFor {
    AskFor::Table {
        table: "fate".into(),
    }
}

fn ask(game: &mut Game<MemoryStorage>, what: &AskFor, seen: SeenBy, on: &[EntityId]) -> Outcome {
    game.ask_for(what, REASON, seen, on).unwrap()
}

/// Answers the oldest open ask of `who`, by its player, with the computer's
/// dice.
fn answer(game: &mut Game<MemoryStorage>, who: EntityId) -> Outcome {
    let open = game.open_asks(Viewer::player(Some(who)));
    game.answer_ask(open[0].asked, who, &Inputs::new(), Answerer::Player)
        .unwrap()
}

fn log(game: &Game<MemoryStorage>, viewer: Viewer) -> Vec<String> {
    game.event_log_after_for(0, viewer)
}

/// The last roll on the Timeline, and the entry which caused it.
fn last_roll(game: &Game<MemoryStorage>) -> (RollRecord, u64) {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(((**record).clone(), e.cause.unwrap())),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_gm_asks_a_player_for_a_die_and_the_player_rolls_it() {
    let mut game = world(GAME, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask(&mut game, &dice("1d12"), SeenBy::Everyone, &[ann]));

    // Ann is asked, with the GM's reason, and what she rolls
    let open = game.open_asks(Viewer::player(Some(ann)));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].question, REASON);
    assert_eq!(open[0].what.as_deref(), Some("Roll 1d12"));
    assert!(open[0].next.is_none(), "there is nothing to choose");
    assert!(game.open_asks(Viewer::player(Some(bob))).is_empty());
    assert!(
        log(&game, Viewer::player(Some(bob))).contains(&format!("The GM asks Ann: {REASON}")),
        "{:?}",
        log(&game, Viewer::player(Some(bob)))
    );

    accepted(answer(&mut game, ann));
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
    let (roll, cause) = last_roll(&game);
    assert_eq!(roll.notation, "1d12");
    assert!(roll.tags.is_empty(), "no one's roll modifiers count");
    let total = roll.total.to_string();
    let n: i64 = total.parse().unwrap();
    assert!((1..=12).contains(&n));
    // Explained from the Timeline alone: the roll is caused by Ann's
    // answer, and the answer by the GM's asking, which says what was asked
    let timeline = game.timeline().unwrap();
    let answered = timeline.iter().find(|e| e.id == cause).unwrap();
    let EntryKind::AskAnswered { asked, by, .. } = &answered.kind else {
        panic!("{answered:?}");
    };
    assert_eq!(*by, Answerer::Player);
    let asking = timeline.iter().find(|e| e.id == *asked).unwrap();
    let EntryKind::Asked { ask, values, .. } = &asking.kind else {
        panic!("{asking:?}");
    };
    assert_eq!(ask, "engine.roll");
    assert_eq!(
        values["dice"],
        charming_rpg_engine::world::Value::String("1d12".into())
    );

    // Everyone reads it, and the GM's list has it
    let line = format!("Ann rolls 1d12: {total}.");
    assert!(log(&game, Viewer::player(Some(bob))).contains(&line));
    let lately = game.asked_lately(Viewer::gm(None), 10).unwrap();
    assert_eq!(lately.len(), 1);
    assert_eq!(lately[0].entity, ann);
    assert_eq!(lately[0].who, "Ann");
    assert_eq!(lately[0].asked, "1d12");
    assert_eq!(lately[0].reason, REASON);
    assert_eq!(lately[0].total.unwrap().to_string(), total);
    assert_eq!(lately[0].line, line);
    assert_eq!(lately[0].by, Answerer::Player);
}

#[test]
fn any_dice_the_game_can_roll_may_be_asked_for_and_no_others() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &dice("4d[fate]"), SeenBy::Everyone, &[ann]));
    accepted(answer(&mut game, ann));
    let (roll, _) = last_roll(&game);
    assert_eq!(roll.dice.len(), 4);
    assert!(
        log(&game, Viewer::gm(None))
            .last()
            .unwrap()
            .starts_with("Ann rolls 4d[fate]: ")
    );

    let why = rejected(ask(&mut game, &dice("1d[luck]"), SeenBy::Everyone, &[ann]));
    assert!(why.starts_with("`1d[luck]` cannot be rolled"), "{why}");
    let why = rejected(ask(&mut game, &dice("  "), SeenBy::Everyone, &[ann]));
    assert_eq!(why, "Say which dice, e.g. 1d12.");
    let why = rejected(ask(
        &mut game,
        &AskFor::Table {
            table: "weather".into(),
        },
        SeenBy::Everyone,
        &[ann],
    ));
    assert_eq!(
        why,
        "There is no random table `weather` for the GM to roll on."
    );
    let why = rejected(ask(&mut game, &dice("1d6"), SeenBy::Everyone, &[]));
    assert_eq!(why, "Choose who is asked.");
    let long = "x".repeat(charming_rpg_engine::MAX_REASON + 1);
    let why = rejected(
        game.ask_for(&dice("1d6"), &long, SeenBy::Everyone, &[ann])
            .unwrap(),
    );
    assert!(why.starts_with("A reason is at most"), "{why}");
}

#[test]
fn a_roll_on_a_table_chooses_its_row_by_the_total() {
    let mut game = world(GAME, 3);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask(&mut game, &fate(), SeenBy::Everyone, &[ann]));
    assert_eq!(
        game.open_asks(Viewer::player(Some(ann)))[0].what.as_deref(),
        Some("Roll on Fate")
    );
    accepted(answer(&mut game, ann));
    let (roll, _) = last_roll(&game);
    let n: i64 = roll.total.to_string().parse().unwrap();
    let row = roll.table.unwrap();
    assert_eq!(row.table, "fate");
    let said = match n {
        1..=4 => "Ill met.",
        5..=8 => "An omen, neither good nor bad",
        _ => "Well met!",
    };
    assert_eq!(row.said, said);
    let stop = if said.ends_with(['.', '!']) { "" } else { "." };
    let line = format!("Ann rolls on Fate: {n}. {said}{stop}");
    assert!(log(&game, Viewer::player(Some(bob))).contains(&line));
    let lately = game.asked_lately(Viewer::gm(None), 10).unwrap();
    assert_eq!(lately[0].asked, "Fate");
    assert_eq!(lately[0].said.as_deref(), Some(said));
}

#[test]
fn seen_by_the_player_and_the_gm_alone() {
    let mut game = world(GAME, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask(&mut game, &dice("1d12"), SeenBy::Player, &[ann]));
    accepted(answer(&mut game, ann));
    let (roll, _) = last_roll(&game);
    let line = format!("Ann rolls 1d12: {}.", roll.total);
    assert!(log(&game, Viewer::player(Some(ann))).contains(&line));
    assert!(log(&game, Viewer::gm(None)).contains(&line));
    assert!(!log(&game, Viewer::player(Some(bob))).contains(&line));
    // The list is the GM's, and Ann's own; not Bob's
    assert_eq!(game.asked_lately(Viewer::gm(None), 10).unwrap().len(), 1);
    assert_eq!(
        game.asked_lately(Viewer::player(Some(ann)), 10)
            .unwrap()
            .len(),
        1
    );
    assert!(
        game.asked_lately(Viewer::player(Some(bob)), 10)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn asked_secretly_nobody_is_asked_and_only_the_gm_sees_it() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &fate(), SeenBy::Gm, &[ann]));
    assert!(
        game.open_asks(Viewer::gm(None)).is_empty(),
        "answered at once"
    );
    let (roll, _) = last_roll(&game);
    let gm = log(&game, Viewer::gm(None));
    assert!(
        gm.iter()
            .any(|l| l.starts_with(&format!("Ann rolls on Fate: {}.", roll.total)))
    );
    assert!(
        log(&game, Viewer::player(Some(ann))).is_empty(),
        "{:?}",
        log(&game, Viewer::player(Some(ann)))
    );
    let lately = game.asked_lately(Viewer::gm(None), 10).unwrap();
    assert_eq!(lately[0].seen, SeenBy::Gm);
    assert_eq!(lately[0].by, Answerer::Gm);
    assert!(
        game.asked_lately(Viewer::player(Some(ann)), 10)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn several_are_asked_at_once_and_the_rules_answer_for_whoever_nobody_plays() {
    let mut game = world(GAME, 1);
    let [ann, bob, goblin] = ["ann", "bob", "goblin"].map(|k| id(&game, k));
    accepted(ask(
        &mut game,
        &dice("1d12"),
        SeenBy::Everyone,
        &[goblin, bob, ann],
    ));
    // The goblin is answered at once; Ann and Bob wait, each for their own
    let open = game.open_asks(Viewer::gm(None));
    let waiting: Vec<EntityId> = open.iter().map(|o| o.entity).collect();
    assert_eq!(waiting, [ann, bob]);
    let lately = game.asked_lately(Viewer::gm(None), 10).unwrap();
    assert_eq!(lately.len(), 1);
    assert_eq!(lately[0].entity, goblin);
    assert_eq!(lately[0].by, Answerer::Rules);

    // Bob answers before Ann; the GM withdraws Ann's
    accepted(answer(&mut game, bob));
    accepted(game.withdraw_ask(open[0].asked, ann).unwrap());
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
    let lately = game.asked_lately(Viewer::gm(None), 10).unwrap();
    let who: Vec<EntityId> = lately.iter().map(|l| l.entity).collect();
    assert_eq!(who, [bob, goblin], "newest first");
}

#[test]
fn the_player_throws_their_own_die() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &dice("1d12"), SeenBy::Everyone, &[ann]));
    let asked = game.open_asks(Viewer::gm(None))[0].asked;
    let outcome = game
        .answer_ask_by_hand(asked, ann, &Inputs::new(), Answerer::Player)
        .unwrap();
    // The throw is asked for with the GM's reason
    assert_eq!(
        outcome,
        Outcome::Waiting {
            question: format!("Waiting for Ann: Roll 1d12 for {REASON}")
        }
    );
    let prompt = game.prompt_id().unwrap();
    accepted(game.enter_faces(prompt, &[7], Answerer::Player).unwrap());
    assert!(log(&game, Viewer::gm(None)).contains(&"Ann rolls 1d12: 7.".to_string()));
    assert_eq!(
        game.asked_lately(Viewer::gm(None), 10).unwrap()[0]
            .total
            .unwrap()
            .to_string(),
        "7"
    );
}

#[test]
fn an_answer_undone_leaves_the_list_and_the_ask_waits_again() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &dice("1d12"), SeenBy::Everyone, &[ann]));
    let tick = game.world().tick + 1;
    accepted(answer(&mut game, ann));
    assert_eq!(game.asked_lately(Viewer::gm(None), 10).unwrap().len(), 1);
    accepted(game.undo(tick).unwrap());
    assert!(game.asked_lately(Viewer::gm(None), 10).unwrap().is_empty());
    assert_eq!(game.open_asks(Viewer::player(Some(ann))).len(), 1);
}

const CARDS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {}
entity_type "omen" {
  visible = false
}
entity_type "teller" {
  container "deck" {
    holds   = omen
    ordered = true
    discard = self.discard
  }
  container "discard" {
    holds            = omen
    ordered          = true
    contents_visible = viewer.SEER
  }
  # No discard: not offered to the GM
  container "hidden" {
    holds   = omen
    ordered = true
  }
}
entity_type "seer" {
  attribute "SEER" {
    type    = bool
    default = false
  }
}
definition "the_tower" {
  type        = omen
  name        = "The Tower"
  description = "What stands will fall."
  image       = "the_tower.webp"
}
definition "the_star" {
  type        = omen
  name        = "The Star"
  description = "Hope, after the storm."
}
scenario "t" {
  name    = "T"
  system  = s
  players = [ann, bob]
}
entity "tent" {
  type = place
}
entity "zora" {
  type     = teller
  name     = "Madame Zora"
  location = tent
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = tent
}
entity "bob" {
  type     = being
  name     = "Bob"
  location = tent
}
entity "tower" {
  definition = the_tower
  location   = zora
  holder     = "deck"
}
entity "star" {
  definition = the_star
  location   = zora
  holder     = "deck"
}
"#;

fn card(game: &Game<MemoryStorage>) -> AskFor {
    AskFor::Card {
        deck: id(game, "zora"),
        container: "deck".into(),
    }
}

#[test]
fn the_gm_offers_the_decks_which_name_their_discard() {
    let game = world(CARDS, 1);
    let decks = game.decks();
    assert_eq!(decks.len(), 1, "{decks:?}");
    assert_eq!(decks[0].entity, id(&game, "zora"));
    assert_eq!(decks[0].container, "deck");
    assert_eq!(decks[0].label, "Madame Zora's deck");
    assert_eq!((decks[0].cards, decks[0].discarded), (2, 0));
    let mut game = game;
    let ann = id(&game, "ann");
    let hidden = AskFor::Card {
        deck: id(&game, "zora"),
        container: "hidden".into(),
    };
    let why = rejected(ask(&mut game, &hidden, SeenBy::Everyone, &[ann]));
    assert!(
        why.starts_with("There is no deck `hidden` of Madame Zora"),
        "{why}"
    );
}

#[test]
fn a_player_draws_a_card_onto_the_discard_in_the_decks_order() {
    let mut game = world(CARDS, 1);
    let [ann, bob, tower, star] = ["ann", "bob", "tower", "star"].map(|k| id(&game, k));
    let what = card(&game);
    accepted(ask(&mut game, &what, SeenBy::Everyone, &[ann]));
    let open = game.open_asks(Viewer::player(Some(ann)));
    assert_eq!(
        open[0].what.as_deref(),
        Some("Draw a card from Madame Zora's deck")
    );
    assert!(open[0].draws);

    // The top card first, as the deck is in creation order until shuffled
    accepted(answer(&mut game, ann));
    let line = "Ann draws The Tower from Madame Zora's deck.".to_string();
    assert!(
        log(&game, Viewer::player(Some(bob))).contains(&line),
        "the ask lets everyone see it"
    );
    assert_eq!(game.decks()[0].cards, 1);
    assert_eq!(game.decks()[0].discarded, 1);
    let lately = game.asked_lately(Viewer::gm(None), 10).unwrap();
    let shown = lately[0].card.clone().unwrap();
    assert_eq!(shown.id, tower);
    assert_eq!(shown.name, "The Tower");
    assert_eq!(shown.description, "What stands will fall.");
    assert_eq!(shown.image.as_deref(), Some("the_tower.webp"));
    assert_eq!(lately[0].asked, "Madame Zora's deck");
    assert!(lately[0].total.is_none());

    // The next, then the deck is gathered again from its discard, shuffled
    accepted(ask(&mut game, &what, SeenBy::Everyone, &[ann]));
    accepted(answer(&mut game, ann));
    assert_eq!(
        game.asked_lately(Viewer::gm(None), 1).unwrap()[0]
            .card
            .as_ref()
            .unwrap()
            .id,
        star
    );
    accepted(ask(&mut game, &what, SeenBy::Everyone, &[ann]));
    accepted(answer(&mut game, ann));
    let shuffles = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Shuffled { .. }))
        .count();
    assert_eq!(shuffles, 1);
    assert_eq!((game.decks()[0].cards, game.decks()[0].discarded), (1, 1));
}

#[test]
fn a_card_seen_by_the_player_and_the_gm_or_the_gm_alone() {
    let mut game = world(CARDS, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let what = card(&game);
    accepted(ask(&mut game, &what, SeenBy::Player, &[ann]));
    accepted(answer(&mut game, ann));
    let line = "Ann draws The Tower from Madame Zora's deck.".to_string();
    assert!(log(&game, Viewer::player(Some(ann))).contains(&line));
    assert!(!log(&game, Viewer::player(Some(bob))).contains(&line));
    let anns = game.asked_lately(Viewer::player(Some(ann)), 10).unwrap();
    assert_eq!(
        anns[0].card.as_ref().unwrap().name,
        "The Tower",
        "the ask lets Ann see it, though the card is hidden from her"
    );
    assert!(
        game.asked_lately(Viewer::player(Some(bob)), 10)
            .unwrap()
            .is_empty()
    );

    accepted(ask(&mut game, &what, SeenBy::Gm, &[ann]));
    let line = "Ann draws The Star from Madame Zora's deck.".to_string();
    assert!(log(&game, Viewer::gm(None)).contains(&line));
    assert!(!log(&game, Viewer::player(Some(ann))).contains(&line));
}

#[test]
fn an_empty_deck_and_discard_draw_nothing_and_say_so() {
    let text = CARDS.replace("  holder     = \"deck\"\n", "  holder     = \"hidden\"\n");
    let mut game = world(&text, 1);
    let ann = id(&game, "ann");
    let what = card(&game);
    accepted(ask(&mut game, &what, SeenBy::Everyone, &[ann]));
    accepted(answer(&mut game, ann));
    assert!(
        log(&game, Viewer::gm(None)).contains(&"Ann finds Madame Zora's deck empty.".to_string())
    );
    assert!(
        game.asked_lately(Viewer::gm(None), 1).unwrap()[0]
            .card
            .is_none()
    );
}
