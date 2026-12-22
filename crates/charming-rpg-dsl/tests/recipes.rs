//! A game system's recipes: loaded, checked by answering them with
//! stand-ins, and answered (see Recipes in docs/dsl/recipes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{AskKind, AttrType, GameDefinition, RecipeValue};
use charming_rpg_dsl::recipe::{Answer, Taken, make};

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "us"
  }
  attribute "LIF" {
    type    = number
    default = 3
  }
}
entity_type "door" {
  attribute "LOCK_DC" {
    type    = number
    default = 10
  }
  barrier {
    stops = ["move"]
  }
}
definition "wolf" {
  type = being
  name = "Wolf"
}
event "pit" {
  label = "A pit"
  param "name" {
    type  = string
    label = "What it is"
  }
  param "dc" {
    type    = number
    default = 10
    label   = "DC"
  }
}
"##;

const RECIPE: &str = r##"
recipe "trap" {
  label = "A trap"
  help  = "A pit, on whoever steps there."

  ask "name" {
    type  = string
    label = "What it is"
  }
  ask "where" {
    type  = area
    label = "Where it is"
  }
  ask "dc" {
    type    = number
    label   = "DC"
    default = 15
  }
  ask "kind" {
    type    = string
    label   = "Damage"
    options = ["fire", "cold"]
    default = "fire"
  }

  make "trigger" {
    in    = ask.where.map
    label = ask.name
    where = ask.where
    on    = "enter"
    who   = is_a(each, entity_type.being)

    effect "emit" {
      event  = pit
      target = trigger.entity
      args {
        name = ask.name
        dc   = ask.dc
      }
    }
  }
}

recipe "someone" {
  label = "Someone to meet"

  ask "name" {
    type  = string
    label = "Name"
  }
  ask "who" {
    type  = definition(being)
    label = "Who they are"
  }
  ask "at" {
    type  = point
    label = "Where they stand"
  }
  ask "side" {
    type    = string
    default = "us"
  }

  make "entity" {
    definition = ask.who
    name       = ask.name
    location   = ask.at.map
    at         = ask.at
    SIDE       = ask.side
  }
  make "trigger" {
    in     = ask.at.map
    where  = circle(ask.at, 2)
    on     = "enter"
    remind = "Here is ${ask.name}."
  }
}

recipe "door" {
  label = "A locked door"

  ask "name" {
    type = string
  }
  ask "line" {
    type = line
  }
  ask "dc" {
    type    = number
    default = 12
  }
  ask "guard" {
    type  = being
    label = "Who guards it"
  }
  ask "to" {
    type  = place
    label = "Where it leads"
  }
  ask "open" {
    type    = bool
    default = false
  }

  make "entity" {
    type     = door
    name     = ask.name
    location = ask.to
    at       = ask.line
    LOCK_DC  = ask.dc
  }
}
"##;

const SCENARIO: &str = r##"
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
map "yard" {
  type    = place
  name    = "Yard"
  grid    = "square"
  columns = 20
  rows    = 14
  scale   = 5
}
entity "hero" {
  type     = being
  location = yard
  at       = point(1, 1)
}
"##;

fn load(system_extra: &str) -> Result<GameDefinition, String> {
    let system = format!("{SYSTEM}{system_extra}");
    load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", SCENARIO),
        ],
        true,
    )
    .map_err(|f| f.render())
}

fn errors(recipes: &str) -> String {
    load(recipes).err().unwrap_or_default()
}

#[test]
fn recipes_with_every_kind_of_ask_load() {
    let game = load(RECIPE).unwrap_or_else(|e| panic!("{e}"));
    let names: Vec<&str> = game.recipes.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["trap", "someone", "door"]);
    let trap = &game.recipes[0];
    assert_eq!(trap.label, "A trap");
    assert_eq!(trap.help.as_deref(), Some("A pit, on whoever steps there."));
    assert_eq!(trap.asks.len(), 4);
    assert_eq!(trap.asks[1].kind, AskKind::Area);
    assert!(!trap.asks[1].visible);
    assert_eq!(trap.asks[2].default, Some(RecipeValue::Number("15".into())));
    assert_eq!(
        trap.asks[3].options,
        [
            RecipeValue::Text("fire".into()),
            RecipeValue::Text("cold".into())
        ]
    );
    assert_eq!(trap.makes[0].kind, "trigger");
    assert_eq!(trap.makes[0].into.as_deref(), Some("where"));
    assert!(trap.makes[0].text.starts_with("make \"trigger\""));
    let someone = &game.recipes[1];
    assert_eq!(
        someone.asks[1].kind,
        AskKind::Value(AttrType::Definition(Some("being".into())))
    );
    assert_eq!(someone.asks[2].kind, AskKind::Value(AttrType::Point));
    let door = &game.recipes[2];
    assert_eq!(door.asks[1].kind, AskKind::Line);
    assert_eq!(
        door.asks[3].kind,
        AskKind::Value(AttrType::Entity("being".into()))
    );
    assert_eq!(door.asks[4].kind, AskKind::Place);
}

#[test]
fn the_stand_ins_checks_use_are_not_left_in_the_game() {
    let game = load(RECIPE).unwrap();
    let keys: Vec<&str> = game.entities.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["yard", "hero"]);
    assert!(
        game.sources
            .files
            .iter()
            .all(|f| !f.path.contains("stand-ins"))
    );
    let yard = game.entities.iter().find(|e| e.key == "yard").unwrap();
    assert!(yard.map.as_ref().unwrap().triggers.is_empty());
    // The same without a scenario
    let system = format!("{SYSTEM}{RECIPE}");
    let alone = load_sources(&[("system.charmrpg", &system)], false).unwrap();
    assert!(alone.entities.is_empty());
}

#[test]
fn a_recipe_is_held_to_what_it_says() {
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    label = \"X\"\n  }\n  make \"entity\" {\n    type = being\n  }\n}\n",
    );
    assert!(out.contains("ask `x` of recipe `r` needs `type`"), "{out}");
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type = wizard\n  }\n  make \"entity\" {\n    type = being\n  }\n}\n",
    );
    assert!(out.contains("unknown entity type `wizard`"), "{out}");
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type = number\n  }\n  make \"wall\" {\n    x = 1\n  }\n}\n",
    );
    assert!(out.contains("a recipe cannot make a `wall`"), "{out}");
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type = string\n  }\n  make \"entity\" {\n    type = being\n    name = ask.y\n  }\n}\n",
    );
    assert!(out.contains("recipe `r` has no question `y`"), "{out}");
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type = string\n  }\n  make \"trigger\" {\n    on = \"enter\"\n  }\n}\n",
    );
    assert!(out.contains("needs `in = ask.<name>.map`"), "{out}");
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type = string\n  }\n  make \"entity\" {\n    type = being\n    name = ask.x.length\n  }\n}\n",
    );
    assert!(out.contains("write `ask.x`"), "{out}");
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type    = number\n    default = \"a\"\n  }\n  make \"entity\" {\n    type = being\n  }\n}\n",
    );
    assert!(
        out.contains("`default` must be written out, as a number"),
        "{out}"
    );
    let out = errors("recipe \"r\" {\n  label = \"R\"\n}\n");
    assert!(out.contains("makes nothing"), "{out}");
}

#[test]
fn what_a_recipe_makes_must_load_with_the_game() {
    // An attribute its kind does not have, and a wrong type: the stand-in
    // is read as the block would be, and said of the recipe
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"x\" {\n    type = string\n  }\n  make \"entity\" {\n    type     = being\n    nonsense = ask.x\n    LIF      = ask.x\n  }\n}\n",
    );
    assert!(
        out.contains("what recipe `r` makes, answered with stand-ins to check it, does not load"),
        "{out}"
    );
    assert!(out.contains("nonsense"), "{out}");
    // Every error, not only the first
    assert!(out.contains("LIF"), "{out}");
    // A trigger which sends an event the game does not have
    let out = errors(
        "recipe \"r\" {\n  label = \"R\"\n  ask \"w\" {\n    type = area\n  }\n  make \"trigger\" {\n    in = ask.w.map\n    where = ask.w\n    on = \"enter\"\n    effect \"emit\" {\n      event = nothing\n      target = trigger.entity\n    }\n  }\n}\n",
    );
    assert!(out.contains("unknown event `nothing`"), "{out}");
}

fn answers(items: &[(&str, Answer)]) -> BTreeMap<String, Answer> {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

#[test]
fn a_recipe_answered_writes_blocks_as_if_typed() {
    let game = load(RECIPE).unwrap();
    let trap = game.recipes.iter().find(|r| r.name == "trap").unwrap();
    let made = make(
        trap,
        &answers(&[
            ("name", Answer::Text("Spiked pit".into())),
            (
                "where",
                Answer::Area {
                    map: "yard".into(),
                    cells: vec![[4, 5], [5, 5]],
                },
            ),
            ("dc", Answer::Number("13".into())),
        ]),
        &Taken::of(&game),
        Some(&game),
    )
    .unwrap();
    assert_eq!(made.len(), 2);
    let (region, trigger) = (&made[0], &made[1]);
    assert_eq!(
        (region.kind.as_str(), region.key.as_str()),
        ("region", "spiked_pit")
    );
    assert_eq!(region.into.as_deref(), Some("yard"));
    assert_eq!(
        region.text,
        "region \"spiked_pit\" {\n  label   = \"Spiked pit\"\n  cells   = [point(4, 5), point(5, 5)]\n  visible = false\n}\n"
    );
    assert_eq!(trigger.kind, "trigger");
    assert_eq!(trigger.into.as_deref(), Some("yard"));
    for want in [
        "trigger \"spiked_pit\" {",
        "label = \"Spiked pit\"",
        "where = region.spiked_pit",
        "dc   = 13",
        "name = \"Spiked pit\"",
    ] {
        assert!(trigger.text.contains(want), "{want}:\n{}", trigger.text);
    }
    assert!(!trigger.text.contains("ask."), "{}", trigger.text);
    assert!(!trigger.text.contains("in "), "{}", trigger.text);

    // What it wrote is a map's blocks, which load with the game
    let scenario = SCENARIO.replace(
        "  scale   = 5\n}",
        &format!("  scale   = 5\n{}\n{}\n}}", region.text, trigger.text),
    );
    let system = format!("{SYSTEM}{RECIPE}");
    let loaded = load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", &scenario),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let yard = loaded.entities.iter().find(|e| e.key == "yard").unwrap();
    let map = yard.map.as_ref().unwrap();
    assert_eq!(map.regions[0].name, "spiked_pit");
    assert!(!map.regions[0].visible);
    assert_eq!(map.triggers[0].name, "spiked_pit");

    // Made again, it is named apart from what is there
    let again = make(
        trap,
        &answers(&[
            ("name", Answer::Text("Spiked pit".into())),
            (
                "where",
                Answer::Area {
                    map: "yard".into(),
                    cells: vec![[8, 8]],
                },
            ),
        ]),
        &Taken::of(&loaded),
        Some(&loaded),
    )
    .unwrap();
    assert_eq!(again[0].key, "spiked_pit_2");
    assert!(
        again[1].text.contains("where = region.spiked_pit_2"),
        "{}",
        again[1].text
    );
    assert!(
        again[1].text.contains("dc   = 15"),
        "its default: {}",
        again[1].text
    );
}

#[test]
fn answers_are_held_to_their_asks() {
    let game = load(RECIPE).unwrap();
    let trap = game.recipes.iter().find(|r| r.name == "trap").unwrap();
    let taken = Taken::of(&game);
    let area = Answer::Area {
        map: "yard".into(),
        cells: vec![[1, 1]],
    };
    let wrong =
        |items: &[(&str, Answer)]| make(trap, &answers(items), &taken, Some(&game)).unwrap_err();
    let e = wrong(&[("where", area.clone())]);
    assert_eq!(e.ask.as_deref(), Some("name"));
    assert!(e.message.contains("needs an answer"), "{e:?}");
    let e = wrong(&[
        ("name", Answer::Number("3".into())),
        ("where", area.clone()),
    ]);
    assert_eq!(e.ask.as_deref(), Some("name"));
    let e = wrong(&[
        ("name", Answer::Text("x".into())),
        ("where", area.clone()),
        ("kind", Answer::Text("acid".into())),
    ]);
    assert_eq!(e.ask.as_deref(), Some("kind"));
    assert!(e.message.contains("must be one of fire, cold"), "{e:?}");
    let e = wrong(&[
        ("name", Answer::Text("x".into())),
        ("where", area.clone()),
        ("dc", Answer::Number("lots".into())),
    ]);
    assert_eq!(e.ask.as_deref(), Some("dc"));
    let e = wrong(&[
        ("name", Answer::Text("x".into())),
        (
            "where",
            Answer::Area {
                map: "nowhere".into(),
                cells: vec![[1, 1]],
            },
        ),
    ]);
    assert_eq!(e.ask.as_deref(), Some("where"));
    let e = wrong(&[
        ("name", Answer::Text("x".into())),
        ("where", area),
        ("speed", Answer::Number("3".into())),
    ]);
    assert_eq!(e.ask.as_deref(), Some("speed"));
    // The other asks
    let someone = game.recipes.iter().find(|r| r.name == "someone").unwrap();
    let e = make(
        someone,
        &answers(&[
            ("name", Answer::Text("Bram".into())),
            ("who", Answer::Definition("dragon".into())),
            (
                "at",
                Answer::Point {
                    map: "yard".into(),
                    x: 3,
                    y: 3,
                },
            ),
        ]),
        &taken,
        Some(&game),
    )
    .unwrap_err();
    assert_eq!(e.ask.as_deref(), Some("who"));
}

#[test]
fn a_recipe_makes_entities_with_references_written_as_the_language_does() {
    let game = load(RECIPE).unwrap();
    let door = game.recipes.iter().find(|r| r.name == "door").unwrap();
    let made = make(
        door,
        &answers(&[
            ("name", Answer::Text("The north door".into())),
            (
                "line",
                Answer::Line {
                    map: "yard".into(),
                    points: vec![[3, 6], [3, 7]],
                    edges: vec![],
                },
            ),
            ("guard", Answer::Entity("hero".into())),
            ("to", Answer::Place("yard".into())),
        ]),
        &Taken::of(&game),
        Some(&game),
    )
    .unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].into, None);
    for want in [
        "entity \"the_north_door\" {",
        "name     = \"The north door\"",
        "location = entity.yard",
        "at       = [point(3, 6), point(3, 7)]",
        "LOCK_DC  = 12",
    ] {
        assert!(made[0].text.contains(want), "{want}:\n{}", made[0].text);
    }
    let someone = game.recipes.iter().find(|r| r.name == "someone").unwrap();
    let made = make(
        someone,
        &answers(&[
            ("name", Answer::Text("Bram \"the Bold\"".into())),
            ("who", Answer::Definition("wolf".into())),
            (
                "at",
                Answer::Point {
                    map: "yard".into(),
                    x: 7,
                    y: 8,
                },
            ),
            ("side", Answer::Text("them".into())),
        ]),
        &Taken::of(&game),
        Some(&game),
    )
    .unwrap();
    assert_eq!(made.len(), 2);
    assert_eq!(made[0].key, "bram_the_bold");
    for want in [
        "definition = definition.wolf",
        "name       = \"Bram \\\"the Bold\\\"\"",
        "location   = entity.yard",
        "at         = point(7, 8)",
        "SIDE       = \"them\"",
    ] {
        assert!(made[0].text.contains(want), "{want}:\n{}", made[0].text);
    }
    assert_eq!(made[1].into.as_deref(), Some("yard"));
    assert!(
        made[1].text.contains("where  = circle(point(7, 8), 2)"),
        "{}",
        made[1].text
    );
}

#[test]
fn answers_are_read_from_json_as_their_asks_say() {
    let kind = |t: AttrType| AskKind::Value(t);
    let read = |k: &AskKind, json: &str| Answer::read(k, &serde_json::from_str(json).unwrap());
    assert_eq!(
        read(&kind(AttrType::Number), "15"),
        Ok(Answer::Number("15".into()))
    );
    assert_eq!(
        read(&kind(AttrType::Number), "\"2.5\""),
        Ok(Answer::Number("2.5".into()))
    );
    assert!(read(&kind(AttrType::Number), "true").is_err());
    assert_eq!(
        read(&kind(AttrType::String), "\"fire\""),
        Ok(Answer::Text("fire".into()))
    );
    assert_eq!(read(&kind(AttrType::Bool), "true"), Ok(Answer::Bool(true)));
    assert_eq!(
        read(&kind(AttrType::Point), r#"{"map": "yard", "x": 1, "y": 2}"#),
        Ok(Answer::Point {
            map: "yard".into(),
            x: 1,
            y: 2
        })
    );
    assert!(matches!(
        read(
            &AskKind::Line,
            r#"{"map": "yard", "points": [{"x": "1", "y": "2"}, {"x": 3, "y": 4}]}"#
        ),
        Ok(Answer::Line { .. })
    ));
    assert!(matches!(
        read(
            &AskKind::Area,
            r#"{"map": "yard", "cells": [{"x": "1", "y": "2"}]}"#
        ),
        Ok(Answer::Area { .. })
    ));
    assert_eq!(
        read(&AskKind::Place, "\"yard\""),
        Ok(Answer::Place("yard".into()))
    );
    let e = read(
        &AskKind::Area,
        r#"{"map": "yard", "cells": [{"x": "1", "y": "2"}], "extra": 1}"#,
    )
    .unwrap_err();
    assert!(e.contains("not what is asked"), "{e}");
    // A cell as a pair, as one was sent before, is refused, saying what
    // it wants (see Requests in docs/API.md)
    let e = read(&AskKind::Area, r#"{"map": "yard", "cells": [[1, 2]]}"#).unwrap_err();
    assert!(e.contains("expected a point"), "{e}");
}

/// A gate and the warden it names: the second `make` named `warden`, and
/// the first naming it as `make.warden`.
const NAMED: &str = r##"
entity_type "gate" {
  attribute "WARDEN" {
    type    = being
    default = null
  }
}
recipe "gate" {
  label = "A gate and its warden"

  ask "name" {
    type = string
  }
  ask "at" {
    type = point
  }

  make "entity" {
    type     = gate
    name     = ask.name
    location = ask.at.map
    WARDEN   = make.warden
  }
  make "entity" "warden" {
    type     = being
    name     = "Warden"
    location = ask.at.map
    at       = ask.at
  }
}
"##;

#[test]
fn a_make_names_another_by_its_name() {
    let game = load(NAMED).unwrap_or_else(|e| panic!("{e}"));
    let gate = game.recipes.iter().find(|r| r.name == "gate").unwrap();
    assert_eq!(gate.makes[0].name, None);
    assert_eq!(gate.makes[1].name.as_deref(), Some("warden"));
    let given = answers(&[
        ("name", Answer::Text("The gate".into())),
        (
            "at",
            Answer::Point {
                map: "yard".into(),
                x: 2,
                y: 3,
            },
        ),
    ]);
    let made = make(gate, &given, &Taken::of(&game), Some(&game)).unwrap();
    let keys: Vec<&str> = made.iter().map(|b| b.key.as_str()).collect();
    assert_eq!(keys, ["the_gate", "the_gate_warden"]);
    assert!(
        made[0].text.contains("WARDEN   = entity.the_gate_warden"),
        "{}",
        made[0].text
    );
    assert!(
        made[1].text.starts_with("entity \"the_gate_warden\" {"),
        "{}",
        made[1].text
    );
    // Named apart from what is there, and named so where it is named
    let mut taken = Taken::of(&game);
    taken.add("entity", "the_gate_warden");
    let made = make(gate, &given, &taken, Some(&game)).unwrap();
    assert_eq!(made[1].key, "the_gate_warden_2");
    assert!(
        made[0].text.contains("entity.the_gate_warden_2"),
        "{}",
        made[0].text
    );
}

#[test]
fn a_make_names_only_what_the_recipe_makes() {
    let named = |first: &str, second: &str| {
        errors(&format!(
            "entity_type \"gate\" {{\n  attribute \"WARDEN\" {{\n    type    = being\n    default = null\n  }}\n}}\nrecipe \"r\" {{\n  label = \"R\"\n  ask \"at\" {{\n    type = point\n  }}\n{first}\n{second}\n}}\n"
        ))
    };
    let warden =
        "  make \"entity\" \"warden\" {\n    type     = being\n    location = ask.at.map\n  }";
    let out = named(
        "  make \"entity\" {\n    type     = gate\n    location = ask.at.map\n    WARDEN   = make.nobody\n  }",
        warden,
    );
    assert!(
        out.contains("recipe `r` makes nothing named `nobody`"),
        "{out}"
    );
    let out = named(
        "  make \"entity\" {\n    type     = gate\n    location = ask.at.map\n    WARDEN   = make.warden.name\n  }",
        warden,
    );
    assert!(out.contains("write `make.warden`"), "{out}");
    let out = named(
        "  make \"entity\" \"warden\" {\n    type     = being\n    location = ask.at.map\n    SIDE     = make.warden\n  }",
        "",
    );
    assert!(out.contains("a `make` cannot name itself"), "{out}");
    let out = named(warden, warden);
    assert!(out.contains("names two of its `make`s `warden`"), "{out}");
    let out = named(
        warden,
        "  make \"trigger\" \"t\" {\n    in    = ask.at.map\n    where = circle(ask.at, 1)\n    on    = \"enter\"\n  }",
    );
    assert!(out.contains("a `trigger` cannot be named"), "{out}");
}

/// An ask of an abstract type is checked with one of its definitions, as
/// the type has no entity of its own; with none, it cannot be checked.
#[test]
fn an_ask_of_an_abstract_type_is_checked_with_a_definition() {
    let abstract_type = "entity_type \"person\" {\n  abstract = true\n}\nentity_type \"guard\" {\n  extends = person\n}\n";
    let recipe = "recipe \"r\" {\n  label = \"R\"\n  ask \"who\" {\n    type = person\n  }\n  make \"entity\" {\n    type     = being\n    location = ask.who\n  }\n}\n";
    let out = errors(&format!("{abstract_type}{recipe}"));
    assert!(
        out.contains(
            "the game has no definition of type `person` to check it with, as `person` is abstract"
        ),
        "{out}"
    );
    let with_one = format!(
        "{abstract_type}definition \"gate_guard\" {{\n  type = guard\n  name = \"Gate guard\"\n}}\n{recipe}"
    );
    load(&with_one).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn an_area_gives_its_first_cell_for_what_stands_on_it() {
    // A marker standing on the pit it marks: `ask.where.at` is the area's
    // upper left cell, by row then column, however it was painted
    let recipe = "recipe \"marked\" {\n  label = \"A marked pit\"\n  ask \"name\" {\n    type = string\n  }\n  ask \"where\" {\n    type = area\n  }\n  make \"entity\" {\n    type     = being\n    name     = ask.name\n    location = ask.where.map\n    at       = ask.where.at\n  }\n}\n";
    let game = load(recipe).unwrap_or_else(|e| panic!("{e}"));
    let marked = game.recipes.iter().find(|r| r.name == "marked").unwrap();
    let made = make(
        marked,
        &answers(&[
            ("name", Answer::Text("Pit".into())),
            (
                "where",
                Answer::Area {
                    map: "yard".into(),
                    cells: vec![[6, 5], [4, 6], [5, 5]],
                },
            ),
        ]),
        &Taken::of(&game),
        Some(&game),
    )
    .unwrap();
    let entity = made.iter().find(|m| m.kind == "entity").unwrap();
    assert!(
        entity.text.contains("at       = point(5, 5)"),
        "{}",
        entity.text
    );
    // Only an area has one
    let out = errors(&recipe.replace("type = area", "type = point"));
    assert!(
        out.contains("`ask.where.at` is a cell of an area: only an `area` question has one"),
        "{out}"
    );
    // And nothing further
    let out = errors(&recipe.replace("ask.where.at", "ask.where.at.x"));
    assert!(
        out.contains("`ask.where.at` for an area's first cell"),
        "{out}"
    );
}

#[test]
fn a_scenario_which_declares_a_recipe_is_refused_and_a_game_system_is_not() {
    let own = r##"
recipe "pit" {
  label = "A pit"
  ask "where" {
    type = area
  }
  make "entity" {
    type     = being
    location = ask.where.map
    at       = ask.where.at
  }
}
"##;
    let load = |system: &str, scenario: &str| {
        load_sources(
            &[
                ("systems/s/system.charmrpg", system),
                ("scenarios/sc/scenario.charmrpg", scenario),
            ],
            true,
        )
        .map_err(|f| f.render())
    };
    // In the game system, it is read
    let game = load(&format!("{SYSTEM}{own}"), SCENARIO).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(game.recipes.len(), 1);
    // In the scenario, it is refused, saying what to do
    let said = load(SYSTEM, &format!("{SCENARIO}{own}")).unwrap_err();
    assert!(
        said.contains("recipe `pit` is in a scenario, and only a game system declares one"),
        "{said}"
    );
    assert!(
        said.contains("move it to a file of the game system"),
        "{said}"
    );
    assert!(said.contains("scenarios/sc/scenario.charmrpg:"), "{said}");
}
