//! A small game several tests play, in text: a field with a hero, an ally,
//! a goblin and an orc, and actions which take several inputs (see Several
//! inputs in docs/dsl/actions.md). The engine's `inputs.rs` plays it directly, and the
//! command's `choosing.rs` through the TTY, each adding what it needs.

#![allow(dead_code)]

/// The game system's first part: its types, events, rules and the `rally`
/// action. What follows begins with an action, a roll tag or a panel.
pub const SYSTEM_START: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "HP" {
    type    = number
    default = 10
  }
  attribute "SIDE" {
    type    = string
    default = "foe"
  }
  attribute "MANA" {
    type    = number
    default = 3
  }
  attribute "BLESSED" {
    type    = bool
    default = false
  }
  attribute "HOW" {
    type    = string
    default = ""
  }
}
event "struck" {}
event "blessed" {}
rule "struck" {
  applies_to = being
  on         = struck
  effect "change" {
    attribute = self.HP
    by        = -1
  }
}
rule "blessed" {
  applies_to = being
  on         = blessed
  effect "set" {
    attribute = self.BLESSED
    value     = true
  }
}
action "missile" {
  label = "Missile (level ${input.level})"
  actor = being
  input "level" {
    label        = "Which level?"
    options      = [for l in [1, 2, 3] : l if l <= self.MANA]
    option_label = "Level ${each}"
  }
  input "darts" {
    label   = "Where do the darts go?"
    options = [for e in contents(self.location) : e if e.SIDE == "foe"]
    count   = 1 + input.level
    repeat  = true
  }
  costs {
    MANA = input.level
  }
  effect "emit" {
    event   = struck
    targets = input.darts
  }
}
action "bless" {
  label = "Bless"
  actor = being
  input "who" {
    options = [for e in contents(self.location) : e if e.SIDE == "friend"]
    max     = 2
  }
  effect "emit" {
    event   = blessed
    targets = input.who
  }
}
action "aim" {
  label = "Aim at ${input.target.name}"
  actor = being
  input "target" {
    options = [for e in contents(self.location) : e if e.SIDE == "foe"]
  }
  input "how" {
    options = input.target.HP > 5 ? ["hard", "soft"] : ["soft"]
  }
  require {
    condition = input.how == "soft" || self.MANA > 5
    reason    = "Too tired to aim hard"
  }
  effect "set" {
    attribute = self.HOW
    value     = input.how
  }
}
action "volley" {
  label = "Volley"
  actor = being
  input "at" {
    options = [for e in contents(self.location) : e if e.SIDE == "foe"]
    count   = 3
  }
}
action "rally" {
  label = "Rally"
  actor = being
  input "who" {
    options = [for e in contents(self.location) : e if e.SIDE == "nobody"]
    max     = 2
  }
}
"#;

/// The scenario's entities and its `scenario` block.
pub const SCENARIO: &str = r#"
entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = field
  SIDE = "friend"
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = field
}
entity "orc" {
  type     = being
  name     = "Orc"
  location = field
  HP = 3
}
entity "ally" {
  type     = being
  name     = "Ally"
  location = field
  SIDE = "friend"
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;
