//! Editing a finished Dicey character: the change between two finishes,
//! applied to the character as play left it (see Editing a character in play in docs/engine/characters.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::{GameDefinition, Revisit};
use charming_rpg_engine::draft::{self, Draft, DraftError, Request};
use charming_rpg_engine::edit::{self, Change, Current, Keep};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{content, id, number};

fn dicey() -> GameDefinition {
    charming_rpg_dsl::load_system(&content("systems/dicey"))
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn value(game: &GameDefinition, draft: &mut Draft, step: &str, id: &str, n: i64) {
    let request = Request::Value {
        id: id.into(),
        value: number(n),
    };
    draft::choose(game, draft, step, &request).unwrap();
}

fn pick(
    game: &GameDefinition,
    draft: &mut Draft,
    step: &str,
    chosen: &[&str],
) -> Result<(), DraftError> {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, draft, step, &Request::Picked { chosen }).map(|_| ())
}

/// Sable: Brawn and Finesse 4, the rest 3, Fencing 2, a cudgel, and at
/// least 10 coin rolled.
fn sable(game: &GameDefinition) -> Draft {
    (1..)
        .find_map(|seed| {
            let mut d = draft::new_draft(game, seed).unwrap();
            let name = Request::Text {
                text: "Sable".into(),
            };
            draft::choose(game, &mut d, "name", &name).unwrap();
            for (id, n) in [
                ("BRAWN", 4),
                ("FINESSE", 4),
                ("GRIT", 3),
                ("WITS", 3),
                ("NERVE", 3),
                ("CHARM", 3),
            ] {
                value(game, &mut d, "attributes", id, n);
            }
            value(game, &mut d, "skills", "FENCING", 2);
            draft::roll(game, &mut d, "coin", false).unwrap();
            if d.rolls["coin"].total < number(10) {
                return None;
            }
            pick(game, &mut d, "weapon", &["cudgel"]).unwrap();
            Some(d)
        })
        .unwrap()
}

/// Sable as made, and an edit of her.
fn made(game: &GameDefinition) -> (Draft, Current) {
    let d = sable(game);
    let now: Current = draft::finish(game, &d).unwrap().into();
    (edit::start(game, &d, "c1", "Sable", None), now)
}

fn change(game: &GameDefinition, d: &Draft, now: &Current) -> Change {
    edit::change(game, d, now).unwrap()
}

fn lines(c: &Change) -> Vec<String> {
    c.values
        .iter()
        .map(|v| match &v.because {
            Some(b) => format!("{} {} → {}, from {b}", v.label, v.was, v.will),
            None => format!("{} {} → {}", v.label, v.was, v.will),
        })
        .collect()
}

#[test]
fn retraining_a_skill_is_the_difference_and_needs_the_gm() {
    let game = dicey();
    let (mut d, now) = made(&game);
    // Nothing changed yet
    let c = change(&game, &d, &now);
    assert!(c.is_empty(), "{c:?}");
    assert!(c.steps.is_empty());
    value(&game, &mut d, "skills", "FENCING", 0);
    value(&game, &mut d, "skills", "LORE", 2);
    let c = change(&game, &d, &now);
    assert_eq!(lines(&c), ["Fencing 2 → 0", "Lore 0 → 2"]);
    assert_eq!(c.steps, ["Skills"]);
    assert!(c.needs_gm, "Skills is `revisit = \"gm\"`");
    assert!(c.can_apply());
    assert_eq!(c.summary(), "Skills, Fencing 2 → 0, Lore 0 → 2");
    // Applied in the library, it is the character with the change
    let after = edit::apply(&c, &now);
    assert_eq!(after.attributes["LORE"], Value::whole(2));
    assert_eq!(after.attributes["FENCING"], Value::whole(0));
    // The stored choices become the edit's
    let kept = edit::made_from(&d);
    assert!(kept.editing.is_none());
    assert_eq!(kept.choices, d.choices);
}

#[test]
fn review_says_an_edit_changes_nothing_until_applied() {
    // A new character's Review speaks of the library; an edit's, of the
    // character it edits
    let game = dicey();
    let review = |d: &Draft| {
        let view = draft::view(&game, d).unwrap();
        view.steps.last().unwrap().short.clone().unwrap()
    };
    let (d, _) = made(&game);
    assert_eq!(
        review(&sable(&game)),
        "Check everything. Finishing adds this character to your library."
    );
    assert_eq!(
        review(&d),
        "Check what changes. Nothing on Sable changes until the edit is applied."
    );
}

#[test]
fn an_edit_may_go_to_any_step_however_the_character_was_made() {
    // Sable was made by choosing alone, as a client of the API may, so only
    // her first step was ever reached
    let game = dicey();
    let (d, _) = made(&game);
    let view = draft::view(&game, &d).unwrap();
    let unreached: Vec<_> = view
        .steps
        .iter()
        .filter(|s| !s.reached)
        .map(|s| &s.id)
        .collect();
    assert!(unreached.is_empty(), "{unreached:?}");
}

#[test]
fn life_lost_in_play_stays_lost() {
    let game = dicey();
    let (mut d, mut now) = made(&game);
    assert_eq!(now.attributes["LIFE"], Value::whole(14));
    // Play: Sable is hurt
    now.attributes.insert("LIFE".into(), Value::whole(9));
    value(&game, &mut d, "attributes", "NERVE", 2);
    value(&game, &mut d, "attributes", "GRIT", 4);
    let c = change(&game, &d, &now);
    assert_eq!(
        lines(&c),
        ["Grit 3 → 4", "Life 9 → 11, from Grit 3 → 4", "Nerve 3 → 2"]
    );
    assert_eq!(c.steps, ["Attributes"]);
}

#[test]
fn coin_belongs_to_play_and_is_kept() {
    let game = dicey();
    let (mut d, mut now) = made(&game);
    now.attributes.insert("COIN".into(), Value::whole(2));
    // Haggling makes the cudgel cheaper, so the new finish has more coin left
    value(&game, &mut d, "skills", "HAGGLING", 1);
    let c = change(&game, &d, &now);
    assert_eq!(lines(&c), ["Haggling 0 → 1"]);
    assert_eq!(c.notes.len(), 1, "{:?}", c.notes);
    assert!(
        c.notes[0].starts_with("Coin: kept at 2 (the edit would have made it "),
        "{:?}",
        c.notes
    );
}

#[test]
fn a_fixed_step_cannot_change_and_keeps_its_roll() {
    let game = dicey();
    let (mut d, _) = made(&game);
    let e = pick(&game, &mut d, "weapon", &["maul"]);
    assert_eq!(
        e,
        Err(DraftError::Refused(
            "Weapon cannot be changed once the character is made".into()
        ))
    );
    let e = draft::roll(&game, &mut d, "coin", false);
    assert!(matches!(e, Err(DraftError::Refused(_))), "{e:?}");
    // Charm changes the coin's dice, and a fixed step owes no new roll
    value(&game, &mut d, "attributes", "CHARM", 2);
    value(&game, &mut d, "attributes", "GRIT", 4);
    let view = draft::view(&game, &d).unwrap();
    let coin = view.steps.iter().find(|s| s.id == "coin").unwrap();
    assert!(coin.fixed);
    assert_eq!(coin.revisit, "never");
    assert!(!coin.roll.as_ref().unwrap().stale);
    assert!(
        view.problems.iter().all(|p| p.step != "coin"),
        "{:?}",
        view.problems
    );
    let skills = view.steps.iter().find(|s| s.id == "skills").unwrap();
    assert!(!skills.fixed);
    assert_eq!(skills.revisit, "gm");
    // A draft which is not an edit has nothing fixed
    let fresh = draft::new_draft(&game, 1).unwrap();
    let view = draft::view(&game, &fresh).unwrap();
    assert!(view.steps.iter().all(|s| !s.fixed));
}

#[test]
fn a_name_changed_in_play_clashes_until_answered() {
    let game = dicey();
    let (mut d, mut now) = made(&game);
    // The GM renamed her
    now.name = "Scarlet".into();
    let rename = Request::Text {
        text: "Rouge".into(),
    };
    draft::choose(&game, &mut d, "name", &rename).unwrap();
    let c = change(&game, &d, &now);
    assert!(!c.needs_gm, "Name keeps the default, \"always\"");
    assert_eq!(c.clashes.len(), 1);
    let clash = &c.clashes[0];
    assert_eq!(
        (clash.made.as_str(), clash.now.as_str(), clash.edit.as_str()),
        ("Sable", "Scarlet", "Rouge")
    );
    assert!(!c.can_apply());
    assert!(c.values.is_empty());
    d.editing
        .as_mut()
        .unwrap()
        .answers
        .insert("name".into(), Keep::Now);
    let c = change(&game, &d, &now);
    assert!(c.can_apply());
    assert!(c.values.is_empty());
    d.editing
        .as_mut()
        .unwrap()
        .answers
        .insert("name".into(), Keep::Edit);
    let c = change(&game, &d, &now);
    assert_eq!(lines(&c), ["Name Scarlet → Rouge"]);
    assert_eq!(edit::apply(&c, &now).name, "Rouge");
}

#[test]
fn an_item_lost_in_play_is_not_taken_away_again() {
    let mut game = dicey();
    let process = game.choice_process.as_mut().unwrap();
    for s in &mut process.steps {
        s.revisit = Revisit::Always;
    }
    let (mut d, mut now) = made(&game);
    pick(&game, &mut d, "weapon", &["paring_knife"]).unwrap();
    let c = change(&game, &d, &now);
    assert_eq!(c.removed.len(), 1);
    assert_eq!(c.removed[0].label, "Cudgel");
    assert_eq!(c.added[0].label, "Paring knife");
    // Play: the cudgel was lost
    now.items.clear();
    let c = change(&game, &d, &now);
    assert!(c.removed.is_empty());
    // A cheaper weapon leaves more coin, which play keeps
    assert_eq!(
        c.notes,
        [
            "Coin: kept at 14 (the edit would have made it 16)",
            "Cudgel: not taken away, as the character no longer has it"
        ]
    );
    let after = edit::apply(&c, &now);
    let held: Vec<_> = after.items.iter().map(|i| i.definition.as_str()).collect();
    assert_eq!(held, ["paring_knife"]);
}

#[test]
fn an_edit_which_breaks_the_rules_cannot_be_applied() {
    let game = dicey();
    let (mut d, now) = made(&game);
    // 14 points must all be spent
    value(&game, &mut d, "attributes", "NERVE", 2);
    let c = change(&game, &d, &now);
    assert!(!c.can_apply());
    assert!(c.problems[0].contains("still to spend"), "{:?}", c.problems);
}

/// A Dicey yard, with Sable in its first seat, brought from a library.
fn seated(game: &GameDefinition) -> (Game<MemoryStorage>, Draft, Current) {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/dicey"), &content("scenarios/dicey_start"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut world =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let d = sable(game);
    let made = draft::finish(game, &d).unwrap();
    let seat = id(&world, "first_hero");
    let filled = world
        .seat_character(
            seat,
            &made.name,
            &made.attributes,
            &made.items,
            Some(&d),
            &[],
        )
        .unwrap();
    assert!(matches!(filled, Outcome::Accepted { .. }), "{filled:?}");
    (world, d, made.into())
}

#[test]
fn a_seat_keeps_the_choices_it_was_made_from() {
    let game = dicey();
    let (world, d, _) = seated(&game);
    let seat = id(&world, "first_hero");
    let kept = world.seat_choices(seat).unwrap();
    assert_eq!(kept.made_from, d);
    // Not as attributes, so no rule can read them
    assert!(
        world
            .world()
            .entity(seat)
            .unwrap()
            .stored
            .keys()
            .all(|k| k != "made_from")
    );
    let back = world.returned_character(seat);
    assert_eq!(back.choices.unwrap().made_from, d);
}

#[test]
fn an_edit_in_a_world_is_one_gm_edit_and_keeps_play() {
    let game = dicey();
    let (mut world, d, _) = seated(&game);
    let seat = id(&world, "first_hero");
    // Play: Sable is hurt
    world
        .edit(
            charming_rpg_engine::world::Edit::Set {
                entity: seat,
                attribute: "LIFE".into(),
                value: Value::whole(9),
            },
            None,
        )
        .unwrap();
    let mut e = edit::start(&game, &d, "first_hero", "Sable", Some("yard"));
    value(&game, &mut e, "attributes", "NERVE", 2);
    value(&game, &mut e, "attributes", "GRIT", 4);
    let now = world.current_character(seat);
    let c = change(&game, &e, &now);
    assert_eq!(
        c.summary(),
        "Attributes, Grit 3 → 4, Life 9 → 11, Nerve 3 → 2"
    );
    let applied = edit::AppliedEdit {
        at: 0,
        world: Some("yard".into()),
        change: c,
    };
    let before = world.timeline().unwrap().len();
    let done = world
        .apply_character_edit(
            seat,
            "Ann's Sable edited: Attributes".into(),
            applied,
            edit::made_from(&e),
            &edit::rolled(&e),
        )
        .unwrap();
    assert!(matches!(done, Outcome::Accepted { .. }), "{done:?}");
    assert_eq!(world.attribute(seat, "LIFE").unwrap(), Value::whole(11));
    assert_eq!(world.attribute(seat, "GRIT").unwrap(), Value::whole(4));
    // One edit, which caused every change
    let entries = &world.timeline().unwrap()[before..];
    let EntryKind::Edited { reason, .. } = &entries[0].kind else {
        panic!("{:?}", entries[0]);
    };
    assert_eq!(reason.as_deref(), Some("Ann's Sable edited: Attributes"));
    let changed = entries
        .iter()
        .filter(|x| matches!(x.kind, EntryKind::AttributeChanged { .. }))
        .count();
    assert_eq!(changed, 3);
    assert!(
        entries[1..].iter().all(|x| x.cause == Some(entries[0].id)),
        "{entries:?}"
    );
    // The world's copy of the choices is the edit's, and the edit is kept
    let kept = world.seat_choices(seat).unwrap();
    assert_eq!(kept.made_from.choices, e.choices);
    assert!(kept.made_from.editing.is_none());
    assert_eq!(kept.edits.len(), 1);
}
