//! `charming-rpg check` warns of arithmetic, an order or a condition on what may
//! be `null`, as an empty slot's attribute, unless something has shown it
//! is not (see Null in docs/dsl/language-rules.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  attribute "LIF" {
    type    = number
    default = 3
  }
  attribute "TAGS" {
    type    = list(string)
    default = []
  }
  slot "hand" {
    holds = item
  }
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 1
  }
  attribute "CURSED" {
    type    = bool
    default = false
  }
}
function "armed" {
  param "who" {}
  value = param.who.hand != null
}
"#;

/// The warnings for `derived "D" { value = <value> }` on a being.
fn warned(value: &str) -> Vec<String> {
    let text = format!(
        "{BASE}entity_type \"hero\" {{\n  extends = being\n  derived \"D\" {{\n    value = {value}\n  }}\n}}\n"
    );
    let game = load_sources(&[("test.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| d.message)
        .collect()
}

#[test]
fn arithmetic_on_an_empty_slots_attribute_is_warned_of() {
    assert_eq!(
        warned("self.STR + self.hand.BONK"),
        [
            "`self.hand.BONK` is nothing when `self.hand` is, and arithmetic cannot take nothing, so this fails in play then"
        ]
    );
    assert_eq!(
        warned("self.hand.CURSED"),
        Vec::<String>::new(),
        "a value which is only shown may be nothing"
    );
    assert_eq!(
        warned("!self.hand.CURSED"),
        [
            "`self.hand.CURSED` is nothing when `self.hand` is, and `!` cannot take nothing, so this fails in play then"
        ]
    );
    assert_eq!(
        warned("self.hand.BONK > 1"),
        [
            "`self.hand.BONK` is nothing when `self.hand` is, and a comparison cannot take nothing, so this fails in play then"
        ]
    );
    assert_eq!(
        warned("index_of(self.TAGS, \"a\") + 1"),
        [
            "`index_of(self.TAGS, \"a\")` can be nothing, and arithmetic cannot take nothing, so this fails in play then"
        ]
    );
    // What is always there is never nothing
    assert!(warned("self.STR + 1").is_empty());
}

#[test]
fn what_shows_it_is_there_or_says_what_nothing_means_is_not_warned_of() {
    for value in [
        "self.STR + default(self.hand.BONK, 0)",
        "self.hand != null && self.hand.BONK > 1",
        "self.hand == null || self.hand.BONK > 1",
        "!(self.hand == null) && self.hand.BONK > 1",
        "self.hand == null ? 0 : self.hand.BONK + 1",
        "self.hand != null ? self.hand.BONK + 1 : 0",
        "is_a(self.hand, entity_type.item) && self.hand.BONK > 1",
        "armed(self) && self.hand.BONK > 1",
        "self.hand.BONK == 2 && self.hand.BONK + 1 > 2",
        "sum([for b in [self] : b.hand.BONK + 1 if b.hand != null])",
    ] {
        assert_eq!(warned(value), Vec::<String>::new(), "{value}");
    }
    // Only where it was shown: the other branch, and the left of `&&`
    assert_eq!(
        warned("self.hand != null ? 0 : self.hand.BONK + 1").len(),
        1
    );
    assert_eq!(warned("self.hand.BONK > 1 && self.hand != null").len(), 1);
}

#[test]
fn a_when_or_a_require_shows_it_for_what_follows() {
    let action = |when: &str, require: &str| {
        let text = format!(
            "{BASE}action \"swing\" {{\n  label = \"Swing\"\n  actor = being\n{when}{require}  effect \"change\" {{\n    attribute = self.LIF\n    by        = -self.hand.BONK\n  }}\n}}\n"
        );
        let game = load_sources(&[("test.charmrpg", &text)], false)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        charming_rpg_dsl::warnings(&game).len()
    };
    assert_eq!(action("", ""), 1);
    assert_eq!(action("  when  = self.hand != null\n", ""), 0);
    assert_eq!(
        action(
            "",
            "  require {\n    condition = self.hand != null\n    reason    = \"empty-handed\"\n  }\n"
        ),
        0
    );
    let effect = |when: &str| {
        let text = format!(
            "{BASE}action \"swing\" {{\n  label = \"Swing\"\n  actor = being\n  effect \"change\" {{\n{when}    attribute = self.LIF\n    by        = -self.hand.BONK\n  }}\n}}\n"
        );
        let game = load_sources(&[("test.charmrpg", &text)], false)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        charming_rpg_dsl::warnings(&game).len()
    };
    assert_eq!(effect("    when      = self.hand != null\n"), 0);
}

/// The distance to what is not on the same map is nothing, so a range check
/// on it fails in play; `in_range` is false then, and a check first is seen,
/// as on a path (see Null in docs/dsl/language-rules.md).
#[test]
fn a_distance_or_direction_compared_is_warned_of() {
    assert_eq!(
        warned("distance(self, self.hand) <= 5"),
        [
            "`distance(self, self.hand)` can be nothing, and a comparison cannot take nothing, so this fails in play then"
        ]
    );
    assert_eq!(
        warned("direction(self, self.hand) + 90"),
        [
            "`direction(self, self.hand)` can be nothing, and arithmetic cannot take nothing, so this fails in play then"
        ]
    );
    for value in [
        "in_range(self, self.hand, 5)",
        "distance(self, self.hand) != null && distance(self, self.hand) <= 5",
        "distance(self, self.hand) == null ? 0 : distance(self, self.hand) + 5",
        "default(distance(self, self.hand), 99) <= 5",
    ] {
        assert_eq!(warned(value), Vec::<String>::new(), "{value}");
    }
}

/// The help for a distance never suggests 0, which would put what is off
/// the map in reach.
#[test]
fn the_help_for_a_distance_suggests_in_range() {
    let text = format!(
        "{BASE}entity_type \"hero\" {{\n  extends = being\n  derived \"D\" {{\n    value = distance(self, self.hand) <= 5\n  }}\n}}\n"
    );
    let game = load_sources(&[("test.charmrpg", &text)], false).unwrap();
    let help = charming_rpg_dsl::warnings(&game)[0].help.clone().unwrap();
    assert!(help.contains("`in_range(self, self.hand, 30)`"), "{help}");
    assert!(!help.contains("default("), "{help}");
}
