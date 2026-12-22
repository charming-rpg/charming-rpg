//! What a command says of itself in its dialog, where it comes first among
//! the party's, and what the party holds together (see Commands and Entity
//! types and attributes in docs/dsl/entity-types.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

fn game(command: &str) -> String {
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
entity_type "chest" {{
  party_store = true
}}
entity_type "box" {{
  extends = chest
}}
entity "ann" {{
  type = hero
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
}}
{command}"#
    )
}

fn load(command: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    let text = game(command);
    load_sources(&[("game.charmrpg", &text)], true).map_err(|f| f.render())
}

const GOOD: &str = r#"
command "rest" {
  label    = "Rest"
  for      = hero
  party    = true
  party_at = ["party", "time"]
  help     = "A rest takes 1 hour."
  note     = "${self.XP} XP to spend"

  effect "change" {
    attribute = self.XP
    by        = 1
  }
}
"#;

#[test]
fn a_command_may_say_its_help_note_and_where_it_comes_first() {
    let loaded = load(GOOD).unwrap();
    let rest = loaded.command("rest").unwrap();
    assert_eq!(rest.help.as_deref(), Some("A rest takes 1 hour."));
    assert_eq!(rest.party_at, ["party", "time"]);
    assert!(rest.note.is_some());
}

#[test]
fn a_party_store_is_a_type_or_one_extending_it() {
    let loaded = load(GOOD).unwrap();
    assert!(loaded.is_party_store("chest"));
    assert!(loaded.is_party_store("box"));
    assert!(!loaded.is_party_store("hero"));
}

#[test]
fn a_place_the_screen_does_not_have_is_refused() {
    let said = load(&GOOD.replace(r#"["party", "time"]"#, r#"["party", "lunch"]"#)).unwrap_err();
    assert!(said.contains("`party_at` names `lunch`"), "{said}");
}

#[test]
fn a_note_reads_self_but_no_param() {
    let said = load(&GOOD.replace("${self.XP} XP to spend", "${param.amount} XP")).unwrap_err();
    assert!(said.contains("param"), "{said}");
    let said = load(&GOOD.replace("${self.XP} XP to spend", "${self.NOPE}")).unwrap_err();
    assert!(said.contains("NOPE"), "{said}");
}

#[test]
fn a_command_may_say_when_it_is_offered_and_it_must_be_a_condition() {
    let with = |when: &str| {
        GOOD.replace(
            "  help     =",
            &format!("  when     = {when}\n  help     ="),
        )
    };
    let loaded = load(&with("self.XP > 0")).unwrap();
    assert!(loaded.command("rest").unwrap().when.is_some());
    let said = load(&with("self.XP + 1")).unwrap_err();
    assert!(said.contains("`when`"), "{said}");
}

const ONE: &str = r#"
command "speak" {
  label = "Speak"
  for   = hero
  one   = true

  effect "change" {
    attribute = self.XP
    by        = 1
  }
}
"#;

#[test]
fn a_command_may_run_on_the_one_the_gm_names() {
    let loaded = load(ONE).unwrap();
    assert!(loaded.command("speak").unwrap().one);
    assert!(!load(GOOD).unwrap().command("rest").unwrap().one);
}

#[test]
fn a_command_for_one_is_not_for_the_party() {
    let said = load(&ONE.replace("one   = true", "one   = true\n  party = true")).unwrap_err();
    assert!(said.contains("cannot be both"), "{said}");
}

#[test]
fn a_command_for_one_shares_nothing() {
    let said = load(&ONE.replace(
        "  effect",
        "  param \"gold\" {\n    type  = number\n    share = true\n  }\n\n  effect",
    ))
    .unwrap_err();
    assert!(said.contains("no one to share `gold` between"), "{said}");
}

const CHOOSES: &str = r#"
command "hit" {
  label = "Hit"
  for   = hero
  param "who" {
    type    = hero
    options = [self]
  }
  param "by" {
    type    = number
    options = [for n in [1, 2, 3] : n if n <= self.XP]
    default = self.XP > 0 ? 1 : null
  }
}
"#;

#[test]
fn a_commands_options_and_default_may_read_self() {
    let loaded = load(CHOOSES).unwrap();
    let hit = loaded.command("hit").unwrap();
    assert!(hit.params[0].options.as_ref().unwrap().reads_self());
    assert!(hit.params[1].default.as_ref().unwrap().reads_self());
}

#[test]
fn an_asks_events_and_procedures_options_may_not_read_self() {
    let ask = r#"
ask "check" {
  label    = "Check"
  for      = hero
  question = "Well?"
  param "n" {
    type    = number
    options = [for n in [1, 2, 3] : n if n <= self.XP]
  }
}
"#;
    let said = load(ask).unwrap_err();
    assert!(said.contains("reads `self`"), "{said}");
    assert!(said.contains("ask `check`"), "{said}");
    let event = r#"
event "tick" {
  label = "Tick"
  param "n" {
    type    = number
    default = self.XP
  }
}
"#;
    let said = load(event).unwrap_err();
    assert!(said.contains("reads `self`"), "{said}");
    assert!(said.contains("event `tick`"), "{said}");
}
