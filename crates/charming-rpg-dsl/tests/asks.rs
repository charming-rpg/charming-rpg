//! Asks: what the GM asks a player to roll, with the GM's params and the
//! player's inputs, and `together` for a group (see Asks in docs/dsl/asks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "SALT" {
    type    = number
    default = 1
  }
  attribute "HEART" {
    type    = number
    default = 2
  }
  attribute "HURT" {
    type    = number
    default = 0
  }
}
entity "field" {
  type = place
}
entity "hero" {
  type     = being
  location = field
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

fn load(ask: &str) -> Result<GameDefinition, String> {
    let text = format!("{SYSTEM}{ask}");
    load_sources(&[("game.charmrpg", &text)], true).map_err(|f| f.render())
}

fn errors(ask: &str) -> String {
    load(ask).err().unwrap_or_default()
}

const WEATHER: &str = r#"
ask "weather_it" {
  label    = "Weather it"
  for      = being
  question = "${param.what} comes. Weather it?"
  secret   = true

  param "what" {
    type    = string
    label   = "What comes"
    default = "The storm"
  }
  param "hurt" {
    type    = number
    label   = "Hurt on a miss"
    options = [1, 2]
    default = 1
  }

  input "with" {
    label   = "With what?"
    options = ["Salt", "Heart"]
  }

  roll "weather" {
    dice     = "2d6"
    succeeds = this.total + (input.with == "Salt" ? self.SALT : self.HEART) >= 7
  }

  message = "${self.name} weathers it with ${input.with}: ${roll.weather.total}."

  effect "change" {
    when      = !roll.weather.succeeded
    attribute = self.HURT
    by        = param.hurt
  }

  result {
    held  = roll.weather.succeeded
    total = roll.weather.total
  }

  together {
    let {
      held = length([for a in answers : a.asked if a.held])
    }

    message = "${let.held} of ${length(answers)} weather it."

    effect "change" {
      when      = let.held * 2 < length(answers)
      attribute = answers[0].asked.HURT
      by        = 1
    }
  }
}
"#;

#[test]
fn an_ask_is_read_with_its_params_inputs_result_and_together() {
    let game = load(WEATHER).unwrap();
    let ask = game.ask("weather_it").unwrap();
    assert_eq!(ask.label, "Weather it");
    assert_eq!(ask.on, "being");
    assert!(ask.secret);
    let params: Vec<&str> = ask.params.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(params, ["what", "hurt"]);
    let inputs: Vec<&str> = ask.inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(inputs, ["with"]);
    let results: Vec<&str> = ask.results.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(results, ["held", "total"]);
    let together = ask.together.as_ref().unwrap();
    assert_eq!(together.lets.len(), 1);
    assert_eq!(together.effects.len(), 1);
    assert!(together.message.is_some());
}

#[test]
fn an_ask_is_not_secret_unless_it_says() {
    let game = load(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look about"
}
"#,
    )
    .unwrap();
    let ask = game.ask("look").unwrap();
    assert!(!ask.secret);
    assert!(ask.together.is_none());
}

#[test]
fn an_ask_needs_its_label_for_and_question() {
    let e = errors(
        r#"
ask "look" {}
"#,
    );
    assert!(e.contains("ask `look` needs `label`"), "{e}");
    assert!(e.contains("ask `look` needs `for`"), "{e}");
    assert!(e.contains("ask `look` needs `question`"), "{e}");
}

#[test]
fn an_ask_is_named_once_and_apart_from_commands() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look about"
}
ask "look" {
  label    = "Look again"
  for      = being
  question = "Look about"
}
"#,
    );
    assert!(e.contains("ask `look` is defined more than once"), "{e}");
}

#[test]
fn the_question_cannot_read_an_input() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look with ${input.with}"
  input "with" {
    options = ["Salt", "Heart"]
  }
}
"#,
    );
    assert!(e.contains("`question` reads `input`"), "{e}");
}

#[test]
fn a_param_needs_a_type_and_is_a_value() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  param "dc" {}
  param "stat" {
    type = attribute(number)
  }
}
"#,
    );
    assert!(
        e.contains("parameter `dc` of ask `look` needs a `type`"),
        "{e}"
    );
    assert!(
        e.contains("parameter `stat` is an attribute, but the GM gives an ask values"),
        "{e}"
    );
}

#[test]
fn an_input_on_the_map_is_refused() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  input "there" {
    point {}
  }
}
"#,
    );
    assert!(
        e.contains("input `there` of ask `look` asks for a place on a map"),
        "{e}"
    );
}

#[test]
fn together_reads_only_what_result_gives() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  roll "look" {
    dice     = "1d6"
    succeeds = this.total > 3
  }
  result {
    seen = roll.look.succeeded
  }
  together {
    message = "${length([for a in answers : a if a.found])} found it, and ${self.name} too."
  }
}
"#,
    );
    assert!(e.contains("unknown name `found`"), "{e}");
    assert!(e.contains("available here: asked, seen"), "{e}");
    assert!(e.contains("`together` reads `self`"), "{e}");
}

#[test]
fn together_reads_no_self_in_a_status_given_as_a_value() {
    let status = |kind: &str| {
        errors(&format!(
            r#"
status "dazed" {{
  applies_to = being
  label      = "Dazed"
}}
ask "look" {{
  label    = "Look"
  for      = being
  question = "Look"
  result {{
    seen = true
  }}
  together {{
    effect "{kind}" {{
      target = answers[0].asked
      status = self.SALT > 0 ? status.dazed : status.dazed
    }}
  }}
}}
"#
        ))
    };
    for kind in ["status", "end_status"] {
        let e = status(kind);
        assert!(e.contains("`together` reads `self`"), "{kind}: {e}");
    }
}

#[test]
fn together_needs_a_result() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  together {
    message = "${length(answers)} looked."
  }
}
"#,
    );
    assert!(
        e.contains("ask `look` has `together`, but no `result`"),
        "{e}"
    );
}

#[test]
fn an_ask_has_one_together() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  result {
    seen = true
  }
  together {}
  together {}
}
"#,
    );
    assert!(e.contains("an ask has at most one `together` block"), "{e}");
}

#[test]
fn answers_are_known_only_in_together() {
    let e = errors(
        r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  message  = "${length(answers)} so far."
}
"#,
    );
    assert!(e.contains("`answers`"), "{e}");
}

#[test]
fn an_ask_is_formatted() {
    let messy = "ask \"look\" {\nlabel = \"Look\"\n  for = being\n question = \"Look\"\n  together {\n message = \"x\"\n }\n}\n";
    let tidy = charming_rpg_dsl::fmt::format(messy);
    assert_eq!(
        tidy,
        "ask \"look\" {\n  label    = \"Look\"\n  for      = being\n  question = \"Look\"\n  together {\n    message = \"x\"\n  }\n}\n"
    );
}

// An ask a player may ask the GM for (see Asks a player may ask for in docs/dsl/asks.md)

const ASKABLE: &str = r#"
ask "look" {
  label           = "Look"
  for             = being
  players_may_ask = ["what"]
  question        = "Look at ${param.what}"

  param "what" {
    type    = string
    options = ["the door", "the floor"]
  }
  param "dc" {
    type    = number
    default = 10
  }

  roll "look" {
    dice = "1d20"
  }
}
"#;

#[test]
fn an_ask_may_say_which_parameters_a_player_chooses() {
    let game = load(ASKABLE).unwrap();
    assert_eq!(game.ask("look").unwrap().players_may_ask, ["what"]);
    let plain = ASKABLE.replace("  players_may_ask = [\"what\"]\n", "");
    assert!(
        load(&plain)
            .unwrap()
            .ask("look")
            .unwrap()
            .players_may_ask
            .is_empty()
    );
}

#[test]
fn what_a_player_may_choose_must_be_a_parameter_of_the_ask() {
    let said = errors(&ASKABLE.replace(r#"["what"]"#, r#"["what", "luck"]"#));
    assert!(said.contains("names `luck`"), "{said}");
    assert!(said.contains("its parameters are what, dc"), "{said}");
    let said = errors(&ASKABLE.replace(r#"["what"]"#, "[1]"));
    assert!(said.contains("list of text"), "{said}");
}

#[test]
fn what_the_player_does_not_choose_needs_a_default_for_the_automatic_gm() {
    let said = errors(&ASKABLE.replace("    default = 10\n", ""));
    assert!(
        said.contains("parameter `dc` of ask `look` has no `default`"),
        "{said}"
    );
    // The player's own parameter needs none
    assert!(load(ASKABLE).is_ok());
}

#[test]
fn a_secret_ask_cannot_be_asked_for_by_a_player() {
    let said = errors(&ASKABLE.replace(
        "  players_may_ask",
        "  secret          = true\n  players_may_ask",
    ));
    assert!(
        said.contains("is secret, but a player may ask for it"),
        "{said}"
    );
}

#[test]
fn a_param_names_its_options_in_words() {
    let good = r#"
ask "look" {
  label    = "Look"
  for      = being
  question = "Look"
  param "how" {
    type         = string
    options      = ["close_up", "far_off"]
    option_label = "Look ${each}"
  }
}
"#;
    assert_eq!(errors(good), "");
    let game = load(good).unwrap();
    let how = &game.asks[0].params[0];
    assert!(how.option_label.is_some());

    // Naming options which are not listed is refused, in the param's words
    let bare = good.replace("    options      = [\"close_up\", \"far_off\"]\n", "");
    let e = errors(&bare);
    assert!(
        e.contains("parameter `how` has an `option_label`, but no `options` to name"),
        "{e}"
    );

    // It reads `each`, and nothing else the GM has not given yet
    let wrong = good.replace("\"Look ${each}\"", "input.nothing");
    assert!(!errors(&wrong).is_empty());

    // A param of a function has no GM to ask
    let function = r#"
function "f" {
  param "x" {
    type         = string
    option_label = "x"
  }
  value = param.x
}
"#;
    assert!(!errors(function).is_empty());
}
