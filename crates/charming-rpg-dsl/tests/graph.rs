//! The graph of a game's content (see The graph in MVP44.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeSet;

use charming_rpg_dsl::graph::{
    FindingKind, FocusError, Graph, Look, NodeKind, Question, WireKind, findings,
};
use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type = number
  }
  attribute "LIF" {
    type    = number
    default = 3
  }
  derived "HIT" {
    value = double(self.STR)
  }
}
entity_type "place" {}
event "hurt" {}
function "double" {
  param "x" {
    type = number
  }
  value = param.x * 2
}
procedure "wound" {
  param "who" {}
  effect "change" {
    attribute = param.who.LIF
    by        = -1
  }
  effect "emit" {
    event  = hurt
    target = param.who
  }
  effect "status" {
    status = dazed
    target = param.who
  }
}
roll_tag "hit" {
  label = "Hit"
}
roll_modifier "keen" {
  applies_to = being
  rolls      = [hit]
  add        = "1d4"
}
rule "second_go" {
  applies_to = being
  on         = engine.roll_made
  rolls      = [hit]
  effect "reroll" {
    roll = trigger.roll
    dice = true
  }
}
status "dazed" {
  applies_to = being
  label      = "Dazed"
  bonus {
    STR = -1
  }
  roll_modifier {
    rolls = [hit]
    add   = "-1d4"
  }
}
action "hit" {
  label = "Hit"
  actor = being
  input "target" {
    select {
      from  = being
      where = each.LIF > 0
    }
  }
  require {
    condition = self.HIT > 1
    reason    = "too weak"
  }
  roll "swing" {
    dice = "1d20"
    tags = [hit]
  }
  effect "wound" {
    who = input.target
  }
}
table "cries" {
  key = "id"
  column "id" {
    type = string
  }
  rows = [
    { id = "ow" },
    { id = "ouch" },
    { id = "argh" },
  ]
}
rule "cry" {
  for_each   = table.cries
  on         = hurt
  applies_to = being
  message    = "${row.key}"
}
entity_type "spell" {
  ability {
    holder = being
    label  = "Spells"
  }
}
definition "zap" {
  type = spell
  name = "Zap"
}
definition "brute" {
  type      = being
  name      = "Brute"
  STR       = 3
  abilities = [zap]
}
action "cast" {
  label   = "Cast ${source.name}"
  actor   = being
  ability = spell
  effect "wound" {
    who = self
  }
}
action "summon" {
  label = "Summon"
  actor = being
  effect "create" {
    definition = definition.brute
    to         = self.location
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
  type     = being
  location = home
  STR      = 2
}
"#;

/// Every block a node of its own, as questions are asked of it.
fn graph() -> Graph {
    Graph::of(&load_sources(&[("game.charmrpg", GAME)], true).unwrap())
}

/// With blocks made from a table folded, as it is drawn.
fn folded() -> Graph {
    graph().folded(&BTreeSet::new())
}

/// Where `rule "cry"` is written, as the graph says it: `game.charmrpg:<line>`.
fn cry_at() -> String {
    let line = GAME.lines().position(|l| l == "rule \"cry\" {").unwrap() + 1;
    format!("game.charmrpg:{line}")
}

fn ids(g: &Graph) -> Vec<&str> {
    g.nodes.iter().map(|n| n.id.as_str()).collect()
}

fn wired(g: &Graph, from: &str, to: &str, kind: WireKind) -> bool {
    g.wires
        .iter()
        .any(|w| w.from == from && w.to == to && w.kind == kind)
}

#[test]
fn a_derived_value_reads_what_its_expression_reads_and_the_functions_it_uses() {
    let g = graph();
    assert!(wired(
        &g,
        "attribute:being.STR",
        "derived:being.HIT",
        WireKind::Reads
    ));
    // The value flows from the function to what uses it
    assert!(wired(
        &g,
        "function:double",
        "derived:being.HIT",
        WireKind::Reads
    ));
}

#[test]
fn what_an_effect_changes_is_changed_and_not_read() {
    let g = graph();
    assert!(wired(
        &g,
        "procedure:wound",
        "attribute:being.LIF",
        WireKind::Changes
    ));
    assert!(!wired(
        &g,
        "attribute:being.LIF",
        "procedure:wound",
        WireKind::Reads
    ));
}

#[test]
fn an_action_reads_its_requirements_and_inputs_and_calls_its_procedures() {
    let g = graph();
    assert!(wired(
        &g,
        "derived:being.HIT",
        "action:hit",
        WireKind::Reads
    ));
    assert!(wired(
        &g,
        "attribute:being.LIF",
        "action:hit",
        WireKind::Reads
    ));
    assert!(wired(&g, "action:hit", "procedure:wound", WireKind::Calls));
}

#[test]
fn an_event_is_wired_from_what_emits_it_to_the_rules_which_hear_it() {
    let g = graph();
    assert!(wired(&g, "procedure:wound", "event:hurt", WireKind::Emits));
    assert!(wired(&g, "event:hurt", "rule:ow", WireKind::Hears));
}

#[test]
fn a_definition_is_wired_to_what_it_grants_and_what_that_offers() {
    let g = graph();
    assert!(wired(
        &g,
        "definition:brute",
        "definition:zap",
        WireKind::Grants
    ));
    assert!(wired(&g, "definition:zap", "action:cast", WireKind::Offers));
    assert!(wired(
        &g,
        "action:summon",
        "definition:brute",
        WireKind::Makes
    ));
    // So what a brute hooks into is found by looking down from it
    let down = g.around("brute", 3, Look::Down).unwrap();
    assert_eq!(
        ids(&down),
        [
            "action:cast",
            "definition:brute",
            "definition:zap",
            "procedure:wound"
        ]
    );
}

#[test]
fn a_status_is_wired_from_what_starts_it_to_what_it_changes_and_its_own() {
    let g = graph();
    assert!(wired(
        &g,
        "procedure:wound",
        "status:dazed",
        WireKind::Starts
    ));
    assert!(wired(
        &g,
        "status:dazed",
        "attribute:being.STR",
        WireKind::Changes
    ));
    assert!(wired(
        &g,
        "status:dazed",
        "roll_modifier:dazed.dazed",
        WireKind::Has
    ));
}

#[test]
fn looking_up_from_a_roll_finds_the_modifiers_which_can_change_it() {
    // What can affect Hit's roll: the modifiers on its tag, the status's
    // own among them
    let up = graph().around("action:hit", 2, Look::Up).unwrap();
    assert!(wired(&up, "roll_tag:hit", "action:hit", WireKind::Rolls));
    assert!(wired(
        &up,
        "roll_modifier:keen",
        "roll_tag:hit",
        WireKind::Modifies
    ));
    assert!(wired(
        &up,
        "roll_modifier:dazed.dazed",
        "roll_tag:hit",
        WireKind::Modifies
    ));
}

#[test]
fn a_rule_which_changes_a_roll_modifies_its_tags() {
    let g = graph();
    assert!(wired(
        &g,
        "rule:second_go",
        "roll_tag:hit",
        WireKind::Modifies
    ));
    assert!(!wired(
        &g,
        "roll_tag:hit",
        "rule:second_go",
        WireKind::Rolls
    ));
}

#[test]
fn what_can_affect_a_roll_is_its_tags_and_all_which_change_them() {
    let rolls = graph().rolls_of("action:hit").unwrap();
    assert_eq!(
        ids(&rolls),
        [
            "action:hit",
            "procedure:wound",
            "roll_modifier:dazed.dazed",
            "roll_modifier:keen",
            "roll_tag:hit",
            "rule:second_go",
            "status:dazed"
        ]
    );
    // A definition's rolls are those of the actions its abilities offer
    let brute = graph().rolls_of("definition:brute").unwrap();
    assert!(ids(&brute).contains(&"action:cast"));
}

#[test]
fn blocks_made_from_a_table_fold_into_one_node_with_their_count() {
    let g = graph();
    let ow = g.nodes.iter().find(|n| n.id == "rule:ow").unwrap();
    assert_eq!(ow.made_from, Some(("rule:cry".into(), "cry".into())));
    let f = folded();
    let cry = f.nodes.iter().find(|n| n.id == "rule:cry").unwrap();
    assert_eq!(cry.kind, NodeKind::Rule);
    assert_eq!(cry.count, 3);
    assert_eq!(cry.at, Some(cry_at()));
    assert!(!f.nodes.iter().any(|n| n.id == "rule:ow"));
    assert!(wired(&f, "event:hurt", "rule:cry", WireKind::Hears));
    // One asked about stays itself
    let keep = BTreeSet::from(["rule:ow".to_string()]);
    let kept = g.folded(&keep);
    assert!(kept.nodes.iter().any(|n| n.id == "rule:ow"));
    assert_eq!(
        kept.nodes
            .iter()
            .find(|n| n.id == "rule:cry")
            .unwrap()
            .count,
        2
    );
}

#[test]
fn a_focus_keeps_what_is_within_its_steps_both_ways() {
    let g = graph();
    let one = g.around("LIF", 1, Look::Both).unwrap();
    assert_eq!(
        ids(&one),
        ["action:hit", "attribute:being.LIF", "procedure:wound"]
    );
    let two = g.around("attribute:being.LIF", 2, Look::Both).unwrap();
    assert!(ids(&two).contains(&"event:hurt"));
    assert!(!ids(&two).contains(&"rule:ow"));
}

#[test]
fn looking_up_finds_what_leads_to_a_node() {
    // What can change Life: the procedure which does, and what calls it
    let up = graph().around("LIF", 2, Look::Up).unwrap();
    assert_eq!(
        ids(&up),
        [
            "action:cast",
            "action:hit",
            "attribute:being.LIF",
            "procedure:wound"
        ]
    );
    assert!(up.wires.iter().all(|w| w.kind != WireKind::Reads));
}

#[test]
fn looking_down_finds_what_follows_from_a_node() {
    // What a change to Strength affects
    let down = graph().around("STR", 2, Look::Down).unwrap();
    assert_eq!(
        ids(&down),
        ["action:hit", "attribute:being.STR", "derived:being.HIT"]
    );
}

#[test]
fn a_focus_on_a_block_made_from_a_table_starts_at_every_copy() {
    let down = graph().around("rule:cry", 1, Look::Up).unwrap();
    assert_eq!(
        ids(&down),
        ["event:hurt", "rule:argh", "rule:ouch", "rule:ow"]
    );
}

#[test]
fn a_path_is_every_way_from_one_node_to_another() {
    let g = graph();
    let path = g.between("action:hit", "rule:cry").unwrap();
    assert_eq!(
        ids(&path),
        [
            "action:hit",
            "event:hurt",
            "procedure:wound",
            "rule:argh",
            "rule:ouch",
            "rule:ow"
        ]
    );
    assert_eq!(
        g.between("rule:ow", "action:hit").unwrap_err(),
        FocusError::NoPath("rule:ow".into(), "action:hit".into())
    );
}

#[test]
fn a_focus_must_name_one_node() {
    let g = graph();
    assert_eq!(
        g.around("STRR", 1, Look::Both).unwrap_err(),
        FocusError::NotFound("STRR".into())
    );
    // `wound` alone is a procedure
    assert!(g.around("wound", 1, Look::Both).is_ok());
}

#[test]
fn the_same_game_gives_the_same_graph() {
    assert_eq!(graph(), graph());
    assert_eq!(graph().to_mermaid(), graph().to_mermaid());
}

#[test]
fn mermaid_and_dot_quote_what_they_must() {
    let g = folded();
    let mermaid = g.to_mermaid();
    assert!(mermaid.starts_with("flowchart LR\n"));
    assert!(mermaid.contains("[\"rule cry ×3\"]"));
    assert!(mermaid.contains("-.->|reads|"));
    let dot = g.to_dot();
    assert!(dot.contains("\"rule:cry\" [label=\"rule\\ncry ×3\"];"));
}

#[test]
fn the_layout_is_the_same_every_time() {
    assert_eq!(folded().layout(), folded().layout());
    assert_eq!(folded().to_svg(), folded().to_svg());
}

#[test]
fn nodes_in_a_column_do_not_overlap() {
    let layout = folded().layout();
    for a in &layout.nodes {
        for b in &layout.nodes {
            if a.id != b.id && a.x == b.x {
                assert!(
                    a.y + a.height <= b.y || b.y + b.height <= a.y,
                    "{} and {} overlap",
                    a.id,
                    b.id
                );
            }
        }
    }
}

#[test]
fn a_wire_leaves_its_output_and_arrives_at_its_input() {
    let layout = folded().layout();
    let at = |id: &str| layout.nodes.iter().find(|n| n.id == id).unwrap();
    for w in &layout.wires {
        let (from, to) = (at(&w.from), at(&w.to));
        let (first, last) = (w.points[0], *w.points.last().unwrap());
        assert_eq!(
            (first.x, first.y),
            (from.x + from.width, from.y + from.height / 2)
        );
        assert_eq!((last.x, last.y), (to.x, to.y + to.height / 2));
    }
}

#[test]
fn what_is_read_is_drawn_before_what_reads_it_and_a_loop_turns_at_a_read() {
    let layout = folded().layout();
    let x = |id: &str| layout.nodes.iter().find(|n| n.id == id).unwrap().x;
    assert!(x("action:hit") < x("procedure:wound"));
    assert!(x("procedure:wound") < x("event:hurt"));
    assert!(x("event:hurt") < x("rule:cry"));
    // Hit wounds, which dazes, which lowers Strength, which Hit reads
    // through HIT: the loop is turned at that read, so calls, starts and
    // changes run left to right
    assert!(x("procedure:wound") < x("status:dazed"));
    assert!(x("status:dazed") < x("attribute:being.STR"));
    assert!(x("attribute:being.STR") < x("derived:being.HIT"));
    assert!(x("derived:being.HIT") > x("action:hit"));
}

#[test]
fn the_svg_draws_each_node_with_its_ports_and_each_wire() {
    let g = folded();
    let svg = g.to_svg();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains(&format!(
        "<g class=\"node rule\" data-id=\"rule:cry\"><title>rule:cry ({})</title>",
        cry_at()
    )));
    assert_eq!(svg.matches("<path class=\"wire").count(), g.wires.len());
    assert!(svg.contains("<text x=\"") && svg.contains(">cry ×3</text>"));
}

/// The test game with more blocks, and what is found in it.
fn found(extra: &str) -> Vec<(FindingKind, String, String)> {
    let game = load_sources(&[("game.charmrpg", GAME), ("extra.charmrpg", extra)], true).unwrap();
    findings(&game)
        .into_iter()
        .map(|f| (f.kind, f.node, f.message))
        .collect()
}

#[test]
fn the_test_game_has_nothing_to_find() {
    assert_eq!(found(""), []);
}

#[test]
fn an_event_sent_and_never_heard_is_found_unless_it_says_something() {
    let send = "action \"shout\" {\n  label = \"Shout\"\n  actor = being\n  effect \"emit\" {\n    event  = echo\n    target = self\n  }\n}\n";
    assert_eq!(
        found(&format!("event \"echo\" {{}}\n{send}")),
        [(
            FindingKind::EventNotHeard,
            "event:echo".into(),
            "event `echo` is sent, but nothing hears it".into()
        )]
    );
    let logged = "event \"echo\" {\n  message = \"Echo!\"\n}\n";
    assert_eq!(found(&format!("{logged}{send}")), []);
}

#[test]
fn an_event_heard_and_never_sent_is_found() {
    let heard = "event \"dawn\" {}\nrule \"wake\" {\n  on         = dawn\n  applies_to = being\n  message    = \"Up.\"\n}\n";
    assert_eq!(
        found(heard),
        [(
            FindingKind::EventNotSent,
            "event:dawn".into(),
            "event `dawn` is heard, but nothing sends it".into()
        )]
    );
    // The engine's own events are sent by the engine
    let engine = "rule \"begin\" {\n  on         = engine.world_started\n  applies_to = being\n  message    = \"Go.\"\n}\n";
    assert_eq!(found(engine), []);
}

#[test]
fn a_procedure_or_function_nothing_uses_is_found() {
    let unused = "procedure \"idle\" {\n  effect \"set\" {\n    attribute = param.who.LIF\n    value     = 1\n  }\n  param \"who\" {}\n}\nfunction \"half\" {\n  param \"x\" {\n    type = number\n  }\n  value = param.x / 2\n}\n";
    let kinds: Vec<FindingKind> = found(unused).into_iter().map(|(k, ..)| k).collect();
    assert_eq!(
        kinds,
        [FindingKind::FunctionNotUsed, FindingKind::ProcedureNotUsed]
    );
    // One with a `label` is a condition the workshop offers on an item
    let offered = "function \"while_attuned\" {\n  label = \"While attuned\"\n  param \"item\" {}\n  value = true\n}\n";
    assert_eq!(found(offered), []);
}

#[test]
fn an_attribute_changed_and_never_read_is_found_and_says_whether_it_is_shown() {
    let types = "entity_type \"crate\" {\n  attribute \"DENTS\" {\n    type    = number\n    default = 0\n  }\n  attribute \"SECRET\" {\n    type    = number\n    default = 0\n    hidden  = true\n  }\n}\n";
    let kick = "action \"kick\" {\n  label = \"Kick\"\n  actor = being\n  input \"target\" {\n    select {\n      from = crate\n    }\n  }\n  effect \"change\" {\n    attribute = input.target.DENTS\n    by        = 1\n  }\n  effect \"set\" {\n    attribute = input.target.SECRET\n    value     = 1\n  }\n}\n";
    assert_eq!(
        found(&format!("{types}{kick}")),
        [
            (
                FindingKind::AttributeNotRead,
                "attribute:crate.DENTS".into(),
                "attribute `DENTS` of `crate` is changed, but no rule reads it".into()
            ),
            (
                FindingKind::AttributeNotRead,
                "attribute:crate.SECRET".into(),
                "attribute `SECRET` of `crate` is changed, but never read".into()
            )
        ]
    );
    // One read anywhere, here in the action's own label, is not found
    let read = kick
        .replace(
            "label = \"Kick\"",
            "label = \"Kick (${self.location.name})\"",
        )
        .replace("by        = 1", "by        = 1 + input.target.DENTS");
    assert_eq!(found(&format!("{types}{read}")).len(), 1);
}

/// `WEIGHT` is on two types, so a read of it goes to the type it is read
/// of, where that is known, and to both where it is not.
const TWO_WEIGHTS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "item" {
  attribute "WEIGHT" {
    type    = number
    default = 1
  }
}
entity_type "crate" {
  attribute "WEIGHT" {
    type    = number
    default = 10
  }
}
entity_type "being" {
  slot "hand" {
    holds = item
  }
  derived "LOAD" {
    value = default(self.hand.WEIGHT, 0)
  }
}
entity_type "place" {}
function "heavy" {
  param "x" {}
  value = param.x.WEIGHT > 5
}
action "lighten" {
  label = "Lighten"
  actor = being
  input "box" {
    select {
      from  = crate
      where = heavy(each) && each.WEIGHT > 1
    }
  }
  effect "change" {
    attribute = input.box.WEIGHT
    by        = -1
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
  type     = being
  location = home
}
"#;

#[test]
fn a_read_goes_to_the_type_it_is_read_of_where_that_is_known() {
    let g = Graph::of(&load_sources(&[("game.charmrpg", TWO_WEIGHTS)], true).unwrap());
    // Through a slot, to what it holds
    assert!(wired(
        &g,
        "attribute:item.WEIGHT",
        "derived:being.LOAD",
        WireKind::Reads
    ));
    assert!(!wired(
        &g,
        "attribute:crate.WEIGHT",
        "derived:being.LOAD",
        WireKind::Reads
    ));
    // An input chosen from a type, and `each` in its selector
    assert!(wired(
        &g,
        "action:lighten",
        "attribute:crate.WEIGHT",
        WireKind::Changes
    ));
    assert!(!wired(
        &g,
        "action:lighten",
        "attribute:item.WEIGHT",
        WireKind::Changes
    ));
    assert!(wired(
        &g,
        "attribute:crate.WEIGHT",
        "action:lighten",
        WireKind::Reads
    ));
    assert!(!wired(
        &g,
        "attribute:item.WEIGHT",
        "action:lighten",
        WireKind::Reads
    ));
    // A parameter of no type could be either
    assert!(wired(
        &g,
        "attribute:item.WEIGHT",
        "function:heavy",
        WireKind::Reads
    ));
    assert!(wired(
        &g,
        "attribute:crate.WEIGHT",
        "function:heavy",
        WireKind::Reads
    ));
}

const STATES: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "AWAKE" {
    type    = bool
    default = false
  }
  attribute "USED" {
    type    = bool
    default = false
  }
  attribute "MOOD" {
    type    = enum
    values  = ["calm", "cross"]
    default = "calm"
  }
}
entity_type "place" {}
recovery "rest" {
  label      = "Rest"
  applies_to = being
  refill {
    USED = false
  }
}
action "wake" {
  label = "Wake"
  actor = being
  effect "set" {
    attribute = self.AWAKE
    value     = true
  }
  effect "status" {
    status = groggy
    target = self
  }
}
action "spend" {
  label = "Spend"
  actor = being
  effect "set" {
    attribute = self.USED
    value     = true
  }
}
action "sulk" {
  label = "Sulk"
  actor = being
  effect "set" {
    attribute = self.MOOD
    value     = self.USED ? "cross" : "calm"
  }
}
status "groggy" {
  applies_to = being
  label      = "Groggy"
  until      = self.USED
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
  type     = being
  location = home
}
"#;

fn machine(id: &str) -> charming_rpg_dsl::graph::Machine {
    let game = load_sources(&[("game.charmrpg", STATES)], true).unwrap();
    charming_rpg_dsl::graph::states(&game)
        .into_iter()
        .find(|m| m.id == id)
        .unwrap()
}

#[test]
fn a_flag_set_one_way_has_no_way_out() {
    let awake = machine("attribute:being.AWAKE");
    assert_eq!(awake.initial, "false");
    assert_eq!(
        awake.moves,
        [charming_rpg_dsl::graph::Move {
            from: None,
            to: "true".into(),
            by: "action:wake".into()
        }]
    );
    assert_eq!(awake.no_way_out, ["true"]);
}

#[test]
fn a_flag_a_recovery_puts_back_has_a_way_out() {
    let used = machine("attribute:being.USED");
    assert!(
        used.moves
            .iter()
            .any(|m| m.by == "recovery:rest" && m.to == "false")
    );
    assert!(used.no_way_out.is_empty());
}

#[test]
fn a_choice_worked_out_in_play_can_go_to_any_value() {
    let mood = machine("attribute:being.MOOD");
    let tos: Vec<&str> = mood.moves.iter().map(|m| m.to.as_str()).collect();
    assert_eq!(tos, ["calm", "cross"]);
    assert!(mood.no_way_out.is_empty());
}

#[test]
fn a_status_starts_by_what_starts_it_and_ends_by_its_until() {
    let groggy = machine("status:groggy");
    let moves: Vec<(Option<&str>, &str, &str)> = groggy
        .moves
        .iter()
        .map(|m| (m.from.as_deref(), m.to.as_str(), m.by.as_str()))
        .collect();
    assert_eq!(
        moves,
        [
            (Some("off"), "on", "action:wake"),
            (Some("on"), "off", "until self.USED")
        ]
    );
    let mermaid = charming_rpg_dsl::graph::states_to_mermaid(&[groggy]);
    assert!(mermaid.contains("m0_off --> m0_on : action#58;wake"));
    assert!(mermaid.contains("m0_on --> m0_off : until self.USED"));
}

#[test]
fn a_node_gives_the_whole_block_it_is_written_as() {
    let game = load_sources(&[("game.charmrpg", GAME)], true).unwrap();
    let g = Graph::of(&game);
    let text = |id: &str| {
        let span = g.span_of(id).unwrap_or_else(|| panic!("{id} has no span"));
        game.sources.text(span).unwrap().to_string()
    };
    for (id, first) in [
        ("procedure:wound", "procedure \"wound\" {"),
        ("action:hit", "action \"hit\" {"),
        ("attribute:being.STR", "attribute \"STR\" {"),
        ("derived:being.HIT", "derived \"HIT\" {"),
        ("status:dazed", "status \"dazed\" {"),
        ("definition:brute", "definition \"brute\" {"),
        ("event:hurt", "event \"hurt\" {}"),
        // Blocks made from a table give the block they were made from
        ("rule:cry", "rule \"cry\" {"),
        ("rule:ow", "rule \"cry\" {"),
    ] {
        let text = text(id);
        assert!(text.starts_with(first), "{id}: {text}");
        assert!(text.ends_with('}'), "{id}: {text}");
    }
    assert!(text("procedure:wound").contains("effect \"emit\" {"));
}

#[test]
fn a_block_as_written_has_the_comments_above_it() {
    let commented = GAME.replace(
        "procedure \"wound\" {",
        "# Hurts, and says so\n# to whoever hears\nprocedure \"wound\" {",
    );
    let game = load_sources(&[("game.charmrpg", &commented)], true).unwrap();
    let g = Graph::of(&game);
    let written = g.written(&game, "procedure:wound").unwrap();
    assert_eq!(written.file, "game.charmrpg");
    let line = commented
        .lines()
        .position(|l| l == "# Hurts, and says so")
        .unwrap()
        + 1;
    assert_eq!(written.line, line);
    assert!(
        written
            .text
            .starts_with("# Hurts, and says so\n# to whoever hears\nprocedure \"wound\" {"),
        "{}",
        written.text
    );
    assert!(written.text.ends_with('}'));
    // A block with nothing above it starts with itself
    assert!(
        g.written(&game, "action:hit")
            .unwrap()
            .text
            .starts_with("action \"hit\" {")
    );
    assert_eq!(g.written(&game, "action:nothing"), None);
}

const ITEMS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
table "items" {
  source = "items.csv"
  key    = "id"
  type   = item
}
# One for each row of items.csv
definition "item" {
  for_each   = table.items
  type       = item
  attributes = row
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = home
}
entity "home" {
  type = place
}
"#;

const ITEMS_CSV: &str =
    "id,name,description,BONK\nstick,Stick,A stick.,1\nstone,Stone,\"Round, \"\"hard\"\".\",2\n";

#[test]
fn a_block_made_from_a_row_gives_its_row_and_the_block_it_was_made_from() {
    let game = load_sources(&[("game.charmrpg", ITEMS), ("items.csv", ITEMS_CSV)], true).unwrap();
    let g = Graph::of(&game);
    let stone = g.written(&game, "definition:stone").unwrap();
    assert_eq!(stone.file, "items.csv");
    assert_eq!(stone.line, 3);
    assert_eq!(stone.text, "stone,Stone,\"Round, \"\"hard\"\".\",2");
    assert_eq!(
        stone.fields,
        [
            ("id".to_string(), "stone".to_string()),
            ("name".into(), "Stone".into()),
            ("description".into(), "Round, \"hard\".".into()),
            ("BONK".into(), "2".into())
        ]
    );
    assert_eq!(stone.made_from.as_deref(), Some("definition:item"));
    // The block they were made from, with its comment
    let item = g.written(&game, "definition:item").unwrap();
    assert!(
        item.text
            .starts_with("# One for each row of items.csv\ndefinition \"item\" {"),
        "{}",
        item.text
    );
    assert!(item.fields.is_empty());
}

/// Three actions which only call one procedure, and one which reads too.
fn alike() -> Graph {
    let mut text = GAME.to_string();
    for name in ["jab", "poke", "prod"] {
        text.push_str(&format!(
            "action \"{name}\" {{\n  label = \"{name}\"\n  actor = being\n  effect \"wound\" {{\n    who = self\n  }}\n}}\n"
        ));
    }
    text.push_str("action \"shove\" {\n  label = \"Shove\"\n  actor = being\n  when  = self.STR > 1\n  effect \"wound\" {\n    who = self\n  }\n}\n");
    Graph::of(&load_sources(&[("game.charmrpg", &text)], true).unwrap())
}

#[test]
fn blocks_with_the_same_wires_in_the_answer_are_one_stack() {
    let up = |steps| {
        alike()
            .answer(&Question::Around {
                focus: "procedure:wound".into(),
                steps,
                look: Look::Up,
            })
            .unwrap()
    };
    // One step up, every action only calls it, as far as the answer shows
    let one = up(1);
    let stack = one.nodes.iter().find(|n| !n.stack.is_empty()).unwrap();
    assert_eq!(stack.id, "stack:action:cast");
    assert_eq!(stack.kind, NodeKind::Action);
    assert_eq!(stack.stack.len(), 6);
    assert_eq!(stack.count, 6);
    assert!(wired(
        &one,
        "stack:action:cast",
        "procedure:wound",
        WireKind::Calls
    ));
    // Drawn as cards behind it
    assert_eq!(one.to_svg().matches("class=\"box behind\"").count(), 2);
    // Two steps up, what Hit and Shove read, and Cast's ability, show,
    // and the three left alike are too few to stack
    let two = up(2);
    assert!(two.nodes.iter().all(|n| n.stack.is_empty()));
    for apart in [
        "action:cast",
        "action:hit",
        "action:jab",
        "action:poke",
        "action:prod",
        "action:shove",
    ] {
        assert!(ids(&two).contains(&apart), "{apart}");
    }
}

#[test]
fn what_was_asked_about_is_never_in_a_stack() {
    let around = alike()
        .answer(&Question::Around {
            focus: "action:poke".into(),
            steps: 2,
            look: Look::Both,
        })
        .unwrap();
    assert!(ids(&around).contains(&"action:poke"));
    let stack = around.nodes.iter().find(|n| !n.stack.is_empty()).unwrap();
    // Shove's Strength is a step beyond this answer, so it stacks here
    assert_eq!(
        stack.stack,
        ["action:cast", "action:jab", "action:prod", "action:shove"]
    );
}

#[test]
fn a_block_as_written_has_its_files_header() {
    let text = format!("# Hurting, and\n# crying out\n#\n# Two paragraphs\n\n{GAME}");
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    let g = Graph::of(&game);
    assert_eq!(
        g.written(&game, "procedure:wound")
            .unwrap()
            .header
            .as_deref(),
        Some("Hurting, and crying out\n\nTwo paragraphs")
    );
    // A file whose first comment is its first block's own gives it no header
    let first = "# The one rule\nrule \"only\" {\n  on         = hurt\n  applies_to = being\n  message    = \"Ow.\"\n}\n";
    let game = load_sources(&[("game.charmrpg", GAME), ("only.charmrpg", first)], true).unwrap();
    let g = Graph::of(&game);
    let only = g.written(&game, "rule:only").unwrap();
    assert!(only.text.starts_with("# The one rule"));
    assert_eq!(only.header, None);
    // A file with no comment first has none
    assert_eq!(g.written(&game, "procedure:wound").unwrap().header, None);
}

/// The line of `GAME` which is `text`, from 1.
fn line_of(text: &str) -> usize {
    GAME.lines().position(|l| l == text).unwrap() + 1
}

#[test]
fn a_wire_says_where_in_the_content_it_comes_from() {
    let g = graph();
    let made_by = |from: &str, to: &str, kind: WireKind| {
        g.wires
            .iter()
            .find(|w| w.from == from && w.to == to && w.kind == kind)
            .unwrap()
            .made_by
            .iter()
            .map(|p| (p.block.as_str(), p.file.as_str(), p.line))
            .collect::<Vec<_>>()
    };
    // A change is its effect
    assert_eq!(
        made_by("procedure:wound", "attribute:being.LIF", WireKind::Changes),
        [(
            "procedure:wound",
            "game.charmrpg",
            line_of("  effect \"change\" {")
        )]
    );
    // A read is the line which reads it
    assert_eq!(
        made_by("attribute:being.STR", "derived:being.HIT", WireKind::Reads),
        [(
            "derived:being.HIT",
            "game.charmrpg",
            line_of("    value = double(self.STR)")
        )]
    );
    // Folded and stacked, a wire keeps every place, once a line
    let folded = folded();
    let hears = folded
        .wires
        .iter()
        .find(|w| w.from == "event:hurt" && w.to == "rule:cry")
        .unwrap();
    assert_eq!(hears.made_by.len(), 1);
}

#[test]
fn kinds_of_card_and_wire_can_be_left_out_but_not_what_was_asked_about() {
    let g = graph();
    let around = Question::Around {
        focus: "attribute:being.LIF".into(),
        steps: 2,
        look: Look::Both,
    };
    let all = g.answer(&around).unwrap();
    assert!(all.nodes.iter().any(|n| n.kind == NodeKind::Action));
    let no_actions = g.answer_without(&around, &["action".into()]).unwrap();
    assert!(no_actions.nodes.iter().all(|n| n.kind != NodeKind::Action));
    assert!(
        no_actions
            .wires
            .iter()
            .all(|w| !w.from.starts_with("action:") && !w.to.starts_with("action:"))
    );
    // What is no longer joined to Life once they are out goes too
    let wired: Vec<&str> = no_actions
        .wires
        .iter()
        .flat_map(|w| [w.from.as_str(), w.to.as_str()])
        .collect();
    assert!(
        no_actions
            .nodes
            .iter()
            .all(|n| n.id == "attribute:being.LIF" || wired.contains(&n.id.as_str()))
    );
    let no_reads = g.answer_without(&around, &["reads".into()]).unwrap();
    assert!(no_reads.wires.iter().all(|w| w.kind != WireKind::Reads));
    // Life is asked about, so it stays though attributes are left out
    let no_attributes = g.answer_without(&around, &["attribute".into()]).unwrap();
    assert!(ids(&no_attributes).contains(&"attribute:being.LIF"));
    assert!(!ids(&no_attributes).contains(&"attribute:being.STR"));
    assert_eq!(
        g.answer_without(&around, &["blocks".into()]).unwrap_err(),
        FocusError::NoSuchKind("blocks".into())
    );
}
