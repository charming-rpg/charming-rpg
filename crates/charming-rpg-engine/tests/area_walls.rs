//! An area stopped by walls: what an action's area covers and who `inside`
//! says is in it leave out what is cut off from where it starts (see
//! `blocked_by` in Inputs from a client, docs/dsl/actions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{id, p, read, world};

/// A mage in the middle of a field, a goblin two cells from it on each side:
/// behind a wall to the east, bars to the west, mist to the north, and nothing
/// to the south. `BY` is what the blast is blocked by.
const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  space {
    unit = "foot"
  }
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "HIT" {
    type    = bool
    default = false
  }
}
action "blast" {
  label = "Blast"
  actor = being
  input "where" {
    area {
      shape = circle(each, 15)
      BY
    }
  }
  effect "set" {
    for_each  = [for e in contents(self.location) : e if e != self && inside(e, input.where INSIDE)]
    attribute = each.HIT
    value     = true
  }
}
map "field" {
  type    = place
  name    = "Field"
  grid    = "square"
  columns = 9
  rows    = 9
  scale   = 5
  wall {
    points = [point(5, 0), point(5, 8)]
  }
  wall {
    points = [point(3, 0), point(3, 8)]
    stops  = ["move"]
  }
  wall {
    points = [point(3, 3), point(5, 3)]
    stops  = ["sight"]
  }
}
entity "mage" {
  type     = being
  name     = "Mage"
  location = field
  at       = point(4, 4)
}
entity "walled" {
  type     = being
  name     = "Walled"
  location = field
  at       = point(6, 4)
}
entity "barred" {
  type     = being
  name     = "Barred"
  location = field
  at       = point(2, 4)
}
entity "misted" {
  type     = being
  name     = "Misted"
  location = field
  at       = point(4, 2)
}
entity "open" {
  type     = being
  name     = "Open"
  location = field
  at       = point(4, 6)
}
scenario "t" {
  name   = "T"
  system = s
  player = mage
}
"#;

const KEYS: [&str; 4] = ["walled", "barred", "misted", "open"];

fn text(by: &str) -> String {
    let (line, third) = if by.is_empty() {
        (String::new(), String::new())
    } else {
        (format!("blocked_by = {by}"), format!(", {by}"))
    };
    GAME.replace("BY\n", &format!("{line}\n"))
        .replace(" INSIDE", &third)
}

/// Who the preview says the blast catches, and who it then does.
fn caught(by: &str) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut game: Game<MemoryStorage> = world(&text(by), 1);
    let mage = id(&game, "mage");
    let gm = Viewer::gm(Some(mage));
    let model = game
        .area_for(mage, "blast", p(4, 4), gm, &Inputs::default())
        .unwrap()
        .unwrap();
    let ids: Vec<EntityId> = model.entities.iter().map(|s| s.id).collect();
    let shown = KEYS.into_iter().filter(|k| ids.contains(&id(&game, k)));
    let shown = shown.collect();
    // A cell is lit as who stands on it is caught
    for (key, at) in KEYS.into_iter().zip([p(6, 4), p(2, 4), p(4, 2), p(4, 6)]) {
        let lit = model.cells.iter().any(|c| c.0 == at);
        assert_eq!(lit, ids.contains(&id(&game, key)), "{by}: {key}");
    }
    let given = Inputs::from([(
        "where".to_string(),
        Input::Area {
            area: p(4, 4),
            shape: None,
            version: None,
        },
    )]);
    let outcome = game.submit("blast", &given).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let hit = KEYS
        .into_iter()
        .filter(|k| read(&game, k, "HIT") == Value::Bool(true));
    let hit = hit.collect();
    (shown, hit)
}

#[test]
fn an_area_leaves_out_what_is_cut_off_from_where_it_starts() {
    for (by, want) in [
        ("", &KEYS[..]),
        ("\"move\"", &["misted", "open"]),
        ("\"sight\"", &["barred", "open"]),
        // Both: a wall stops it, and neither bars nor mist do
        ("[\"move\", \"sight\"]", &["barred", "misted", "open"]),
        ("[]", &KEYS[..]),
    ] {
        let (shown, hit) = caught(by);
        assert_eq!(shown, want, "{by}");
        assert_eq!(hit, want, "{by}");
    }
}

/// `inside` asks it of a point too, as of who stands there.
#[test]
fn a_point_is_cut_off_as_an_entity_is() {
    let asks = |at: Point| {
        let value = format!(
            "inside(point({}, {}), circle(point(4, 4), 15), [\"move\", \"sight\"])",
            at.x, at.y
        );
        let game = world(
            &text("").replace(
                "attribute \"HIT\" {",
                &format!("derived \"SEES\" {{\n    value = {value}\n  }}\n  attribute \"HIT\" {{"),
            ),
            1,
        );
        read(&game, "mage", "SEES")
    };
    assert_eq!(asks(p(6, 4)), Value::Bool(false));
    assert_eq!(asks(p(2, 4)), Value::Bool(true));
    // Past its edge, whatever is between
    assert_eq!(asks(p(4, 8)), Value::Bool(false));
}

#[test]
fn what_blocks_an_area_is_checked() {
    for (by, says) in [
        (
            "\"smell\"",
            "`blocked_by` is \"move\" or the name of a sense, not `smell`",
        ),
        (
            "\"smell\"",
            "the third of `inside`, is \"move\" or the name of a sense, not `smell`",
        ),
        ("[\"move\", \"smell\"]", "not `smell`"),
        ("3", "`blocked_by` must be text in quotes, or a list of it"),
        (
            "3",
            "this needs \"move\" or a sense, as text, or a list of them",
        ),
    ] {
        let text = text(by);
        let failure =
            charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true).unwrap_err();
        let said = failure.render();
        assert!(said.contains(says), "{by}: {said}");
    }
}
