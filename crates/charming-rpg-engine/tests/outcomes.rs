//! Graded outcomes: grades, extras and a roll's margin (see Outcomes in docs/dsl/rolls.md), in a
//! small game system whose rolls are replaced by a number the test chooses,
//! so each grade can be reached on purpose.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
use charming_rpg_engine::world::{Edit, Input, Inputs, Value};
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{act, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "FORCE" {
    type    = number
    default = 0
  }
  attribute "SKILL" {
    type    = number
    default = 50
  }
  attribute "SEEN" {
    type    = string
    default = ""
  }
  attribute "GOOD" {
    type    = bool
    default = false
  }
}
entity_type "place" {}
roll_tag "forced" {}
roll_tag "late" {}

# A fumble below the default, and a special above success
outcome "check" {
  grade "fumble" {}
  grade "failure" {}
  grade "success" {}
  grade "special" {
    label = "Special"
  }
  # Not in the order of their names, so the order they are shown in is
  # the outcome's
  extra "lucky" {}
  extra "improves" {
    type  = number
    label = "Improves"
  }

  default       = failure
  succeeds_from = success
}

procedure "check" {
  param "tags" {}

  roll "check" {
    dice    = "1d100"
    tags    = param.tags
    outcome = check
    margin  = self.SKILL - this.total
    # Not in the outcome's order, which is the order recorded
    grades {
      special = this.margin >= 0 && this.total <= floor(self.SKILL / 5)
      fumble  = this.total >= 96
      success = this.margin >= 0
    }
    extras {
      improves = this.margin >= 0 && this.total <= 100 - self.SKILL ? min(0.5, 0.1 + 0.1 * floor(this.margin / 20)) : 0
      lucky    = this.total == 7
    }
  }

  result {
    grade = roll.check.grade
  }
}

# A roll which only passes or fails, with a margin
procedure "plain" {
  roll "plain" {
    dice     = "1d100"
    tags     = [forced]
    margin   = self.SKILL - this.total
    succeeds = this.margin >= 0
  }
}

# Each roll is replaced by the roller's FORCE, so a test chooses it
rule "force" {
  on    = engine.roll_made
  rolls = [forced]
  effect "replace_roll" {
    roll  = trigger.roll
    value = trigger.roll.roller.FORCE
  }
}
# Once its outcome is known, a late roll becomes a 1
rule "late" {
  on    = engine.roll_resolved
  rolls = [late]
  effect "replace_roll" {
    roll  = trigger.roll
    value = 1
  }
}
# Rules read the grade and extras of the roll
rule "seen" {
  on    = engine.roll_resolved
  rolls = [forced]
  when  = trigger.roll.grade != null
  effect "set" {
    attribute = trigger.roll.roller.SEEN
    value     = "${trigger.roll.grade}%{ if trigger.roll.extra.lucky } lucky%{ endif }"
  }
}

action "roll" {
  label = "Roll"
  actor = being
  effect "check" "c" {
    tags = [roll_tag.forced]
  }
  effect "set" {
    attribute = self.GOOD
    value     = call.c.grade >= outcome.check.success
  }
}
action "roll_late" {
  label = "Roll late"
  actor = being
  effect "check" {
    tags = [roll_tag.forced, roll_tag.late]
  }
}
action "roll_plain" {
  label = "Roll plain"
  actor = being
  effect "plain" {}
}

scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
"#;

fn number(text: &str) -> Decimal {
    Decimal::parse(text).unwrap()
}

/// Rolls, as if the dice gave `force`.
fn roll_at(force: i64, action: &str) -> Game<MemoryStorage> {
    let mut game = world(GAME, 0);
    let entity = game.by_key("hero").unwrap();
    let set = Edit::Set {
        entity,
        attribute: "FORCE".into(),
        value: Value::whole(force),
    };
    game.edit(set, None).unwrap();
    let outcome = act(&mut game, action);
    assert!(
        matches!(outcome, charming_rpg_engine::Outcome::Accepted { .. }),
        "{outcome:?}"
    );
    game
}

fn last_roll(game: &Game<MemoryStorage>) -> (RollRecord, String) {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some((*record.clone(), game.entry_text(e, false))),
            _ => None,
        })
        .unwrap()
}

fn hero(game: &Game<MemoryStorage>, attribute: &str) -> Value {
    game.attribute(game.by_key("hero").unwrap(), attribute)
        .unwrap()
}

fn grade(record: &RollRecord) -> &str {
    &record.grade.as_ref().unwrap().grade
}

#[test]
fn the_grade_is_the_highest_whose_condition_holds() {
    let game = roll_at(10, "roll");
    let (record, _) = last_roll(&game);
    // Success and special both hold
    assert_eq!(grade(&record), "special");
    assert_eq!(record.succeeded, Some(true));
    assert_eq!(hero(&game, "GOOD"), Value::Bool(true));
}

#[test]
fn no_condition_holding_gives_the_default() {
    let game = roll_at(60, "roll");
    let (record, _) = last_roll(&game);
    assert_eq!(grade(&record), "failure");
    assert_eq!(record.succeeded, Some(false));
    assert_eq!(hero(&game, "GOOD"), Value::Bool(false));
}

#[test]
fn a_grade_can_be_below_the_default() {
    let game = roll_at(99, "roll");
    let (record, text) = last_roll(&game);
    assert_eq!(grade(&record), "fumble");
    assert_eq!(record.succeeded, Some(false));
    assert_eq!(record.margin, Some(number("-49")));
    assert!(text.contains(" fumble, margin -49"), "{text}");
}

#[test]
fn extras_are_worked_out_beside_the_grade() {
    let game = roll_at(7, "roll");
    let (record, text) = last_roll(&game);
    assert_eq!(grade(&record), "special");
    assert_eq!(record.margin, Some(number("43")));
    // 0.1, and 0.1 for each 20 of the margin
    assert_eq!(
        record.extras.get("improves"),
        Some(&Value::Number(number("0.3")))
    );
    assert_eq!(record.extras.get("lucky"), Some(&Value::Bool(true)));
    assert!(
        text.contains(" special, lucky, improves 0.3, margin 43 (from "),
        "{text}"
    );
    assert_eq!(hero(&game, "SEEN"), Value::String("special lucky".into()));
}

#[test]
fn an_extra_not_shown_is_false_or_0() {
    let game = roll_at(60, "roll");
    let (record, text) = last_roll(&game);
    assert_eq!(
        record.extras.get("improves"),
        Some(&Value::Number(Decimal::ZERO))
    );
    assert_eq!(record.extras.get("lucky"), Some(&Value::Bool(false)));
    assert!(!text.contains("improves"), "{text}");
    assert_eq!(hero(&game, "SEEN"), Value::String("failure".into()));
}

#[test]
fn a_roll_changed_after_its_outcome_is_graded_again() {
    let game = roll_at(60, "roll_late");
    let (record, _) = last_roll(&game);
    assert_eq!(grade(&record), "special");
    assert_eq!(record.margin, Some(number("49")));
    assert_eq!(
        record.extras.get("improves"),
        Some(&Value::Number(number("0.3")))
    );
    let outcome = record
        .steps
        .iter()
        .find(|s| s.kind == charming_rpg_engine::timeline::RollStepKind::Outcome)
        .unwrap();
    assert_eq!(outcome.detail, "failure, margin -10");
}

#[test]
fn every_condition_is_recorded_with_what_it_read() {
    let game = roll_at(45, "roll");
    let reads = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { graded_reads, .. } => Some(graded_reads.clone()),
            _ => None,
        })
        .unwrap();
    let names: Vec<&str> = reads.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "margin",
            "grade.fumble",
            "grade.success",
            "grade.special",
            "extra.lucky",
            "extra.improves"
        ]
    );
    let margin = &reads[0].1;
    assert_eq!(margin, &["SKILL of Hero = 50", "this.total = 45"]);
}

#[test]
fn a_roll_which_passes_or_fails_can_have_a_margin() {
    let game = roll_at(45, "roll_plain");
    let (record, text) = last_roll(&game);
    assert_eq!(record.grade, None);
    assert_eq!(record.succeeded, Some(true));
    assert_eq!(record.margin, Some(number("5")));
    assert!(text.contains(" succeeded, margin 5"), "{text}");
}

fn load_errors(text: &str) -> String {
    match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

/// The game with `from` replaced by `to`, which must be in it.
fn changed(from: &str, to: &str) -> String {
    assert!(GAME.contains(from), "{from}");
    GAME.replacen(from, to, 1)
}

#[test]
fn the_test_game_loads() {
    assert_eq!(load_errors(GAME), "");
}

#[test]
fn a_misspelt_grade_or_extra_is_an_error() {
    let errors = load_errors(&changed(
        "      special = this.margin",
        "      specal = this.margin",
    ));
    assert!(
        errors.contains("outcome `check` has no grade `specal`"),
        "{errors}"
    );
    assert!(errors.contains("did you mean `special`?"), "{errors}");
    let errors = load_errors(&changed("      lucky    = this", "      luck     = this"));
    assert!(
        errors.contains("outcome `check` has no extra `luck`"),
        "{errors}"
    );
}

#[test]
fn the_default_grade_has_no_condition() {
    let errors = load_errors(&changed(
        "      fumble  = this.total >= 96",
        "      failure = this.total >= 96",
    ));
    assert!(
        errors
            .contains("`failure` is the default grade of outcome `check`, so it has no condition"),
        "{errors}"
    );
}

#[test]
fn an_extra_holds_a_value_of_its_type() {
    let errors = load_errors(&changed(
        "      lucky    = this.total == 7",
        "      lucky    = 7",
    ));
    assert!(
        errors.contains("extra `lucky` must be true or false"),
        "{errors}"
    );
    let errors = load_errors(&changed(
        "      improves = this.margin >= 0 && this.total <= 100 - self.SKILL ? min(0.5, 0.1 + 0.1 * floor(this.margin / 20)) : 0",
        "      improves = this.margin >= 0",
    ));
    assert!(
        errors.contains("extra `improves` needs numbers"),
        "{errors}"
    );
}

#[test]
fn a_roll_has_an_outcome_or_succeeds() {
    let errors = load_errors(&changed(
        "    outcome = check\n",
        "    outcome = check\n    succeeds = true\n",
    ));
    assert!(
        errors.contains("has both `outcome` and `succeeds`"),
        "{errors}"
    );
    let errors = load_errors(&changed("    outcome = check\n", ""));
    assert!(
        errors.contains("`grades` needs the roll to have an `outcome`"),
        "{errors}"
    );
}

#[test]
fn an_outcome_names_its_default_and_where_success_starts() {
    let errors = load_errors(&changed(
        "  default       = failure",
        "  default       = fail",
    ));
    assert!(
        errors.contains("`default` must be one of the grades of outcome `check`"),
        "{errors}"
    );
    let errors = load_errors(&changed("  succeeds_from = success\n", ""));
    assert!(errors.contains("needs `succeeds_from`"), "{errors}");
}

#[test]
fn grades_compare_only_within_one_outcome() {
    let errors = load_errors(&changed(
        "value     = call.c.grade >= outcome.check.success",
        "value     = call.c.grade >= 2",
    ));
    assert!(
        errors.contains("this compares a grade with a number, which has no order with it"),
        "{errors}"
    );
    let errors = load_errors(&changed(
        "value     = call.c.grade >= outcome.check.success",
        "value     = call.c.grade == \"success\"",
    ));
    assert!(errors.contains("which are never equal"), "{errors}");
    let errors = load_errors(&changed(
        "value     = call.c.grade >= outcome.check.success",
        "value     = call.c.grade >= outcome.check.sucess",
    ));
    assert!(errors.contains("did you mean `success`?"), "{errors}");
}

/// A world of a game in `content/`.
fn content_world(system: &str, scenario: &str, seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &support::content(&format!("systems/{system}")),
        &support::content(&format!("scenarios/{scenario}")),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
        seed,
    )
    .unwrap()
}

fn set(game: &mut Game<MemoryStorage>, key: &str, attribute: &str, value: i64) {
    let entity = game.by_key(key).unwrap();
    let edit = Edit::Set {
        entity,
        attribute: attribute.into(),
        value: Value::whole(value),
    };
    game.edit(edit, None).unwrap();
}

/// Every roll called `name` on the Timeline.
fn rolls(game: &Game<MemoryStorage>, name: &str) -> Vec<RollRecord> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll {
                name: n, record, ..
            } if n == name => Some(*record.clone()),
            _ => None,
        })
        .collect()
}

fn faces(record: &RollRecord) -> Vec<i64> {
    record
        .dice
        .iter()
        .filter(|d| d.kept)
        .map(|d| d.face)
        .collect()
}

#[test]
fn a_dicey_pool_counts_hits_and_glitches() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let mut game = content_world("dicey", "dicey_start", seed);
        // Four dice, and a post which is always hit
        set(&mut game, "first_hero", "BRAWN", 4);
        set(&mut game, "straw_post", "GUARD", 0);
        let hero = game.by_key("first_hero").unwrap();
        let post = game.by_key("straw_post").unwrap();
        let inputs = charming_rpg_engine::world::Inputs::from([(
            "target".to_string(),
            charming_rpg_engine::world::Input::Entity(post),
        )]);
        game.submit_as(
            Some(hero),
            "strike",
            &inputs,
            charming_rpg_engine::timeline::Answerer::Player,
        )
        .unwrap();
        let pool = rolls(&game, "pool");
        let [pool] = pool.as_slice() else {
            panic!("seed {seed}: {pool:?}");
        };
        let faces = faces(pool);
        // Each 6 explodes into another die (see Dice in docs/dsl/dice.md)
        let sixes = faces.iter().filter(|f| **f == 6).count();
        assert_eq!(faces.len(), 4 + sixes);
        let hits = faces.iter().filter(|f| **f >= 4).count();
        // A skull is on the 1
        let ones = faces.iter().filter(|f| **f == 1).count();
        assert_eq!(
            pool.symbols.get("skull"),
            Some(&u32::try_from(ones).unwrap())
        );
        let expected = match hits {
            0 if ones >= 2 => "botch",
            0 => "failure",
            1 | 2 => "success",
            _ => "strong",
        };
        assert_eq!(grade(pool), expected, "seed {seed}: {faces:?}");
        assert_eq!(pool.succeeded, Some(hits > 0));
        assert_eq!(
            pool.extras.get("hits"),
            Some(&Value::whole(i64::try_from(hits).unwrap()))
        );
        assert_eq!(pool.extras.get("glitch"), Some(&Value::Bool(ones >= 2)));
        // The post loses a Life for each hit
        let life = game.attribute(post, "LIFE").unwrap();
        assert_eq!(life, Value::whole(6 - i64::try_from(hits).unwrap()));
        seen.insert(expected);
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
}

#[test]
fn a_dicey_test_has_a_margin() {
    let mut game = content_world("dicey", "dicey_start", 3);
    let hero = game.by_key("first_hero").unwrap();
    let option = game
        .actions_for(hero)
        .into_iter()
        .find(|o| o.action == "prowl")
        .unwrap();
    game.submit_as(
        Some(hero),
        "prowl",
        &option.inputs,
        charming_rpg_engine::timeline::Answerer::Player,
    )
    .unwrap();
    let [check] = rolls(&game, "check").try_into().unwrap();
    let margin = check.margin.unwrap();
    // The bonus, Finesse and Prowling, against 12
    let bonus = ["FINESSE", "PROWLING"].map(|a| match game.attribute(hero, a).unwrap() {
        Value::Number(n) => n,
        other => panic!("{other:?}"),
    });
    let expected = check
        .total
        .checked_add(bonus[0])
        .and_then(|t| t.checked_add(bonus[1]))
        .and_then(|t| t.checked_sub(number("12")))
        .unwrap();
    assert_eq!(margin, expected);
    assert_eq!(check.succeeded, Some(margin >= Decimal::ZERO));
    assert_eq!(check.grade, None);
}

#[test]
fn a_lanterns_move_has_a_partial_success() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let mut game = content_world("lanterns", "lanterns_quay", seed);
        set(&mut game, "first_crew", "SALT", 1);
        let crew = game.by_key("first_crew").unwrap();
        game.submit_as(
            Some(crew),
            "steady_yourself",
            &Default::default(),
            charming_rpg_engine::timeline::Answerer::Player,
        )
        .unwrap();
        let [roll] = rolls(&game, "move").try_into().unwrap();
        let total = roll.total.to_int().unwrap() + 1;
        let expected = match total {
            ..=6 => "miss",
            7..=9 => "partial",
            _ => "full",
        };
        assert_eq!(grade(&roll), expected, "seed {seed}: {total}");
        assert_eq!(roll.succeeded, Some(total >= 7));
        let said = game
            .timeline()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match &e.kind {
                EntryKind::Message { .. } => Some(game.entry_text(e, false)),
                _ => None,
            })
            .unwrap();
        let words = match expected {
            "miss" => "Slipping.",
            "partial" => "Holding, but something gives.",
            _ => "Holding.",
        };
        assert!(said.contains(&format!(": {total}. {words}\"")), "{said}");
        seen.insert(expected);
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

/// Lanterns' GM asks the crew to weather the storm, and says a miss hurts
/// 2; the player meets it with Heart. The move is graded with Heart, and
/// only a miss hurts (see Asks in docs/dsl/asks.md).
#[test]
fn a_lanterns_crew_weathers_what_the_gm_asks_with_the_stat_it_chooses() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let mut game = content_world("lanterns", "lanterns_quay", seed);
        set(&mut game, "first_crew", "HEART", 2);
        let crew = game.by_key("first_crew").unwrap();
        let hurt = BTreeMap::from([("hurt".to_string(), Value::whole(2))]);
        game.ask("weather_it", &[crew], hurt).unwrap();
        let open = game.open_asks(Viewer::gm(None));
        assert_eq!(open[0].question, "The storm comes. Weather it?");
        let heart = Inputs::from([(
            "with".to_string(),
            Input::Value {
                value: Value::String("Heart".into()),
            },
        )]);
        game.answer_ask(open[0].asked, crew, &heart, Answerer::Player)
            .unwrap();
        let [roll] = rolls(&game, "move").try_into().unwrap();
        let total = roll.total.to_int().unwrap() + 2;
        let expected = match total {
            ..=6 => "miss",
            7..=9 => "partial",
            _ => "full",
        };
        assert_eq!(grade(&roll), expected, "seed {seed}: {total}");
        let hurt = if expected == "miss" { 2 } else { 0 };
        assert_eq!(
            game.attribute(crew, "HURT").unwrap(),
            Value::whole(hurt),
            "seed {seed}"
        );
        let log = game.event_log();
        let said = format!("weathers it with Heart: {total}.");
        assert!(log.iter().any(|l| l.contains(&said)), "{log:?}");
        seen.insert(expected);
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

fn said(game: &Game<MemoryStorage>, line: &str) -> bool {
    game.event_log().iter().any(|l| l.contains(line))
}

/// At your Harm, you are out: a crew whose Hurt reaches their Harm, 4, is
/// out, and makes no moves, until mended below it. The GM can still ask
/// them to weather what comes (see content/systems/lanterns/harm.charmrpg).
#[test]
fn a_lanterns_crew_at_their_harm_is_out_until_mended() {
    let mut out_seen = false;
    for seed in 0..40 {
        let mut game = content_world("lanterns", "lanterns_quay", seed);
        set(&mut game, "first_crew", "HURT", 3);
        let crew = game.by_key("first_crew").unwrap();
        let moves = |game: &Game<MemoryStorage>| -> Vec<String> {
            game.actions_for(crew)
                .into_iter()
                .map(|o| o.action)
                .collect()
        };
        assert!(moves(&game).contains(&"steady_yourself".to_string()));
        let hurt = BTreeMap::from([("hurt".to_string(), Value::whole(1))]);
        game.ask("weather_it", &[crew], hurt.clone()).unwrap();
        let salt = Inputs::from([(
            "with".to_string(),
            Input::Value {
                value: Value::String("Salt".into()),
            },
        )]);
        let open = game.open_asks(Viewer::gm(None));
        game.answer_ask(open[0].asked, crew, &salt, Answerer::Player)
            .unwrap();
        if game.attribute(crew, "HURT").unwrap() != Value::whole(4) {
            // Weathered it: not out
            assert!(moves(&game).contains(&"steady_yourself".to_string()));
            continue;
        }
        out_seen = true;
        assert!(said(&game, "First on the quay is out."));
        assert!(!moves(&game).contains(&"steady_yourself".to_string()));
        // Mended by the GM, and back once the rules next run
        set(&mut game, "first_crew", "HURT", 0);
        game.ask("weather_it", &[crew], hurt).unwrap();
        let open = game.open_asks(Viewer::gm(None));
        game.answer_ask(open[0].asked, crew, &salt, Answerer::Player)
            .unwrap();
        assert!(said(&game, "First on the quay is back on their feet."));
        assert!(moves(&game).contains(&"steady_yourself".to_string()));
    }
    assert!(out_seen, "no seed missed");
}

/// A Lanterns crew with `moves`, each made from its definition and put in
/// the crew's `moves`.
fn crew_with(
    seed: u64,
    moves: &[&str],
) -> (Game<MemoryStorage>, charming_rpg_engine::world::EntityId) {
    let mut game = content_world("lanterns", "lanterns_quay", seed);
    set(&mut game, "first_crew", "SALT", 1);
    let crew = game.by_key("first_crew").unwrap();
    for (n, m) in moves.iter().enumerate() {
        let key = format!("move_{n}");
        let create = Edit::Create {
            description: None,
            key: Some(key.clone()),
            name: (*m).to_string(),
            entity_type: None,
            definition: Some((*m).to_string()),
            location: Some(crew),
            holder: None,
            values: Default::default(),
        };
        game.edit(create, None).unwrap();
        let entity = game.by_key(&key).unwrap();
        let held = Edit::Move {
            entity,
            to: crew,
            holder: Some("moves".into()),
        };
        game.edit(held, None).unwrap();
    }
    (game, crew)
}

fn listed(game: &Game<MemoryStorage>, crew: charming_rpg_engine::world::EntityId) -> Vec<String> {
    game.actions_for(crew)
        .into_iter()
        .map(|o| o.action)
        .collect()
}

#[test]
fn a_lanterns_move_is_for_a_crew_who_has_it() {
    let (game, crew) = crew_with(0, &[]);
    let actions = listed(&game, crew);
    assert!(
        !actions.contains(&"read_the_swell".to_string()),
        "{actions:?}"
    );
    let (game, crew) = crew_with(0, &["read_the_swell", "hold_your_breath"]);
    let actions = listed(&game, crew);
    assert!(
        actions.contains(&"read_the_swell".to_string()),
        "{actions:?}"
    );
    assert!(
        actions.contains(&"hold_your_breath".to_string()),
        "{actions:?}"
    );
}

#[test]
fn a_lanterns_partial_costs_what_the_move_says() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..40 {
        for (action, hurts) in [
            ("read_the_swell", ["partial"].as_slice()),
            ("hold_your_breath", ["miss", "partial"].as_slice()),
        ] {
            let (mut game, crew) = crew_with(seed, &["read_the_swell", "hold_your_breath"]);
            game.submit_as(
                Some(crew),
                action,
                &Default::default(),
                charming_rpg_engine::timeline::Answerer::Player,
            )
            .unwrap();
            let [roll] = rolls(&game, "move").try_into().unwrap();
            let hurt = game.attribute(crew, "HURT").unwrap();
            let expected = i64::from(hurts.contains(&grade(&roll)));
            assert_eq!(hurt, Value::whole(expected), "{action}, seed {seed}");
            seen.insert((action, grade(&roll).to_string()));
        }
    }
    assert_eq!(seen.len(), 6, "{seen:?}");
}
