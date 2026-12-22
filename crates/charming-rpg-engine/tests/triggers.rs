//! Triggers and reminders (see Triggers in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, Entry, EntryKind};
use charming_rpg_engine::world::{
    Edit, EntityId, Input, NewTrigger, TriggerChange, TriggerDoes, TriggerWho, Value, World,
};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{id, p, world};

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  time {
    unit   = "round"
    event  = round_passes
    action = 0
  }
  space {
    unit  = "foot"
    units = "feet"
  }
}

event "round_passes" {}

event "walked" {}

event "hurt" {}

# Offered to the GM, for a trigger to send (see Events a GM may send in
# DSL.md)
event "snared" {
  label = "A snare"

  param "name" {
    type  = string
    label = "What it is"
  }
  param "bite" {
    type    = number
    label   = "Bite"
    options = [1, 2, 3]
    default = 1
  }
  param "loud" {
    type    = bool
    label   = "Rings a bell"
    default = false
  }
}

rule "snare_it" {
  on         = snared
  applies_to = being
  effect "change" {
    attribute = self.LIF
    by        = -trigger.bite
  }
}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "MOVE" {
    type    = number
    default = 100
  }
  attribute "LIF" {
    type    = number
    default = 10
  }
  attribute "SNEAKING" {
    type    = bool
    default = false
  }
  attribute "HEARD" {
    type    = number
    default = 0
  }
  attribute "STOPPED" {
    type    = string
    default = ""
  }
}

rule "hurt_it" {
  on         = hurt
  applies_to = being
  effect "change" {
    attribute = self.LIF
    by        = -1
  }
}

rule "walked_it" {
  on         = walked
  applies_to = being
  effect "set" {
    attribute = self.STOPPED
    value     = default(trigger.stopped, "no")
  }
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  takes = 0
  input "route" {
    path {
      limit = 100
    }
  }
  message = "${self.name} walks."
  effect "walk" {
    entity = self
    path   = input.route
    spends = self.MOVE
    then   = walked
  }
}

action "swing" {
  label = "Swing"
  actor = being
  takes = 0
  roll "swing" {
    dice = "1d100"
  }
  effect "set" {
    attribute = self.HEARD
    value     = roll.swing.total
  }
}

action "poke" {
  label = "Poke"
  actor = being
  takes = 0
  input "target" {
    select {
      from = being
    }
  }
  effect "change" {
    attribute = input.target.LIF
    by        = -1
  }
}

action "hop" {
  label = "Hop"
  actor = being
  takes = 0
  when  = self.position != null
  effect "move" {
    entity = self
    at     = point(7, 7)
  }
}
"##;

fn scenario(triggers: &str) -> String {
    format!(
        r##"
scenario "t" {{
  name               = "T"
  version            = "0.1.0"
  system             = s
  min_system_version = "0.1.0"
  players            = [ada, bob]
  gm                 = "manual"
}}

map "hall" {{
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 12
  rows    = 8
  scale   = 5
  ambient = 2

  region "well" {{
    label = "the well"
    cells = [point(3, 1), point(4, 1)]
  }}
  {triggers}
}}

entity "ada" {{
  type     = being
  name     = "Ada"
  location = hall
  at       = point(1, 1)
}}

entity "bob" {{
  type     = being
  name     = "Bob"
  location = hall
  at       = point(1, 5)
}}

entity "guard" {{
  type     = being
  name     = "Guard"
  location = hall
  at       = point(9, 1)
}}
"##
    )
}

fn game(triggers: &str) -> Game<MemoryStorage> {
    world(&format!("{SYSTEM}{}", scenario(triggers)), 7)
}

fn walk(g: &mut Game<MemoryStorage>, who: &str, path: &[Point]) -> Outcome {
    let inputs = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: path.to_vec(),
            version: None,
        },
    )]);
    let actor = id(g, who);
    g.submit_as(Some(actor), "walk", &inputs, Answerer::Player)
        .unwrap()
}

fn act(g: &mut Game<MemoryStorage>, who: &str, action: &str) -> Outcome {
    let actor = id(g, who);
    g.submit_as(Some(actor), action, &BTreeMap::new(), Answerer::Player)
        .unwrap()
}

fn notes(g: &Game<MemoryStorage>) -> Vec<String> {
    g.world().reminders.iter().map(|r| r.note.clone()).collect()
}

fn along(xs: std::ops::RangeInclusive<i64>, y: i64) -> Vec<Point> {
    xs.map(|x| p(x, y)).collect()
}

const WELL: &str = r#"
  trigger "ghost" {
    where  = region.well
    on     = "enter"
    label  = "the well"
    remind = "${trigger.entity.name} reached the well, on ${self.name}."
  }
"#;

#[test]
fn a_trigger_with_no_label_is_not_named_by_its_id_in_its_reminder() {
    let mut g = game(
        &WELL
            .replace("    label  = \"the well\"\n", "")
            .replace("\"ghost\"", "\"altar_bell\""),
    );
    walk(&mut g, "ada", &along(2..=5, 1));
    let title = &g.world().reminders[0].title;
    assert_eq!(title, "Ada reached altar bell.");
    assert!(!title.contains("altar_bell"), "{title}");
}

#[test]
fn a_note_comes_when_someone_enters_and_only_once() {
    let mut g = game(WELL);
    assert!(matches!(
        walk(&mut g, "ada", &along(2..=5, 1)),
        Outcome::Accepted { .. }
    ));
    assert_eq!(notes(&g), ["Ada reached the well, on Hall."]);
    let reminder = &g.world().reminders[0];
    assert_eq!(reminder.title, "Ada reached the well.");
    // No time has passed, so it says none, not "Round 0"
    assert_eq!(reminder.when, None);
    assert_eq!(reminder.at.unwrap().0, p(3, 1), "where it happened");
    walk(
        &mut g,
        "ada",
        &along(4..=4, 1).into_iter().rev().collect::<Vec<_>>(),
    );
    assert_eq!(notes(&g).len(), 1, "it is spent");
    let model = g.triggers_on(id(&g, "hall")).unwrap();
    assert!(model[0].spent);
    assert_eq!(model[0].cells.len(), 2);
}

#[test]
fn each_on_fires_at_its_moment() {
    let triggers = r#"
  trigger "in" {
    where  = region.well
    on     = "enter"
    repeat = "each"
    remind = "in"
  }
  trigger "out" {
    where  = region.well
    on     = "leave"
    repeat = "each"
    remind = "out"
  }
  trigger "stay" {
    where  = region.well
    on     = "stop"
    repeat = "each"
    remind = "stay"
  }
  trigger "on_it" {
    where  = region.well
    on     = "step"
    repeat = "each"
    remind = "step"
  }
  trigger "did" {
    on     = "action"
    action = action.poke
    target = entity.guard
    remind = "poked"
  }
  trigger "from_there" {
    on     = "action"
    action = action.swing
    where  = region.well
    remind = "swung"
  }
"#;
    let mut g = game(triggers);
    walk(&mut g, "ada", &along(2..=3, 1));
    assert_eq!(notes(&g), ["in", "step", "stay"]);
    act(&mut g, "ada", "swing");
    assert_eq!(notes(&g)[3..], ["swung"]);
    walk(&mut g, "ada", &[p(4, 1), p(5, 1)]);
    assert_eq!(notes(&g)[4..], ["step", "out"]);
    act(&mut g, "ada", "swing");
    assert_eq!(notes(&g).len(), 6, "not from there");
    let inputs = BTreeMap::from([("target".to_string(), Input::Entity(id(&g, "bob")))]);
    let ada = id(&g, "ada");
    g.submit_as(Some(ada), "poke", &inputs, Answerer::Player)
        .unwrap();
    assert_eq!(notes(&g).len(), 6, "not on that");
    let inputs = BTreeMap::from([("target".to_string(), Input::Entity(id(&g, "guard")))]);
    g.submit_as(Some(ada), "poke", &inputs, Answerer::Player)
        .unwrap();
    assert_eq!(notes(&g)[6..], ["poked"]);
}

#[test]
fn who_says_who_and_each_entity_counts_each() {
    let triggers = r#"
  trigger "guards" {
    where  = region.well
    on     = "enter"
    who    = each.key_of_none != null
    remind = "never"
  }
"#;
    let wrong = charming_rpg_dsl::load_sources(
        &[("g.charmrpg", &format!("{SYSTEM}{}", scenario(triggers)))],
        true,
    );
    assert!(wrong.is_ok(), "`each` is not checked further");

    let triggers = r#"
  trigger "loud" {
    where  = region.well
    on     = "enter"
    who    = !each.SNEAKING
    repeat = "each_entity"
    remind = "${trigger.entity.name} is heard"
  }
"#;
    let mut g = game(triggers);
    let edit = Edit::Set {
        entity: id(&g, "bob"),
        attribute: "SNEAKING".into(),
        value: Value::Bool(true),
    };
    g.edit(edit, None).unwrap();
    walk(&mut g, "ada", &along(2..=5, 1));
    walk(&mut g, "ada", &along(4..=4, 1));
    assert_eq!(notes(&g), ["Ada is heard"], "once for Ada");
    walk(&mut g, "bob", &[p(2, 4), p(3, 3), p(3, 2), p(3, 1)]);
    assert_eq!(notes(&g).len(), 1, "Bob is sneaking");
}

#[test]
fn by_default_only_those_in_a_seat_set_one_off() {
    let mut g = game(WELL);
    let guard = id(&g, "guard");
    let inputs = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: along(4..=8, 1).into_iter().rev().collect(),
            version: None,
        },
    )]);
    g.submit_as(Some(guard), "walk", &inputs, Answerer::Gm)
        .unwrap();
    assert_eq!(g.world().position(guard), Some(p(4, 1)));
    assert!(notes(&g).is_empty());
}

#[test]
fn a_trigger_around_something_follows_it() {
    let triggers = r#"
  trigger "noticed" {
    where  = circle(entity.guard, 10)
    on     = "enter"
    repeat = "each"
    remind = "The guard calls out to ${trigger.entity.name}."
  }
"#;
    let mut g = game(triggers);
    walk(&mut g, "ada", &along(2..=6, 1));
    assert!(notes(&g).is_empty(), "the guard is 3 cells off");
    // The guard walks up, and Ada, who stood still, is within reach.
    let guard = id(&g, "guard");
    let inputs = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(8, 1)],
            version: None,
        },
    )]);
    g.submit_as(Some(guard), "walk", &inputs, Answerer::Gm)
        .unwrap();
    assert_eq!(notes(&g), ["The guard calls out to Ada."]);
}

#[test]
fn a_spent_trigger_can_be_set_again_and_switched_off() {
    let mut g = game(WELL);
    let hall = id(&g, "hall");
    walk(&mut g, "ada", &along(2..=5, 1));
    assert_eq!(notes(&g).len(), 1);
    let rearm = Edit::Trigger {
        map: hall,
        change: TriggerChange::Rearm { id: 1 },
    };
    g.edit(rearm, None).unwrap();
    walk(&mut g, "ada", &[p(4, 1)]);
    assert_eq!(notes(&g).len(), 2);

    let off = Edit::Trigger {
        map: hall,
        change: TriggerChange::Set {
            id: 1,
            enabled: Some(false),
            remind: None,
            stop: None,
            label: None,
            who: None,
            on: None,
            repeat: None,
            does: None,
        },
    };
    g.edit(off, None).unwrap();
    let again = Edit::Trigger {
        map: hall,
        change: TriggerChange::Rearm { id: 1 },
    };
    g.edit(again, None).unwrap();
    walk(&mut g, "ada", &[p(5, 1), p(4, 1)]);
    assert_eq!(notes(&g).len(), 2, "switched off");
    let gone = Edit::Trigger {
        map: hall,
        change: TriggerChange::Remove { id: 1 },
    };
    g.edit(gone, None).unwrap();
    assert!(g.triggers_on(hall).unwrap().is_empty());
}

/// A trigger made on cells is taken as a trigger on an area made of them,
/// kept from the players; one of the scenario's is taken back only if it
/// was changed in the world.
#[test]
fn a_trigger_on_cells_is_taken_on_an_area_and_an_edited_one_is_taken_back() {
    let triggers = r#"
  trigger "hello" {
    where  = region.well
    on     = "enter"
    remind = "Hi"
  }
  trigger "other" {
    where  = region.well
    on     = "leave"
    remind = "Bye"
  }
"#;
    let mut g = game(triggers);
    let hall = id(&g, "hall");
    let (hcl, left) = g.map_hcl_taken(hall).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert!(!hcl.contains("hello"), "as it was: {hcl}");
    assert!(g.map_as_written(hall));

    let new = NewTrigger {
        on: "leave".into(),
        cells: Some(vec![p(5, 4)]),
        label: Some("The spot at 5, 4".into()),
        remind: Some("Gone".into()),
        ..NewTrigger::default()
    };
    let added = add(&mut g, new);
    assert!(matches!(added, Outcome::Accepted { .. }), "{added:?}");
    let edit = Edit::Trigger {
        map: hall,
        change: TriggerChange::Set {
            id: 1,
            enabled: None,
            remind: Some("Hello again".into()),
            stop: None,
            label: None,
            who: None,
            on: None,
            repeat: None,
            does: None,
        },
    };
    g.edit(edit, None).unwrap();
    assert!(!g.map_as_written(hall));
    let (hcl, left) = g.map_hcl_taken(hall).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert!(hcl.contains("region \"the_spot_at_5_4\" {"), "{hcl}");
    assert!(hcl.contains("visible = false"), "{hcl}");
    assert!(hcl.contains("where  = region.the_spot_at_5_4"), "{hcl}");
    assert!(hcl.contains("remind = \"Hello again\""), "{hcl}");
    assert!(
        !hcl.contains("\"Bye\""),
        "an unedited one is as written: {hcl}"
    );
}

/// A scenario's trigger taken out in the world is taken out of the design
/// when the maps are taken back, so one made again is not there twice.
#[test]
fn a_scenario_trigger_removed_in_the_world_is_removed_from_the_design() {
    let triggers = r#"
  trigger "hello" {
    where  = region.well
    on     = "enter"
    remind = "Hi"
  }
  trigger "other" {
    where  = region.well
    on     = "leave"
    remind = "Bye"
  }
"#;
    let mut g = game(triggers);
    let hall = id(&g, "hall");
    assert!(g.map_triggers_removed(hall).is_empty());
    let listed = g.triggers_on(hall).unwrap();
    let hello = listed.iter().find(|t| t.name == "hello").unwrap().id;
    let gone = Edit::Trigger {
        map: hall,
        change: TriggerChange::Remove { id: hello },
    };
    g.edit(gone, None).unwrap();
    assert_eq!(g.map_triggers_removed(hall), ["hello"]);
    assert!(!g.map_as_written(hall));
    let (hcl, _) = g.map_hcl_taken(hall).unwrap();
    let design = scenario(triggers);
    let taken =
        charming_rpg_dsl::structure::take_map_without(&design, "hall", &hcl, &["hello".into()])
            .unwrap()
            .unwrap();
    assert!(!taken.contains("trigger \"hello\""), "{taken}");
    assert!(taken.contains("trigger \"other\""), "{taken}");
}

/// Where the party stands now, which the scenario does not say, is offered
/// to write back beside each character; what it says already is not.
#[test]
fn the_partys_places_are_taken_where_the_scenario_does_not_say_them() {
    let mut g = game("");
    assert!(g.party_places().is_empty());
    place(&mut g, "ada", p(4, 4));
    assert_eq!(
        g.party_places(),
        [(
            "ada".to_string(),
            "Ada".to_string(),
            "hall".to_string(),
            "point(4, 4)".to_string()
        )]
    );
    place(&mut g, "ada", p(1, 1));
    assert!(g.party_places().is_empty());
}

/// The rolls of a Timeline, each with its result.
fn rolls(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll {
                record, rng_after, ..
            } => Some(format!("{} {rng_after}", record.total)),
            _ => None,
        })
        .collect()
}

/// What the world is, but for what a reminder may change, and where in the
/// file things were written, as the text of the triggers moved them.
fn without_reminders(world: &World) -> serde_json::Value {
    fn no_spans(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                fields.remove("span");
                fields.values_mut().for_each(no_spans);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(no_spans),
            _ => {}
        }
    }
    let mut world = world.clone();
    world.reminders.clear();
    for map in world.maps.values_mut() {
        map.def.triggers.clear();
        map.spent.clear();
    }
    let mut value = serde_json::to_value(&world).unwrap();
    no_spans(&mut value);
    value
}

fn play(g: &mut Game<MemoryStorage>) {
    for x in [2, 3, 4, 5] {
        act(g, "ada", "swing");
        walk(g, "ada", &[p(x, 1)]);
        act(g, "bob", "swing");
    }
    walk(g, "bob", &along(2..=6, 5));
    act(g, "ada", "hop");
    act(g, "ada", "swing");
}

#[test]
fn adding_only_reminders_gives_the_same_rolls_and_world_with_only_the_gms_entries_added() {
    let notes_only = r#"
  trigger "one" {
    where  = region.well
    on     = "enter"
    repeat = "each"
    remind = "In ${trigger.entity.name}."
  }
  trigger "two" {
    where  = circle(entity.bob, 10)
    on     = "step"
    repeat = "each"
    remind = "Near ${trigger.entity.name}."
  }
  trigger "three" {
    on     = "action"
    action = action.swing
    repeat = "each"
    remind = "Swung."
  }
  trigger "four" {
    where  = region.well
    on     = "stop"
    remind = "${trigger.entity.NO_SUCH_THING}"
  }
"#;
    let mut plain = game("");
    let mut noted = game(notes_only);
    play(&mut plain);
    play(&mut noted);
    assert!(notes(&noted).len() > 5, "{:?}", notes(&noted));
    assert_eq!(
        rolls(&plain.timeline().unwrap()),
        rolls(&noted.timeline().unwrap())
    );
    assert_eq!(
        without_reminders(plain.world()),
        without_reminders(noted.world())
    );
    // The Timeline is the same but for entries for the GM alone, which take
    // no Pass, and what a player is told of it is the same to the number.
    // An origin is an entry number, which the GM's entries move on, so it
    // is compared as where its act is among the rest.
    let shown = |g: &Game<MemoryStorage>| -> Vec<(u64, u64, u32, u32, String)> {
        let everyone = Viewer::player(None);
        let timeline = g.timeline().unwrap();
        let rest: Vec<&Entry> = timeline.iter().filter(|e| !e.kind.for_gm_alone()).collect();
        let place = |id: u64| rest.iter().position(|e| e.id == id);
        rest.iter()
            .map(|e| {
                let mut kind = e.kind.clone();
                let act = match &mut kind {
                    EntryKind::Event { origin, .. }
                    | EntryKind::RuleRun { origin, .. }
                    | EntryKind::Roll { origin, .. } => origin.take().map(place),
                    _ => None,
                };
                (
                    g.seen_entry(e.id, everyone),
                    e.tick,
                    e.pass,
                    e.sequence,
                    format!("{kind:?} for {act:?}"),
                )
            })
            .collect()
    };
    let (a, b) = (shown(&plain), shown(&noted));
    let same_but_sequence = |x: &(u64, u64, u32, u32, String), y: &(u64, u64, u32, u32, String)| {
        (x.0, x.1, x.2, &x.4) == (y.0, y.1, y.2, &y.4)
    };
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!(same_but_sequence(x, y), "{x:?}\n{y:?}");
    }
    let timeline = noted.timeline().unwrap();
    let added: Vec<&Entry> = timeline.iter().filter(|e| e.kind.for_gm_alone()).collect();
    assert!(!added.is_empty());
    assert_eq!(plain.event_log(), noted.event_log());
    let player = Viewer::player(Some(id(&noted, "ada")));
    assert_eq!(
        plain.summary_as(player).last_entry,
        noted.summary_as(player).last_entry
    );
    assert_eq!(plain.summary_as(player).tick, noted.summary_as(player).tick);
}

const HOLD: &str = r#"
  trigger "hold" {
    where  = region.well
    on     = "enter"
    stop   = true
    remind = "Read the inscription."
  }
"#;

#[test]
fn stop_ends_a_walk_part_way_and_the_steps_not_taken_are_not_paid_for() {
    let mut g = game(HOLD);
    let ada = id(&g, "ada");
    walk(&mut g, "ada", &along(2..=6, 1));
    assert_eq!(g.world().position(ada), Some(p(3, 1)));
    assert_eq!(
        g.attribute(ada, "MOVE").unwrap(),
        Value::Number(Decimal::from_int(90).unwrap())
    );
    assert_eq!(
        g.attribute(ada, "STOPPED").unwrap(),
        Value::String("held".to_string())
    );
    assert_eq!(notes(&g), ["Read the inscription."]);
    assert_eq!(g.world().reminders[0].title, "Ada stopped: hold.");
    assert_eq!(
        g.event_log().iter().filter(|l| *l == "Ada stops.").count(),
        1,
        "{:?}",
        g.event_log()
    );
    // It is spent, so they can move on.
    walk(&mut g, "ada", &along(4..=6, 1));
    assert_eq!(g.world().position(ada), Some(p(6, 1)));
}

#[test]
fn stop_gives_the_same_on_a_replay() {
    let run = || {
        let mut g = game(HOLD);
        walk(&mut g, "ada", &along(2..=6, 1));
        let ada = id(&g, "ada");
        (
            g.world().position(ada),
            g.world().rng,
            rolls(&g.timeline().unwrap()),
        )
    };
    assert_eq!(run(), run());
}

#[test]
fn a_stop_can_say_more_than_the_default() {
    let triggers = r#"
  trigger "hold" {
    where   = region.well
    on      = "enter"
    stop    = true
    message = "${trigger.entity.name} freezes."
  }
"#;
    let mut g = game(triggers);
    walk(&mut g, "ada", &along(2..=6, 1));
    assert!(g.event_log().contains(&"Ada freezes.".to_string()));
}

const TRAP: &str = r#"
  trigger "darts" {
    where  = region.well
    on     = "enter"
    repeat = "each"
    when   = entity.guard.LIF > 0
    effect "emit" {
      event  = hurt
      target = trigger.entity
    }
  }
"#;

#[test]
fn a_trap_runs_its_effects_as_a_rule_does() {
    let mut g = game(TRAP);
    let ada = id(&g, "ada");
    walk(&mut g, "ada", &along(2..=5, 1));
    assert_eq!(
        g.attribute(ada, "LIF").unwrap(),
        Value::Number(Decimal::from_int(9).unwrap())
    );
    assert!(notes(&g).is_empty(), "it has no note");
    assert!(
        g.timeline()
            .unwrap()
            .iter()
            .any(|e| e.actor == "trigger darts" && matches!(e.kind, EntryKind::Event { .. })),
        "the Timeline says what did it"
    );
}

fn place(g: &mut Game<MemoryStorage>, who: &str, at: Point) {
    let entity = id(g, who);
    let edit = Edit::Place {
        entity,
        map: None,
        at,
        facing: None,
    };
    assert!(matches!(
        g.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
}

#[test]
fn a_gms_drag_fires_a_note_and_nothing_else_by_its_final_position() {
    let both = r#"
  trigger "ghost" {
    where  = region.well
    on     = "enter"
    repeat = "each"
    remind = "Boris!"
    stop   = true
    effect "emit" {
      event  = hurt
      target = trigger.entity
    }
  }
"#;
    let mut g = game(both);
    let ada = id(&g, "ada");
    let rng = g.world().rng;
    // Across the well, and not ending there.
    place(&mut g, "ada", p(5, 1));
    assert!(notes(&g).is_empty(), "only where it ends counts");
    place(&mut g, "ada", p(3, 1));
    assert_eq!(notes(&g), ["Boris!"]);
    assert_eq!(
        g.attribute(ada, "LIF").unwrap(),
        Value::Number(Decimal::from_int(10).unwrap()),
        "no effect runs"
    );
    assert_eq!(g.world().rng, rng);
    assert_eq!(g.world().position(ada), Some(p(3, 1)));
    // In one batch, only the end counts too.
    let batch = Edit::Batch {
        edits: vec![
            Edit::Place {
                entity: ada,
                map: None,
                at: p(4, 1),
                facing: None,
            },
            Edit::Place {
                entity: ada,
                map: None,
                at: p(8, 5),
                facing: None,
            },
        ],
    };
    g.edit(batch, None).unwrap();
    assert_eq!(notes(&g).len(), 1, "left it");
}

#[test]
fn a_drag_does_not_use_up_what_a_trap_will_do() {
    let once = r#"
  trigger "ghost" {
    where  = region.well
    on     = "enter"
    remind = "Boris!"
    effect "emit" {
      event  = hurt
      target = trigger.entity
    }
  }
"#;
    let mut g = game(once);
    place(&mut g, "ada", p(3, 1));
    place(&mut g, "ada", p(1, 1));
    let ada = id(&g, "ada");
    walk(&mut g, "ada", &[p(2, 1), p(3, 1)]);
    assert_eq!(
        g.attribute(ada, "LIF").unwrap(),
        Value::Number(Decimal::from_int(9).unwrap())
    );
}

/// A trap with no note of its own tells the GM that a drag did not set it
/// off, so they can run it by hand, and is not used up.
#[test]
fn a_drag_onto_a_trap_with_no_note_tells_the_gm_it_did_not_go_off() {
    let mut g = game(TRAP);
    let ada = id(&g, "ada");
    place(&mut g, "ada", p(3, 1));
    assert_eq!(
        notes(&g),
        [
            "Darts was not set off, as this move sets nothing off: what it does has not happened. To walk them in as the rules do, drag them there and choose to walk, or take their walking action under Act for them."
        ]
    );
    assert_eq!(
        g.attribute(ada, "LIF").unwrap(),
        Value::Number(Decimal::from_int(10).unwrap()),
        "no effect runs"
    );
    place(&mut g, "ada", p(1, 1));
    walk(&mut g, "ada", &[p(2, 1), p(3, 1)]);
    assert_eq!(
        g.attribute(ada, "LIF").unwrap(),
        Value::Number(Decimal::from_int(9).unwrap()),
        "a walk still sets it off"
    );
}

/// Editing a trap on the page with its note left empty must not make an
/// empty reminder of it, and a drag names it as the GM does.
#[test]
fn an_empty_note_on_an_edit_leaves_a_trap_with_no_note() {
    let mut g = game(TRAP);
    let hall = id(&g, "hall");
    let edit = Edit::Trigger {
        map: hall,
        change: TriggerChange::Set {
            id: 1,
            enabled: None,
            remind: Some(String::new()),
            stop: None,
            label: Some("Dart trap".into()),
            who: None,
            on: None,
            repeat: None,
            does: None,
        },
    };
    g.edit(edit, None).unwrap();
    place(&mut g, "ada", p(3, 1));
    assert_eq!(
        notes(&g),
        [
            "Dart trap was not set off, as this move sets nothing off: what it does has not happened. To walk them in as the rules do, drag them there and choose to walk, or take their walking action under Act for them."
        ]
    );
}

/// A trigger on an area is placed by the area's label, not its name.
#[test]
fn a_trigger_on_an_area_is_placed_by_its_label() {
    let g = game(TRAP);
    let hall = id(&g, "hall");
    let triggers = g.triggers_on(hall).unwrap();
    assert_eq!(triggers[0].place, "the well");
}

/// A trigger written with no label is listed by its name in words, as the
/// GM's Triggers tool and a drop's question show it, never by its id.
#[test]
fn a_trigger_with_no_label_is_listed_in_words() {
    let g = game(&TRAP.replace("trigger \"darts\"", "trigger \"poison_darts\""));
    let triggers = g.triggers_on(id(&g, "hall")).unwrap();
    assert_eq!(triggers[0].name, "poison_darts");
    assert_eq!(triggers[0].label, "Poison darts");
}

#[test]
fn a_free_move_fires_a_note_too() {
    let text = format!("{SYSTEM}{}", scenario(WELL));
    let text = text.replace("units = \"feet\"", "units = \"feet\"\n    free_move = true");
    let mut g = world(&text, 7);
    let ada = id(&g, "ada");
    g.free_move(ada, p(3, 1), Answerer::Player).unwrap();
    assert_eq!(g.world().position(ada), Some(p(3, 1)));
    assert_eq!(notes(&g), ["Ada reached the well, on Hall."]);
}

#[test]
fn a_move_by_the_rules_fires_triggers_too() {
    let triggers = r#"
  trigger "landed" {
    where  = circle(point(7, 7), 5)
    on     = "enter"
    stop   = true
    remind = "It landed."
  }
"#;
    let mut g = game(triggers);
    act(&mut g, "ada", "hop");
    assert_eq!(notes(&g), ["It landed."]);
}

#[test]
fn a_where_which_cannot_be_worked_out_is_told_or_halts() {
    // A note only: it says what went wrong, and changes nothing.
    let ghost = r#"
  trigger "ghost" {
    where  = [circle(point(3, 1), 1)][3]
    on     = "enter"
    remind = "Boris!"
  }
"#;
    let mut g = game(ghost);
    assert!(matches!(
        walk(&mut g, "ada", &along(2..=3, 1)),
        Outcome::Accepted { .. }
    ));
    let said = notes(&g);
    assert!(!said.is_empty(), "the mistake is told");
    assert!(
        said[0].starts_with("ghost could not be worked out:") && said[0].contains("this list of 1"),
        "{said:?}"
    );
    // One which does more halts, as a rule would.
    let darts = r#"
  trigger "darts" {
    where  = [circle(point(3, 1), 1)][3]
    on     = "enter"
    effect "emit" {
      event  = hurt
      target = trigger.entity
    }
  }
"#;
    let mut g = game(darts);
    let Outcome::Halted { reason } = walk(&mut g, "ada", &along(2..=3, 1)) else {
        panic!("the walk was not halted");
    };
    assert!(reason.contains("this list of 1"), "{reason}");
    // The GM's drag is not stopped by it.
    place(&mut g, "ada", p(3, 1));
    // An area of `null` takes in nothing, and is no mistake.
    let mut g = game(&darts.replace("[circle(point(3, 1), 1)][3]", "null"));
    assert!(matches!(
        walk(&mut g, "ada", &along(2..=3, 1)),
        Outcome::Accepted { .. }
    ));
}

#[test]
fn a_note_made_on_the_page_has_no_expressions() {
    let mut g = game("");
    let hall = id(&g, "hall");
    let ada = id(&g, "ada");
    let add = |new: NewTrigger| Edit::Trigger {
        map: hall,
        change: TriggerChange::Add(Box::new(new)),
    };
    let edit = add(NewTrigger {
        on: "enter".into(),
        cells: Some(vec![p(2, 1)]),
        who: TriggerWho::One(ada),
        remind: Some("${self.name} is not read".into()),
        label: Some("the spot".into()),
        ..NewTrigger::default()
    });
    assert!(matches!(
        g.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let version = g.world().maps.get(&hall).unwrap().version;
    assert_eq!(version, 0, "players read the version");
    walk(&mut g, "bob", &[p(2, 4), p(2, 3), p(2, 2), p(2, 1)]);
    assert!(notes(&g).is_empty(), "it is for Ada");
    place(&mut g, "bob", p(1, 5));
    walk(&mut g, "ada", &[p(2, 1)]);
    assert_eq!(notes(&g), ["${self.name} is not read"]);

    for (wrong, says) in [
        (
            NewTrigger {
                on: "enter".into(),
                remind: Some("x".into()),
                ..NewTrigger::default()
            },
            "give `cells`",
        ),
        (
            NewTrigger {
                on: "enter".into(),
                cells: Some(vec![p(99, 1)]),
                remind: Some("x".into()),
                ..NewTrigger::default()
            },
            "is not on this map",
        ),
        (
            NewTrigger {
                on: "enter".into(),
                cells: Some(vec![p(1, 1)]),
                ..NewTrigger::default()
            },
            "needs a note",
        ),
        (
            NewTrigger {
                on: "sees".into(),
                target: Some(ada),
                remind: Some("x".into()),
                ..NewTrigger::default()
            },
            "`sees` needs `fog`",
        ),
        (
            NewTrigger {
                on: "landed".into(),
                remind: Some("x".into()),
                ..NewTrigger::default()
            },
            "`on` is",
        ),
    ] {
        let outcome = g.edit(add(wrong), None).unwrap();
        let text = format!("{outcome:?}");
        assert!(text.contains(says), "{text}");
    }
}

#[test]
fn everything_of_a_trigger_is_for_the_gm_alone() {
    let mut g = game(WELL);
    let hall = id(&g, "hall");
    let player = Viewer::player(Some(id(&g, "ada")));
    let before = g.summary_as(player);
    let edit = Edit::Trigger {
        map: hall,
        change: TriggerChange::Set {
            id: 1,
            enabled: None,
            remind: Some("Changed".into()),
            stop: None,
            label: None,
            who: None,
            on: None,
            repeat: None,
            does: None,
        },
    };
    g.edit(edit, None).unwrap();
    let after = g.summary_as(player);
    assert_eq!(before.last_entry, after.last_entry);
    assert_eq!(before.tick, after.tick);
    assert!(g.summary_as(Viewer::gm(None)).tick > after.tick);
    for entry in g.timeline().unwrap().iter().rev().take(2) {
        assert!(entry.kind.for_gm_alone(), "{entry:?}");
    }
    walk(&mut g, "ada", &along(2..=3, 1));
    let log = g.event_log_since_restart_for(player).join("\n");
    assert!(!log.contains("Changed"), "{log}");
}

const SEEN: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  space {
    unit  = "foot"
    units = "feet"
  }
}

event "alarm" {}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "SCARED" {
    type    = number
    default = 0
  }
}

rule "scare" {
  on         = alarm
  applies_to = being
  effect "change" {
    attribute = self.SCARED
    by        = 1
  }
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = 100
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

scenario "t" {
  name               = "T"
  version            = "0.1.0"
  system             = s
  min_system_version = "0.1.0"
  players            = [ada]
  gm                 = "manual"
}

map "hall" {
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 12
  rows    = 6
  scale   = 5
  fog     = "sight"

  wall {
    points = [point(6, 0), point(6, 5)]
  }
  trigger "spotted" {
    on     = "sees"
    target = entity.idol
    remind = "${trigger.entity.name} sees the idol."
    effect "emit" {
      event  = alarm
      target = trigger.entity
    }
  }
}

entity "ada" {
  type     = being
  name     = "Ada"
  location = hall
  at       = point(1, 1)
}

entity "idol" {
  type     = being
  name     = "Idol"
  location = hall
  at       = point(9, 1)
}
"##;

#[test]
fn sees_fires_once_it_is_seen_in_a_pass_of_that_tick() {
    let mut g = world(SEEN, 1);
    let ada = id(&g, "ada");
    walk(&mut g, "ada", &[p(2, 1)]);
    assert!(notes(&g).is_empty(), "the wall hides it");
    walk(&mut g, "ada", &[p(3, 2), p(4, 3), p(5, 4), p(6, 5)]);
    assert_eq!(notes(&g), ["Ada sees the idol."]);
    assert_eq!(
        g.attribute(ada, "SCARED").unwrap(),
        Value::Number(Decimal::from_int(1).unwrap()),
        "its effects ran in that tick"
    );
    assert_eq!(
        g.world().reminders[0].title,
        "Ada sees Idol.",
        "{:?}",
        g.world().reminders
    );
}

fn with_scenario(system: &str, text: &str) -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("g.charmrpg", &format!("{system}{text}"))], true)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

#[test]
fn a_chapter_switches_off_a_trigger_whose_effect_reads_what_has_gone() {
    let keeps = format!("{TRAP}{WELL}");
    let mut g = Game::create_seeded(
        with_scenario(SYSTEM, &scenario(&keeps)),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        7,
    )
    .unwrap();
    // The next chapter has no event for the trap to send.
    let less = SYSTEM
        .replace(
            r#"rule "hurt_it" {
  on         = hurt
  applies_to = being
  effect "change" {
    attribute = self.LIF
    by        = -1
  }
}
"#,
            "",
        )
        .replace("event \"hurt\" {}\n", "");
    let next = with_scenario(&less, &scenario(""));
    let report = g.check_scenario(next.clone());
    assert!(
        report.gone.iter().any(|g| g.contains("darts")),
        "the preview says so: {:?}",
        report.gone
    );
    assert!(
        !report.gone.iter().any(|g| g.contains("ghost")),
        "a note stays"
    );
    g.start_scenario(next).unwrap();
    let hall = id(&g, "hall");
    let list = g.triggers_on(hall).unwrap();
    let by_name = |n: &str| list.iter().find(|t| t.name == n).unwrap();
    assert!(!by_name("darts").enabled);
    assert!(by_name("ghost").enabled, "reminders always carry on");
    walk(&mut g, "ada", &along(2..=3, 1));
    assert_eq!(notes(&g).len(), 1);
}

#[test]
fn an_id_is_kept_for_an_entity_with_no_key() {
    let mut g = game("");
    let hall = id(&g, "hall");
    let made = Edit::Create {
        description: None,
        key: None,
        name: "Idol".into(),
        entity_type: Some("being".into()),
        definition: None,
        location: Some(hall),
        holder: None,
        values: BTreeMap::new(),
    };
    g.edit(made, None).unwrap();
    let idol: EntityId = g.world().entities.last().unwrap().id;
    // What waits in the tray is not there to be poked.
    let place = Edit::Place {
        entity: idol,
        map: None,
        at: Point::whole(2, 2).unwrap(),
        facing: None,
    };
    g.edit(place, None).unwrap();
    let edit = Edit::Trigger {
        map: hall,
        change: TriggerChange::Add(Box::new(NewTrigger {
            on: "action".into(),
            target: Some(idol),
            remind: Some("Touched".into()),
            ..NewTrigger::default()
        })),
    };
    g.edit(edit, None).unwrap();
    let inputs = BTreeMap::from([("target".to_string(), Input::Entity(idol))]);
    let ada = id(&g, "ada");
    let outcome = g
        .submit_as(Some(ada), "poke", &inputs, Answerer::Player)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(notes(&g), ["Touched"]);
}

fn snare(bite: i64) -> TriggerDoes {
    TriggerDoes::Event {
        event: "snared".into(),
        args: BTreeMap::from([
            ("name".to_string(), Value::String("A noose".into())),
            ("bite".to_string(), Value::whole(bite)),
        ]),
    }
}

fn add(g: &mut Game<MemoryStorage>, new: NewTrigger) -> Outcome {
    let hall = id(g, "hall");
    let edit = Edit::Trigger {
        map: hall,
        change: TriggerChange::Add(Box::new(new)),
    };
    g.edit(edit, None).unwrap()
}

fn on_the_well(who: TriggerWho, does: Option<TriggerDoes>) -> NewTrigger {
    NewTrigger {
        on: "enter".into(),
        region: Some("well".into()),
        who,
        does,
        ..NewTrigger::default()
    }
}

fn life(g: &Game<MemoryStorage>, who: &str) -> Value {
    g.attribute(id(g, who), "LIF").unwrap()
}

/// Any being is anyone of that type, whoever plays it: the guard, whom no
/// seat plays, sets it off, as Any character, those in seats, does not
/// let it.
#[test]
fn anyone_of_a_kind_sets_off_a_trap_made_on_the_page_and_any_character_only_a_seat() {
    for (who, bitten) in [
        (TriggerWho::Type("being".into()), 8),
        (TriggerWho::Seats, 10),
    ] {
        let mut g = game("");
        let added = add(&mut g, on_the_well(who.clone(), Some(snare(2))));
        assert!(matches!(added, Outcome::Accepted { .. }), "{added:?}");
        walk(
            &mut g,
            "guard",
            &along(4..=8, 1).into_iter().rev().collect::<Vec<_>>(),
        );
        assert_eq!(life(&g, "guard"), Value::whole(bitten), "{who:?}");
    }
    // Ada is in a seat, so Any character is hers to set off
    let mut g = game("");
    add(&mut g, on_the_well(TriggerWho::Seats, Some(snare(3))));
    walk(&mut g, "ada", &along(2..=3, 1));
    assert_eq!(life(&g, "ada"), Value::whole(7));
    assert!(notes(&g).is_empty(), "a trap with no note is a trap");
}

/// A value of the wrong type, not among the options, or missing, is
/// refused, saying which, and so is anything the game does not have.
#[test]
fn what_a_trigger_made_on_the_page_does_is_checked_as_it_is_added() {
    let mut g = game("");
    let ada = id(&g, "ada");
    let with = |args: &[(&str, Value)]| TriggerDoes::Event {
        event: "snared".into(),
        args: args
            .iter()
            .map(|(n, v)| (n.to_string(), v.clone()))
            .collect(),
    };
    let noose = ("name", Value::String("A noose".into()));
    for (does, who, says) in [
        (
            with(&[noose.clone(), ("bite", Value::String("two".into()))]),
            TriggerWho::Seats,
            "Bite is a number",
        ),
        (
            with(&[noose.clone(), ("bite", Value::whole(5))]),
            TriggerWho::Seats,
            "Bite must be one of 1, 2, 3",
        ),
        (
            with(&[("bite", Value::whole(1))]),
            TriggerWho::Seats,
            "What it is needs a value",
        ),
        (
            with(&[noose.clone(), ("teeth", Value::whole(1))]),
            TriggerWho::Seats,
            "has no value `teeth`",
        ),
        (
            TriggerDoes::Event {
                event: "hurt".into(),
                args: BTreeMap::new(),
            },
            TriggerWho::Seats,
            "the game gives it no `label`",
        ),
        (
            TriggerDoes::Event {
                event: "nope".into(),
                args: BTreeMap::new(),
            },
            TriggerWho::Seats,
            "no event `nope`",
        ),
        (
            TriggerDoes::Move(ada),
            TriggerWho::Seats,
            "Ada holds no map",
        ),
        (
            TriggerDoes::Encounter("brawl".into()),
            TriggerWho::Seats,
            "no encounter `brawl`",
        ),
        (
            snare(1),
            TriggerWho::Type("dragon".into()),
            "no entity type `dragon`",
        ),
    ] {
        let outcome = add(&mut g, on_the_well(who, Some(does)));
        let text = format!("{outcome:?}");
        assert!(text.contains(says), "{says}: {text}");
    }
    let hall = id(&g, "hall");
    assert!(g.world().maps.get(&hall).unwrap().def.triggers.is_empty());
}

/// A GM's drag sets off no trap, made on the page or written, but leaves
/// its note.
#[test]
fn a_drag_sets_off_no_trap_made_on_the_page_but_leaves_its_note() {
    let mut g = game("");
    add(
        &mut g,
        NewTrigger {
            remind: Some("Mind the noose".into()),
            ..on_the_well(TriggerWho::Seats, Some(snare(3)))
        },
    );
    place(&mut g, "ada", p(3, 1));
    assert_eq!(notes(&g), ["Mind the noose"]);
    assert_eq!(life(&g, "ada"), Value::whole(10), "nothing bit");
}

/// The list says what a trigger does and who sets it off, in Add a
/// trigger's words, and gives back its choices for Edit, which changes
/// them; a trigger written in the text is not the page's to change so.
/// A `who` written in the text is said as that text, not as "Written".
#[test]
fn a_who_written_by_hand_is_listed_as_its_condition() {
    let g = game(
        r#"
  trigger "loud" {
    where  = region.well
    on     = "enter"
    who    = !each.SNEAKING
    remind = "heard"
  }
"#,
    );
    let list = g.triggers_on(id(&g, "hall")).unwrap();
    let loud = list.iter().find(|t| t.name == "loud").unwrap();
    assert_eq!(loud.who, "Written by hand: !each.SNEAKING");
    assert!(loud.written);
}

#[test]
fn a_trigger_made_on_the_page_is_listed_in_words_and_edited_by_its_choices() {
    let mut g = game(TRAP);
    let hall = id(&g, "hall");
    add(
        &mut g,
        on_the_well(TriggerWho::Type("being".into()), Some(snare(2))),
    );
    let list = g.triggers_on(hall).unwrap();
    let made = list.last().unwrap();
    assert_eq!(made.who, "Any being");
    assert_eq!(made.does.as_deref(), Some("A snare: A noose (Bite 2)"));
    assert!(!made.written);
    let chosen = serde_json::to_value(made.chosen.as_ref().unwrap()).unwrap();
    assert_eq!(
        chosen,
        serde_json::json!({
            "who": {"kind": "entity_type", "entity_type": "being"},
            "does": {"kind": "event", "event": "snared", "args": {
                "name": {"String": "A noose"}, "bite": {"Number": "2"}
            }}
        })
    );
    let darts = list.iter().find(|t| t.name == "darts").unwrap();
    assert_eq!(darts.does.as_deref(), Some("Sends hurt"));
    assert!(darts.written);
    assert!(darts.chosen.is_none());

    let set = |id: u64, who, does| Edit::Trigger {
        map: hall,
        change: TriggerChange::Set {
            id,
            enabled: None,
            remind: None,
            stop: None,
            label: None,
            who,
            on: Some("leave".into()),
            repeat: Some("each".into()),
            does,
        },
    };
    let changed = g
        .edit(
            set(
                made.id,
                Some(TriggerWho::Seats),
                Some(Some(TriggerDoes::Event {
                    event: "snared".into(),
                    args: BTreeMap::from([
                        ("name".to_string(), Value::String("A bell".into())),
                        ("loud".to_string(), Value::Bool(true)),
                    ]),
                })),
            ),
            None,
        )
        .unwrap();
    assert!(matches!(changed, Outcome::Accepted { .. }), "{changed:?}");
    let list = g.triggers_on(hall).unwrap();
    let made = list.last().unwrap();
    assert_eq!(made.who, "Any character");
    assert_eq!(made.on, charming_rpg_engine::TriggerKind::Leave);
    assert_eq!(made.repeat, "each");
    assert_eq!(
        made.does.as_deref(),
        Some("A snare: A bell (Bite 1, loud)"),
        "a default is said too"
    );
    // Nothing left to do but nothing: a trigger needs something
    let none = g.edit(set(made.id, None, Some(None)), None).unwrap();
    assert!(format!("{none:?}").contains("needs a note"), "{none:?}");
    let written = g.edit(set(darts.id, None, None), None).unwrap();
    assert!(
        format!("{written:?}").contains("written in the text"),
        "{written:?}"
    );
}

/// Take its maps writes each trigger made on the page as the block a
/// scenario would hold, which loads clean and does what was made: a value
/// left at its default is not written, and one chosen is named by its
/// key. One for something with no key is left out, saying so.
#[test]
fn a_trigger_made_on_the_page_is_taken_to_the_design_as_its_block() {
    let mut g = game("");
    let hall = id(&g, "hall");
    let ada = id(&g, "ada");
    let snared = TriggerDoes::Event {
        event: "snared".into(),
        args: BTreeMap::from([
            ("name".to_string(), Value::String("A \"noose\"".into())),
            ("bite".to_string(), Value::whole(1)),
            ("loud".to_string(), Value::Bool(true)),
        ]),
    };
    for new in [
        NewTrigger {
            label: Some("The noose".into()),
            ..on_the_well(TriggerWho::Type("being".into()), Some(snared))
        },
        NewTrigger {
            on: "stop".into(),
            repeat: Some("each".into()),
            remind: Some("Through the door".into()),
            ..on_the_well(TriggerWho::One(ada), Some(TriggerDoes::Move(hall)))
        },
    ] {
        let added = add(&mut g, new);
        assert!(matches!(added, Outcome::Accepted { .. }), "{added:?}");
    }
    let made = g.world().entities.len();
    g.edit(
        Edit::Create {
            description: None,
            key: None,
            name: "Idol".into(),
            entity_type: Some("being".into()),
            definition: None,
            location: Some(hall),
            holder: None,
            values: BTreeMap::new(),
        },
        None,
    )
    .unwrap();
    let idol = g.world().entities[made].id;
    add(&mut g, on_the_well(TriggerWho::One(idol), Some(snare(2))));

    let (hcl, left) = g.map_hcl_taken(hall).unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].contains("no name in the scenario"), "{left:?}");
    for written in [
        "who   = is_a(each, entity_type.being)",
        "        name = \"A \\\"noose\\\"\"\n        loud = true\n",
        "who    = each == entity.ada",
        "to     = entity.hall",
    ] {
        assert!(hcl.contains(written), "{written} in {hcl}");
    }
    assert!(!hcl.contains("bite"), "a default is not written: {hcl}");

    // The block loads clean, and does what was made
    let whole = scenario("");
    let start = whole.find("map \"hall\"").unwrap();
    let end = whole.find("entity \"ada\"").unwrap();
    let text = format!("{SYSTEM}{}{hcl}\n{}", &whole[..start], &whole[end..]);
    let loaded = charming_rpg_dsl::load_sources(&[("g.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}\n{hcl}", f.render()));
    let taken = &loaded.entities.iter().find(|e| e.key == "hall").unwrap();
    let taken = &taken.map.as_ref().unwrap().triggers;
    let held = &g.world().maps.get(&hall).unwrap().def.triggers;
    let does = |t: &charming_rpg_dsl::model::TriggerDef| {
        let does = charming_rpg_dsl::chosen::Does::of(&t.effects)
            .unwrap()
            .unwrap();
        does.hcl("", |_, _| false)
    };
    assert_eq!(taken.len(), 2);
    assert_eq!(
        does(&taken[0]),
        does(&held[0]).replace("    bite = 1\n", "")
    );
    assert_eq!(does(&taken[1]), does(&held[1]));
    assert_eq!(
        taken[0]
            .who
            .as_ref()
            .map(|w| charming_rpg_dsl::chosen::type_of_who(w).map(str::to_string)),
        Some(Some("being".to_string()))
    );
    assert_eq!(taken[1].on, held[1].on);
    assert_eq!(taken[1].repeat, held[1].repeat);
}

/// A trigger with no label is named to the GM in words, not by its id.
#[test]
fn a_trigger_with_no_label_is_named_in_words_not_by_its_id() {
    let mut g = game(&TRAP.replace("\"darts\"", "\"into_the_temple\""));
    place(&mut g, "ada", p(3, 1));
    let said = notes(&g);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("Into the temple was not set off"),
        "{said:?}"
    );
    assert!(!said[0].contains('_'), "{said:?}");
}

/// Who offers only what stands on a cell itself, not a background, a skill
/// or an item a creature holds, and starts at the type above them all.
#[test]
fn who_offers_only_kinds_which_stand_on_a_cell() {
    let extra = r##"
entity_type "background" {}
entity_type "gem" {}
entity_type "beast" {
  extends = being
}
"##;
    let held = r##"
entity "farmhand" {
  type     = background
  name     = "Farmhand"
  location = ada
}
entity "ruby" {
  type     = gem
  name     = "Ruby"
  location = ada
}
entity "wolf" {
  type     = beast
  name     = "Wolf"
  location = hall
  at       = point(5, 5)
}
"##;
    let g = world(&format!("{SYSTEM}{extra}{}{held}", scenario("")), 7);
    let offers = g.trigger_offers();
    let kinds: Vec<&str> = offers
        .kinds
        .iter()
        .map(|k| k.entity_type.as_str())
        .collect();
    assert_eq!(kinds, ["being", "beast"]);
    assert_eq!(offers.anyone.as_deref(), Some("being"));
    assert_eq!(offers.kinds[0].label, "Any being");
}

/// Who offers a game's `character` kind beside those in seats, which it
/// does not call by the same words, and says each kind by its own label.
#[test]
fn who_offers_a_character_kind_beside_those_in_seats_and_each_by_its_own_label() {
    let extra = r##"
entity_type "character" {
  extends = being
}
entity_type "monster" {
  label   = "Bog foe"
  extends = being
}
"##;
    let held = r##"
entity "hero" {
  type     = character
  name     = "Hero"
  location = hall
  at       = point(4, 5)
}
entity "wolf" {
  type     = monster
  name     = "Wolf"
  location = hall
  at       = point(5, 5)
}
"##;
    let mut g = world(&format!("{SYSTEM}{extra}{}{held}", scenario("")), 7);
    let offers = g.trigger_offers();
    let said: Vec<(&str, &str)> = offers
        .kinds
        .iter()
        .map(|k| (k.entity_type.as_str(), k.label.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("being", "Any being"),
            ("character", "Any character, seat or not"),
            ("monster", "Any bog foe"),
        ]
    );
    // One made for the kind is told in the same words, apart from the seats'
    let hall = id(&g, "hall");
    for who in [TriggerWho::Seats, TriggerWho::Type("character".into())] {
        let new = NewTrigger {
            on: "leave".into(),
            cells: Some(vec![p(5, 4)]),
            remind: Some("Gone".into()),
            who,
            ..NewTrigger::default()
        };
        let added = add(&mut g, new);
        assert!(matches!(added, Outcome::Accepted { .. }), "{added:?}");
    }
    let list = g.triggers_on(hall).unwrap();
    let told: Vec<&str> = list[list.len() - 2..]
        .iter()
        .map(|t| t.who.as_str())
        .collect();
    assert_eq!(told, ["Any character", "Any character, seat or not"]);
}

/// A trigger made with a label is keyed from it, as a recipe's are, made
/// unique on its map; one with none is `note_` and its number.
#[test]
fn a_trigger_made_with_a_label_is_keyed_from_it() {
    let mut g = game("");
    let hall = id(&g, "hall");
    for (label, remind) in [
        (Some("The Race"), "One"),
        (Some("The Race"), "Two"),
        (None, "Three"),
    ] {
        let new = NewTrigger {
            on: "leave".into(),
            cells: Some(vec![p(5, 4)]),
            label: label.map(Into::into),
            remind: Some(remind.into()),
            ..NewTrigger::default()
        };
        let added = add(&mut g, new);
        assert!(matches!(added, Outcome::Accepted { .. }), "{added:?}");
    }
    let names: Vec<String> = g
        .triggers_on(hall)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["the_race", "the_race_2", "note_3"]);
}

const ESCAPED: &str = r#"
ending "escaped" {
  label      = "Escaped"
  read_aloud = "They climb out of the pit."
}
"#;

/// A trigger made on the page ends the scenario with one of its endings,
/// as `effect "end_scenario"` with `ending` would, which is how an ending
/// is reached where the GM is automatic.
#[test]
fn a_trigger_made_on_the_page_ends_the_scenario_with_an_ending() {
    let mut g = world(
        &format!(
            "{SYSTEM}{}{ESCAPED}",
            scenario("").replace("\"manual\"", "\"auto\"")
        ),
        7,
    );
    // The page offers the endings, by label
    let offers = g.trigger_offers();
    assert_eq!(
        offers
            .endings
            .iter()
            .map(|e| (e.name.as_str(), e.label.as_str()))
            .collect::<Vec<_>>(),
        [("escaped", "Escaped")]
    );
    // One the scenario lacks is refused
    let refused = add(
        &mut g,
        on_the_well(
            TriggerWho::Seats,
            Some(TriggerDoes::EndScenario("nowhere".into())),
        ),
    );
    assert!(
        format!("{refused:?}").contains("no ending `nowhere`"),
        "{refused:?}"
    );
    accepted_edit(add(
        &mut g,
        on_the_well(
            TriggerWho::Seats,
            Some(TriggerDoes::EndScenario("escaped".into())),
        ),
    ));
    // Listed in words, and read back as chosen
    let list = g.triggers_on(id(&g, "hall")).unwrap();
    let made = list.last().unwrap();
    assert_eq!(made.does.as_deref(), Some("Ends the scenario: Escaped"));
    assert!(!made.written);
    let chosen = serde_json::to_value(made.chosen.as_ref().unwrap()).unwrap();
    assert_eq!(
        chosen["does"],
        serde_json::json!({"kind": "end_scenario", "ending": "escaped"})
    );
    // Walked into, it ends with the ending
    assert!(g.ended().is_none());
    walk(&mut g, "ada", &along(2..=3, 1));
    assert!(g.ended().is_some(), "the scenario has ended");
    assert_eq!(g.world().ending.as_deref(), Some("escaped"));
}

fn accepted_edit(outcome: Outcome) {
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

#[test]
fn a_reminder_says_when_in_the_games_units_not_in_its_smallest_alone() {
    // One unit: "Round 4"
    let mut g = game(WELL);
    g.advance_time_sure(4).unwrap();
    walk(&mut g, "ada", &along(2..=5, 1));
    assert_eq!(g.world().reminders[0].when.as_deref(), Some("Round 4"));
    // Larger units: as the header says how long it has been going, not
    // "Round 4366"
    let text = format!("{SYSTEM}{}", scenario(WELL)).replace(
        "    unit   = \"round\"\n",
        "    unit   = \"round\"\n    larger \"watch\" { of = 10 }\n",
    );
    let mut g = world(&text, 7);
    g.advance_time_sure(25).unwrap();
    walk(&mut g, "ada", &along(2..=5, 1));
    assert_eq!(
        g.world().reminders[0].when.as_deref(),
        Some("2 watches and 5 rounds in")
    );
}
