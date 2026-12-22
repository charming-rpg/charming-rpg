//! A condition which says where someone is, and how a number compares with
//! another of the same creature's, as the workshop's sentences write them
//! (see Conditions as sentences in docs/page/gm-screen.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "party"
    label   = "Side"
  }
  attribute "HP" {
    type    = number
    default = 10
    label   = "Hit points"
  }
  attribute "HP_MAX" {
    type    = number
    default = 10
    label   = "Hit point maximum"
  }
  token {
    blocks = mover.SIDE != self.SIDE && self.HP > 0
    bar "hp" {
      value = self.HP
      max   = self.HP_MAX
    }
  }
}
action "hurt" {
  label = "Hurt"
  actor = being
  effect "change" {
    attribute = entity.sesk.HP
    by        = -5
  }
}
action "leave" {
  label = "Leave"
  actor = being
  effect "move" {
    entity = entity.sesk
    to     = off_map
  }
}
action "cross" {
  label = "Cross"
  actor = being
  effect "move" {
    entity = entity.sesk
    to     = entity.fen
    at     = point(4, 4)
  }
}
map "temple" {
  type    = place
  name    = "The temple"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
  region "bone_cage" {
    label = "The bone cage"
    cells = [point(1, 1), point(2, 1)]
  }
}
map "fen" {
  type    = place
  name    = "The Fen"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
  region "reeds" {
    cells = [point(4, 4)]
  }
}
entity "ovin" {
  type     = being
  name     = "Ovin"
  location = temple
  at       = point(6, 6)
}
entity "sesk" {
  type     = being
  name     = "Sesk"
  location = temple
  at       = point(1, 1)
}
scenario "t" {
  name   = "T"
  system = s
  player = ovin
}
"#;

/// Each expression with its opposite, so that one which cannot be worked
/// out (which is never likely) is not taken for one which is false.
const SAYINGS: [(&str, &str); 10] = [
    (
        "in the cage",
        "contains(regions_at(entity.sesk), region.bone_cage)",
    ),
    ("on the temple", "entity.sesk.map == entity.temple"),
    ("on the fen", "entity.sesk.map == entity.fen"),
    ("on no map", "entity.sesk.map == null"),
    (
        "in the reeds",
        "contains(regions_at(entity.sesk), region.reeds)",
    ),
    (
        "ovin in the cage",
        "contains(regions_at(entity.ovin), region.bone_cage)",
    ),
    ("hurt", "entity.sesk.HP <= entity.sesk.HP_MAX / 2"),
    ("a third", "entity.sesk.HP * 3 <= entity.sesk.HP_MAX"),
    (
        "seated",
        "all([for c in seated() : c.HP <= c.HP_MAX / 2]) || entity.sesk.map == null && entity.ovin.HP > 0",
    ),
    // `&&` binds tighter than `||`, so this is true: the page writes groups
    // as brackets only where this would read them wrongly
    (
        "and binds tighter",
        "entity.ovin.HP > 0 || entity.ovin.HP < 0 && entity.ovin.HP < 0",
    ),
];

fn endings() -> String {
    let mut text = GAME.to_string();
    for (name, expression) in SAYINGS {
        let key = name.replace(' ', "_");
        text +=
            &format!("ending \"{key}\" {{\n  label  = \"{name}\"\n  likely = {expression}\n}}\n");
        text += &format!(
            "ending \"not_{key}\" {{\n  label  = \"not {name}\"\n  likely = !({expression})\n}}\n"
        );
    }
    text
}

/// Which of the sayings hold now, each checked against its opposite.
fn holding(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
) -> Vec<&'static str> {
    let endings = game.endings();
    let likely = |key: String| endings.iter().find(|e| e.name == key).unwrap().likely;
    SAYINGS
        .iter()
        .filter_map(|(name, _)| {
            let key = name.replace(' ', "_");
            let (yes, no) = (likely(key.clone()), likely(format!("not_{key}")));
            assert_ne!(yes, no, "`{name}` is worked out, one way or the other");
            yes.then_some(*name)
        })
        .collect()
}

/// In a region, out of it, on another map and on no map.
#[test]
fn where_someone_is_can_be_said() {
    let mut game = world(&endings(), 1);
    // Sesk, in the cage, at 10 of 10
    assert_eq!(
        holding(&game),
        ["in the cage", "on the temple", "and binds tighter"]
    );
    // Hurt to 5, which is half, so "at most half"; a third is 5 * 3 > 10
    act(&mut game, "hurt");
    assert_eq!(
        holding(&game),
        ["in the cage", "on the temple", "hurt", "and binds tighter"]
    );
    // On another map, in its region
    act(&mut game, "cross");
    assert_eq!(
        holding(&game),
        ["on the fen", "in the reeds", "hurt", "and binds tighter"]
    );
    // Off every map, which is in no region
    act(&mut game, "leave");
    assert_eq!(
        holding(&game),
        ["on no map", "hurt", "seated", "and binds tighter"]
    );
    let _ = id(&game, "sesk");
}

/// A number compared with a scaled one: whole numbers only, a division
/// rounded to three decimal places.
#[test]
fn a_number_is_compared_with_a_fraction_of_another() {
    let mut game = world(&endings(), 1);
    act(&mut game, "hurt");
    act(&mut game, "hurt");
    // 0 of 10: at most half, and at most a third (0 * 3 <= 10)
    let held = holding(&game);
    assert!(
        held.contains(&"hurt") && held.contains(&"a third"),
        "{held:?}"
    );
}

/// What the page offers for where someone is: the maps and the regions,
/// by name; and the first thing a creature is said of is what its token
/// draws, hit points, not a side which the token only reads to move.
#[test]
fn the_page_is_offered_maps_regions_and_hit_points_first() {
    let game = world(&endings(), 1);
    let offers = game.condition_offers();
    let maps: Vec<(&str, &str)> = offers
        .maps
        .iter()
        .map(|m| (m.key.as_str(), m.name.as_str()))
        .collect();
    assert_eq!(maps, [("temple", "The temple"), ("fen", "The Fen")]);
    let regions: Vec<(&str, &str)> = offers
        .regions
        .iter()
        .map(|r| (r.key.as_str(), r.name.as_str()))
        .collect();
    assert_eq!(
        regions,
        [("bone_cage", "The bone cage"), ("reeds", "Reeds")]
    );
    let sesk = offers.who.iter().find(|w| w.key == "sesk").unwrap();
    let names: Vec<&str> = sesk
        .subject
        .attributes
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(names, ["HP", "HP_MAX", "SIDE"]);
}
