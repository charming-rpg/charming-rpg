//! Advancement: gaining a level, by an advancement's steps, replayed after
//! creation, and applied as an edit (see Advancement in docs/engine/characters.md), in a small game written
//! here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::Game;
use charming_rpg_engine::Viewer;
use charming_rpg_engine::draft::{self, Draft, Finished, Request};
use charming_rpg_engine::edit::{self, Current};
use charming_rpg_engine::sheet::PartModel;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::Value;

const SYSTEM: &str = r#"
system "hedge" {
  name    = "Hedge"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "WARDEN_LEVEL" {
    type    = number
    default = 0
  }
  attribute "SEER_LEVEL" {
    type    = number
    default = 0
  }
  attribute "LIFE" {
    type    = number
    default = 0
  }
  attribute "INSIGHT" {
    type    = number
    default = 0
  }
  container "callings" {
    holds  = calling
    grants = true
  }
  container "boons" {
    holds = boon
  }
}
entity_type "calling" {
  attribute "KEY" {
    type    = string
    default = ""
  }
}
entity_type "boon" {}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "steady" {
  type        = knack
  name        = "Steady"
  description = "A warden's, at 1st."
}
definition "keen" {
  type        = knack
  name        = "Keen"
  description = "A warden's, at 2nd."
}
definition "sight" {
  type        = knack
  name        = "Sight"
  description = "A seer's, at 1st."
}
table "warden" {
  key  = "LEVEL"
  rows = [
    { LEVEL = 1, KNACKS = [steady] },
    { LEVEL = 2, KNACKS = [keen] },
  ]

  column "LEVEL" {
    type = number
  }
  column "KNACKS" {
    type = list(definition)
  }
}
table "seer" {
  key  = "LEVEL"
  rows = [
    { LEVEL = 1, KNACKS = [sight] },
  ]

  column "LEVEL" {
    type = number
  }
  column "KNACKS" {
    type = list(definition)
  }
}
definition "warden" {
  type        = calling
  name        = "Warden"
  description = "Watches."
  KEY         = "warden"

  progression {
    table  = table.warden
    level  = self.location.WARDEN_LEVEL
    grants = row.KNACKS
  }
}
definition "seer" {
  type        = calling
  name        = "Seer"
  description = "Sees."
  KEY         = "seer"

  progression {
    table  = table.seer
    level  = self.location.SEER_LEVEL
    grants = row.KNACKS
  }
}
definition "oak" {
  type        = boon
  name        = "Oak"
  description = "Sturdy."
}
definition "ash" {
  type        = boon
  name        = "Ash"
  description = "Quick."
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "knacks" {
      label = "Knacks"
      abilities "knacks" {
        kind = knack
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
  finish {
    WARDEN_LEVEL = length([for c in self.callings : c if c.KEY == "warden"])
    SEER_LEVEL   = length([for c in self.callings : c if c.KEY == "seer"])
    LIFE         = 10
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
  step "boon" {
    kind  = "choose"
    label = "Boon"
    short = "A warden's second level gives a boon."
    when  = this.class.KEY == "warden" && self.WARDEN_LEVEL == 1
    from  = boon
    to    = self.boons
    min   = 1
  }
  step "insight" {
    kind      = "roll"
    label     = "Insight"
    short     = "A seer's second level rolls for insight."
    when      = this.class.KEY == "seer" && self.SEER_LEVEL == 1
    dice      = "1d6"
    attribute = self.INSIGHT
    revisit   = "never"
  }
  finish {
    WARDEN_LEVEL = self.WARDEN_LEVEL + (this.class.KEY == "warden" ? 1 : 0)
    SEER_LEVEL   = self.SEER_LEVEL + (this.class.KEY == "seer" ? 1 : 0)
    LIFE         = self.LIFE + 5
  }
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn pick(game: &GameDefinition, d: &mut Draft, step: &str, chosen: &[&str]) {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen })
        .unwrap_or_else(|e| panic!("{step}: {e}"));
}

/// Rowan, a warden at 1st level.
fn rowan(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text {
        text: "Rowan".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    pick(game, &mut d, "calling", &["warden"]);
    d
}

fn number(f: &Finished, attr: &str) -> String {
    match &f.attributes[attr] {
        Value::Number(n) => n.to_string(),
        other => panic!("{attr} is {other:?}"),
    }
}

/// The knacks a finished character's sheet lists: those its callings grant
/// with them, as a finished character lists only what it learnt.
fn knacks(game: &GameDefinition, f: &Finished) -> Vec<String> {
    let sheet = draft::finished_sheet(game, f, None).unwrap();
    sheet
        .columns
        .iter()
        .flat_map(|c| &c.groups)
        .flat_map(|g| &g.parts)
        .find_map(|p| match p {
            PartModel::Abilities { abilities, .. } => {
                Some(abilities.iter().map(|a| a.name.clone()).collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// What a finished character holds, by holder and definition.
fn holding(f: &Finished, holder: &str) -> Vec<String> {
    f.items
        .iter()
        .filter(|i| i.holder == holder)
        .map(|i| i.definition.clone())
        .collect()
}

#[test]
fn a_level_is_worked_out_on_the_character_and_kept_as_a_level() {
    let game = game();
    let made = rowan(&game);
    let first = draft::finish(&game, &made).unwrap();
    assert_eq!(number(&first, "WARDEN_LEVEL"), "1");
    assert_eq!(knacks(&game, &first), ["Steady"]);

    // The warden gains its second level, and a boon with it
    let mut level = draft::new_level(&game, &made).unwrap();
    let callings: Vec<String> = draft::options(&game, &level, "calling", None, None, 1)
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.id)
        .collect();
    assert_eq!(callings, ["warden", "seer"]);
    pick(&game, &mut level, "calling", &["warden"]);
    let steps: Vec<String> = draft::view(&game, &level)
        .unwrap()
        .steps
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(steps, ["calling", "boon", "review"]);
    pick(&game, &mut level, "boon", &["oak"]);
    let second = draft::finish(&game, &level).unwrap();
    assert_eq!(number(&second, "WARDEN_LEVEL"), "2");
    assert_eq!(number(&second, "LIFE"), "15");
    // The calling held is not held again; its next row is granted
    assert_eq!(holding(&second, "callings"), ["warden"]);
    assert_eq!(holding(&second, "boons"), ["oak"]);
    assert_eq!(knacks(&game, &second), ["Steady", "Keen"]);

    // Kept as a level, replayed after creation, it makes the same character
    let mut started = edit::start_level(&game, &made, "rowan", "Rowan", None).unwrap();
    started.choices = level.choices.clone();
    let kept = edit::made_from(&started);
    assert_eq!(kept.levels.len(), 1);
    assert_eq!(draft::finish(&game, &kept).unwrap(), second);
}

#[test]
fn a_new_class_is_added_and_the_level_after_reads_both() {
    let game = game();
    let made = rowan(&game);
    // A second calling: a seer, which a warden's boon step does not ask
    let mut level = draft::new_level(&game, &made).unwrap();
    pick(&game, &mut level, "calling", &["seer"]);
    let steps: Vec<String> = draft::view(&game, &level)
        .unwrap()
        .steps
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(steps, ["calling", "review"]);
    let mut started = edit::start_level(&game, &made, "rowan", "Rowan", None).unwrap();
    started.choices = level.choices.clone();
    let two = edit::made_from(&started);
    let f = draft::finish(&game, &two).unwrap();
    assert_eq!(holding(&f, "callings"), ["warden", "seer"]);
    assert_eq!(knacks(&game, &f), ["Steady", "Sight"]);

    // Then the warden's second: the boon is asked, as its level is 1
    let mut third = draft::new_level(&game, &two).unwrap();
    pick(&game, &mut third, "calling", &["warden"]);
    pick(&game, &mut third, "boon", &["ash"]);
    let f = draft::finish(&game, &third).unwrap();
    assert_eq!(number(&f, "WARDEN_LEVEL"), "2");
    assert_eq!(number(&f, "SEER_LEVEL"), "1");
    assert_eq!(number(&f, "LIFE"), "20");
    assert_eq!(knacks(&game, &f), ["Steady", "Keen", "Sight"]);
}

#[test]
fn a_level_is_applied_as_an_edit_keeping_what_play_did() {
    let game = game();
    let made = rowan(&game);
    // Rowan, in play, is down to 4 Life
    let mut now = Current::from(draft::finish(&game, &made).unwrap());
    now.attributes.insert("LIFE".into(), Value::whole(4));
    let mut level = edit::start_level(&game, &made, "rowan", "Rowan", None).unwrap();
    pick(&game, &mut level, "calling", &["warden"]);
    pick(&game, &mut level, "boon", &["oak"]);
    let change = edit::change(&game, &level, &now).unwrap();
    assert!(change.problems.is_empty(), "{:?}", change.problems);
    let after = edit::apply(&change, &now);
    // Life gains the level's 5, from 4: wounds are kept
    assert_eq!(after.attributes["LIFE"], Value::whole(9));
    assert_eq!(after.attributes["WARDEN_LEVEL"], Value::whole(2));
    let mut held: Vec<(String, String)> = after
        .items
        .iter()
        .map(|i| (i.holder.clone(), i.definition.clone()))
        .collect();
    held.sort();
    assert!(held.contains(&("boons".into(), "oak".into())), "{held:?}");
}

/// A level being gained is new, so a step which is `revisit = "never"` is
/// rolled in it, though the level is an edit of the character.
#[test]
fn a_level_rolls_a_step_which_is_never_revisited() {
    let game = game();
    let made = rowan(&game);
    let mut started = edit::start_level(&game, &made, "rowan", "Rowan", None).unwrap();
    pick(&game, &mut started, "calling", &["seer"]);
    let two = edit::made_from(&started);
    let mut level = edit::start_level(&game, &two, "rowan", "Rowan", None).unwrap();
    pick(&game, &mut level, "calling", &["seer"]);
    draft::roll(&game, &mut level, "insight", false).unwrap();
    let f = draft::finish(&game, &edit::made_from(&level)).unwrap();
    let insight: i64 = number(&f, "INSIGHT").parse().unwrap();
    assert!((1..=6).contains(&insight), "{insight}");
}

/// Rowan with levels gained, each kept: `levels` is the picks of each, in
/// order, as (step, chosen).
fn levelled(game: &GameDefinition, levels: &[&[(&str, &[&str])]]) -> Draft {
    let mut made = rowan(game);
    for picks in levels {
        let mut level = edit::start_level(game, &made, "rowan", "Rowan", None).unwrap();
        for (step, chosen) in *picks {
            pick(game, &mut level, step, chosen);
        }
        made = edit::made_from(&level);
    }
    made
}

/// A level kept can be revised: its choices changed, worked out on the
/// character as the levels before left it, with the levels after replayed,
/// and the difference applied (see A level's record in docs/engine/characters.md).
#[test]
fn a_level_is_revised_and_the_levels_after_replayed() {
    let game = game();
    let made = levelled(
        &game,
        &[
            &[("calling", &["warden"]), ("boon", &["oak"])],
            &[("calling", &["seer"])],
        ],
    );
    let now = Current::from(draft::finish(&game, &made).unwrap());
    let mut revised = edit::start_level_edit(&game, &made, 0, "rowan", "Rowan", None).unwrap();
    pick(&game, &mut revised, "boon", &["ash"]);
    let change = edit::change(&game, &revised, &now).unwrap();
    assert!(change.problems.is_empty(), "{:?}", change.problems);
    assert_eq!(change.steps, ["Boon"]);
    let removed: Vec<&str> = change.removed.iter().map(|i| i.label.as_str()).collect();
    let added: Vec<&str> = change.added.iter().map(|i| i.label.as_str()).collect();
    assert_eq!((removed, added), (vec!["Oak"], vec!["Ash"]));
    // Kept, it is the same two levels, the first changed
    let kept = edit::made_from(&revised);
    assert_eq!(kept.levels.len(), 2);
    let f = draft::finish(&game, &kept).unwrap();
    assert_eq!(holding(&f, "boons"), ["ash"]);
    assert_eq!(holding(&f, "callings"), ["warden", "seer"]);
    assert_eq!(number(&f, "LIFE"), "20");

    // There is no third level to revise
    let e = edit::start_level_edit(&game, &made, 2, "rowan", "Rowan", None).unwrap_err();
    assert!(e.to_string().contains("no level 3 to revise"), "{e}");
}

/// A revision which breaks a later level's choices is flagged, by the level,
/// and cannot be applied until it is put right.
#[test]
fn what_a_revision_breaks_later_is_flagged() {
    let game = game();
    // A warden's second level, then its third: the boon is the second's
    let made = levelled(
        &game,
        &[
            &[("calling", &["warden"]), ("boon", &["oak"])],
            &[("calling", &["warden"])],
        ],
    );
    let now = Current::from(draft::finish(&game, &made).unwrap());
    // The first made a seer: the warden's second level is now the later one,
    // which asks for a boon it never chose
    let mut revised = edit::start_level_edit(&game, &made, 0, "rowan", "Rowan", None).unwrap();
    pick(&game, &mut revised, "calling", &["seer"]);
    let view = draft::view(&game, &revised).unwrap();
    let problems: Vec<String> = view.problems.into_iter().map(|p| p.text).collect();
    assert_eq!(problems, ["The 2nd level gained, Boon: Choose 1 more"]);
    assert!(!view.can_finish);
    let change = edit::change(&game, &revised, &now).unwrap();
    assert!(!change.can_apply());
    assert!(
        change.problems[0].contains("The 2nd level gained"),
        "{:?}",
        change.problems
    );
}

/// A step which is never revisited keeps its roll when its level is revised.
#[test]
fn a_revised_level_keeps_a_roll_which_is_never_revisited() {
    let game = game();
    let mut made = levelled(&game, &[&[("calling", &["seer"])]]);
    let mut level = edit::start_level(&game, &made, "rowan", "Rowan", None).unwrap();
    pick(&game, &mut level, "calling", &["seer"]);
    draft::roll(&game, &mut level, "insight", false).unwrap();
    made = edit::made_from(&level);
    let rolled = made.levels[1].rolls["insight"].clone();
    let mut revised = edit::start_level_edit(&game, &made, 1, "rowan", "Rowan", None).unwrap();
    let e = draft::roll(&game, &mut revised, "insight", false).unwrap_err();
    assert!(e.to_string().contains("cannot be changed"), "{e}");
    assert_eq!(revised.rolls["insight"], rolled);
}

/// The last level can be taken back: the character without it, the
/// difference applied, so what play did since stays.
#[test]
fn the_last_level_is_taken_back_keeping_what_play_did() {
    let game = game();
    let made = levelled(&game, &[&[("calling", &["warden"]), ("boon", &["oak"])]]);
    // Rowan has 15 Life at 2nd level, and has lost 3 in play
    let mut now = Current::from(draft::finish(&game, &made).unwrap());
    now.attributes.insert("LIFE".into(), Value::whole(12));
    let back = edit::take_back_level(&game, &made, "rowan", "Rowan", None).unwrap();
    let change = edit::change(&game, &back, &now).unwrap();
    assert!(change.can_apply(), "{change:?}");
    assert_eq!(change.steps, ["Calling", "Boon"]);
    let after = edit::apply(&change, &now);
    assert_eq!(after.attributes["LIFE"], Value::whole(7));
    assert_eq!(after.attributes["WARDEN_LEVEL"], Value::whole(1));
    assert!(!after.items.iter().any(|i| i.definition == "oak"));
    assert!(edit::made_from(&back).levels.is_empty());

    // With none left, there is nothing to take back
    let e = edit::take_back_level(&game, &rowan(&game), "rowan", "Rowan", None).unwrap_err();
    assert!(e.to_string().contains("no levels to take back"), "{e}");
}

/// Hedge with experience, which a level makes at least 100 for each level
/// held, and the advancement's `on_edit` lines.
fn with_experience(on_edit: &str) -> GameDefinition {
    let text = SYSTEM
        .replacen(
            "  container \"callings\" {",
            "  attribute \"XP\" {\n    type    = number\n    default = 0\n  }\n  container \"callings\" {",
            1,
        )
        .replacen(
            "    LIFE         = self.LIFE + 5\n  }",
            &format!(
                "    LIFE         = self.LIFE + 5\n    XP = max(self.XP, 100 * (self.WARDEN_LEVEL + self.SEER_LEVEL + 1))\n  }}\n{on_edit}"
            ),
            1,
        );
    charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

/// `"raise"` makes an attribute at least the new finish's value and never
/// lowers it: experience awarded in play stays, and a level raises only what
/// is short of its threshold. `"add"`, the default for a number, adds the
/// level's replay gaining it from 0 to what was awarded, which counts it
/// twice (the play-test before going live, in a fifth edition game).
#[test]
fn raise_makes_a_value_at_least_the_edits_and_never_lowers_it() {
    let raise = with_experience("  on_edit {\n    XP = \"raise\"\n  }\n");
    let add = with_experience("");
    let gain = |game: &GameDefinition, xp: i64| {
        let made = rowan(game);
        let mut now = Current::from(draft::finish(game, &made).unwrap());
        assert_eq!(now.attributes["XP"], Value::whole(0));
        now.attributes.insert("XP".into(), Value::whole(xp));
        let mut level = edit::start_level(game, &made, "rowan", "Rowan", None).unwrap();
        pick(game, &mut level, "calling", &["warden"]);
        pick(game, &mut level, "boon", &["oak"]);
        let change = edit::change(game, &level, &now).unwrap();
        assert!(change.can_apply(), "{change:?}");
        edit::apply(&change, &now).attributes["XP"].clone()
    };
    assert_eq!(gain(&add, 200), Value::whole(400));
    assert_eq!(gain(&raise, 200), Value::whole(200));
    assert_eq!(gain(&raise, 250), Value::whole(250));
    // In a library, levelled with none awarded: the threshold
    assert_eq!(gain(&raise, 0), Value::whole(200));

    // A level taken back leaves what play awarded, and says so
    let made = levelled(&raise, &[&[("calling", &["warden"]), ("boon", &["oak"])]]);
    let mut now = Current::from(draft::finish(&raise, &made).unwrap());
    assert_eq!(now.attributes["XP"], Value::whole(200));
    now.attributes.insert("XP".into(), Value::whole(260));
    let back = edit::take_back_level(&raise, &made, "rowan", "Rowan", None).unwrap();
    let change = edit::change(&raise, &back, &now).unwrap();
    assert!(change.can_apply(), "{change:?}");
    assert!(!change.values.iter().any(|v| v.attribute == "XP"));
    assert!(
        change
            .notes
            .contains(&"XP: kept at 260, as an edit never lowers it (it would have been 0)".into()),
        "{:?}",
        change.notes
    );
    assert_eq!(
        edit::apply(&change, &now).attributes["XP"],
        Value::whole(260)
    );
}

/// The system with the advancement's own lines added, after its `advances`.
fn growing_with(lines: &str) -> GameDefinition {
    let text = SYSTEM.replace(
        "  advances = hero\n",
        &format!("  advances = hero\n{lines}"),
    );
    assert_ne!(text, SYSTEM, "test setup");
    charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

/// `approval = "gm"`: a level, in a world, waits for the GM, whatever steps
/// it changed; with none, a level applies at once.
#[test]
fn a_level_waits_for_the_gm_if_the_advancement_says_so() {
    for (game, waits) in [
        (game(), false),
        (growing_with("  approval = \"gm\"\n"), true),
    ] {
        let made = rowan(&game);
        let now = Current::from(draft::finish(&game, &made).unwrap());
        let mut level = edit::start_level(&game, &made, "rowan", "Rowan", None).unwrap();
        pick(&game, &mut level, "calling", &["seer"]);
        let change = edit::change(&game, &level, &now).unwrap();
        assert_eq!(change.needs_gm, waits);
        // Taking a level back waits too
        let gained = edit::made_from(&level);
        let back = edit::take_back_level(&game, &gained, "rowan", "Rowan", None).unwrap();
        let now = Current::from(draft::finish(&game, &gained).unwrap());
        assert_eq!(edit::change(&game, &back, &now).unwrap().needs_gm, waits);
    }
}

const HEDGE_END: &str = r#"
scenario "hedge_end" {
  name    = "Hedge End"
  version = "1"
  system  = hedge
  players = [rowan]
}
entity "lane" {
  type = place
  name = "The lane"
}
entity "rowan" {
  type     = hero
  name     = "Rowan"
  location = lane
  LIFE     = 12
}
"#;

/// Hedge End, with `extra` in the advancement.
fn hedge_end(extra: &str) -> Game<MemoryStorage> {
    let text = SYSTEM.replace(
        "  advances = hero\n",
        &format!("  advances = hero\n{extra}"),
    );
    let defs = charming_rpg_dsl::load_sources(
        &[("system.charmrpg", &text), ("scenario.charmrpg", HEDGE_END)],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

/// `available`: whether a level is due, read on the character in a world.
#[test]
fn a_level_is_due_as_the_advancement_says() {
    // With none, a level is always due
    let g = hedge_end("");
    assert!(g.level_due(g.by_key("rowan").unwrap()).unwrap());
    let g = hedge_end("  available = self.LIFE >= 10\n");
    assert!(g.level_due(g.by_key("rowan").unwrap()).unwrap());
    let g = hedge_end("  available = self.LIFE >= 20\n");
    assert!(!g.level_due(g.by_key("rowan").unwrap()).unwrap());
}

/// The summary tells the GM of every seat with a level due, and a player of
/// their own, so nobody has to open a sheet to find one (the session at the
/// table, finding 1).
#[test]
fn the_summary_says_which_seats_have_a_level_due() {
    let game = game();
    let made = rowan(&game);
    let finished = draft::finish(&game, &made).unwrap();
    for (extra, due) in [("", true), ("  available = self.LIFE >= 100\n", false)] {
        let mut g = hedge_end(extra);
        let seat = g.by_key("rowan").unwrap();
        // The scenario's own Rowan was made by no choices, so cannot level
        assert!(g.summary_as(Viewer::gm(None)).levels_due.is_empty());
        g.seat_character(
            seat,
            &finished.name,
            &finished.attributes,
            &finished.items,
            Some(&made),
            &[],
        )
        .unwrap();
        let expected = if due { vec![seat] } else { Vec::new() };
        assert_eq!(g.summary_as(Viewer::gm(None)).levels_due, expected);
        assert_eq!(g.summary_for(Some(seat)).levels_due, expected);
        // Nobody else is told of it
        assert!(g.summary_for(None).levels_due.is_empty());
    }
}

/// An `available` which cannot be worked out is told to the GM, not taken as
/// "no level is due" (the second pass over the API).
#[test]
fn a_mistake_in_available_is_told_to_the_gm() {
    let game = game();
    let made = rowan(&game);
    let finished = draft::finish(&game, &made).unwrap();
    let mut g = hedge_end("  available = self.LIFE / (self.LIFE - self.LIFE) > 0\n");
    let seat = g.by_key("rowan").unwrap();
    g.seat_character(
        seat,
        &finished.name,
        &finished.attributes,
        &finished.items,
        Some(&made),
        &[],
    )
    .unwrap();
    let gm = g.summary_as(Viewer::gm(None));
    assert!(gm.levels_due.is_empty());
    assert_eq!(gm.errors.len(), 1, "{:?}", gm.errors);
    assert!(
        gm.errors[0].starts_with("Whether Rowan has a level due: "),
        "{:?}",
        gm.errors
    );
    // A player is told no more than before
    assert!(g.summary_for(Some(seat)).errors.is_empty());
}

/// Only an advancement has `approval` and `available`, and `approval` is
/// "none" or "gm".
#[test]
fn approval_and_available_are_checked() {
    let errors = |from: &str, to: &str| {
        let text = SYSTEM.replace(from, to);
        assert_ne!(text, SYSTEM, "test setup");
        match charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let e = errors(
        "  advances = hero\n",
        "  advances = hero\n  approval = \"often\"\n",
    );
    assert!(e.contains("`approval` must be \"none\" or \"gm\""), "{e}");
    let e = errors(
        "  creates = hero\n",
        "  creates = hero\n  available = true\n",
    );
    assert!(
        e.contains("only an advancement, with `advances`, has"),
        "{e}"
    );
    let e = errors(
        "  advances = hero\n",
        "  advances = hero\n  available = self.LIFE\n",
    );
    assert!(e.contains("available"), "{e}");
}
