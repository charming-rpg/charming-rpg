//! The turns' `rank` and `rank_says` (see What orders the slots in
//! docs/engine/turns.md): read with `self` and the Initiative roll as `this`, and
//! held to what a roll has.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

fn load(turns: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    let system = format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"

  turns {{
    mode = "encounter"
    from = being
    roll "initiative" {{
      dice     = "1d20"
      succeeds = this.total <= self.DEX
    }}
{turns}
  }}
}}
entity_type "being" {{
  attribute "DEX" {{
    type    = number
    default = 10
  }}
  attribute "SIDE" {{
    type    = string
    default = "mice"
  }}
}}
"#
    );
    let scenario = r#"
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [hero]
}
entity_type "place" {}
entity "yard" {
  type = place
}
entity "hero" {
  type     = being
  location = yard
}
"#;
    charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", scenario),
        ],
        true,
    )
    .map_err(|f| f.render())
}

#[test]
fn a_rank_is_read_from_the_participant_and_its_roll() {
    let game = load(
        "    rank = [this.succeeded, self.SIDE == \"mice\", this.total]\n    rank_says = \"${this.succeeded ? \"passed\" : \"failed\"} its save\"\n",
    )
    .unwrap();
    let turns = game.system.turns.unwrap();
    assert!(turns.rank.is_some() && turns.rank_says.is_some());
}

#[test]
fn a_game_with_no_rank_orders_by_the_total_as_it_did() {
    assert!(load("").unwrap().system.turns.unwrap().rank.is_none());
}

#[test]
fn a_rank_which_reads_what_is_not_there_is_refused() {
    let error = load("    rank = [self.NOPE]\n").unwrap_err();
    assert!(error.contains("NOPE"), "{error}");
}

#[test]
fn a_roll_with_a_when_is_held_to_a_rank_to_place_those_who_do_not_roll() {
    let roll = r#"
    roll "initiative" {
      dice = "1d20"
      when = self.SIDE == "mice"
    }
"#;
    // The harness's own roll block stands in `load`; here it is the whole system
    let source = |turns: &str| {
        format!(
            "system \"s\" {{\n  name = \"S\"\n  version = \"1\"\n  turns {{\n    mode = \"encounter\"\n    from = being\n{roll}{turns}  }}\n}}\nentity_type \"being\" {{\n  attribute \"SIDE\" {{\n    type = string\n    default = \"mice\"\n  }}\n}}\nscenario \"sc\" {{\n  name = \"Sc\"\n  system = s\n  players = [hero]\n}}\nentity_type \"place\" {{}}\nentity \"yard\" {{\n  type = place\n}}\nentity \"hero\" {{\n  type = being\n  location = yard\n}}\n"
        )
    };
    let load = |turns: &str| {
        charming_rpg_dsl::load_sources(&[("game.charmrpg", &source(turns))], true)
            .map_err(|f| f.render())
    };
    let error = load("").unwrap_err();
    assert!(
        error.contains("take part without rolling") && error.contains("`rank`"),
        "{error}"
    );
    load("    rank = [this.made, this.total]\n").unwrap();
}
