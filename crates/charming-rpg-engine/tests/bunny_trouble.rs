//! The "Bunny Trouble" scenario: a Vorpal Bunny which bites back, with its
//! own rolls, and can bonk Uugh. Fixed seeds show each ending.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

use charming_rpg_engine::timeline::RollStepKind;
mod support;
use support::content;

fn seeded(seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/uugh"),
        &content("scenarios/bunny_trouble"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

/// Takes the action with this label, or this label followed by a chance,
/// declining to Duck (see `take_ducking`).
fn take(game: &mut Game<MemoryStorage>, label: &str) {
    take_answering(game, label, false);
}

/// Takes the action, answering yes to every Duck it leads to.
fn take_ducking(game: &mut Game<MemoryStorage>, label: &str) {
    take_answering(game, label, true);
}

fn take_answering(game: &mut Game<MemoryStorage>, label: &str, duck: bool) {
    let options = game.actions();
    let option = options
        .iter()
        .find(|o| o.label == label || o.label.starts_with(&format!("{label} (")))
        .unwrap_or_else(|| {
            panic!(
                "no action {label:?}: {:?}",
                options.iter().map(|o| &o.label).collect::<Vec<_>>()
            )
        });
    assert!(option.unavailable.is_none(), "{label} is unavailable");
    let mut outcome = game
        .submit(&option.action.clone(), &option.inputs.clone())
        .unwrap();
    while let Outcome::Waiting { .. } = outcome {
        outcome = game.answer(duck, Answerer::Player).unwrap();
    }
    assert!(
        matches!(outcome, Outcome::Accepted { .. }),
        "{label}: {outcome:?}"
    );
}

fn number(game: &Game<MemoryStorage>, key: &str, attr: &str) -> Value {
    game.attribute(game.by_key(key).unwrap(), attr).unwrap()
}

/// Whether Uugh is off balance, a status (see Sustaining in docs/dsl/statuses.md).
fn off_balance(game: &Game<MemoryStorage>) -> bool {
    let uugh = game.by_key("uugh").unwrap();
    game.world()
        .instances
        .iter()
        .any(|i| i.status == "off_balance" && i.target == uugh)
}

fn armed(seed: u64) -> Game<MemoryStorage> {
    let mut game = seeded(seed);
    for label in ["Wake up", "Pick up Tree branch", "Go to Outside"] {
        take(&mut game, label);
    }
    game
}

#[test]
fn the_bunny_warns_that_it_bites_back() {
    let game = armed(1);
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(
        labels.contains(&"Hit Vorpal Bunny (50%, it bite back)".to_string()),
        "{labels:?}"
    );
    assert_eq!(
        number(&game, "bunny", "MOOD"),
        Value::String("fierce: it bite back!".into())
    );
}

#[test]
fn bonking_the_bunny_wins() {
    // Seed 8: the Bunny takes two hits (23 and 6 against 50, each for 5),
    // and bites once between them (18, Uugh's Life 5 -> 2).
    let mut game = armed(8);
    take(&mut game, "Hit Vorpal Bunny");
    assert_eq!(number(&game, "bunny", "LIF"), Value::whole(2));
    assert!(game.ended().is_none(), "one hit is not enough");
    assert_eq!(number(&game, "uugh", "LIF"), Value::whole(2));
    take(&mut game, "Hit Vorpal Bunny");
    assert_eq!(number(&game, "bunny", "LIF"), Value::whole(-3));
    assert_eq!(
        game.ended().as_deref(),
        Some("Uugh beat Vorpal Bunny! Uugh eat like chief tonight.")
    );
}

#[test]
fn a_miss_provokes_a_bite_with_the_bunnys_own_roll() {
    // Seed 1: the hit misses (66), and the Bunny bites with 20 against its
    // Bite skill of 30. Bite is a skill like Throw: the success is also at
    // most 100 - 30, so it improves (see The Skill Rule in content/systems/uugh/GAME.md).
    let mut game = armed(1);
    take(&mut game, "Hit Vorpal Bunny");
    assert_eq!(number(&game, "uugh", "LIF"), Value::whole(2));
    assert_eq!(
        number(&game, "bunny", "BITE"),
        Value::Number(charming_rpg_dsl::decimal::Decimal::parse("30.1").unwrap())
    );
    // The rule's message comes before its effects, so the bite is logged
    // before the improvement it caused.
    let log = game.event_log();
    let bite = log
        .iter()
        .position(|l| l == "Vorpal Bunny bite Uugh: rolled 20, needed 30 or less. Ow!");
    let improved = log
        .iter()
        .position(|l| l == "Vorpal Bunny's bite went from 30 to 30.1.");
    assert!(
        matches!((bite, improved), (Some(b), Some(i)) if b < i),
        "{log:?}"
    );
    assert!(
        game.event_log()
            .contains(&"Vorpal Bunny bite Uugh: rolled 20, needed 30 or less. Ow!".to_string()),
        "{:?}",
        game.event_log()
    );
    // The bite is the Bunny's roll, in the round after the hit, which the
    // GM approved because the hit took a round (see Time in docs/engine/time.md).
    let timeline = game.timeline().unwrap();
    let chain = |from: &charming_rpg_engine::timeline::Entry| {
        let mut chain = Vec::new();
        let mut current = Some(from);
        while let Some(e) = current {
            chain.push(match &e.kind {
                EntryKind::Call { procedure, .. } => format!("call {procedure}"),
                EntryKind::RuleRun { rule, .. } => format!("rule {rule}"),
                EntryKind::Event { event, args, .. } => format!("event {event} {args:?}"),
                EntryKind::AttributeChanged { attribute, .. } => format!("{attribute} changed"),
                EntryKind::Action { action, .. } => format!("action {action}"),
                other => other.name().to_string(),
            });
            current = e.cause.and_then(|c| timeline.iter().find(|x| x.id == c));
        }
        chain
    };
    let rolls: Vec<_> = timeline
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .collect();
    let bite = rolls[1];
    assert_eq!(bite.target, game.by_key("bunny"), "the Bunny is the roller");
    assert_eq!(
        chain(bite),
        [
            "roll",
            "call check",
            "call skill_check",
            "rule angry_bite",
            "event round_passes []",
            "time passed",
            "time answered",
            "time requested",
            "action hit"
        ]
    );
    // It bites Uugh because the miss angered it, with Uugh as the provoker.
    let angered = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "QUARRY"))
        .unwrap();
    assert_eq!(
        chain(angered),
        [
            "QUARRY changed",
            "rule bite_back",
            "event provoked []",
            "call startle",
            "call check",
            "action hit"
        ]
    );
}

#[test]
fn a_vorpal_bite_bonks_uugh() {
    // Seed 4: the hit misses, and the Bunny bites with a 5, a special
    // success (at most a fifth of its Bite, 30 / 5 = 6): vorpal, so it bonks
    // twice as hard, 6, and Uugh is bonked.
    let mut game = armed(4);
    take(&mut game, "Hit Vorpal Bunny");
    let log = game.event_log();
    assert!(
        log.contains(
            &"Vorpal Bunny bite Uugh: rolled 5, needed 30 or less. VORPAL BITE!".to_string()
        ),
        "{log:?}"
    );
    assert_eq!(number(&game, "uugh", "LIF"), Value::whole(-1));
    assert_eq!(number(&game, "uugh", "BONKED"), Value::Bool(true));
    assert_eq!(
        game.ended().as_deref(),
        Some("Uugh bonked by bunny. Uugh sleep now, hungry.")
    );
}

#[test]
fn the_rabbit_hides_and_the_bunny_stays() {
    // Seed 3: two throws at the Rabbit miss (54, then 62 and 30 keeping 62).
    let mut game = seeded(3);
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Rabbit",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    assert_eq!(game.whereabouts(game.by_key("rabbit").unwrap()), "Burrow");
    assert!(game.ended().is_none(), "the Bunny is still there");
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(labels.iter().all(|l| !l.contains("Rabbit")), "{labels:?}");

    // Five rounds later (the throw's own round is the first) it comes
    // back, far away, and its scares have worn off.
    for _ in 0..3 {
        take(&mut game, "Wait");
    }
    assert_eq!(game.whereabouts(game.by_key("rabbit").unwrap()), "Burrow");
    take(&mut game, "Wait");
    assert_eq!(game.whereabouts(game.by_key("rabbit").unwrap()), "Outside");
    assert_eq!(
        number(&game, "rabbit", "DISTANCE"),
        Value::String("far".into())
    );
    assert_eq!(number(&game, "rabbit", "STARTLED"), Value::whole(0));
    assert!(
        game.event_log()
            .contains(&"Rabbit peek out of burrow, far away.".to_string()),
        "{:?}",
        game.event_log()
    );
}

#[test]
fn waiting_lets_a_scare_wear_off() {
    // Seed 3: the first throw at the Rabbit misses, so it is nervous. Three
    // rounds later (the throw's own round is the first) the scare wears off.
    let mut game = seeded(3);
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    assert_eq!(number(&game, "rabbit", "STARTLED"), Value::whole(1));
    take(&mut game, "Wait");
    assert_eq!(number(&game, "rabbit", "STARTLED"), Value::whole(1));
    take(&mut game, "Wait");
    assert_eq!(number(&game, "rabbit", "STARTLED"), Value::whole(0));
    // It hopped closer after the miss, so, calm again, it is easy to hit.
    assert_eq!(
        number(&game, "rabbit", "MOOD"),
        Value::String("unaware: easy to hit".into())
    );
}

#[test]
fn an_angry_bunny_gives_chase_until_its_anger_fades() {
    // Seed 1: the hit misses and the Bunny bites (20). Running to the Cave
    // does not help: it follows, and bites again (91, a miss) a round
    // later. After three rounds its anger has faded, and it stops biting.
    let mut game = armed(1);
    take(&mut game, "Hit Vorpal Bunny");
    assert_eq!(number(&game, "bunny", "ANGER"), Value::whole(2));
    take(&mut game, "Go to Cave");
    assert_eq!(game.whereabouts(game.by_key("bunny").unwrap()), "Cave");
    let bites = |game: &Game<MemoryStorage>| {
        game.event_log()
            .iter()
            .filter(|l| l.starts_with("Vorpal Bunny bite Uugh"))
            .count()
    };
    assert_eq!(bites(&game), 1, "it chases in the round Uugh runs");
    take(&mut game, "Wait");
    assert_eq!(bites(&game), 2);
    assert_eq!(number(&game, "bunny", "ANGER"), Value::whole(0));
    for _ in 0..3 {
        take(&mut game, "Wait");
    }
    assert_eq!(bites(&game), 2, "no more bites once its anger has faded");
    assert!(
        game.event_log()
            .contains(&"Vorpal Bunny chase Uugh!".to_string())
    );
}

#[test]
fn a_beast_never_runs_away_or_becomes_watchful() {
    // Seed 28: four hits miss, so the Bunny is startled four times, and all
    // its bites miss. The first two scares have worn off by the fourth
    // (see startle in procedures.charmrpg).
    let mut game = armed(28);
    for _ in 0..4 {
        take(&mut game, "Hit Vorpal Bunny");
        // A beast does not become watchful, so there is no disadvantage.
        let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
        assert!(
            labels.contains(&"Hit Vorpal Bunny (50%, it bite back)".to_string()),
            "{labels:?}"
        );
    }
    assert_eq!(number(&game, "bunny", "STARTLED"), Value::whole(2));
    assert_eq!(game.whereabouts(game.by_key("bunny").unwrap()), "Outside");
    assert!(!game.event_log().iter().any(|l| l.contains("run away")));
    assert!(
        game.event_log()
            .iter()
            .any(|l| l.ends_with("Miss! Vorpal Bunny angry!")),
        "{:?}",
        game.event_log()
    );
    assert_eq!(number(&game, "uugh", "LIF"), Value::whole(5));
    assert!(game.ended().is_none());
}

#[test]
fn a_bonked_creature_is_no_longer_caught_unaware() {
    // Seed 2, with the Stone: the first throw at the near, unstartled
    // Bunny gets the unaware -1d20 (11, total 4) and hits; once bonked,
    // the second (37) does not.
    let mut game = seeded(2);
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Vorpal Bunny",
    ] {
        take(&mut game, label);
    }
    assert_eq!(number(&game, "bunny", "WARY"), Value::Bool(true));
    let unaware = |game: &Game<MemoryStorage>| {
        game.timeline()
            .unwrap()
            .iter()
            .filter(|e| {
                matches!(&e.kind, EntryKind::Roll { record, .. }
                if record.steps.iter().any(|s| s.source.contains("unaware")))
            })
            .count()
    };
    assert_eq!(unaware(&game), 1);
    take(&mut game, "Pick up Stone");
    take(&mut game, "Throw Stone at Vorpal Bunny");
    assert_eq!(unaware(&game), 1, "the second throw is not unaware");
}

#[test]
fn ducking_turns_a_bite_into_a_miss_but_leaves_uugh_off_balance() {
    // Seed 1: the hit misses, and the Bunny rolls 20 to bite, needing 30 or
    // less. Ducking adds 20, so 40 misses.
    let mut game = armed(1);
    take_ducking(&mut game, "Hit Vorpal Bunny");
    assert_eq!(number(&game, "uugh", "LIF"), Value::whole(5));
    let log = game.event_log();
    let duck = log.iter().position(|l| l == "Uugh duck!");
    let bite = log
        .iter()
        .position(|l| l == "Vorpal Bunny bite Uugh: rolled 20, total 40, needed 30 or less. Miss!");
    assert!(
        matches!((duck, bite), (Some(d), Some(b)) if d < b),
        "{log:?}"
    );
    assert_eq!(number(&game, "uugh", "REACTIONS"), Value::whole(0));
    assert!(off_balance(&game), "a status since MVP 14");
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(
        labels.contains(&"Hit Vorpal Bunny (50%, disadvantage, it bite back)".to_string()),
        "{labels:?}"
    );
    // The duck is traced to the Prompt's answer: the change to the bite is
    // made by the reaction, which the roll event started.
    let timeline = game.timeline().unwrap();
    let change = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::RollChanged { .. }))
        .unwrap();
    assert!(
        matches!(&change.kind, EntryKind::RollChanged { step, .. } if step.source == "reaction duck by Uugh")
    );
    let reaction = timeline
        .iter()
        .find(|e| Some(e.id) == change.cause)
        .unwrap();
    assert!(matches!(
        reaction.kind,
        EntryKind::Reaction {
            yes: true,
            by: Answerer::Player,
            ..
        }
    ));
    let event = timeline
        .iter()
        .find(|e| Some(e.id) == reaction.cause)
        .unwrap();
    assert!(matches!(&event.kind, EntryKind::Event { event, .. } if event == "engine.roll_made"));

    // A round later, Uugh is steady again, with his reaction back.
    take(&mut game, "Wait");
    assert!(!off_balance(&game));
    assert_eq!(number(&game, "uugh", "REACTIONS"), Value::whole(1));
}

#[test]
fn a_lucky_shell_rerolls_a_die_of_96_or_more() {
    // Seed 13, carrying the Shiny shell: the throw at the Rabbit has
    // advantage, and one of its dice is 96 or more, so it is re-rolled.
    let mut game = seeded(13);
    for label in [
        "Wake up",
        "Pick up Shiny shell",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    assert!(
        game.event_log()
            .contains(&"Lucky! Uugh roll again.".to_string())
    );
    let record = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(*record.clone()),
            _ => None,
        })
        .unwrap();
    let rerolled: Vec<i64> = record.dice.iter().flat_map(|d| d.rerolls.clone()).collect();
    assert_eq!(rerolled.len(), 1);
    assert!(rerolled[0] >= 96, "{rerolled:?}");
    assert!(
        record
            .steps
            .iter()
            .any(|s| s.kind == RollStepKind::Rerolled && s.source == "rule lucky_reroll")
    );
}
