//! A game system's `log_rolls`: the kinds of roll, by their tags, the Event
//! Log shows with their dice, so a player can see what they rolled (see
//! Rolls in the Event Log in docs/engine/timeline.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;
use support::{act, world};

const GAME: &str = r#"
system "s" {
  name      = "S"
  version   = "1"
  log_rolls = [roll_tag.test]
}
roll_tag "test" {}
roll_tag "quiet" {}
roll_tag "boosted" {}
roll_tag "steadied" {}
roll_flag "advantage" {}
roll_flag "disadvantage" {}
entity_type "being" {
  attribute "HITS" {
    type    = number
    default = 0
  }
}
action "try" {
  label = "Try"
  actor = being
  roll "go" {
    dice = "2d20kh1"
    tags = [roll_tag.test]
  }
  message = "Hero tries: ${roll.go.total}."
}
action "hush" {
  label = "Hush"
  actor = being
  roll "go" {
    dice = "1d6"
    tags = [roll_tag.quiet]
  }
  message = "Hero hushes."
}
action "blessed" {
  label = "Blessed try"
  actor = being
  roll "go" {
    dice = "1d20"
    tags = [roll_tag.test, roll_tag.boosted]
  }
  message = "Hero tries."
}
action "under" {
  label = "Under"
  actor = being
  roll "go" {
    dice = "2d20kl1"
    tags = [roll_tag.test]
  }
  message = "Hero goes under."
}
action "steady" {
  label = "Steady"
  actor = being
  roll "go" {
    dice = this.flags.advantage > 0 ? "2d20kl1" : "1d20"
    tags = [roll_tag.test, roll_tag.steadied]
  }
  message = "Hero steadies."
}
roll_modifier "edge" {
  applies_to = being
  rolls      = [steadied]
  flag       = advantage
}
procedure "strike" {
  roll "hit" {
    term "d20" {
      dice = "1d20"
    }
    term "bonus" {
      dice = 5
    }
    tags = [roll_tag.test]
  }
  result {
    total = roll.hit.total
  }
}
action "swing" {
  label = "Swing"
  actor = being
  effect "strike" "blow" {}
  message = "Hero swings."
}
roll_modifier "boon" {
  applies_to = being
  rolls      = [boosted]
  add        = "1d4"
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
  name = "Hero"
}
"#;

/// A roll of a kind the game logs is shown with its dice, those not kept
/// said so, before what its action says; a roll of another kind is not.
#[test]
fn a_logged_roll_shows_its_dice_and_another_does_not() {
    let mut game = world(GAME, 1);
    act(&mut game, "try");
    act(&mut game, "hush");
    let log = game.event_log();
    let rolled: Vec<&String> = log.iter().filter(|l| l.starts_with("Hero rolls")).collect();
    assert_eq!(rolled.len(), 1, "{log:?}");
    let line = rolled[0];
    assert!(
        line.starts_with("Hero rolls the higher of 2d20: "),
        "{line}"
    );
    assert!(!line.contains("kh"), "{line}");
    assert!(line.contains(" and "), "{line}");
    assert!(line.ends_with(" kept."), "{line}");
    let at = log.iter().position(|l| l == line).unwrap();
    assert!(log[at + 1].starts_with("Hero tries: "), "{log:?}");
}

/// Keeping the higher of two d20 is advantage in a roll-over game and
/// disadvantage in a roll-under one: the line says which die was kept, and
/// says advantage only where the roll's own flags do.
#[test]
fn two_dice_kept_say_advantage_only_where_the_flags_do() {
    let mut game = world(GAME, 1);
    act(&mut game, "under");
    let log = game.event_log();
    let line = log.iter().find(|l| l.starts_with("Hero rolls")).unwrap();
    assert!(line.starts_with("Hero rolls the lower of 2d20: "), "{line}");
    assert!(!line.contains("advantage"), "{line}");
    let mut game = world(GAME, 1);
    act(&mut game, "steady");
    let log = game.event_log();
    let line = log.iter().find(|l| l.starts_with("Hero rolls")).unwrap();
    assert!(line.starts_with("Hero rolls with advantage: "), "{line}");
    // What the roller's own sheet gives is not named for them
    assert!(!line.contains("(Hero)"), "{line}");
}

/// A modifier's dice are said as an addition, named by whom it is on and not
/// by the program's name for it, and are not among the roll's own dice.
#[test]
fn a_modifiers_dice_are_said_apart_in_words() {
    let mut game = world(GAME, 1);
    act(&mut game, "blessed");
    let log = game.event_log();
    let line = log.iter().find(|l| l.starts_with("Hero rolls")).unwrap();
    assert!(line.starts_with("Hero rolls 1d20: "), "{line}");
    assert!(
        !line.contains("roll modifier") && !line.contains("boon"),
        "{line}"
    );
    // One d20, one number, then what was added: "+ 3 (1d4)", the roller's
    // own blessing not named for them
    let (own, added) = line.split_once(", + ").unwrap();
    assert!(!own.contains(" and "), "{line}");
    assert!(added.contains(" (1d4), "), "{line}");
    assert!(!added.contains("Hero"), "{line}");
    assert!(added.ends_with(" in all."), "{line}");
}

/// A roll's own named term is said by its amount, as a player adds it, not
/// by the term's name or the program's name for the procedure it is in.
#[test]
fn a_rolls_own_number_is_not_named_by_the_program() {
    let mut game = world(GAME, 1);
    act(&mut game, "swing");
    let log = game.event_log();
    let line = log.iter().find(|l| l.starts_with("Hero rolls")).unwrap();
    assert!(line.contains(", + 5, "), "{line}");
    assert!(
        !line.contains("bonus") && !line.contains("procedure") && !line.contains("strike"),
        "{line}"
    );
}

/// The GM's Timeline says a roll's dice as a player does, never as `kh1`.
#[test]
fn the_timeline_says_kept_dice_as_a_player_does() {
    for (dice, said) in [
        ("2d20kh1", "2d20, the higher"),
        ("2d20kl1", "2d20, the lower"),
        ("4d6kh3", "4d6, keeping the highest 3"),
    ] {
        let mut game = world(&GAME.replace("2d20kh1", dice), 1);
        act(&mut game, "try");
        let lines: Vec<String> = game
            .timeline()
            .unwrap()
            .iter()
            .filter(|e| e.kind.name() == "roll")
            .filter_map(|e| game.entry_words(e))
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains(said), "{}", lines[0]);
        assert!(
            !lines[0].contains("kh") && !lines[0].contains("kl"),
            "{}",
            lines[0]
        );
    }
}

/// The lower of two dice and other kept dice are in words too.
#[test]
fn kept_dice_are_in_words() {
    for (dice, said) in [
        ("2d20kl1", "the lower of 2d20"),
        ("4d6kh3", "4d6, keeping the highest 3"),
        ("3d8kl2", "3d8, keeping the lowest 2"),
    ] {
        let mut game = world(&GAME.replace("2d20kh1", dice), 1);
        act(&mut game, "try");
        let log = game.event_log();
        let line = log.iter().find(|l| l.starts_with("Hero rolls")).unwrap();
        assert!(line.starts_with(&format!("Hero rolls {said}: ")), "{line}");
    }
}

/// A system which names no tag that is not one is refused.
#[test]
fn log_rolls_names_roll_tags() {
    let text = GAME.replace("[roll_tag.test]\n}", "[roll_tag.loud]\n}");
    let out = charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(out.contains("loud"), "{out}");
}

const WOUNDS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "party"
  }
  attribute "HP" {
    type    = number
    default = 10
    label   = "Hit points"
    logged  = self.SIDE == "party"
  }
  attribute "FEAR" {
    type    = number
    default = 0
    label   = "Fear"
    logged  = true
  }
}
action "hurt" {
  label = "Hurt"
  actor = being
  effect "change" {
    attribute = self.HP
    by        = -3
  }
  effect "change" {
    attribute = self.FEAR
    by        = 1
  }
  effect "change" {
    attribute = entity.ogre.HP
    by        = -3
  }
  effect "change" {
    attribute = entity.ogre.FEAR
    by        = 1
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
  name = "Hero"
}
entity "ogre" {
  type = being
  name = "Ogre"
  SIDE = "foe"
}
"#;

/// A `logged` condition tells the table's players of the changes it lets,
/// as `visible` does, and the GM always; `logged = true` tells all.
#[test]
fn a_logged_condition_keeps_a_changes_from_those_it_does_not_tell() {
    use charming_rpg_engine::Viewer;
    let mut game = world(WOUNDS, 1);
    let hero = support::id(&game, "hero");
    support::accepted(act(&mut game, "hurt"));
    let lines = |viewer| game.event_log_after_for(0, viewer);
    let player = lines(Viewer::player(Some(hero)));
    let gm = lines(Viewer::gm(None));
    for told in [&player, &gm] {
        assert!(
            told.iter()
                .any(|l| l.contains("Hero's hit points went from 10 to 7")),
            "{told:?}"
        );
        assert!(
            told.iter()
                .any(|l| l.contains("Ogre's fear went from 0 to 1")),
            "{told:?}"
        );
    }
    assert!(
        gm.iter()
            .any(|l| l.contains("Ogre's hit points went from 10 to 7")),
        "{gm:?}"
    );
    assert!(
        !player.iter().any(|l| l.contains("Ogre's hit points")),
        "{player:?}"
    );
}
