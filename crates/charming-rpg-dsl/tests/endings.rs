//! What `charming-rpg check` holds endings to (see Endings in docs/dsl/scenarios.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

fn game(gm: &str, rest: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "hero" {{
  attribute "XP" {{
    type    = number
    default = 0
  }}
}}
entity "ann" {{
  type = hero
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
  gm     = "{gm}"
}}
{rest}"#
    )
}

fn errors(gm: &str, rest: &str) -> String {
    let text = game(gm, rest);
    load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

fn warnings(gm: &str, rest: &str) -> Vec<String> {
    let text = game(gm, rest);
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| d.message)
        .collect()
}

const ENDING: &str = r#"
ending "won" {
  label   = "Won"
  rewards = "10 XP"
  likely  = entity.ann.XP > 5

  effect "change" {
    for_each  = seated()
    attribute = each.XP
    by        = 10
  }
}
"#;

#[test]
fn an_ending_with_its_rewards_loads() {
    assert_eq!(errors("manual", ENDING), "");
    assert!(warnings("manual", ENDING).is_empty());
}

#[test]
fn an_ending_needs_a_label_and_reads_no_self() {
    let out = errors(
        "manual",
        r#"
ending "won" {
  effect "change" {
    attribute = self.XP
    by        = 1
  }
}
"#,
    );
    assert!(out.contains("ending `won` needs `label`"), "{out}");
    assert!(out.contains("`self`"), "{out}");
}

#[test]
fn end_scenario_needs_a_message_or_an_ending_of_the_scenarios() {
    let out = errors(
        "manual",
        &format!(
            r#"{ENDING}
action "quit" {{
  label = "Quit"
  actor = hero
  effect "end_scenario" {{}}
}}
action "win" {{
  label = "Win"
  actor = hero
  effect "end_scenario" {{
    ending = ending.lost
  }}
}}
action "odd" {{
  label = "Odd"
  actor = hero
  effect "end_scenario" {{
    ending = entity.ann
  }}
}}
"#
        ),
    );
    assert!(
        out.contains("needs `message`, what the players are told, or `ending`"),
        "{out}"
    );
    assert!(out.contains("`lost`"), "{out}");
    assert!(
        out.contains("`ending` must be one of the scenario's endings"),
        "{out}"
    );
}

/// With no GM to choose it, an ending no rule names is never reached.
#[test]
fn an_ending_nothing_reaches_is_warned_of() {
    let out = warnings("auto", ENDING);
    assert!(
        out.iter()
            .any(|w| w.contains("ending `won` is never reached: no rule ends the scenario with it")),
        "{out:?}"
    );
    let named = format!(
        r#"{ENDING}
action "win" {{
  label = "Win"
  actor = hero
  effect "end_scenario" {{
    ending = ending.won
  }}
}}
"#
    );
    assert!(warnings("auto", &named).is_empty());
}

/// A scenario which says what it `follows`, with a rule on how the last
/// chapter ended.
fn following(follows: &str, rule: &str) -> String {
    let text = game("manual", rule).replace(
        "  gm     = \"manual\"\n",
        &format!("  gm     = \"manual\"\n  follows = {follows}\n"),
    );
    load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

const WELCOME: &str = r#"
rule "welcome" {
  on   = engine.chapter_started
  when = previous_ending() == "won"

  effect "change" {
    attribute = entity.ann.XP
    by        = 1
  }
}
"#;

/// `previous_ending()` is text, or `null`, read anywhere, and a scenario
/// may say which scenario and endings it follows.
#[test]
fn a_scenario_follows_another_and_reads_its_ending() {
    let follows = r#"{ scenario = "before", endings = ["won", "lost"] }"#;
    assert_eq!(following(follows, WELCOME), "");
    let none = WELCOME.replace("== \"won\"", "== null");
    assert_eq!(following(follows, &none), "");
    let text = game("manual", WELCOME);
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    assert!(game.scenario.follows.is_none());
}

/// An ending `follows` does not list is caught where `previous_ending()`
/// is compared with it, as a renamed ending would be, with the endings it
/// does list.
#[test]
fn previous_ending_compared_with_an_ending_not_followed_is_refused() {
    let follows = r#"{ scenario = "before", endings = ["lost", "fled"] }"#;
    let out = following(follows, WELCOME);
    assert!(
        out.contains("\"won\" is not an ending this scenario follows"),
        "{out}"
    );
    assert!(
        out.contains("it follows \"lost\", \"fled\" of before; if before has \"won\", add it"),
        "{out}"
    );
    // At its line, the rule's `when`
    assert!(out.contains("game.charmrpg:25:31"), "{out}");
}

/// `follows` is held to its form: a scenario's id and its endings' keys.
#[test]
fn follows_says_a_scenario_and_its_endings() {
    let out = following(r#""before""#, "");
    assert!(
        out.contains("`follows` says the scenario this one follows, and its endings"),
        "{out}"
    );
    let out = following(r#"{ scenario = "before" }"#, "");
    assert!(
        out.contains("`follows` needs both `scenario` and `endings`"),
        "{out}"
    );
    let out = following(
        r#"{ scenario = "before", endings = ["won", "won"], wins = 1 }"#,
        "",
    );
    assert!(out.contains("ending \"won\" is said twice"), "{out}");
    assert!(out.contains("`follows` has no `wins`"), "{out}");
    let out = following(r#"{ scenario = before, endings = [won] }"#, "");
    assert!(
        out.contains("`scenario` of `follows` is the id of the scenario it follows"),
        "{out}"
    );
    assert!(
        out.contains("each ending it follows is its key, in quotes"),
        "{out}"
    );
}
