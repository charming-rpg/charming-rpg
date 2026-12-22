//! A step which takes away an ability the character has learnt, in an
//! advancement (see Choice processes in docs/dsl/choice-processes.md and Advancement in
//! ENGINE.md), in a small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, DraftError, Finished, Request};
use charming_rpg_engine::edit::{self, Current};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome, Viewer};

const SYSTEM: &str = r#"
system "grove" {
  name    = "Grove"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "RANK" {
    type    = number
    default = 0
  }
  container "callings" {
    holds  = calling
    grants = true
  }
}
entity_type "calling" {
  attribute "KEY" {
    type    = string
    default = ""
  }
}
entity_type "charm" {
  ability {
    holder = hero
    label  = "Charms"

    ready {
      label = "Prepared"
      limit = 4
    }
  }

  attribute "TIER" {
    type    = number
    default = 1
  }
}
definition "druid" {
  type        = calling
  name        = "Druid"
  description = "Of the grove."
  KEY         = "druid"
  grants      = [hush]
}
definition "hush" {
  type        = charm
  name        = "Hush"
  description = "A druid's own: it is granted, not learnt."
}
definition "bloom" {
  type        = charm
  name        = "Bloom"
  description = "Flowers."
}
definition "thorn" {
  type        = charm
  name        = "Thorn"
  description = "Brambles."
}
definition "mist" {
  type        = charm
  name        = "Mist"
  description = "Fog."
}
definition "frost" {
  type        = charm
  name        = "Frost"
  description = "Ice."
  TIER        = 2
}
definition "gale" {
  type        = charm
  name        = "Gale"
  description = "Wind."
  TIER        = 2
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "charms" {
      label = "Charms"
      abilities "charms" {
        kind = charm
      }
    }
  }
}
view "hero_view" {
  subject = viewer
  sheet   = hero_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "calling" {
    kind  = "choose"
    label = "Calling"
    short = "Choose one."
    from  = calling
    to    = self.callings
    min   = 1
  }
  step "charms" {
    kind   = "choose"
    label  = "Charms"
    short  = "Choose two."
    from   = charm
    source = self.callings[0]
    min    = 2
    max    = 2
    where  = this.option.TIER == 1
  }
  finish {
    RANK = 1
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "calling" {
    kind  = "advance"
    label = "Calling"
    short = "Which calling gains the level?"
    from  = calling
    to    = self.callings
  }
  step "swap" {
    kind   = "forget"
    label  = "Forget a charm"
    short  = "You may forget one charm you chose, to learn another."
    from   = charm
    source = this.class
    max    = 1
  }
  step "charms" {
    kind   = "choose"
    label  = "Charms"
    short  = "Choose ${this.forgot.swap + 1}."
    from   = charm
    source = this.class
    min    = this.forgot.swap + 1
    max    = this.forgot.swap + 1
    where  = this.option.TIER <= self.RANK + 1
  }
  finish {
    RANK = self.RANK + 1
  }
}
"#;

const SCENARIO: &str = r#"
scenario "grove_end" {
  name    = "Grove End"
  version = "1"
  system  = grove
  players = [fern]
}
entity "glade" {
  type = place
  name = "The glade"
}
entity "fern" {
  type     = hero
  name     = "Fern"
  location = glade
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn pick(
    game: &GameDefinition,
    d: &mut Draft,
    step: &str,
    chosen: &[&str],
) -> Result<(), DraftError> {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen }).map(|_| ())
}

/// Fern, a druid who has chosen Bloom and Thorn, and has Hush granted.
fn fern(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text {
        text: "Fern".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    pick(game, &mut d, "calling", &["druid"]).unwrap();
    pick(game, &mut d, "charms", &["bloom", "thorn"]).unwrap();
    d
}

/// Fern gaining a level, with the druid chosen.
fn level(game: &GameDefinition, made: &Draft) -> Draft {
    let mut level = edit::start_level(game, made, "fern", "Fern", None).unwrap();
    pick(game, &mut level, "calling", &["druid"]).unwrap();
    level
}

fn offered(game: &GameDefinition, d: &Draft, step: &str) -> Vec<String> {
    draft::options(game, d, step, None, None, 1)
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.id)
        .collect()
}

/// The charms a finished character has learnt, in order.
fn charms(f: &Finished) -> Vec<String> {
    f.items
        .iter()
        .filter(|i| i.holder == "charm")
        .map(|i| i.definition.clone())
        .collect()
}

fn step_counts(game: &GameDefinition, d: &Draft, step: &str) -> (Option<u64>, Option<u64>) {
    let step = draft::view(game, d)
        .unwrap()
        .steps
        .into_iter()
        .find(|s| s.id == step)
        .unwrap();
    (step.min, step.max)
}

#[test]
fn a_step_offers_what_was_learnt_and_not_what_is_granted() {
    let game = game();
    let made = fern(&game);
    assert_eq!(
        charms(&draft::finish(&game, &made).unwrap()),
        ["bloom", "thorn"]
    );
    let level = level(&game, &made);
    // Hush is a druid's own, granted: taking it away is taking the druid away
    assert_eq!(offered(&game, &level, "swap"), ["bloom", "thorn"]);
    // What is not one's own to forget is refused
    let mut level = level;
    let refused = pick(&game, &mut level, "swap", &["hush"]);
    assert!(matches!(refused, Err(DraftError::Refused(r)) if r.contains("not an option")));
    let refused = pick(&game, &mut level, "swap", &["mist"]);
    assert!(
        matches!(refused, Err(DraftError::Refused(_))),
        "{refused:?}"
    );
    // Two, where the step takes one
    let refused = pick(&game, &mut level, "swap", &["bloom", "thorn"]);
    assert!(
        matches!(refused, Err(DraftError::Refused(_))),
        "{refused:?}"
    );
}

#[test]
fn a_charm_forgotten_is_replaced_by_the_step_after_it() {
    let game = game();
    let made = fern(&game);
    let mut level = level(&game, &made);
    // Nothing forgotten yet, so the level takes the charm it adds, and no more
    assert_eq!(step_counts(&game, &level, "charms"), (Some(1), Some(1)));
    pick(&game, &mut level, "swap", &["bloom"]).unwrap();
    assert_eq!(step_counts(&game, &level, "charms"), (Some(2), Some(2)));
    // The step after it lists Bloom, which is no longer learnt, but not to
    // choose: taking it back is forgetting nothing
    assert!(offered(&game, &level, "charms").contains(&"bloom".to_string()));
    let page = draft::options(&game, &level, "charms", None, None, 1).unwrap();
    let bloom = page.options.iter().find(|o| o.id == "bloom").unwrap();
    assert_eq!(
        bloom.unavailable.as_deref(),
        Some("You forgot Bloom in Forget a charm, so choose another.")
    );
    assert!(pick(&game, &mut level, "charms", &["bloom", "mist"]).is_err());
    assert_eq!(
        draft::view(&game, &level)
            .unwrap()
            .problems
            .iter()
            .map(|p| p.text.clone())
            .collect::<Vec<_>>(),
        ["Choose 2 more"]
    );
    pick(&game, &mut level, "charms", &["mist", "frost"]).unwrap();
    assert!(draft::view(&game, &level).unwrap().problems.is_empty());
    let done = draft::finish(&game, &edit::made_from(&level)).unwrap();
    // Bloom gone, Thorn kept, two added; Hush is granted, so not listed
    assert_eq!(charms(&done), ["thorn", "mist", "frost"]);
}

#[test]
fn a_level_which_forgets_nothing_adds_one_charm() {
    let game = game();
    let made = fern(&game);
    let mut level = level(&game, &made);
    pick(&game, &mut level, "charms", &["frost"]).unwrap();
    assert!(draft::view(&game, &level).unwrap().problems.is_empty());
    let done = draft::finish(&game, &edit::made_from(&level)).unwrap();
    assert_eq!(charms(&done), ["bloom", "thorn", "frost"]);
    // As the step was skipped, a pick taken back leaves the count at one
    pick(&game, &mut level, "swap", &["thorn"]).unwrap();
    pick(&game, &mut level, "swap", &[]).unwrap();
    assert_eq!(step_counts(&game, &level, "charms"), (Some(1), Some(1)));
}

#[test]
fn what_a_step_forgot_is_gone_from_the_charms_which_are_ready() {
    let game = game();
    let made = fern(&game);
    let mut level = level(&game, &made);
    pick(&game, &mut level, "swap", &["thorn"]).unwrap();
    pick(&game, &mut level, "charms", &["frost", "gale"]).unwrap();
    let kept = edit::made_from(&level);
    // Replayed from the stored level, it makes the same character
    let done = draft::finish(&game, &kept).unwrap();
    assert_eq!(charms(&done), ["bloom", "frost", "gale"]);
    let sheet = serde_json::to_string(&draft::finished_sheet(&game, &done, None).unwrap()).unwrap();
    assert!(!sheet.contains("Thorn"), "{sheet}");
    assert!(sheet.contains("Frost"), "{sheet}");
    // A second level offers what the first left, not what it forgot
    let mut second = edit::start_level(&game, &kept, "fern", "Fern", None).unwrap();
    pick(&game, &mut second, "calling", &["druid"]).unwrap();
    assert_eq!(offered(&game, &second, "swap"), ["bloom", "frost", "gale"]);
}

#[test]
fn a_charm_not_had_any_more_is_a_problem_in_a_level_kept() {
    let game = game();
    let made = fern(&game);
    let mut level = level(&game, &made);
    pick(&game, &mut level, "swap", &["thorn"]).unwrap();
    pick(&game, &mut level, "charms", &["frost", "gale"]).unwrap();
    // The creation changes: Thorn is no longer chosen, so the level cannot
    // forget it
    let mut changed = made;
    pick(&game, &mut changed, "charms", &["bloom", "mist"]).unwrap();
    let mut stale = level.clone();
    stale.base = Some(Box::new(changed));
    let problems: Vec<String> = draft::view(&game, &stale)
        .unwrap()
        .problems
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert!(
        problems
            .iter()
            .any(|p| p.contains("Thorn is not one you have")),
        "{problems:?}"
    );
}

fn world() -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_sources(
        &[("system.charmrpg", SYSTEM), ("scenario.charmrpg", SCENARIO)],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

fn names(game: &Game<MemoryStorage>, who: charming_rpg_engine::world::EntityId) -> Vec<String> {
    let mut names: Vec<String> = game
        .abilities_of(who, Viewer::gm(None))
        .into_iter()
        .map(|a| a.name)
        .collect();
    names.sort();
    names
}

#[test]
fn a_level_gained_in_a_world_forgets_it_on_the_timeline() {
    let game = game();
    let made = fern(&game);
    let done = draft::finish(&game, &made).unwrap();
    let mut world = world();
    let seat = world.by_key("fern").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&made),
            &[],
        )
        .unwrap();
    assert_eq!(names(&world, seat), ["Bloom", "Hush", "Thorn"]);

    let made_from = world.seat_choices(seat).unwrap().made_from.clone();
    let game = world.definition().clone();
    let mut level = edit::start_level(&game, &made_from, "fern", "Fern", None).unwrap();
    pick(&game, &mut level, "calling", &["druid"]).unwrap();
    pick(&game, &mut level, "swap", &["bloom"]).unwrap();
    pick(&game, &mut level, "charms", &["mist", "frost"]).unwrap();
    let now: Current = world.current_character(seat);
    let change = edit::change(&game, &level, &now).unwrap();
    assert!(change.can_apply(), "{change:?}");
    // The review says what the level takes away, and what it adds
    let removed = format!("{:?}", change.removed);
    assert!(
        removed.contains("bloom") && !removed.contains("thorn"),
        "{removed}"
    );
    let added = format!("{:?}", change.added);
    assert!(added.contains("mist") && added.contains("frost"), "{added}");
    let applied = edit::AppliedEdit {
        at: 0,
        world: None,
        change,
    };
    let rolls = edit::rolled(&level);
    let out = world
        .apply_character_edit(
            seat,
            "Level".into(),
            applied,
            edit::made_from(&level),
            &rolls,
        )
        .unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    assert_eq!(names(&world, seat), ["Frost", "Hush", "Mist", "Thorn"]);
    assert_eq!(
        world.current_character(seat).attributes["RANK"],
        Value::whole(2)
    );

    // Said on the Timeline: Bloom lost, the level's other charms gained
    let kinds: Vec<String> = world
        .timeline()
        .unwrap()
        .iter()
        .map(|e| format!("{:?}", e.kind))
        .collect();
    assert!(
        kinds
            .iter()
            .any(|k| k.starts_with("AbilityLost") && k.contains("bloom")),
        "{kinds:?}"
    );
    assert!(
        kinds
            .iter()
            .any(|k| k.starts_with("AbilityGained") && k.contains("mist")),
        "{kinds:?}"
    );
}
