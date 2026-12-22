//! Where something came from: an act's origin, carried to the events and
//! rules it sets off, and read as `trigger.origin` (see Origins in docs/dsl/rules.md
//! and ENGINE.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, Value};

mod support;
use support::{accepted, act, id, number, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit  = "round"
    event = round_passes
  }
}
entity_type "place" {
  attribute "BY" {
    type    = being
    default = null
  }
  attribute "ACTION" {
    type    = string
    default = ""
  }
  attribute "KIND" {
    type    = string
    default = ""
  }
  attribute "ID" {
    type    = number
    default = 0
  }
  attribute "NOBODY" {
    type    = bool
    default = false
  }
  attribute "ANSWERED" {
    type    = string
    default = ""
  }
}
entity_type "being" {}
event "struck" {}
event "passed_on" {}
event "noted" {}
event "round_passes" {}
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
  name     = "Hero"
  location = home
}
entity "imp" {
  type     = being
  name     = "Imp"
  location = home
}

# An act: it sends an event, through a procedure
procedure "strike" {
  effect "emit" {
    event  = struck
    target = self
  }
}
action "strike" {
  label = "Strike"
  actor = being
  effect "strike" {}
}

# A rule sends another event: what it sets off is still the strike's
rule "pass_on" {
  applies_to = being
  on         = struck
  effect "emit" {
    event  = passed_on
    target = self
  }
}

# Where it ends up, what came of it is noted on the place
rule "note" {
  applies_to = being
  on         = passed_on
  effect "set" {
    entity = self.location
    values {
      BY     = trigger.origin == null ? null : trigger.origin.actor
      ACTION = trigger.origin == null ? "" : "${trigger.origin.action}"
      KIND   = trigger.origin == null ? "" : trigger.origin.kind
      ID     = trigger.origin == null ? 0 : trigger.origin.id
      NOBODY = trigger.origin == null
    }
  }
}

# The GM's command sets the same off, as nobody's act
command "shove" {
  label = "Shove"
  for   = being
  effect "strike" {}
}

# A roll, which the Imp, whom nobody plays, reacts to. The reaction reads
# what it answers, the Hero's throw, as `trigger.origin`; what it does is
# the Imp's own act
action "throw" {
  label = "Throw"
  actor = being
  roll "r" {
    dice = "1d6"
  }
}
reaction "flinch" {
  actor    = being
  on       = engine.roll_made
  when     = trigger.target != self
  unplayed = true
  label    = "Flinch?"
  effect "set" {
    entity = self.location
    values {
      ANSWERED = "${trigger.origin.action}"
    }
  }
  effect "emit" {
    event  = passed_on
    target = self
  }
}

# The GM asks: an answer is its answerer's act, and `together` nobody's
ask "brace" {
  label    = "Brace"
  for      = being
  question = "Brace?"
  effect "emit" {
    event  = passed_on
    target = self
  }
}
ask "rally" {
  label    = "Rally"
  for      = being
  question = "Rally?"
  result {
    done = true
  }
  together {
    effect "emit" {
      event  = passed_on
      target = entity.imp
    }
  }
}

# Taking time: the round's passing is nobody's act, though the action asked
# for it
action "wait" {
  label = "Wait"
  actor = being
  takes = 1
}
rule "each_round" {
  applies_to = being
  on         = round_passes
  effect "emit" {
    event  = passed_on
    target = self
  }
}
"#;

/// The Timeline entry of the latest action of that name.
fn action_entry(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    name: &str,
) -> u64 {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == name))
        .unwrap()
        .id
}

/// An action's origin reaches a rule two events and a procedure call away:
/// who acted, the action, its kind, and the action's entry as its id.
#[test]
fn an_actions_origin_is_carried_through_calls_events_and_rules() {
    let mut game = world(GAME, 0);
    accepted(act(&mut game, "strike"));
    let hero = id(&game, "hero");
    assert_eq!(read(&game, "home", "BY"), Value::Entity(hero));
    assert_eq!(
        read(&game, "home", "ACTION"),
        Value::String("strike".into())
    );
    assert_eq!(read(&game, "home", "KIND"), Value::String("action".into()));
    let entry = i64::try_from(action_entry(&game, "strike")).unwrap();
    assert_eq!(read(&game, "home", "ID"), Value::Number(number(entry)));
    assert_eq!(read(&game, "home", "NOBODY"), Value::Bool(false));
}

/// A GM's command is an act of its own, the GM's, so it has no actor, and
/// everything it runs on shares its one origin.
#[test]
fn a_command_is_an_act_with_no_actor() {
    let mut game = world(GAME, 0);
    let hero = id(&game, "hero");
    accepted(game.run_command("shove", &[hero], BTreeMap::new()).unwrap());
    assert_eq!(read(&game, "home", "NOBODY"), Value::Bool(false));
    assert_eq!(read(&game, "home", "KIND"), Value::String("command".into()));
    assert_eq!(read(&game, "home", "BY"), Value::Null);
    assert_eq!(
        read(&game, "home", "ACTION"),
        Value::String("nothing".into())
    );
    let entry = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::Command { .. }))
        .unwrap()
        .id;
    let entry = i64::try_from(entry).unwrap();
    assert_eq!(read(&game, "home", "ID"), Value::Number(number(entry)));
}

/// Game Time passing is nobody's act, though an action asked for it, so
/// a rule on the time event, and what it sets off, act for nobody.
#[test]
fn a_rule_on_time_passing_acts_for_nobody() {
    let mut game = world(GAME, 0);
    accepted(act(&mut game, "wait"));
    assert_eq!(read(&game, "home", "NOBODY"), Value::Bool(true));
}

/// An event's parameter cannot be called `origin`, which every event has.
#[test]
fn an_event_parameter_cannot_be_called_origin() {
    let text = format!("{GAME}\nevent \"bad\" {{\n  param \"origin\" {{}}\n}}\n");
    let err = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(
        err.contains("`origin` is already part of every event"),
        "{err}"
    );
}

/// `kind` compared with anything but the kinds an origin has is never
/// true, so `charming-rpg check` says so.
#[test]
fn an_origin_compared_with_an_unknown_kind_is_refused() {
    let text = format!(
        "{GAME}\nrule \"odd\" {{\n  applies_to = being\n  on = struck\n  when = trigger.origin.kind == \"attack\"\n}}\n"
    );
    let err = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(err.contains("an origin is never of kind `attack`"), "{err}");
}

/// An origin has the fields it declares, and no others.
#[test]
fn an_origin_has_no_other_fields() {
    let text = format!(
        "{GAME}\nrule \"odd\" {{\n  applies_to = being\n  on = struck\n  when = trigger.origin.weapon != null\n}}\n"
    );
    let err = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(err.contains("weapon"), "{err}");
}

/// An origin is read as fields and never stored: an attribute holds no
/// group of values. Its `id`, a number, can be.
#[test]
fn an_origin_cannot_be_stored_in_an_attribute() {
    let rule = |value: &str| {
        format!(
            "{GAME}\nrule \"keep\" {{\n  applies_to = place\n  on = struck\n  effect \"set\" {{\n    values {{\n      BY = {value}\n    }}\n  }}\n}}\n"
        )
    };
    let err = charming_rpg_dsl::load_sources(&[("game.charmrpg", &rule("trigger.origin"))], true)
        .unwrap_err()
        .render();
    assert!(err.contains("a group of values"), "{err}");
    let text = rule("trigger.origin.actor\n      ID = trigger.origin.id");
    assert!(charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true).is_ok());
}

/// An origin is what its act was: once its actor is removed, `actor`
/// reads `null`, and the rest as it was.
#[test]
fn an_origin_whose_actor_has_gone_reads_null_for_it() {
    let extra = r#"
event "vanish" {}
event "after" {}
action "vanish" {
  label = "Vanish"
  actor = being
  effect "emit" {
    event  = vanish
    target = self
  }
}
rule "gone" {
  applies_to = being
  on         = vanish
  effect "remove" {
    entity = trigger.origin.actor
  }
  effect "emit" {
    event  = after
    target = trigger.origin.actor.location
  }
}
rule "after" {
  applies_to = place
  on         = after
  effect "set" {
    entity = self
    values {
      NOBODY = trigger.origin.actor == null
      KIND   = trigger.origin.kind
    }
  }
}
"#;
    let mut game = world(&format!("{GAME}{extra}"), 0);
    let imp = id(&game, "imp");
    let option = game
        .actions_for(imp)
        .into_iter()
        .find(|o| o.action == "vanish")
        .unwrap();
    accepted(
        game.submit_as(Some(imp), "vanish", &option.inputs, Answerer::Gm)
            .unwrap(),
    );
    assert!(game.by_key("imp").is_none());
    assert_eq!(read(&game, "home", "NOBODY"), Value::Bool(true));
    assert_eq!(read(&game, "home", "KIND"), Value::String("action".into()));
}

/// A reaction taken is an act of its own, its actor's, and reads what it
/// answers, the roller's action, as `trigger.origin`.
#[test]
fn a_reaction_is_its_actors_act_and_reads_what_it_answers() {
    let mut game = world(GAME, 0);
    accepted(act(&mut game, "throw"));
    let imp = id(&game, "imp");
    assert_eq!(
        read(&game, "home", "ANSWERED"),
        Value::String("throw".into())
    );
    assert_eq!(
        read(&game, "home", "KIND"),
        Value::String("reaction".into())
    );
    assert_eq!(read(&game, "home", "BY"), Value::Entity(imp));
}

/// An ask's answer is the answerer's act, and its `together` an act with
/// no actor.
#[test]
fn an_asks_answer_is_its_answerers_act_and_together_nobodys() {
    let mut game = world(GAME, 0);
    let imp = id(&game, "imp");
    accepted(game.ask("brace", &[imp], BTreeMap::new()).unwrap());
    assert_eq!(read(&game, "home", "KIND"), Value::String("ask".into()));
    assert_eq!(read(&game, "home", "BY"), Value::Entity(imp));
    accepted(game.ask("rally", &[imp], BTreeMap::new()).unwrap());
    assert_eq!(read(&game, "home", "KIND"), Value::String("ask".into()));
    assert_eq!(read(&game, "home", "BY"), Value::Null);
}

/// A game with turns, where the rules take the Imp's.
const TURNS: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  turns {
    mode    = "always"
    from    = being
    actions = 1
    event   = take_turn
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {
  attribute "BY" {
    type    = being
    default = null
  }
  attribute "KIND" {
    type    = string
    default = ""
  }
}
entity_type "being" {}
event "struck" {}
event "take_turn" {}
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
  name     = "Hero"
  location = home
}
entity "imp" {
  type     = being
  name     = "Imp"
  location = home
}
action "strike" {
  label = "Strike"
  actor = being
  effect "emit" {
    event  = struck
    target = self
  }
}
ready "imp_moves" {
  label = "When the Imp moves"
  actor = being
  on    = take_turn
}
rule "imp_turn" {
  applies_to = being
  on         = take_turn
  effect "emit" {
    event  = struck
    target = self
  }
}
rule "note" {
  applies_to = being
  on         = struck
  effect "set" {
    entity = self.location
    values {
      BY   = trigger.origin == null ? null : trigger.origin.actor
      KIND = trigger.origin == null ? "" : trigger.origin.kind
    }
  }
}
"#;

/// Moves play on until it is `who`'s turn, the GM ending the turns of
/// others, and answering no to any Prompt.
fn turn_of(
    game: &mut charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    who: charming_rpg_engine::world::EntityId,
) {
    for _ in 0..20 {
        if game.turn_of().contains(&who) {
            return;
        }
        if game.prompt().is_some() {
            game.answer(false, Answerer::Gm).unwrap();
        } else {
            game.end_turn(None, Answerer::Gm).unwrap();
        }
    }
    panic!("never {who:?}'s turn");
}

/// A turn the rules take is an act, of the one whose turn it is.
#[test]
fn a_turn_the_rules_take_is_the_act_of_whose_turn_it_is() {
    let mut game = world(TURNS, 0);
    let [hero, imp] = ["hero", "imp"].map(|k| id(&game, k));
    accepted(act(&mut game, "strike"));
    for _ in 0..4 {
        if read(&game, "home", "KIND") == Value::String("turn".into()) {
            break;
        }
        turn_of(&mut game, hero);
        accepted(act(&mut game, "strike"));
    }
    assert_eq!(read(&game, "home", "KIND"), Value::String("turn".into()));
    assert_eq!(read(&game, "home", "BY"), Value::Entity(imp));
}

/// A held action, as it fires, is its holder's action.
#[test]
fn a_held_action_fires_as_its_holders_action() {
    let mut game = world(TURNS, 0);
    let hero = id(&game, "hero");
    accepted(act(&mut game, "strike"));
    turn_of(&mut game, hero);
    // Holding uses the Hero's action, so the Imp's turn may follow at once:
    // the rules take it, and the Hero is asked whether to strike.
    game.ready_action(
        Some(hero),
        Answerer::Player,
        "strike",
        &BTreeMap::new(),
        "imp_moves",
    )
    .unwrap();
    for _ in 0..4 {
        if game.prompt().is_some() {
            break;
        }
        game.end_turn(None, Answerer::Gm).unwrap();
    }
    assert!(game.prompt().is_some(), "never asked to fire");
    accepted(game.answer(true, Answerer::Player).unwrap());
    assert_eq!(read(&game, "home", "KIND"), Value::String("action".into()));
    assert_eq!(read(&game, "home", "BY"), Value::Entity(hero));
}

/// A game of what lasts: a scheduled event, statuses and a zone, each
/// acting for what made it, or for its holder's own acts (step 3).
const LASTING: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit  = "round"
    event = round_passes
  }
}
event "round_passes" {}
event "struck" {}
event "noted" {}
event "noted_made" {
  param "made" {
    type = string
  }
}
entity_type "ground" {
  is_map = true
}
entity_type "ledger" {
  attribute "BY" {
    type    = thing
    default = null
  }
  attribute "ACTION" {
    type    = string
    default = ""
  }
  attribute "ID" {
    type    = number
    default = 0
  }
  attribute "MADE" {
    type    = string
    default = ""
  }
  attribute "KIND" {
    type    = string
    default = ""
  }
}
entity_type "thing" {
  abstract = true
}
entity_type "item" {
  extends = thing
}
entity_type "being" {
  extends = thing
  slot "hand" {
    holds = item
  }
  attribute "HURT" {
    type    = bool
    default = false
  }
  attribute "MARKED" {
    type    = bool
    default = false
  }
}
entity_type "beacon" {
  extends = thing
  zone {
    area = circle(self, 5)
    who  = is_a(each, entity_type.being)
    trigger "glow" {
      on = ["enter"]
      effect "emit" {
        event  = noted
        target = trigger.entity
      }
    }
  }
}
definition "beacon" {
  type = beacon
  name = "Beacon"
}

# What came of it is written in the ledger
rule "note" {
  applies_to = thing
  on         = noted
  effect "set" {
    entity = entity.ledger
    values {
      BY     = trigger.origin == null ? null : trigger.origin.actor
      ACTION = trigger.origin == null ? "" : "${trigger.origin.action}"
      ID     = trigger.origin == null ? 0 : trigger.origin.id
      KIND   = trigger.origin == null ? "" : trigger.origin.kind
    }
  }
}
rule "note_made" {
  applies_to = thing
  on         = noted_made
  effect "set" {
    entity = entity.ledger
    values {
      MADE = trigger.made
    }
  }
}

# A poison which stings each round, and says what made it
status "poisoned" {
  applies_to = being
  label      = "Poisoned"
  rule "sting" {
    on = round_passes
    effect "emit" {
      event  = noted
      target = self
    }
    effect "emit" {
      event  = noted_made
      target = self
      args {
        made = "${instance.origin.action}"
      }
    }
  }
}

# An aura on whoever has it, which answers being struck
status "aura" {
  applies_to = being
  label      = "Aura"
  rule "answer" {
    on = struck
    effect "emit" {
      event  = noted
      target = self
    }
  }
}

# A poison on a blade, which answers the blade striking
status "envenomed" {
  applies_to = item
  label      = "Envenomed"
  rule "bite" {
    on = struck
    effect "emit" {
      event  = noted
      target = self
    }
  }
}

# A hex which runs out after a round, and says so as it ends
status "hexed" {
  applies_to = being
  label      = "Hexed"
  on_end {
    effect "emit" {
      event  = noted
      target = self
    }
  }
}

action "poison" {
  label = "Poison"
  actor = being
  effect "status" {
    status = poisoned
    target = entity.hero
  }
}
action "bless" {
  label = "Bless"
  actor = being
  effect "status" {
    status = aura
    target = entity.hero
  }
}
action "coat" {
  label = "Coat"
  actor = being
  effect "status" {
    status = envenomed
    target = entity.blade
  }
}
action "hex" {
  label = "Hex"
  actor = being
  effect "status" {
    status = hexed
    target = entity.hero
    lasts  = 1
  }
}
action "plant" {
  label = "Plant"
  actor = being
  effect "create" {
    definition = definition.beacon
    to         = self.location
    at         = point(5, 6)
  }
}
action "strike" {
  label = "Strike"
  actor = being
  effect "emit" {
    event  = struck
    target = self
  }
}
action "poke" {
  label = "Poke"
  actor = being
  effect "emit" {
    event  = struck
    target = entity.hero
  }
}
action "slash" {
  label = "Slash"
  actor = being
  effect "emit" {
    event  = struck
    target = self.hand
  }
}
action "later" {
  label = "Later"
  actor = being
  effect "schedule" {
    event  = noted
    target = self
    after  = 1
  }
}
action "wait" {
  label = "Wait"
  actor = being
  takes = 1
}
# Noticed at the end of a Pass: a `becomes` rule and a watcher act for
# whoever made what they noticed
action "wound" {
  label = "Wound"
  actor = being
  effect "set" {
    attribute = entity.hero.HURT
    value     = true
  }
}
rule "hurt" {
  applies_to = being
  becomes    = self.HURT
  effect "emit" {
    event  = noted_made
    target = self
    args {
      made = "${trigger.origin.action}"
    }
  }
}
action "mark" {
  label = "Mark"
  actor = being
  effect "set" {
    attribute = entity.hero.MARKED
    value     = true
  }
}
watcher "marked" {
  applies_to = being
  becomes    = self.MARKED
  effect "emit" {
    event  = noted
    target = self
  }
}

# A pit's darts: the trap's own act, with no actor, though the walker set
# it off
action "hop" {
  label = "Hop"
  actor = being
  effect "move" {
    entity = self
    at     = point(3, 3)
  }
}
action "step" {
  label = "Step"
  actor = being
  effect "move" {
    entity = self
    at     = point(5, 5)
  }
}

scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "ledger" {
  type = ledger
}
map "field" {
  type    = ground
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5

  region "pit" {
    cells = [point(3, 3)]
  }

  trigger "darts" {
    where = region.pit
    on    = "enter"
    effect "emit" {
      event  = noted
      target = trigger.entity
    }
    effect "emit" {
      event  = noted_made
      target = trigger.entity
      args {
        made = "${trigger.origin.action}"
      }
    }
  }
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = field
  at       = point(1, 1)
}
entity "imp" {
  type     = being
  name     = "Imp"
  location = field
  at       = point(9, 9)
}
entity "blade" {
  type     = item
  name     = "Blade"
  location = hero
  holder   = "hand"
}
"#;

type World = charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>;

/// The Imp, whom nobody plays, acts, as the GM may have it do.
fn imp_does(game: &mut World, action: &str) {
    let imp = id(game, "imp");
    let option = game
        .actions_for(imp)
        .into_iter()
        .find(|o| o.action == action)
        .unwrap_or_else(|| panic!("the Imp cannot {action}"));
    accepted(
        game.submit_as(Some(imp), action, &option.inputs, Answerer::Gm)
            .unwrap(),
    );
}

fn ledger(game: &World, attribute: &str) -> Value {
    read(game, "ledger", attribute)
}

/// A scheduled event is emitted for the act which scheduled it, a round
/// later, in a tick of its own.
#[test]
fn a_scheduled_event_keeps_the_origin_it_was_scheduled_for() {
    let mut game = world(LASTING, 0);
    let hero = id(&game, "hero");
    accepted(act(&mut game, "later"));
    let later = i64::try_from(action_entry(&game, "later")).unwrap();
    accepted(act(&mut game, "wait"));
    assert_eq!(ledger(&game, "BY"), Value::Entity(hero));
    assert_eq!(ledger(&game, "ACTION"), Value::String("later".into()));
    assert_eq!(ledger(&game, "ID"), Value::Number(number(later)));
}

/// A poison stings as the round passes, which nobody did, so it acts for
/// what poisoned, and `instance.origin` says what that was.
#[test]
fn a_status_woken_by_no_act_acts_for_what_made_it() {
    let mut game = world(LASTING, 0);
    let imp = id(&game, "imp");
    imp_does(&mut game, "poison");
    accepted(act(&mut game, "wait"));
    assert_eq!(ledger(&game, "BY"), Value::Entity(imp));
    assert_eq!(ledger(&game, "ACTION"), Value::String("poison".into()));
    assert_eq!(ledger(&game, "MADE"), Value::String("poison".into()));
}

/// An aura on the Hero, from the Imp's blessing: the Hero striking is the
/// Hero's own act, but the Imp poking the Hero acts for the blessing.
#[test]
fn a_status_acts_for_its_targets_own_acts_and_otherwise_for_what_made_it() {
    let mut game = world(LASTING, 0);
    let [hero, imp] = ["hero", "imp"].map(|k| id(&game, k));
    imp_does(&mut game, "bless");
    let bless = i64::try_from(action_entry(&game, "bless")).unwrap();
    accepted(act(&mut game, "strike"));
    assert_eq!(ledger(&game, "BY"), Value::Entity(hero));
    assert_eq!(ledger(&game, "ACTION"), Value::String("strike".into()));
    imp_does(&mut game, "poke");
    assert_eq!(ledger(&game, "BY"), Value::Entity(imp));
    assert_eq!(ledger(&game, "ACTION"), Value::String("bless".into()));
    assert_eq!(ledger(&game, "ID"), Value::Number(number(bless)));
}

/// A poison the Imp put on the Hero's blade: the Hero's slash is the
/// wielder's act, as the Hero holds the blade.
#[test]
fn a_status_on_what_is_held_acts_for_its_holders_acts() {
    let mut game = world(LASTING, 0);
    let hero = id(&game, "hero");
    imp_does(&mut game, "coat");
    accepted(act(&mut game, "slash"));
    assert_eq!(ledger(&game, "BY"), Value::Entity(hero));
    assert_eq!(ledger(&game, "ACTION"), Value::String("slash".into()));
}

/// A hex which runs out as time passes ends for what made it.
#[test]
fn a_status_ending_by_itself_acts_for_what_made_it() {
    let mut game = world(LASTING, 0);
    let imp = id(&game, "imp");
    imp_does(&mut game, "hex");
    accepted(act(&mut game, "wait"));
    assert_eq!(ledger(&game, "BY"), Value::Entity(imp));
    assert_eq!(ledger(&game, "ACTION"), Value::String("hex".into()));
}

/// A GM's edit sets nothing off, so a poison the GM puts on the Hero has
/// no origin, whatever was done before it, and its sting acts for nobody.
#[test]
fn a_status_the_gm_starts_has_no_origin() {
    let mut game = world(LASTING, 0);
    let [hero, ledger_id] = ["hero", "ledger"].map(|k| id(&game, k));
    // An act just before is not the edit's
    imp_does(&mut game, "poke");
    let edits = [
        Edit::Set {
            entity: ledger_id,
            attribute: "KIND".into(),
            value: Value::String("before".into()),
        },
        Edit::StartStatus {
            until: None,
            entity: hero,
            status: "poisoned".into(),
            lasts: None,
            anyway: false,
            source: None,
        },
    ];
    for edit in edits {
        accepted(game.edit(edit, None).unwrap());
    }
    accepted(act(&mut game, "wait"));
    assert_eq!(ledger(&game, "KIND"), Value::String(String::new()));
    assert_eq!(ledger(&game, "BY"), Value::Null);
}

/// A beacon the Imp planted: the Hero stepping into its glow is the
/// Hero's act, but not the beacon's bearer's, so the glow acts for the
/// planting, a tick before.
#[test]
fn a_zone_acts_for_what_made_its_bearer() {
    let mut game = world(LASTING, 0);
    let imp = id(&game, "imp");
    imp_does(&mut game, "plant");
    let plant = i64::try_from(action_entry(&game, "plant")).unwrap();
    accepted(act(&mut game, "step"));
    assert_eq!(ledger(&game, "BY"), Value::Entity(imp));
    assert_eq!(ledger(&game, "ACTION"), Value::String("plant".into()));
    assert_eq!(ledger(&game, "ID"), Value::Number(number(plant)));
}

/// A `becomes` rule reads, as `trigger.origin`, the act which made what it
/// noticed, here the Imp's wounding of the Hero.
#[test]
fn a_becomes_rule_reads_the_act_which_made_what_it_noticed() {
    let mut game = world(LASTING, 0);
    imp_does(&mut game, "wound");
    assert_eq!(ledger(&game, "MADE"), Value::String("wound".into()));
}

/// A watcher's event acts for whoever made what it noticed.
#[test]
fn a_watchers_event_acts_for_the_act_which_made_what_it_noticed() {
    let mut game = world(LASTING, 0);
    let imp = id(&game, "imp");
    imp_does(&mut game, "mark");
    assert_eq!(ledger(&game, "BY"), Value::Entity(imp));
    assert_eq!(ledger(&game, "ACTION"), Value::String("mark".into()));
}

/// A map's trigger is an act of its own, with no actor, and reads the
/// walker's act as `trigger.origin`.
#[test]
fn a_maps_trigger_is_its_own_act_and_reads_what_set_it_off() {
    let mut game = world(LASTING, 0);
    accepted(act(&mut game, "hop"));
    assert_eq!(ledger(&game, "KIND"), Value::String("trigger".into()));
    assert_eq!(ledger(&game, "BY"), Value::Null);
    assert_eq!(ledger(&game, "MADE"), Value::String("hop".into()));
}

const ROLLS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
roll_tag "save" {}
roll_flag "worse" {}
event "blasted" {}
entity_type "ledger" {
  attribute "WORSE" {
    type    = number
    default = -1
  }
  attribute "ACTION" {
    type    = string
    default = ""
  }
  attribute "ID" {
    type    = number
    default = 0
  }
  attribute "KNOWN" {
    type    = bool
    default = false
  }
  attribute "HEARD" {
    type    = string
    default = ""
  }
}
entity_type "being" {}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "ledger" {
  type = ledger
}
entity "hero" {
  type = being
  name = "Hero"
}
entity "imp" {
  type = being
  name = "Imp"
}

# Heightened: the saves of the one act which started it are worse,
# however many there are, and no others
status "heightened" {
  applies_to = being
  label      = "Heightened"
  roll_modifier {
    rolls = [save]
    when  = origin != null && origin.id == instance.origin.id
    flag  = worse
  }
}

# Whoever is blasted saves, in a rule of theirs, for the blast
rule "save" {
  applies_to = being
  on         = blasted
  effect "saving" {}
}
procedure "saving" {
  roll "r" {
    tags     = [save]
    dice     = "1d6"
    succeeds = this.origin != null && this.origin.kind == "action"
  }
  effect "set" {
    entity = entity.ledger
    values {
      WORSE  = roll.r.flags.worse
      ACTION = "${roll.r.origin.action}"
      ID     = roll.r.origin.id
      KNOWN  = roll.r.succeeded
    }
  }
}

# A rule on the roll's moment reads the roll's origin
rule "hear" {
  applies_to = being
  on         = engine.roll_made
  effect "set" {
    entity = entity.ledger
    values {
      HEARD = "${trigger.roll.origin.action}"
    }
  }
}

action "heighten" {
  label = "Heighten"
  actor = being
  effect "status" {
    status = heightened
    target = entity.imp
  }
  effect "emit" {
    event  = blasted
    target = entity.imp
  }
}
action "zap" {
  label = "Zap"
  actor = being
  effect "emit" {
    event  = blasted
    target = entity.imp
  }
}

# The Imp's own save, made in its own act
action "brace" {
  label = "Brace"
  actor = being
  roll "r" {
    tags = [save]
    dice = "1d6"
  }
  effect "set" {
    entity = entity.ledger
    values {
      WORSE = roll.r.flags.worse
    }
  }
}
"#;

/// A roll's record has the origin of the act it is made in, as `this`,
/// `roll.<name>` and `trigger.roll` read it, though the roll is made by
/// another, in a rule of theirs.
#[test]
fn a_roll_has_the_origin_of_the_act_it_is_made_in() {
    let mut game = world(ROLLS, 0);
    accepted(act(&mut game, "zap"));
    let zap = i64::try_from(action_entry(&game, "zap")).unwrap();
    assert_eq!(ledger(&game, "ACTION"), Value::String("zap".into()));
    assert_eq!(ledger(&game, "ID"), Value::Number(number(zap)));
    assert_eq!(ledger(&game, "KNOWN"), Value::Bool(true));
    assert_eq!(ledger(&game, "HEARD"), Value::String("zap".into()));
}

/// A roll modifier reads the roll's `origin`, so a status can change the
/// saves of the act which started it, and no others: not another act's,
/// nor the Imp's own, nor as the Imp's actions are listed, before any act.
#[test]
fn a_roll_modifier_reads_the_origin_of_the_roll() {
    let mut game = world(ROLLS, 0);
    accepted(act(&mut game, "heighten"));
    assert_eq!(ledger(&game, "WORSE"), Value::Number(number(1)));
    accepted(act(&mut game, "zap"));
    assert_eq!(ledger(&game, "WORSE"), Value::Number(number(0)));
    imp_does(&mut game, "brace");
    assert_eq!(ledger(&game, "WORSE"), Value::Number(number(0)));
}

/// A roll modifier's `origin` has an origin's fields, which `charming
/// check` knows.
#[test]
fn a_roll_modifiers_origin_is_checked() {
    let text = format!(
        "{ROLLS}\nroll_modifier \"odd\" {{\n  applies_to = being\n  rolls = [save]\n  when = origin.kind == \"attack\"\n  flag = worse\n}}\n"
    );
    let err = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(err.contains("an origin is never of kind `attack`"), "{err}");
    let text = format!(
        "{ROLLS}\naction \"odd\" {{\n  label = \"Odd\"\n  actor = being\n  roll \"r\" {{\n    dice = \"1d6\"\n    succeeds = this.origin.weapon != null\n  }}\n}}\n"
    );
    let err = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(err.contains("weapon"), "{err}");
}

/// The origin an entry records, if it is an event, a rule run or a roll.
fn recorded(e: &charming_rpg_engine::timeline::Entry) -> Option<u64> {
    match &e.kind {
        EntryKind::Event { origin, .. }
        | EntryKind::RuleRun { origin, .. }
        | EntryKind::Roll { origin, .. } => *origin,
        _ => None,
    }
}

/// The latest entry of a rule run of that name.
fn rule_entry(game: &World, rule: &str) -> charming_rpg_engine::timeline::Entry {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::RuleRun { rule: r, .. } if r == rule))
        .unwrap_or_else(|| panic!("no run of {rule}"))
        .clone()
}

/// The latest entry of an event of that name.
fn event_entry(game: &World, event: &str) -> charming_rpg_engine::timeline::Entry {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::Event { event: v, .. } if v == event))
        .unwrap_or_else(|| panic!("no {event}"))
        .clone()
}

/// Each event and rule run records the act it was done for, as the act's
/// entry, and the time passing records none.
#[test]
fn the_timeline_records_the_act_each_event_and_rule_was_done_for() {
    let mut game = world(GAME, 0);
    accepted(act(&mut game, "strike"));
    let strike = action_entry(&game, "strike");
    assert_eq!(recorded(&event_entry(&game, "passed_on")), Some(strike));
    assert_eq!(recorded(&rule_entry(&game, "note")), Some(strike));
    accepted(act(&mut game, "wait"));
    assert_eq!(recorded(&event_entry(&game, "round_passes")), None);
    assert_eq!(recorded(&rule_entry(&game, "each_round")), None);
}

/// A roll records the act it was made in, as its record does.
#[test]
fn the_timeline_records_the_act_a_roll_was_made_in() {
    let mut game = world(ROLLS, 0);
    accepted(act(&mut game, "zap"));
    let zap = action_entry(&game, "zap");
    let timeline = game.timeline().unwrap();
    let roll = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .unwrap();
    assert_eq!(recorded(roll), Some(zap));
}

/// The Timeline's text names the act where an entry's causes do not lead
/// to it: the poison stinging as the round passes was done for the Imp's
/// poisoning, a tick before. What the sting sets off, and an entry whose
/// causes lead to its act, do not name it.
#[test]
fn the_timeline_names_an_act_its_causes_do_not_lead_to() {
    let mut game = world(LASTING, 0);
    imp_does(&mut game, "poison");
    let poison = action_entry(&game, "poison");
    accepted(act(&mut game, "wait"));
    let sting = rule_entry(&game, "poisoned.sting");
    let text = game.entry_text(&sting, false);
    assert!(
        text.contains(&format!("(for #{poison} Imp's poison)")),
        "{text}"
    );
    let noted = event_entry(&game, "noted");
    assert_eq!(recorded(&noted), Some(poison));
    let text = game.entry_text(&noted, false);
    assert!(!text.contains("(for"), "{text}");
    accepted(act(&mut game, "strike"));
    let text = game.entry_text(&event_entry(&game, "struck"), false);
    assert!(!text.contains("(for"), "{text}");
}

/// A read of an origin says who did what, and the act's entry.
#[test]
fn a_read_of_an_origin_says_who_did_what() {
    let mut game = world(ROLLS, 0);
    accepted(act(&mut game, "zap"));
    let zap = action_entry(&game, "zap");
    let reads = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { outcome_reads, .. } => Some(outcome_reads.clone()),
            _ => None,
        })
        .unwrap();
    let said = format!("this.origin = Hero's zap (#{zap})");
    assert!(reads.contains(&said), "{reads:?}");
}
