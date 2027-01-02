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
    caught_at(&text(by), by, p(4, 4))
}

/// The same of a game's text, with the blast put at a place.
fn caught_at(text: &str, by: &str, at: Point) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut game: Game<MemoryStorage> = world(text, 1);
    let mage = id(&game, "mage");
    let gm = Viewer::gm(Some(mage));
    let model = game
        .area_for(mage, "blast", at, gm, &Inputs::default())
        .unwrap()
        .unwrap();
    let ids: Vec<EntityId> = model.entities.iter().map(|s| s.id).collect();
    let shown = KEYS.into_iter().filter(|k| ids.contains(&id(&game, k)));
    let shown = shown.collect();
    // A cell is lit as who stands on it is caught
    for (key, stands) in KEYS.into_iter().zip([p(6, 4), p(2, 4), p(4, 2), p(4, 6)]) {
        let lit = model.cells.iter().any(|c| c.0 == stands);
        assert_eq!(lit, ids.contains(&id(&game, key)), "{by}: {key}");
    }
    let given = Inputs::from([(
        "where".to_string(),
        Input::Area {
            area: at,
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

/// A square with a wall through it, its middle past the wall from the mage:
/// what is cut off is what is past the wall from where it starts.
#[test]
fn a_square_is_cut_off_from_where_it_says_it_starts() {
    let by = "[\"move\", \"sight\"]";
    let text = text(by);
    for (shape, want) in [
        ("square(each, 25)", &["walled"][..]),
        ("square(each, 25, self)", &["misted", "open"]),
        ("square(each, 25, point(4, 5))", &["misted", "open"]),
        ("square(each, 25, each)", &["walled"]),
    ] {
        let text = text.replace("circle(each, 15)", shape);
        let (shown, hit) = caught_at(&text, by, p(6, 4));
        assert_eq!(shown, want, "{shape}");
        assert_eq!(hit, want, "{shape}");
    }
}

/// A selector's `blocked_by` asks it of the same place.
#[test]
fn a_selector_asks_from_where_a_square_starts() {
    let offered = |start: &str| {
        let shove = format!(
            "action \"shove\" {{
  label = \"Shove\"
  actor = being
  input \"who\" {{
    select {{
      from       = being
      within     = square(point(6, 4), 25{start})
      blocked_by = \"move\"
      exclude    = [self]
    }}
  }}
  message = \"Out of it.\"
}}
map \"field\" {{"
        );
        let text = text("").replace("map \"field\" {", &shove);
        let taken = |key: &&str| {
            let mut game = world(&text, 1);
            let who = Input::Entity(id(&game, key));
            let given = Inputs::from([("who".to_string(), who)]);
            matches!(game.submit("shove", &given), Ok(Outcome::Accepted { .. }))
        };
        KEYS.into_iter().filter(taken).collect::<Vec<_>>()
    };
    assert_eq!(offered(""), ["walled"]);
    assert_eq!(offered(", self"), ["misted", "open"]);
}

/// A square which starts at what is on no map is no area, as one round it is.
#[test]
fn a_square_which_starts_nowhere_is_no_area() {
    let away = "entity \"away\" {\n  type = place\n  name = \"Away\"\n}\nscenario \"t\" {";
    for (start, want) in [("", false), (", self", false), (", entity.away", true)] {
        let derived = format!(
            "derived \"NONE\" {{\n    value = square(self, 25{start}) == null\n  }}\n  attribute \"HIT\" {{"
        );
        let text = text("")
            .replace("scenario \"t\" {", away)
            .replace("attribute \"HIT\" {", &derived);
        let game = world(&text, 1);
        assert_eq!(read(&game, "mage", "NONE"), Value::Bool(want), "{start}");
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

#[test]
fn where_a_square_starts_is_a_place() {
    let text = text("").replace("circle(each, 15)", "square(each, 25, 5)");
    let failure =
        charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true).unwrap_err();
    let said = failure.render();
    assert!(
        said.contains("`square` needs a point or an entity"),
        "{said}"
    );
}
