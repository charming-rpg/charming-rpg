//! Commands: what a game system offers the GM, run on the entities the GM
//! selects, with values the GM gives (see Commands in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, Inputs, Value};
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{accepted, act, id, night, rejected, seeded};

fn values(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

#[test]
fn the_game_system_offers_its_commands() {
    let game = night();
    let offered = game.commands();
    let names: Vec<&str> = offered.iter().map(|c| c.command.as_str()).collect();
    assert_eq!(names, ["deal_damage", "dawn"]);
    // A save is asked of a fighter's player, not run for them (see Asks in docs/dsl/asks.md).
    let asks = game.asks();
    let save = &asks[0];
    assert_eq!(asks.len(), 1);
    assert_eq!(save.ask, "save");
    assert_eq!(save.label, "Save");
    assert_eq!(save.on, "fighter");
    assert_eq!(save.params[0].label, "Against");
    assert_eq!(save.params[0].kind, charming_rpg_engine::ParamKind::Number);
    assert_eq!(save.params[0].default, Some(Value::whole(10)));
}

#[test]
fn a_command_runs_on_each_selected_through_the_games_own_rules() {
    let mut game = night();
    let [ash, bryn, ghoul, gate] = ["ash", "bryn", "ghoul", "gate"].map(|k| id(&game, k));
    let life = |g: &Game<MemoryStorage>, who| g.attribute(who, "LIF").unwrap();
    for who in [ash, bryn, ghoul] {
        let set = Edit::Set {
            entity: who,
            attribute: "LIF".into(),
            value: Value::whole(10),
        };
        accepted(game.edit(set, None).unwrap());
    }
    // The gate is no fighter, so it is left out.
    assert_eq!(game.left_out_of("deal_damage", &[ghoul, gate, ash]), [gate]);
    let tick = game.world().tick + 1;
    accepted(
        game.run_command(
            "deal_damage",
            &[ghoul, gate, ash],
            values(&[("amount", Value::whole(2))]),
        )
        .unwrap(),
    );
    assert_eq!(game.world().tick, tick, "one tick for all of them");
    assert_eq!(life(&game, ash), Value::whole(8));
    assert_eq!(life(&game, ghoul), Value::whole(8));
    assert_eq!(life(&game, bryn), Value::whole(10));

    // Recorded once, on whom, in entity order, and each change is caused by it.
    let timeline = game.timeline().unwrap();
    let command = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Command { .. }))
        .unwrap();
    let EntryKind::Command { on, .. } = &command.kind else {
        unreachable!()
    };
    assert_eq!(on, &[ash, ghoul]);
    assert_eq!(command.actor, "GM");
    // It set off the game's own rules: `hurt` was emitted for each.
    let hurt = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(&e.kind, EntryKind::Event { event, .. } if event == "hurt"))
        .count();
    assert_eq!(hurt, 2);
    // Explain says who did it.
    let gm = Viewer::gm(None);
    let latest = game.history(ash, "LIF", gm, None).unwrap().changes;
    assert_eq!(latest[0].cause, "Deal damage, by the GM");
    let log = game.event_log();
    assert!(log.iter().any(|l| l == "Ash takes 2."), "{log:?}");

    // And the GM can take it back.
    accepted(game.undo(tick).unwrap());
    assert_eq!(life(&game, ash), Value::whole(10));
}

#[test]
fn a_save_asked_of_everyone_is_rolled_as_each_answers() {
    let mut game = night();
    let [ash, bryn, ghoul] = ["ash", "bryn", "ghoul"].map(|k| id(&game, k));
    let rolls = |g: &Game<MemoryStorage>| {
        g.timeline()
            .unwrap()
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Roll { .. }))
            .count()
    };
    accepted(
        game.ask("save", &[ash, bryn, ghoul], BTreeMap::new())
            .unwrap(),
    );
    // The ghoul, whom nobody plays, is answered by the rules at once; Ash
    // and Bryn wait for their players.
    assert_eq!(rolls(&game), 1);
    let open = game.open_asks(Viewer::gm(None));
    let waiting: Vec<_> = open.iter().map(|o| o.entity).collect();
    assert_eq!(waiting, [ash, bryn]);
    let asked = open[0].asked;
    for (who, by) in [(ash, Answerer::Player), (bryn, Answerer::Gm)] {
        accepted(game.answer_ask(asked, who, &Inputs::new(), by).unwrap());
    }
    assert_eq!(rolls(&game), 3);
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
    let log = game.event_log();
    let said: Vec<&String> = log.iter().filter(|l| l.contains("against 10)")).collect();
    assert_eq!(said.len(), 3, "{log:?}");
}

#[test]
fn values_are_checked_before_anything_runs() {
    let mut game = night();
    let ash = id(&game, "ash");
    let gate = id(&game, "gate");
    let before = game.world().tick;
    let reason = rejected(
        game.run_command("deal_damage", &[ash], BTreeMap::new())
            .unwrap(),
    );
    assert_eq!(reason, "How much needs a value.");
    let text = values(&[("amount", Value::String("lots".into()))]);
    let reason = rejected(game.run_command("deal_damage", &[ash], text).unwrap());
    assert!(reason.starts_with("How much is a number, but"), "{reason}");
    let extra = values(&[("amount", Value::whole(1)), ("kind", Value::whole(1))]);
    let reason = rejected(game.run_command("deal_damage", &[ash], extra).unwrap());
    assert_eq!(reason, "Deal damage has no value `kind`.");
    let one = values(&[("amount", Value::whole(1))]);
    let reason = rejected(
        game.run_command("deal_damage", &[gate], one.clone())
            .unwrap(),
    );
    assert_eq!(
        reason,
        "Deal damage is only for a fighter, and none is chosen."
    );
    let reason = rejected(game.run_command("fireball", &[ash], one).unwrap());
    assert_eq!(reason, "This game system has no command `fireball`.");
    assert_eq!(game.world().tick, before);
}

#[test]
fn a_requirement_which_fails_skips_that_one_and_the_rest_go_on() {
    let mut game = seeded(1);
    act(&mut game, "wake_up");
    let [uugh, rabbit] = ["uugh", "rabbit"].map(|k| id(&game, k));
    let bonked = Edit::Set {
        entity: rabbit,
        attribute: "BONKED".into(),
        value: Value::Bool(true),
    };
    accepted(game.edit(bonked, None).unwrap());
    let life = game.attribute(uugh, "LIF").unwrap();
    accepted(
        game.run_command("bonk", &[uugh, rabbit], BTreeMap::new())
            .unwrap(),
    );
    assert_ne!(game.attribute(uugh, "LIF").unwrap(), life);
    // Bonk's own requirement, in the game's procedure, skipped the rabbit.
    let skipped = game.timeline().unwrap().iter().any(|e| {
        matches!(
            &e.kind,
            EntryKind::Call { procedure, skipped: Some(_), .. } if procedure == "bonk"
        )
    });
    assert!(skipped);
    // Nobody provoked Uugh: the GM did it.
    let angry = game
        .timeline()
        .unwrap()
        .iter()
        .any(|e| matches!(&e.kind, EntryKind::RuleRun { rule, .. } if rule == "get_angry"));
    assert!(!angry);
}

#[test]
fn a_commands_own_requirement_skips_and_says_why() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "UP" {
    type    = bool
    default = true
  }
  attribute "HITS" {
    type    = number
    default = 0
  }
}
command "knock" {
  label = "Knock"
  for   = being
  param "times" {
    type    = number
    options = [1, 2, 3]
    default = 1
  }
  require {
    condition = self.UP
    reason    = "${self.name} is down already"
  }
  effect "change" {
    attribute = self.HITS
    by        = param.times
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = ann
}
entity "ann" {
  type = being
}
entity "bob" {
  type = being
  UP   = false
}
"#;
    let mut game = support::world(text, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let four = values(&[("times", Value::whole(4))]);
    let reason = rejected(game.run_command("knock", &[ann], four).unwrap());
    assert_eq!(reason, "times must be one of 1, 2, 3.");
    let two = values(&[("times", Value::whole(2))]);
    accepted(game.run_command("knock", &[ann, bob], two).unwrap());
    assert_eq!(game.attribute(ann, "HITS").unwrap(), Value::whole(2));
    assert_eq!(game.attribute(bob, "HITS").unwrap(), Value::whole(0));
    let timeline = game.timeline().unwrap();
    let skipped = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::CommandSkipped { .. }))
        .unwrap();
    assert_eq!(skipped.target, Some(bob));
    assert!(
        game.entry_text(skipped, false)
            .contains("bob is down already")
    );
}

#[test]
fn a_mistake_in_a_commands_options_is_told_as_one() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HITS" {
    type    = number
    default = 0
  }
}
command "knock" {
  label = "Knock"
  for   = being
  param "times" {
    type    = number
    options = [[1, 2, 3]][entity.ann.HITS + 1]
  }
  effect "change" {
    attribute = self.HITS
    by        = param.times
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = ann
}
entity "ann" {
  type = being
}
"#;
    let mut game = support::world(text, 1);
    let ann = id(&game, "ann");
    let two = values(&[("times", Value::whole(2))]);
    let reason = rejected(game.run_command("knock", &[ann], two).unwrap());
    assert!(reason.contains("this list of 1"), "{reason}");
    assert!(reason.contains("game.charmrpg:"), "{reason}");
}

/// A parameter which is a definition of a type is a choice of the game's
/// definitions of that type, its own and those of types extending it, by
/// name: the GM gives a found item, and the command makes one.
#[test]
fn a_definition_is_chosen_from_those_of_its_type() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  container "pack" {
    holds = thing
  }
}
entity_type "thing" {}
entity_type "tool" {
  extends = thing
}
definition "rope" {
  type = thing
  name = "Rope"
}
definition "lantern" {
  type = thing
  name = "A lantern"
}
definition "saw" {
  type = tool
  name = "Saw"
}
definition "fox" {
  type = being
  name = "Fox"
}
command "give" {
  label = "Give an item"
  for   = being
  param "item" {
    type  = definition(thing)
    label = "Item"
  }
  effect "create" {
    definition = param.item
    to         = self.pack
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = ann
}
entity "ann" {
  type = being
}
"#;
    let mut game = support::world(text, 1);
    let ann = id(&game, "ann");
    let give = game.command_named("give").unwrap();
    let item = &give.params[0];
    assert_eq!(item.kind, charming_rpg_engine::ParamKind::Definition);
    let rope = Value::Block {
        kind: charming_rpg_dsl::model::BlockKind::Definition,
        name: "rope".into(),
    };
    let def = |name: &str| Value::Block {
        kind: charming_rpg_dsl::model::BlockKind::Definition,
        name: name.into(),
    };
    assert_eq!(
        item.options,
        Some(vec![def("lantern"), def("rope"), def("saw")])
    );
    assert_eq!(
        item.labels,
        Some(vec!["A lantern".into(), "Rope".into(), "Saw".into()])
    );
    let fox = values(&[("item", def("fox"))]);
    rejected(game.run_command("give", &[ann], fox).unwrap());
    accepted(
        game.run_command("give", &[ann], values(&[("item", rope)]))
            .unwrap(),
    );
    let names: Vec<String> = game
        .world()
        .entities
        .into_iter()
        .filter(|e| e.entity_type == "thing")
        .map(|e| e.definition.clone().unwrap_or_default())
        .collect();
    assert_eq!(names, ["rope"]);
}

/// A parameter which is a definition of a type may have `options`: what is
/// worked out in the world as the GM is asked, with `definitions(...)` and
/// what a definition is written with; the GM chooses only from them, a
/// definition not among them is refused saying which are, and what is
/// chosen is on the Timeline.
#[test]
fn a_definition_parameter_takes_options_worked_out_in_the_world() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "KNOWN" {
    type    = list(string)
    default = []
  }
}
entity_type "trick" {
  ability {
    holder = being
    label  = "Tricks"
  }
  attribute "SCHOOL" {
    type    = string
    default = "plain"
  }
  attribute "ALSO" {
    type    = set(string)
    default = []
  }
}
definition "bow" {
  type   = trick
  name   = "Bow"
  SCHOOL = "grace"
}
definition "leap" {
  type = trick
  name = "Leap"
  ALSO = ["grace"]
}
definition "yawn" {
  type = trick
  name = "A yawn"
}
command "teach" {
  label = "Teach a trick"
  for   = being
  param "trick" {
    type    = definition(trick)
    label   = "Trick"
    options = [for d in definitions(entity_type.trick) : d if d.SCHOOL == "grace" || contains(d.ALSO, "grace")]
  }
  message = "${self.name} learns ${param.trick.name}."
  effect "learn" {
    ability = param.trick
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = ann
}
entity "ann" {
  type = being
}
"#;
    let mut game = support::world(text, 1);
    let ann = id(&game, "ann");
    let teach = game.command_named("teach").unwrap();
    let def = |name: &str| Value::Block {
        kind: charming_rpg_dsl::model::BlockKind::Definition,
        name: name.into(),
    };
    let trick = &teach.params[0];
    // Worked out, by key, called by name
    assert_eq!(trick.options, Some(vec![def("bow"), def("leap")]));
    assert_eq!(trick.labels, Some(vec!["Bow".into(), "Leap".into()]));
    assert_eq!(trick.definition_of.as_deref(), Some("trick"));

    // One of its type, but not among the options
    let reason = rejected(
        game.run_command("teach", &[ann], values(&[("trick", def("yawn"))]))
            .unwrap(),
    );
    assert!(reason.contains("must be one of Bow, Leap"), "{reason}");
    assert!(game.world().abilities.is_empty());

    accepted(
        game.run_command("teach", &[ann], values(&[("trick", def("leap"))]))
            .unwrap(),
    );
    let learnt: Vec<&str> = game
        .world()
        .abilities
        .iter()
        .map(|k| k.ability.as_str())
        .collect();
    assert_eq!(learnt, ["leap"]);
    // The choice is on the Timeline, with the command
    let timeline = game.timeline().unwrap();
    let command = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Command { .. }))
        .unwrap();
    let EntryKind::Command { values: params, .. } = &command.kind else {
        unreachable!()
    };
    assert_eq!(params.get("trick"), Some(&def("leap")));
    assert!(
        game.event_log().iter().any(|l| l == "ann learns Leap."),
        "{:?}",
        game.event_log()
    );
}

/// A command with a `when` is offered only on those it holds of, and the
/// GM may still run it on another, as `require` decides (see Commands in
/// DSL.md).
#[test]
fn a_command_with_a_when_is_offered_where_it_holds() {
    let game = support::world(
        r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "hero" {
  attribute "RESTING" {
    type    = bool
    default = false
  }
}
entity "ann" {
  type = hero
}
entity "bo" {
  type = hero
  RESTING = true
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = ann
}
command "wake" {
  label = "Wake"
  for   = hero
  party = true
  when  = self.RESTING
}
"#,
        1,
    );
    let (ann, bo) = (id(&game, "ann"), id(&game, "bo"));
    assert_eq!(game.not_offered_on("wake", &[ann, bo]), [ann]);
    assert!(game.not_offered_on("wake", &[bo]).is_empty());
    // Not of its type at all is not offered either
    assert_eq!(game.left_out_of("wake", &[ann, bo]), []);
}

const OWN_CHOICES: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "MAX" {
    type    = number
    default = 2
  }
  attribute "HITS" {
    type    = number
    default = 0
  }
}
command "knock" {
  label = "Knock"
  for   = being
  param "times" {
    type    = number
    options = [for n in [1, 2, 3, 4] : n if n <= self.MAX]
    default = self.MAX
  }
  param "plain" {
    type    = number
    options = [5, 6]
  }
  effect "change" {
    attribute = self.HITS
    by        = param.times
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = ann
}
entity "ann" {
  type = being
}
entity "bob" {
  type = being
  MAX  = 3
}
"#;

#[test]
fn a_commands_options_and_default_are_worked_out_for_each_it_runs_on() {
    let game = support::world(OWN_CHOICES, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let whole = |ns: &[i64]| ns.iter().map(|n| Value::whole(*n)).collect::<Vec<_>>();
    // Not asked about anyone, it says only that it reads `self`
    let bare = game.command_named("knock").unwrap();
    assert!(bare.params[0].reads_self && bare.params[0].options.is_none());
    // A parameter which reads nothing of `self` is as it was
    assert!(!bare.params[1].reads_self && bare.params[1].each.is_empty());
    assert_eq!(bare.params[1].options, Some(whole(&[5, 6])));
    // One is offered its own
    let own = game.command_params_on("knock", &[bob]).unwrap();
    assert_eq!(own[0].options, Some(whole(&[1, 2, 3])));
    assert_eq!(own[0].default, Some(Value::whole(3)));
    // Several are offered what holds for every one, and each its own
    let both = game.command_params_on("knock", &[ann, bob]).unwrap();
    assert_eq!(both[0].options, Some(whole(&[1, 2])));
    assert_eq!(both[0].default, None, "they do not agree on one");
    assert_eq!(both[0].each.len(), 2);
    assert_eq!(both[0].each[1].entity, bob);
    assert_eq!(both[0].each[1].options, Some(whole(&[1, 2, 3])));
    assert_eq!(both[1], bare.params[1]);
}

#[test]
fn a_choice_whose_default_is_null_is_offered_with_nothing_chosen() {
    let content = OWN_CHOICES
        .replace(
            "default = self.MAX\n",
            "default = self.MAX > 2 ? self.MAX : null\n",
        )
        .replace(
            "options = [5, 6]\n",
            "options = [5, 6]\n    default = null\n",
        );
    let mut game = support::world(&content, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let offered =
        |on: &[charming_rpg_engine::world::EntityId]| game.command_params_on("knock", on).unwrap();
    // One with a default is as it was, and one with none is blank
    assert!(!offered(&[bob])[0].blank);
    assert_eq!(offered(&[bob])[0].default, Some(Value::whole(3)));
    assert!(offered(&[ann])[0].blank);
    assert_eq!(offered(&[ann])[0].default, None);
    // Of several, where it is for any one of them
    assert!(offered(&[ann, bob])[0].blank);
    // And where it reads nothing of `self`; no `default` at all is not blank
    assert!(offered(&[bob])[1].blank);
    let plain = support::world(OWN_CHOICES, 1);
    assert!(!plain.command_named("knock").unwrap().params[1].blank);
    // Left out, it is asked for, and nothing is chosen for the GM
    let ran = game.run_command("knock", &[bob], values(&[])).unwrap();
    assert!(
        format!("{ran:?}").contains("plain needs a value."),
        "{ran:?}"
    );
}

#[test]
fn a_value_outside_one_entitys_list_skips_that_one_with_the_reason() {
    let mut game = support::world(OWN_CHOICES, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let given = values(&[("times", Value::whole(3)), ("plain", Value::whole(5))]);
    accepted(game.run_command("knock", &[ann, bob], given).unwrap());
    assert_eq!(game.attribute(ann, "HITS").unwrap(), Value::whole(0));
    assert_eq!(game.attribute(bob, "HITS").unwrap(), Value::whole(3));
    let timeline = game.timeline().unwrap();
    let skipped = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::CommandSkipped { .. }))
        .unwrap();
    assert_eq!(skipped.target, Some(ann));
    assert!(
        game.entry_text(skipped, false)
            .contains("times must be one of 1, 2 for ann.")
    );
}

#[test]
fn a_default_which_reads_self_is_each_ones_own_when_none_is_given() {
    let mut game = support::world(OWN_CHOICES, 1);
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let given = values(&[("plain", Value::whole(5))]);
    accepted(game.run_command("knock", &[ann, bob], given).unwrap());
    assert_eq!(game.attribute(ann, "HITS").unwrap(), Value::whole(2));
    assert_eq!(game.attribute(bob, "HITS").unwrap(), Value::whole(3));
}
