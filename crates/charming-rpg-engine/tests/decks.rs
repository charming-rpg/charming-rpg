//! Decks: ordered containers, capacity, `shuffle` and `draw` (see Decks and making entities in docs/engine/decks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::eval::Eval;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "card" {
  visible = contains(viewer.hand, self)
}
entity_type "person" {
  attribute "EXTRA" {
    type    = number
    default = 0
  }
  container "deck" {
    holds   = card
    ordered = true
  }
  container "discard" {
    holds   = card
    ordered = true
  }
  container "hand" {
    holds    = card
    capacity = 3 + self.EXTRA
  }
  container "bag" {
    holds = card
  }
  slot "held" {
    holds = card
  }
}
entity_type "room" {
}
action "shuffle_deck" {
  label = "Shuffle"
  actor = person
  effect "shuffle" {
    container = self.deck
  }
}
action "gather_all" {
  label = "Gather"
  actor = person
  effect "shuffle" {
    container = self.deck
    gather    = [self.hand, self.discard]
  }
}
action "draw_one" {
  label = "Draw"
  actor = person
  effect "draw" {
    from = self.deck
    to   = self.hand
  }
}
action "draw_two_to_bag" {
  label = "Draw two"
  actor = person
  effect "draw" {
    from  = self.deck
    to    = self.bag
    count = 2
  }
}
action "draw_to_slot" {
  label = "Draw to the slot"
  actor = person
  effect "draw" {
    from  = self.deck
    to    = self.held
    count = 2
  }
}
action "fill_hand" {
  label = "Fill"
  actor = person
  effect "draw" {
    from   = self.deck
    to     = self.hand
    until  = 3
    refill = self.discard
  }
}
action "swap_card" {
  label = "Swap"
  actor = person
  effect "move" {
    entity = self.hand[0]
    to     = self.discard
  }
  effect "draw" {
    from  = self.deck
    to    = self.hand
    until = 3
  }
}
action "discard_top" {
  label = "Discard"
  actor = person
  effect "move" {
    entity = self.deck[0]
    to     = self.discard
  }
}
action "overfill" {
  label = "Overfill"
  actor = person
  effect "move" {
    entity = self.deck[0]
    to     = self.hand
  }
}
action "shuffle_then_fail" {
  label = "Shuffle, then fail"
  actor = person
  effect "shuffle" {
    container = self.discard
  }
  effect "move" {
    entity = self
    to     = self.bag
  }
}
action "grow" {
  label = "Grow"
  actor = person
  effect "set" {
    attribute = self.EXTRA
    value     = 2
  }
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
entity "bob" {
  type     = person
  name     = "Bob"
  location = hall
}
"#;

const SCENARIO_START: &str = r#"
scenario "cards" {
  name   = "Cards"
  system = s
  player = ann
}
"#;

/// The game, with `n` cards in Ann's deck, named `c1` upwards.
fn deck(n: usize, seed: u64) -> Game<MemoryStorage> {
    let mut text = format!("{GAME}{SCENARIO_START}");
    for i in 1..=n {
        text.push_str(&format!(
            "entity \"c{i}\" {{\n  type = card\n  name = \"C{i}\"\n  location = ann\n  holder = \"deck\"\n}}\n"
        ));
    }
    world(&text, seed)
}

fn pile(game: &Game<MemoryStorage>, who: &str, holder: &str) -> Vec<EntityId> {
    let who = id(game, who);
    let e = Eval::new(game.definition(), game.world());
    let read = e.attribute(None, who, holder).unwrap();
    let Value::List(items) = read else {
        panic!("{holder} is not a list")
    };
    items
        .into_iter()
        .map(|v| match v {
            Value::Entity(id) => id,
            other => panic!("{other:?}"),
        })
        .collect()
}

fn cards(game: &Game<MemoryStorage>, n: usize) -> Vec<EntityId> {
    (1..=n).map(|i| id(game, &format!("c{i}"))).collect()
}

fn entries(game: &Game<MemoryStorage>, name: &str) -> Vec<EntryKind> {
    let timeline = game.timeline_after(0).unwrap();
    let all = timeline.iter().map(|e| e.kind.clone());
    all.filter(|k| k.name() == name).collect()
}

#[test]
fn a_deck_starts_in_creation_order() {
    let game = deck(4, 1);
    assert_eq!(pile(&game, "ann", "deck"), cards(&game, 4));
}

#[test]
fn a_shuffle_gives_the_same_order_from_the_same_seed() {
    let order = |seed| {
        let mut game = deck(12, seed);
        act(&mut game, "shuffle_deck");
        let c = cards(&game, 12);
        let order: Vec<usize> = pile(&game, "ann", "deck")
            .iter()
            .map(|id| c.iter().position(|x| x == id).unwrap())
            .collect();
        order
    };
    assert_eq!(order(5), order(5));
    assert_ne!(order(5), order(6));
    let mut sorted = order(5);
    assert_ne!(sorted, (0..12).collect::<Vec<_>>());
    sorted.sort_unstable();
    assert_eq!(sorted, (0..12).collect::<Vec<_>>());
}

#[test]
fn every_shuffle_is_on_the_timeline_with_its_order_and_the_generator() {
    let mut game = deck(6, 3);
    let before = game.world().rng;
    act(&mut game, "shuffle_deck");
    let found = entries(&game, "shuffled");
    let [
        EntryKind::Shuffled {
            holder,
            order,
            rng_before,
            rng_after,
        },
    ] = found.as_slice()
    else {
        panic!("{found:?}")
    };
    assert_eq!(holder, "deck");
    assert_eq!(*order, pile(&game, "ann", "deck"));
    assert_eq!(*rng_before, before);
    assert_eq!(*rng_after, game.world().rng);
}

#[test]
fn a_card_moved_in_goes_to_the_bottom() {
    // A seed whose top card was created after the next, so that the order
    // of arrival cannot be mistaken for creation order.
    let (mut game, tops) = (1..)
        .find_map(|seed| {
            let mut game = deck(4, seed);
            act(&mut game, "shuffle_deck");
            let tops = pile(&game, "ann", "deck")[..2].to_vec();
            (tops[0] > tops[1]).then_some((game, tops))
        })
        .unwrap();
    act(&mut game, "discard_top");
    act(&mut game, "discard_top");
    assert_eq!(pile(&game, "ann", "discard"), tops);
}

#[test]
fn gathering_empties_what_is_gathered_and_keeps_every_card() {
    let mut game = deck(5, 1);
    act(&mut game, "draw_one");
    act(&mut game, "discard_top");
    act(&mut game, "gather_all");
    assert!(pile(&game, "ann", "hand").is_empty());
    assert!(pile(&game, "ann", "discard").is_empty());
    let mut all = pile(&game, "ann", "deck");
    all.sort();
    assert_eq!(all, cards(&game, 5));
}

#[test]
fn a_halted_tick_undoes_a_shuffle_and_the_generator() {
    let mut game = deck(3, 1);
    act(&mut game, "fill_hand");
    let (rng, places) = (game.world().rng, game.world().places.clone());
    let outcome = act(&mut game, "shuffle_then_fail");
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(game.world().rng, rng);
    assert_eq!(game.world().places, places);
}

#[test]
fn drawing_takes_the_top_and_keeps_the_rest_in_order() {
    let mut game = deck(4, 1);
    let c = cards(&game, 4);
    act(&mut game, "draw_one");
    assert_eq!(pile(&game, "ann", "hand"), vec![c[0]]);
    assert_eq!(pile(&game, "ann", "deck"), c[1..].to_vec());
    assert_eq!(entries(&game, "moved").len(), 1);
}

#[test]
fn drawing_more_than_there_are_stops_and_says_why() {
    let mut game = deck(1, 1);
    let outcome = act(&mut game, "draw_two_to_bag");
    assert!(!matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(pile(&game, "ann", "bag").len(), 1);
    let found = entries(&game, "drawn");
    let [
        EntryKind::Drawn {
            asked,
            drawn,
            stopped,
            ..
        },
    ] = found.as_slice()
    else {
        panic!("{found:?}")
    };
    assert_eq!(*asked, Some(2));
    assert_eq!(*drawn, 1);
    assert_eq!(stopped.as_deref(), Some("`deck` is empty"));
}

#[test]
fn a_draw_into_a_slot_stops_when_it_is_full() {
    let mut game = deck(3, 1);
    let outcome = act(&mut game, "draw_to_slot");
    assert!(!matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(pile(&game, "ann", "deck").len(), 2);
}

#[test]
fn until_draws_up_to_a_number_held() {
    let mut game = deck(6, 1);
    act(&mut game, "draw_one");
    act(&mut game, "fill_hand");
    assert_eq!(pile(&game, "ann", "hand").len(), 3);
    assert_eq!(pile(&game, "ann", "deck").len(), 3);
}

#[test]
fn until_counts_what_the_effects_before_it_did() {
    let mut game = deck(6, 1);
    act(&mut game, "fill_hand");
    // The move out of the hand comes first, in the same moment, so `until`
    // draws one. Worked out in advance, it would draw none.
    act(&mut game, "swap_card");
    assert_eq!(pile(&game, "ann", "hand").len(), 3);
    assert_eq!(pile(&game, "ann", "discard").len(), 1);
}

#[test]
fn an_empty_deck_is_refilled_from_its_discards_shuffled() {
    let mut game = deck(3, 1);
    act(&mut game, "discard_top");
    act(&mut game, "discard_top");
    act(&mut game, "discard_top");
    act(&mut game, "fill_hand");
    assert_eq!(pile(&game, "ann", "hand").len(), 3);
    assert!(pile(&game, "ann", "discard").is_empty());
    assert_eq!(entries(&game, "shuffled").len(), 1);
}

#[test]
fn a_draw_with_nothing_left_at_all_stops() {
    let mut game = deck(1, 1);
    let outcome = act(&mut game, "fill_hand");
    assert!(!matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(pile(&game, "ann", "hand").len(), 1);
    assert!(entries(&game, "shuffled").is_empty());
}

#[test]
fn a_move_into_a_full_container_halts_the_tick() {
    let mut game = deck(5, 1);
    act(&mut game, "fill_hand");
    let outcome = act(&mut game, "overfill");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}")
    };
    assert!(reason.contains("holds at most 3"), "{reason}");
    assert_eq!(pile(&game, "ann", "hand").len(), 3);
}

#[test]
fn a_full_container_stops_a_draw() {
    let mut game = deck(5, 1);
    act(&mut game, "fill_hand");
    let outcome = act(&mut game, "draw_one");
    assert!(!matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(pile(&game, "ann", "hand").len(), 3);
    let found = entries(&game, "drawn");
    let Some(EntryKind::Drawn { stopped, .. }) = found.last() else {
        panic!("{found:?}")
    };
    assert_eq!(stopped.as_deref(), Some("`hand` is full"));
}

#[test]
fn capacity_is_worked_out_each_time() {
    let mut game = deck(5, 1);
    act(&mut game, "fill_hand");
    act(&mut game, "grow");
    act(&mut game, "overfill");
    assert_eq!(pile(&game, "ann", "hand").len(), 4);
}

/// A capacity which cannot be worked out halts the draw, and says where it
/// is in the content: the `capacity`, not the `draw` which asked for it.
#[test]
fn a_capacity_which_fails_says_where_it_is() {
    let mut text = GAME.replace("capacity = 3 + self.EXTRA", "capacity = 3 / self.EXTRA");
    text.push_str(SCENARIO_START);
    text.push_str("entity \"c1\" {\n  type = card\n  location = ann\n  holder = \"deck\"\n}\n");
    let line = 1 + text
        .lines()
        .position(|l| l.contains("capacity = 3 / self.EXTRA"))
        .unwrap();
    let mut game = world(&text, 1);
    let Outcome::Halted { reason } = act(&mut game, "fill_hand") else {
        panic!("the draw did not halt");
    };
    assert!(
        reason.contains(&format!("game.charmrpg:{line}:")),
        "{reason}"
    );
}

#[test]
fn the_gm_cannot_overfill_a_container_and_their_move_goes_to_the_bottom() {
    let mut game = deck(5, 1);
    let c = cards(&game, 5);
    let ann = id(&game, "ann");
    act(&mut game, "fill_hand");
    let into_hand = Edit::Move {
        entity: c[3],
        to: ann,
        holder: Some("hand".into()),
    };
    let refused = game.edit(into_hand, None).unwrap();
    assert!(!matches!(refused, Outcome::Accepted { .. }), "{refused:?}");
    let into_deck = Edit::Move {
        entity: c[0],
        to: ann,
        holder: Some("deck".into()),
    };
    game.edit(into_deck, None).unwrap();
    assert_eq!(pile(&game, "ann", "deck"), vec![c[3], c[4], c[0]]);
}

#[test]
fn a_card_in_a_hand_is_seen_only_by_who_holds_it() {
    let mut game = deck(2, 1);
    act(&mut game, "draw_one");
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    let c = cards(&game, 2);
    let as_player = |who| Viewer::player(Some(who));
    assert!(game.can_see(c[0], as_player(ann)));
    assert!(!game.can_see(c[0], as_player(bob)));
    assert!(!game.can_see(c[1], as_player(ann)));
    assert!(game.can_see(c[1], Viewer::gm(None)));
}

#[test]
fn nothing_is_stored_for_a_world_with_no_decks() {
    let game = deck(2, 1);
    let json = serde_json::to_string(game.world()).unwrap();
    assert!(!json.contains("places"));
}

#[test]
fn a_card_leaving_a_deck_loses_its_place() {
    let mut game = deck(4, 1);
    act(&mut game, "shuffle_deck");
    act(&mut game, "draw_one");
    let hand = pile(&game, "ann", "hand");
    assert!(!game.world().places.contains_key(&hand[0]));
    assert_eq!(game.world().places.len(), 3);
}

#[test]
fn a_scenario_says_which_container_an_entity_starts_in() {
    let wrong = "entity \"c\" {\n type = card\n location = ann\n holder = \"pocket\"\n}\n";
    assert!(errors(wrong).contains("no slot or container called `pocket`"));
    let lost = "entity \"c\" {\n type = card\n holder = \"deck\"\n}\n";
    assert!(errors(lost).contains("needs a `location`"));
    let person = "entity \"p\" {\n type = person\n location = ann\n holder = \"deck\"\n}\n";
    assert!(errors(person).contains("holds card entities"));
    let one = "entity \"c\" {\n type = card\n location = ann\n holder = \"held\"\n}\n";
    let two = one.replace("\"c\"", "\"d\"");
    assert!(errors(&format!("{one}{two}")).contains("only one thing"));
}

#[test]
fn a_scenario_cannot_start_a_container_too_full() {
    let cards: String = ["a", "b", "c"]
        .iter()
        .map(|k| {
            format!("entity \"{k}\" {{\n type = card\n location = ann\n holder = \"hand\"\n}}\n")
        })
        .collect();
    let load = |capacity: &str| {
        let game = GAME.replace("capacity = 3 + self.EXTRA", capacity);
        let full = format!("{game}{SCENARIO_START}{cards}");
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", full.as_str())], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let over = load("capacity = 2");
    assert!(over.contains("`hand` holds at most 2"), "{over}");
    assert_eq!(over.matches("holds at most").count(), 1, "{over}");
    assert_eq!(load("capacity = 3"), "");
    // What it comes to depends on the entity, so it is left to play.
    assert_eq!(errors(&cards), "");
}

fn errors(text: &str) -> String {
    let full = format!("{GAME}{SCENARIO_START}{text}");
    match charming_rpg_dsl::load_sources(&[("game.charmrpg", full.as_str())], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn action_with(effect: &str) -> String {
    format!("action \"bad\" {{\n  label = \"Bad\"\n  actor = person\n  {effect}\n}}\n")
}

#[test]
fn the_checker_wants_ordered_containers() {
    let found = errors(&action_with(
        "effect \"shuffle\" {\n container = self.bag\n}",
    ));
    assert!(found.contains("`bag` is not"), "{found}");
    assert!(found.contains("ordered = true"), "{found}");
    let found = errors(&action_with(
        "effect \"draw\" {\n from = self.bag\n to = self.hand\n}",
    ));
    assert!(found.contains("must be an ordered container"), "{found}");
}

#[test]
fn the_checker_knows_what_is_a_container() {
    let found = errors(&action_with(
        "effect \"shuffle\" {\n container = self.pile\n}",
    ));
    assert!(found.contains("a person has no `pile`"), "{found}");
    let found = errors(&action_with(
        "effect \"draw\" {\n from = self.deck\n to = 3\n}",
    ));
    assert!(found.contains("must name a slot or container"), "{found}");
}

#[test]
fn the_checker_refuses_a_draw_which_would_never_end() {
    let found = errors(&action_with(
        "effect \"draw\" {\n from = self.deck\n to = self.deck\n}",
    ));
    assert!(found.contains("must all be different"), "{found}");
    let found = errors(&action_with(
        "effect \"draw\" {\n from = self.deck\n to = self.hand\n refill = self.deck\n}",
    ));
    assert!(found.contains("must all be different"), "{found}");
}

#[test]
fn count_and_until_cannot_go_together() {
    let found = errors(&action_with(
        "effect \"draw\" {\n from = self.deck\n to = self.hand\n count = 1\n until = 2\n}",
    ));
    assert!(found.contains("`count` or `until`"), "{found}");
}

#[test]
fn capacity_must_be_a_number_and_only_containers_have_it() {
    let bad =
        "entity_type \"box\" {\n container \"inside\" {\n holds = card\n capacity = \"x\"\n }\n}\n";
    assert!(errors(bad).contains("`capacity`"), "{}", errors(bad));
    let slot = "entity_type \"box\" {\n slot \"inside\" {\n holds = card\n ordered = true\n }\n}\n";
    assert!(errors(slot).contains("ordered"), "{}", errors(slot));
}

/// What a list expression in `value` gives, in an action reading it.
fn list_of(value: &str) -> Value {
    let text = format!(
        "{GAME}{SCENARIO_START}action \"look\" {{\n label = \"Look\"\n actor = person\n let {{\n x = {value}\n }}\n}}\n"
    );
    let mut game = world(&text, 1);
    let outcome = act(&mut game, "look");
    if let Outcome::Halted { reason } | Outcome::Rejected { reason } = outcome {
        return Value::String(reason);
    }
    let values = game
        .timeline_after(0)
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Value { value, .. } => Some(value.clone()),
            _ => None,
        });
    values.unwrap()
}

fn numbers(items: &[i64]) -> Value {
    Value::List(items.iter().map(|n| Value::whole(*n)).collect())
}

#[test]
fn sum_adds_a_list_exactly() {
    assert_eq!(list_of("sum([])"), Value::whole(0));
    assert_eq!(list_of("sum([1, 2, 3])"), Value::whole(6));
    assert_eq!(list_of("sum([0.1, 0.2]) == 0.3"), Value::Bool(true));
    let Value::String(why) = list_of("sum([1, \"x\"])") else {
        panic!()
    };
    assert!(why.contains("list of numbers"), "{why}");
}

#[test]
fn index_of_finds_the_first_or_nothing() {
    assert_eq!(list_of("index_of([5, 6, 5], 5)"), Value::whole(0));
    assert_eq!(list_of("index_of([5, 6], 6)"), Value::whole(1));
    assert_eq!(list_of("default(index_of([5], 6), 9)"), Value::whole(9));
}

#[test]
fn any_and_all_read_a_list_of_true_and_false() {
    assert_eq!(list_of("any([false, true])"), Value::Bool(true));
    assert_eq!(list_of("all([false, true])"), Value::Bool(false));
    assert_eq!(list_of("any([])"), Value::Bool(false));
    assert_eq!(list_of("all([])"), Value::Bool(true));
    let Value::String(why) = list_of("any([1])") else {
        panic!()
    };
    assert!(why.contains("true or false"), "{why}");
}

#[test]
fn slice_gives_part_of_a_list_and_stops_at_its_end() {
    assert_eq!(list_of("slice([1, 2, 3, 4], 1, 3)"), numbers(&[2, 3]));
    assert_eq!(list_of("slice([1, 2], 0, 9)"), numbers(&[1, 2]));
    assert_eq!(list_of("slice([1, 2], 5, 9)"), numbers(&[]));
    assert_eq!(list_of("slice([1, 2, 3], 2, 1)"), numbers(&[]));
}

#[test]
fn insert_gives_a_longer_list_and_refuses_a_place_past_the_end() {
    assert_eq!(list_of("insert([1, 3], 1, 2)"), numbers(&[1, 2, 3]));
    assert_eq!(list_of("insert([1], 1, 2)"), numbers(&[1, 2]));
    let Value::String(why) = list_of("insert([1], 2, 2)") else {
        panic!()
    };
    assert!(why.contains("nothing can go in at 2"), "{why}");
    let Value::String(why) = list_of("slice([1], 0 - 1, 1)") else {
        panic!()
    };
    assert!(why.contains("whole number"), "{why}");
}

/// A deck which names its `discard`: a `draw` with no `refill` gathers it
/// again when the deck runs out (see Decks in docs/dsl/containers.md).
#[test]
fn a_draw_with_no_refill_refills_from_the_decks_discard() {
    let text = format!("{GAME}{SCENARIO_START}")
        .replace(
            "  container \"deck\" {\n    holds   = card\n    ordered = true\n  }",
            "  container \"deck\" {\n    holds   = card\n    ordered = true\n    discard = self.discard\n  }",
        )
        + "entity \"c1\" {\n  type = card\n  location = ann\n  holder = \"discard\"\n}\nentity \"c2\" {\n  type = card\n  location = ann\n  holder = \"discard\"\n}\n";
    assert!(text.contains("discard = self.discard"));
    let mut game = world(&text, 1);
    act(&mut game, "draw_one");
    assert_eq!(pile(&game, "ann", "hand").len(), 1);
    assert_eq!(pile(&game, "ann", "discard").len(), 0);
    assert_eq!(pile(&game, "ann", "deck").len(), 1);
    assert_eq!(entries(&game, "shuffled").len(), 1);
}

#[test]
fn the_checker_holds_a_discard_to_another_ordered_container() {
    let deck = |discard: &str, ordered: bool| {
        format!(
            "entity_type \"table\" {{\n container \"cards\" {{\n holds = card\n ordered = {ordered}\n discard = {discard}\n }}\n container \"pile\" {{\n holds = card\n ordered = true\n }}\n container \"heap\" {{\n holds = card\n }}\n}}\n"
        )
    };
    assert_eq!(errors(&deck("self.pile", true)), "");
    let found = errors(&deck("self.heap", true));
    assert!(
        found.contains("`discard` must be an ordered container, and `heap` is not"),
        "{found}"
    );
    let found = errors(&deck("self.pyle", true));
    assert!(found.contains("a table has no `pyle`"), "{found}");
    let found = errors(&deck("self.cards", true));
    assert!(found.contains("`cards`'s `discard` is itself"), "{found}");
    let found = errors(&deck("self.pile", false));
    assert!(
        found.contains("only a deck has a `discard`, and `cards` is not ordered"),
        "{found}"
    );
    let found = errors(&deck("3", true));
    assert!(
        found.contains("`discard` must name a slot or container"),
        "{found}"
    );
}
