//! An act which announces its start, a reaction on `engine.action_started`
//! and the effect `stop_act` (see Stopping an act in docs/dsl/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{ACTION_STARTED, EffectKind};

fn game(extra: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{}}
entity_type "hero" {{
  attribute "SLOTS" {{
    type    = number
    default = 3
  }}
}}
entity_type "spell" {{
  ability {{
    holder    = hero
    label     = "Spells"
    announces = true
  }}
}}
definition "bolt" {{
  type        = spell
  name        = "Bolt"
  description = "Zaps."
}}
action "cast" {{
  label   = "Cast"
  actor   = hero
  ability = bolt
  costs {{
    SLOTS = 1
  }}
}}
action "shout" {{
  label     = "Shout"
  actor     = hero
  announces = true
}}
{extra}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = hero
}}
entity "home" {{
  type = place
}}
entity "hero" {{
  type     = hero
  location = home
}}
"#
    )
}

const COUNTER: &str = r#"
reaction "counter" {
  actor = hero
  on    = engine.action_started
  when  = trigger.origin.source != null && trigger.target != self
  label = "Counter ${trigger.origin.action}?"
  effect "stop_act" {
    act    = trigger.origin
    refund = [SLOTS]
  }
}
"#;

#[test]
fn an_action_and_a_kind_announce_and_a_reaction_stops_what_it_answers() {
    let defs = load_sources(&[("game.charmrpg", &game(COUNTER))], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    assert!(defs.action("shout").unwrap().announces);
    assert!(!defs.action("cast").unwrap().announces);
    assert!(defs.ability_of("spell").unwrap().announces);
    let reaction = defs.reactions.iter().find(|r| r.name == "counter").unwrap();
    assert_eq!(reaction.on, ACTION_STARTED);
    assert!(matches!(
        &reaction.effects[0].kind,
        EffectKind::StopAct { refund, .. } if refund == &["SLOTS".to_string()]
    ));
}

#[test]
fn a_refund_must_be_a_list_of_attribute_names() {
    let text = COUNTER.replace("[SLOTS]", "\"SLOTS\"");
    let failure = load_sources(&[("game.charmrpg", &game(&text))], true).unwrap_err();
    assert!(
        failure
            .render()
            .contains("`refund` must be a list of attribute names"),
        "{}",
        failure.render()
    );
}

#[test]
fn an_act_is_needed() {
    let text = COUNTER.replace("    act    = trigger.origin\n", "");
    let failure = load_sources(&[("game.charmrpg", &game(&text))], true).unwrap_err();
    assert!(failure.render().contains("`act`"), "{}", failure.render());
}

#[test]
fn a_reaction_on_the_start_reads_its_origin_and_no_other_event_is_made_up() {
    // `trigger.origin.nothing` is no field of an origin
    let text = COUNTER.replace(
        "trigger.origin.source != null",
        "trigger.origin.nothing != null",
    );
    let failure = load_sources(&[("game.charmrpg", &game(&text))], true).unwrap_err();
    assert!(failure.render().contains("nothing"), "{}", failure.render());
}

/// A reaction may announce its start too, and say the ability it is taken
/// with, read with its inputs, as `source` in its effects; and what answers
/// a start reads the inputs it was taken with, as `trigger.input`.
#[test]
fn a_reaction_announces_with_its_source_and_a_start_reads_the_inputs() {
    let text = r#"
reaction "zap_back" {
  actor     = hero
  on        = engine.action_started
  when      = trigger.target != self && trigger.input != null
  announces = true
  source    = first(abilities(self, entity_type.spell))
  input "power" {
    options = [1, 2]
  }
  label   = "Zap back?"
  message = "${self.name} zaps back with ${source.name}, ${input.power}."
  effect "change" {
    attribute = self.SLOTS
    by        = -input.power
  }
}
"#;
    let defs = load_sources(&[("game.charmrpg", &game(text))], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let reaction = defs
        .reactions
        .iter()
        .find(|r| r.name == "zap_back")
        .unwrap();
    assert!(reaction.announces);
    assert!(reaction.source.is_some());
    // `source` is not there without it
    let without = text.replace(
        "  source    = first(abilities(self, entity_type.spell))\n",
        "",
    );
    let failure = load_sources(&[("game.charmrpg", &game(&without))], true).unwrap_err();
    assert!(failure.render().contains("source"), "{}", failure.render());
}
