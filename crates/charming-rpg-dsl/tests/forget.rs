//! A `forget` step, which takes away an ability the character has learnt, in
//! an advancement (see Choice processes in docs/dsl/choice-processes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::StepKind;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "LEVEL" {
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
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "warden" {
  type        = calling
  name        = "Warden"
  description = "Watches."
  KEY         = "warden"
}
definition "steady" {
  type        = knack
  name        = "Steady"
  description = "Stands."
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "who" {
      row "level" {
        label = "Level"
        value = subject.LEVEL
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
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "calling" {
    kind  = "advance"
    label = "Calling"
    short = "Which gains the level?"
    from  = calling
    to    = self.callings
  }
  step "swap" {
    kind   = "forget"
    label  = "Forget a knack"
    short  = "You may forget one."
    from   = knack
    source = this.class
    max    = 1
    where  = this.option.name != "Nothing"
  }
  step "knacks" {
    kind   = "choose"
    label  = "Knacks"
    short  = "Choose as many as you forgot."
    from   = knack
    source = this.class
    min    = this.forgot.swap
    max    = this.forgot.swap
  }
  finish {
    LEVEL = self.LEVEL + (this.class.KEY == "warden" ? 1 : 0)
  }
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
  type     = hero
  location = home
}
"#;

fn errors(replace: &str, with: &str) -> String {
    assert!(GAME.contains(replace), "{replace}");
    let game = GAME.replace(replace, with);
    load_sources(&[("s/game.charmrpg", game.as_str())], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn a_forget_step_loads_and_a_later_step_reads_what_it_took() {
    let game = load_sources(&[("s/game.charmrpg", GAME)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let advancement = game.advancement.as_ref().unwrap();
    let StepKind::Choose(swap) = &advancement.steps[1].kind else {
        panic!("a forget step is a kind of choose step");
    };
    assert!(swap.forgets());
    assert!(!swap.learns() && !swap.advances() && !swap.readies());
    assert_eq!(swap.from, "knack");
    // The others are not forgetters
    let StepKind::Choose(knacks) = &advancement.steps[2].kind else {
        panic!("choose");
    };
    assert!(!knacks.forgets() && knacks.learns());
}

#[test]
fn a_forget_step_takes_what_is_learnt_so_it_needs_an_ability_kind() {
    let e = errors(
        r#"    from   = knack
    source = this.class
    max    = 1"#,
        r#"    from   = calling
    source = this.class
    max    = 1"#,
    );
    assert!(e.contains("is a `forget` step"), "{e}");
    assert!(e.contains("`calling` is not one"), "{e}");
}

#[test]
fn a_forget_step_is_only_an_advancements() {
    let e = errors(
        r#"    attribute = self.name
  }
}
choice_process "growing""#,
        r#"    attribute = self.name
  }
  step "swap" {
    kind  = "forget"
    label = "Forget"
    short = "No."
    from  = knack
  }
}
choice_process "growing""#,
    );
    assert!(e.contains("which only an advancement can have"), "{e}");
}

#[test]
fn a_forget_step_puts_and_buys_nothing() {
    for (key, line) in [
        ("to", "to     = self.callings"),
        ("all", "all    = true"),
        ("default", "default = true"),
        ("repeat", "repeat  = true"),
        ("count", "count   = 2"),
    ] {
        let e = errors(
            "    max    = 1\n    where  = this.option.name",
            &format!("    max    = 1\n    {line}\n    where  = this.option.name"),
        );
        assert!(e.contains(&format!("which has no `{key}`")), "{key}: {e}");
    }
    let e = errors(
        "    max    = 1\n    where  = this.option.name",
        "    max    = 1\n    cost   = { points = 1 }\n    where  = this.option.name",
    );
    assert!(e.contains("`cost`"), "{e}");
}

#[test]
fn this_forgot_names_only_the_forget_steps_before() {
    // A step before the forget step cannot read what it took
    let e = errors(
        r#"    short = "Which gains the level?"
    from  = calling
    to    = self.callings
  }"#,
        r#"    short = "Which gains the level?"
    from  = calling
    to    = self.callings
  }
  step "early" {
    kind  = "choose"
    label = "Early"
    short = "Too soon."
    when  = this.forgot.swap > 0
    from  = calling
    to    = self.callings
  }"#,
    );
    assert!(e.contains("forgot"), "{e}");
    // And a step which is no forget step is not one it counts
    let e = errors("min    = this.forgot.swap", "min    = this.forgot.calling");
    assert!(e.contains("calling"), "{e}");
}

#[test]
fn a_forget_step_is_kept_in_the_kinds_the_workshop_offers() {
    let kinds = charming_rpg_dsl::shapes::STEP
        .fields
        .iter()
        .find(|f| f.key == "kind")
        .unwrap();
    assert!(format!("{kinds:?}").contains("forget"));
}
