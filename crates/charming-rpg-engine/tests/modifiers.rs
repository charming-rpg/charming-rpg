//! Roll modifiers before the roll (see Before the roll: roll modifiers in docs/dsl/rolls.md), in "Uugh!" with fixed seeds.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{EntryKind, RollRecord};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::seeded;

/// Takes the action with this label, or this label followed by a chance.
fn take(game: &mut Game<MemoryStorage>, label: &str) {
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
    let outcome = game
        .submit(&option.action.clone(), &option.inputs.clone())
        .unwrap();
    assert!(
        matches!(outcome, Outcome::Accepted { .. }),
        "{label}: {outcome:?}"
    );
}

fn rolls(game: &Game<MemoryStorage>) -> Vec<RollRecord> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(*record.clone()),
            _ => None,
        })
        .collect()
}

fn faces(r: &RollRecord) -> Vec<(i64, bool)> {
    r.dice
        .iter()
        .filter(|d| d.source.is_none())
        .map(|d| (d.face, d.kept))
        .collect()
}

fn steps(r: &RollRecord) -> Vec<String> {
    r.steps
        .iter()
        .map(|s| format!("{} {} [{}]", s.kind, s.detail, s.source))
        .collect()
}

#[test]
fn a_lucky_shell_gives_advantage() {
    // Seed 1: 2d100 keeping the lower, which is better in "Uugh!": 66 and 20, keeping 20.
    let mut game = seeded(1);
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
    let r = &rolls(&game)[0];
    assert_eq!(r.notation, "2d100kl1");
    assert_eq!(faces(r), [(66, false), (20, true)]);
    assert_eq!(r.flags.get("advantage"), Some(&1));
    assert!(
        steps(r).contains(&"flag advantage [roll modifier lucky_charm on Shiny shell]".to_string()),
        "{:?}",
        steps(r)
    );
    assert_eq!(r.succeeded, Some(true));
    assert_eq!(game.ended().as_deref(), Some("Uugh eat tonight!"));
}

#[test]
fn a_watchful_rabbit_gives_disadvantage() {
    // Seed 1, without the shell: the first throw misses (66), so the
    // Rabbit is watchful; the second has disadvantage: 20 and 91, keeping 91.
    let mut game = seeded(1);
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
    let r = &rolls(&game)[1];
    assert_eq!(r.notation, "2d100kh1");
    assert_eq!(faces(r), [(20, false), (91, true)]);
    assert!(
        steps(r).contains(&"flag disadvantage [roll modifier watchful on Rabbit]".to_string()),
        "{:?}",
        steps(r)
    );
    assert_eq!(r.succeeded, Some(false));
    assert_eq!(game.ended().as_deref(), Some("Uugh hungry tonight."));
}

#[test]
fn advantage_and_disadvantage_cancel_out() {
    // Seed 3, with the shell: advantage misses (54 and 62); then advantage
    // and disadvantage cancel, so one die is rolled: 30, a hit.
    let mut game = seeded(3);
    for label in [
        "Wake up",
        "Pick up Shiny shell",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
        "Throw Stone at Rabbit",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    let r = &rolls(&game)[1];
    assert_eq!(r.notation, "1d100");
    assert_eq!((r.flags["advantage"], r.flags["disadvantage"]), (1, 1));
    assert_eq!(r.total.to_string(), "30");
    assert_eq!(r.succeeded, Some(true));
}

#[test]
fn an_unaware_rabbit_adds_dice_to_the_roll() {
    // Seed 2: Sneak succeeds (11), so the Rabbit is near but not startled;
    // the throw rolls 27 and gets -1d20 = -12, for 15.
    let mut game = seeded(2);
    for label in [
        "Wake up",
        "Go to Outside",
        "Sneak up on Rabbit",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    let r = &rolls(&game)[1];
    assert_eq!(
        (r.natural.to_string(), r.total.to_string()),
        ("27".into(), "15".into())
    );
    let added: Vec<_> = r.dice.iter().filter(|d| d.source.is_some()).collect();
    assert_eq!(added.len(), 1);
    assert!(added[0].negative);
    assert_eq!(
        added[0].source.as_deref(),
        Some("roll modifier unaware on Rabbit")
    );
    assert!(
        steps(r).contains(&"added -1d20 = -12 [roll modifier unaware on Rabbit]".to_string()),
        "{:?}",
        steps(r)
    );
    assert!(
        game.event_log()
            .iter()
            .any(|l| l.starts_with("Uugh throw Stone at Rabbit: rolled 27, total 15, needed 60")),
        "{:?}",
        game.event_log()
    );
}

#[test]
fn labels_show_flags_and_what_a_miss_would_do() {
    // Seed 3, with the shell: the first throw has advantage, and both dice
    // are shown; after the miss, advantage and disadvantage cancel, and a
    // second miss would make the Rabbit run.
    let mut game = seeded(3);
    for label in [
        "Wake up",
        "Pick up Shiny shell",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
    ] {
        take(&mut game, label);
    }
    let labels = |game: &Game<MemoryStorage>| -> Vec<String> {
        game.actions().into_iter().map(|o| o.label).collect()
    };
    assert!(
        labels(&game).contains(&"Throw Stone at Rabbit (40%, advantage)".to_string()),
        "{:?}",
        labels(&game)
    );
    take(&mut game, "Throw Stone at Rabbit");
    assert!(
        game.event_log()
            .iter()
            .any(|l| l
                .starts_with("Uugh throw Stone at Rabbit: rolled 54 and 62, keep 54, needed 40")),
        "{:?}",
        game.event_log()
    );
    take(&mut game, "Pick up Stone");
    assert!(
        labels(&game).contains(&"Throw Stone at Rabbit (60%, miss and Rabbit run)".to_string()),
        "{:?}",
        labels(&game)
    );
}

#[test]
fn labels_show_the_chance() {
    let mut game = seeded(1);
    take(&mut game, "Wake up");
    take(&mut game, "Go to Outside");
    take(&mut game, "Pick up Stone");
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(
        labels.contains(&"Throw Stone at Rabbit (40%)".to_string()),
        "{labels:?}"
    );
    assert!(
        labels.contains(&"Sneak up on Rabbit (30%)".to_string()),
        "{labels:?}"
    );
}

#[test]
fn listing_actions_never_rolls() {
    let mut game = seeded(1);
    take(&mut game, "Wake up");
    take(&mut game, "Go to Outside");
    let before = game.world().rng;
    for _ in 0..20 {
        game.actions();
        game.view("play", None).unwrap();
    }
    assert_eq!(game.world().rng, before);
}
