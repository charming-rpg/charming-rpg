//! Points and areas as values, and inputs which are more than entities (see
//! Maps in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Area, Point};
use charming_rpg_engine::Outcome;
use charming_rpg_engine::world::{EntityId, TickStart, Value};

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
  attribute "HOME" {
    type    = point
    default = point(2, 7.5)
  }
  attribute "AWAY" {
    type    = point
    default = null
  }
  attribute "ROUTE" {
    type    = list(point)
    default = [point(1, 1), point(2, 1)]
  }
  derived "EAST" {
    value = self.HOME.x + 1
  }
  derived "AT_HOME" {
    value = self.HOME == point(2, 7.5)
  }
  derived "BLAST" {
    value = blast(point(3, 4))
  }
  derived "ROUND_ME" {
    value = blast(self)
  }
}
event "wandered" {
  message = "Now at ${trigger.target.AWAY}."
}
action "wander" {
  label = "Wander"
  actor = being
  effect "set" {
    attribute = self.AWAY
    value     = point(self.HOME.y, self.EAST)
  }
  effect "emit" {
    event  = event.wandered
    target = self
  }
}
action "wander_into_a_number" {
  label = "No"
  actor = being
  effect "set" {
    attribute = self.HOME
    value     = default(self.AWAY, 3)
  }
}
function "blast" {
  param "where" {}
  value = circle(param.where, 10)
}
entity "cave" {
  type = place
}
entity "uugh" {
  type     = being
  location = cave
}
scenario "t" {
  name   = "T"
  system = "s"
  player = uugh
}
"#;

fn at(x: i64, y: i64) -> Point {
    Point::whole(x, y).unwrap()
}

fn number(text: &str) -> Decimal {
    Decimal::parse(text).unwrap()
}

#[test]
fn a_point_is_a_value_with_x_and_y_compared_with_equals() {
    let mut g = world(GAME, 1);
    let uugh = id(&g, "uugh");
    assert_eq!(
        g.attribute(uugh, "HOME").unwrap(),
        Value::Point(Point::new(number("2"), number("7.5")))
    );
    assert_eq!(g.attribute(uugh, "AWAY").unwrap(), Value::Null);
    assert_eq!(
        g.attribute(uugh, "ROUTE").unwrap(),
        Value::List(vec![Value::Point(at(1, 1)), Value::Point(at(2, 1))])
    );
    assert_eq!(g.attribute(uugh, "EAST").unwrap(), Value::whole(3));
    assert_eq!(g.attribute(uugh, "AT_HOME").unwrap(), Value::Bool(true));

    act(&mut g, "wander");
    assert_eq!(
        g.attribute(uugh, "AWAY").unwrap(),
        Value::Point(Point::new(number("7.5"), number("3")))
    );
    let log = g.event_log().join("\n");
    assert!(log.contains("Now at (7.5, 3)."), "{log}");
}

#[test]
fn a_point_attribute_refuses_anything_else() {
    let mut g = world(GAME, 1);
    let outcome = act(&mut g, "wander_into_a_number");
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert_eq!(
        g.attribute(id(&g, "uugh"), "HOME").unwrap(),
        Value::Point(Point::new(number("2"), number("7.5")))
    );
}

#[test]
fn an_area_is_a_value_made_from_points() {
    let g = world(GAME, 1);
    let uugh = id(&g, "uugh");
    assert_eq!(
        g.attribute(uugh, "BLAST").unwrap(),
        Value::Area(Area::Circle {
            centre: at(3, 4),
            radius: number("10"),
        })
    );
    // Around something with no position there is no area.
    assert_eq!(g.attribute(uugh, "ROUND_ME").unwrap(), Value::Null);
}

#[test]
fn a_stopped_tick_can_hold_inputs_of_any_kind() {
    let start = TickStart::Action {
        action: "blink".into(),
        inputs: BTreeMap::from([
            ("there".to_string(), Value::Point(at(3, 4))),
            ("who".to_string(), Value::Entity(EntityId(2))),
            (
                "route".to_string(),
                Value::List(vec![Value::Point(at(1, 0)), Value::Point(at(2, 0))]),
            ),
            ("amount".to_string(), Value::whole(3)),
        ]),
        actor: None,
        by: None,
        recorded: BTreeMap::new(),
    };
    let text = serde_json::to_string(&start).unwrap();
    let read: TickStart = serde_json::from_str(&text).unwrap();
    assert_eq!(read, start);
}
