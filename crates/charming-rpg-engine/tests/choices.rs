//! Characters a scenario writes as the choices they were made by, worked out as
//! a world is made (see Characters made by choices in docs/dsl/scenarios.md), in a small game
//! written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Request};
use charming_rpg_engine::edit::{self, AppliedEdit};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::number;

const SYSTEM: &str = r#"
system "burrow" {
  name    = "Burrow"
  version = "2"
}
entity_type "place" {}
entity_type "hero" {
  attribute "DIG" {
    type    = number
    default = 0
    short   = "How well it digs."
  }
  attribute "SNIFF" {
    type    = number
    default = 0
    short   = "How well it smells."
  }
  attribute "ROLLED" {
    type    = list(number)
    default = []
  }
  attribute "LIFE" {
    type    = number
    default = 0
  }
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  slot "calling" {
    holds = calling
  }
  container "pack" {
    holds = gear
  }
}
entity_type "calling" {}
entity_type "gear" {}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "digger" {
  type        = calling
  name        = "Digger"
  description = "Digs."
}
definition "sniffer" {
  type        = calling
  name        = "Sniffer"
  description = "Sniffs."
}
definition "trowel" {
  type        = gear
  name        = "Trowel"
  description = "Small."
}
definition "lamp" {
  type        = gear
  name        = "Lamp"
  description = "Bright."
}
definition "tunnel_sense" {
  type        = knack
  name        = "Tunnel sense"
  description = "Knows the way."
}
definition "deep_nose" {
  type        = knack
  name        = "Deep nose"
  description = "Smells far."
}
panel "sheet" {
  kind  = "attributes"
  title = "Sheet"
}
view "hero_view" {
  subject = viewer
  panels  = [sheet]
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
  step "roll" {
    kind      = "roll"
    label     = "Roll"
    dice      = "1d6"
    times     = 2
    attribute = self.ROLLED
    revisit   = "never"
  }
  step "scores" {
    kind   = "assign"
    label  = "Scores"
    values = self.ROLLED
    min    = 1
    max    = 6
    option "DIG" {}
    option "SNIFF" {}
  }
  step "calling" {
    kind  = "choose"
    label = "Calling"
    from  = calling
    to    = self.calling
    min   = 1
    max   = 1
  }
  step "knack" {
    kind   = "choose"
    label  = "Knack"
    from   = knack
    source = self.calling
    min    = 1
    max    = 1
  }
  step "gear" {
    kind  = "choose"
    label = "Gear"
    from  = gear
    to    = self.pack
    max   = 2
  }
  finish {
    LIFE = 5 + self.DIG
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "calling" {
    kind  = "advance"
    label = "Calling"
    from  = calling
    to    = self.calling
  }
  step "life" {
    kind      = "roll"
    label     = "Life"
    dice      = "1d4"
    attribute = self.GAINED
    revisit   = "never"
  }
  finish {
    LEVEL = self.LEVEL + 1
    LIFE  = self.LIFE + 2
  }
}
"#;

/// A scenario with Pip, written as `pip`, and a second seat for a library
/// character to be brought to.
fn scenario(pip: &str) -> String {
    format!(
        r#"
scenario "warren" {{
  name    = "The Warren"
  version = "1"
  system  = burrow
  players = [pip, spare]
}}
entity "warren" {{
  type = place
  name = "The warren"
}}
{pip}
entity "spare" {{
  type     = hero
  name     = "Spare"
  location = warren
}}
"#
    )
}

const PIP: &str = r#"
entity "pip" {
  location = warren

  choices {
    version = "2"

    step "name" { text = "Pip" }
    step "roll" { rolled = [5, 3] }
    step "scores" { values = { DIG = 5, SNIFF = 3 } }
    step "calling" { chosen = [digger] }
    step "knack" { chosen = [tunnel_sense] }
    step "gear" { chosen = [trowel, lamp] }
  }
}
"#;

fn system_text() -> String {
    // The advancement's roll gives an attribute of its own
    SYSTEM.replace(
        "  attribute \"LEVEL\" {",
        "  attribute \"GAINED\" {\n    type    = number\n    default = 0\n  }\n  attribute \"LEVEL\" {",
    )
}

fn load(pip: &str) -> Result<GameDefinition, String> {
    let system = system_text();
    let scenario = scenario(pip);
    draft::checked(charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", &scenario),
        ],
        true,
    ))
    .map_err(|f| f.render())
}

fn world(pip: &str) -> Game<MemoryStorage> {
    let game = load(pip).unwrap_or_else(|e| panic!("{e}"));
    Game::create_seeded(game, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

fn value(g: &Game<MemoryStorage>, id: EntityId, attribute: &str) -> Value {
    g.world().entity(id).unwrap().stored[attribute].clone()
}

/// What an entity holds in a slot or container, by definition.
fn holding(g: &Game<MemoryStorage>, id: EntityId, holder: &str) -> Vec<String> {
    g.world()
        .held(id, holder)
        .filter_map(|e| e.definition.clone())
        .collect()
}

/// What it has learnt, with the name of what it learnt it from, and
/// whether it is ready.
fn learnt(g: &Game<MemoryStorage>, id: EntityId) -> Vec<(String, String, bool)> {
    g.world()
        .abilities
        .iter()
        .filter(|k| k.holder == id)
        .map(|k| (k.ability.clone(), k.source_name.clone(), k.ready))
        .collect()
}

/// Pip, made in the character maker, as a library would have him.
fn made_by_hand(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 7).unwrap();
    let text = Request::Text { text: "Pip".into() };
    draft::choose(game, &mut d, "name", &text).unwrap();
    // The roll as written, as a table's dice would give it
    d.rolls = draft::from_choices(
        game,
        load(PIP).unwrap().entities[1].choices.as_ref().unwrap(),
    )
    .unwrap()
    .rolls;
    for (id, n) in [("DIG", 5), ("SNIFF", 3)] {
        let r = Request::Value {
            id: id.into(),
            value: number(n),
        };
        draft::choose(game, &mut d, "scores", &r).unwrap();
    }
    for (step, chosen) in [
        ("calling", vec!["digger"]),
        ("knack", vec!["tunnel_sense"]),
        ("gear", vec!["trowel", "lamp"]),
    ] {
        let r = Request::Picked {
            chosen: chosen.into_iter().map(String::from).collect(),
        };
        draft::choose(game, &mut d, step, &r).unwrap_or_else(|e| panic!("{step}: {e}"));
    }
    d
}

#[test]
fn a_character_is_worked_out_from_its_choices_as_the_world_is_made() {
    let g = world(PIP);
    let pip = g.by_key("pip").unwrap();
    let e = g.world().entity(pip).unwrap();
    assert_eq!(e.entity_type, "hero");
    assert_eq!(g.reading().name(pip), "Pip");
    assert_eq!(value(&g, pip, "DIG"), Value::Number(number(5)));
    assert_eq!(value(&g, pip, "SNIFF"), Value::Number(number(3)));
    // `finish`
    assert_eq!(value(&g, pip, "LIFE"), Value::Number(number(10)));
    assert_eq!(holding(&g, pip, "calling"), ["digger"]);
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "lamp"]);
    // Learnt from what it holds in the slot, ready
    assert_eq!(
        learnt(&g, pip),
        [("tunnel_sense".to_string(), "Digger".to_string(), true)]
    );
    // What it holds is keyed by it and its holder, the same each time
    for key in ["pip_calling_1", "pip_pack_1", "pip_pack_2"] {
        assert!(g.by_key(key).is_some(), "{key}");
    }
    // Its choices are kept beside it, as a seated library character's
    assert!(g.seat_choices(pip).is_some());
}

/// The same as a library character made by the same choices and seated,
/// value for value, item for item, ability for ability.
#[test]
fn it_is_the_same_as_a_library_character_seated() {
    let mut g = world(PIP);
    let game = g.definition().clone();
    let made = made_by_hand(&game);
    let finished = draft::finish(&game, &made).unwrap();
    let spare = g.by_key("spare").unwrap();
    g.seat_character(
        spare,
        &finished.name,
        &finished.attributes,
        &finished.items,
        Some(&made),
        &[],
    )
    .unwrap();
    let pip = g.by_key("pip").unwrap();
    for attribute in ["DIG", "SNIFF", "ROLLED", "LIFE", "LEVEL"] {
        assert_eq!(
            value(&g, pip, attribute),
            value(&g, spare, attribute),
            "{attribute}"
        );
    }
    for holder in ["calling", "pack"] {
        assert_eq!(holding(&g, pip, holder), holding(&g, spare, holder));
    }
    assert_eq!(learnt(&g, pip), learnt(&g, spare));
}

/// A value written beside the choices is the scenario's start, and wins.
#[test]
fn a_value_written_beside_the_choices_wins() {
    let g = world(&PIP.replace(
        "  location = warren\n",
        "  location = warren\n  LIFE     = 2\n",
    ));
    let pip = g.by_key("pip").unwrap();
    assert_eq!(value(&g, pip, "LIFE"), Value::Number(number(2)));
    assert_eq!(value(&g, pip, "DIG"), Value::Number(number(5)));
}

/// A slot holds one thing: an item the scenario writes into it for the
/// character gives way to nothing, and what the choices put there goes.
#[test]
fn an_item_written_into_a_slot_wins_over_what_the_choices_put_there() {
    let pip = format!(
        "{}\nentity \"pip_calling\" {{\n  definition = sniffer\n  location   = pip\n  holder     = \"calling\"\n}}\n",
        PIP
    );
    let g = world(&pip);
    let pip = g.by_key("pip").unwrap();
    assert_eq!(holding(&g, pip, "calling"), ["sniffer"]);
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "lamp"]);
}

#[test]
fn levels_are_gained_in_order() {
    let levelled = PIP.replace(
        "    step \"gear\" { chosen = [trowel, lamp] }\n",
        "    step \"gear\" { chosen = [trowel, lamp] }\n\n    level {\n      step \"calling\" { chosen = [digger] }\n      step \"life\" { rolled = [3] }\n    }\n    level {\n      step \"calling\" { chosen = [digger] }\n      step \"life\" { rolled = [1] }\n    }\n",
    );
    let g = world(&levelled);
    let pip = g.by_key("pip").unwrap();
    assert_eq!(value(&g, pip, "LEVEL"), Value::Number(number(3)));
    assert_eq!(value(&g, pip, "LIFE"), Value::Number(number(14)));
    // The last level's roll
    assert_eq!(value(&g, pip, "GAINED"), Value::Number(number(1)));
    assert_eq!(holding(&g, pip, "calling"), ["digger"]);
    let kept = g.seat_choices(pip).unwrap();
    assert_eq!(kept.made_from.levels.len(), 2);
}

/// A draft made from the choices has been through every step, Review too,
/// as an edit of a finished character has, so the character maker opens it
/// at Review (a fifth edition scenario's play-test in the workshop).
#[test]
fn a_draft_from_the_choices_has_reached_review() {
    let game = load(PIP).unwrap();
    let made = draft::from_choices(&game, game.entities[1].choices.as_ref().unwrap()).unwrap();
    assert!(
        made.reached.iter().any(|r| r == "review"),
        "{:?}",
        made.reached
    );
    let view = draft::view(&game, &made).unwrap();
    assert!(view.steps.iter().all(|s| s.reached));
}

/// What is wrong is said at the step, in the game's words, every problem
/// at once.
#[test]
fn what_is_wrong_is_said_at_its_step() {
    let wrong = PIP
        .replace("{ DIG = 5, SNIFF = 3 }", "{ DIG = 5 }")
        .replace("chosen = [trowel, lamp]", "chosen = [trowel, lamp, spade]")
        .replace("step \"calling\" {", "step \"caling\" {");
    let err = load(&wrong).unwrap_err();
    assert!(
        err.contains("chooses for a step `caling`, which making it has not"),
        "{err}"
    );
    assert!(err.contains("did you mean `calling`?"), "{err}");
    let wrong = PIP.replace("{ DIG = 5, SNIFF = 3 }", "{ DIG = 5 }");
    let err = load(&wrong).unwrap_err();
    assert!(err.contains("`pip`'s Scores"), "{err}");
    assert!(err.contains("scenario.charmrpg:"), "{err}");
}

#[test]
fn the_type_is_the_one_the_process_makes() {
    let err = load(&PIP.replace(
        "  location = warren\n",
        "  type     = place\n  location = warren\n",
    ))
    .unwrap_err();
    assert!(
        err.contains("entity `pip` is of type `place`, but its `choices` make a `hero`"),
        "{err}"
    );
}

/// Choices made by an older version are worked out by the one loaded, as
/// a draft begun under it is: only what no longer holds is wrong.
#[test]
fn choices_made_by_an_older_version_are_worked_out_by_this_one() {
    let g = world(&PIP.replace("version = \"2\"", "version = \"1\""));
    let pip = g.by_key("pip").unwrap();
    assert_eq!(value(&g, pip, "LIFE"), Value::Number(number(10)));
}

/// A world made again from its definition, as a restart is, does not work
/// the choices out twice.
#[test]
fn worked_out_once() {
    let mut game = load(PIP).unwrap();
    draft::work_out_choices(&mut game).unwrap();
    let n = game.entities.len();
    draft::work_out_choices(&mut game).unwrap();
    assert_eq!(game.entities.len(), n);
    let g =
        Game::create_seeded(game, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let pip = g.by_key("pip").unwrap();
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "lamp"]);
}

/// A draft written as a `choices` block, as the workshop writes one, loads
/// as the character it was: the text is the draft.
#[test]
fn a_draft_written_out_is_the_same_character() {
    let game = load(PIP).unwrap();
    let mut made = made_by_hand(&game);
    // Rolled in the character maker, so the dice are kept in a comment
    let mut rolled = draft::new_draft(&game, 3).unwrap();
    draft::roll(&game, &mut rolled, "roll", false).unwrap();
    made.rolls = rolled.rolls.clone();
    let totals = &made.rolls["roll"].each;
    let (a, b) = (totals[0].total, totals[1].total);
    made.choices.insert(
        "scores".into(),
        draft::Choice::Values(
            [("DIG".to_string(), Some(a)), ("SNIFF".to_string(), Some(b))]
                .into_iter()
                .collect(),
        ),
    );
    let written = draft::entity_hcl(&game, "pip", Some("warren"), &made).unwrap();
    assert!(written.contains("    # 1d6: "), "{written}");
    assert!(
        written.contains("    step \"gear\" { chosen = [trowel, lamp] }\n"),
        "{written}"
    );
    let g = world(&written);
    let pip = g.by_key("pip").unwrap();
    assert_eq!(value(&g, pip, "DIG"), Value::Number(a));
    assert_eq!(value(&g, pip, "SNIFF"), Value::Number(b));
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "lamp"]);
    let kept = &g.seat_choices(pip).unwrap().made_from;
    assert_eq!(kept.choices, made.choices);
}

/// What a game with a kind of ability some only ready adds to the game above.
const CHARMS: &str = r#"
entity_type "charm" {
  ability {
    holder = hero
    label  = "Charms"
    ready {
      label = "Held"
      limit = 2
    }
  }
}
definition "luck" {
  type = charm
  name = "Luck"
}
definition "grace" {
  type = charm
  name = "Grace"
}
action "hold" {
  label = "Hold ${input.charm.name}"
  actor = hero
  input "charm" {
    options = [for c in abilities(self, entity_type.charm) : c if !contains(ready_abilities(self), c)]
  }
  effect "prepare" {
    ability = input.charm
  }
}
"#;

/// A character written with its choices is taught a charm ready, and one
/// known and not ready, as `learn` leaves one in play: the second stays so,
/// with room for it, until it is prepared (see Characters made by choices in
/// docs/dsl/scenarios.md).
#[test]
fn an_ability_taught_learnt_beside_the_choices_is_not_ready_until_it_is_prepared() {
    let system = format!("{}{CHARMS}", system_text());
    let pip = PIP.replace(
        "  location = warren\n",
        "  location = warren\n  abilities        = [luck]\n  abilities_learnt = [grace]\n",
    );
    let scenario = scenario(&pip);
    let game = draft::checked(charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", system.as_str()),
            ("scenario.charmrpg", scenario.as_str()),
        ],
        true,
    ))
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut g =
        Game::create_seeded(game, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let pip = g.by_key("pip").unwrap();
    let ready = |g: &Game<MemoryStorage>| -> Vec<(String, bool)> {
        learnt(g, pip)
            .into_iter()
            .filter(|(a, ..)| a == "luck" || a == "grace")
            .map(|(a, _, ready)| (a, ready))
            .collect()
    };
    // The two are known, and only the one taught as ready is
    assert_eq!(
        ready(&g),
        [("luck".to_string(), true), ("grace".to_string(), false)]
    );
    // What its choices learnt is as it was
    assert!(learnt(&g, pip).contains(&("tunnel_sense".to_string(), "Digger".to_string(), true)));
    support::act_on(&mut g, "hold", "Hold Grace");
    assert_eq!(
        ready(&g),
        [("luck".to_string(), true), ("grace".to_string(), true)]
    );
}

/// Pip with what the GM gave him beside his choices (see Given by the GM, in
/// For a design in docs/page/making-a-character.md): a Sniff of 6, where his choices give 3, and a
/// second trowel no choice gave.
fn given_pip() -> String {
    format!(
        "{}\nentity \"pip_trowel\" {{\n  definition = trowel\n  location   = pip\n  holder     = \"pack\"\n}}\n",
        PIP.replace(
            "  location = warren\n",
            "  location = warren\n  SNIFF    = 6\n"
        )
    )
}

/// `edit` applied to Pip's seat in play, as the API applies an edit or a
/// level of a seated character: worked out on him as he is now.
fn apply(g: &mut Game<MemoryStorage>, pip: EntityId, edit: &Draft) {
    let game = g.definition().clone();
    let change = edit::change(&game, edit, &g.current_character(pip)).unwrap();
    assert!(change.problems.is_empty(), "{:?}", change.problems);
    let applied = AppliedEdit {
        at: 0,
        world: Some("warren".into()),
        change,
    };
    let outcome = g
        .apply_character_edit(
            pip,
            "Pip edited".into(),
            applied,
            edit::made_from(edit),
            &edit::rolled(edit),
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

/// A seat made from choices gains a level and is edited in play, as a library
/// character's is (Where a character's choices live in docs/engine/characters.md), and keeps
/// what the GM gave it beside them: a value neither changes, and an item no
/// choice gave.
#[test]
fn a_seat_made_from_choices_is_levelled_and_edited_in_play_keeping_what_the_gm_gave() {
    let mut g = world(&given_pip());
    let game = g.definition().clone();
    let pip = g.by_key("pip").unwrap();
    assert_eq!(value(&g, pip, "SNIFF"), Value::Number(number(6)));
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "lamp", "trowel"]);
    // In play, he is down to 4 Life
    let wounded = Edit::Set {
        entity: pip,
        attribute: "LIFE".into(),
        value: Value::Number(number(4)),
    };
    g.edit(wounded, None).unwrap();

    // A level
    let made = g.seat_choices(pip).unwrap().made_from.clone();
    let mut level = edit::start_level(&game, &made, "pip", "Pip", None).unwrap();
    let digger = Request::Picked {
        chosen: vec!["digger".into()],
    };
    draft::choose(&game, &mut level, "calling", &digger).unwrap();
    draft::roll(&game, &mut level, "life", false).unwrap();
    apply(&mut g, pip, &level);
    assert_eq!(value(&g, pip, "LEVEL"), Value::Number(number(2)));
    // Its 2 from 4: wounds are kept, as they are for a library character
    assert_eq!(value(&g, pip, "LIFE"), Value::Number(number(6)));
    assert_eq!(value(&g, pip, "SNIFF"), Value::Number(number(6)));
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "lamp", "trowel"]);
    assert_eq!(g.seat_choices(pip).unwrap().made_from.levels.len(), 1);

    // An edit of a choice made at creation: the lamp left behind
    let made = g.seat_choices(pip).unwrap().made_from.clone();
    let mut changed = edit::start(&game, &made, "pip", "Pip", None);
    let trowel = Request::Picked {
        chosen: vec!["trowel".into()],
    };
    draft::choose(&game, &mut changed, "gear", &trowel).unwrap();
    apply(&mut g, pip, &changed);
    assert_eq!(holding(&g, pip, "pack"), ["trowel", "trowel"]);
    assert_eq!(value(&g, pip, "SNIFF"), Value::Number(number(6)));
    assert_eq!(value(&g, pip, "LEVEL"), Value::Number(number(2)));
}
