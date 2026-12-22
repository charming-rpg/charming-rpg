//! Prepared encounters held to their form (see The `encounter` block in
//! MVP44.md), and their node in the graph.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::graph::Graph;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  turns {
    mode  = "encounter"
    from  = being
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {
  is_map = true
}
entity_type "being" {}
entity_type "item" {}
definition "skeleton" {
  type = being
  name = "Skeleton"
}
definition "sword" {
  type = item
  name = "Sword"
}
"#;

const SCENARIO: &str = r#"
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [hero]
}
map "crypt" {
  type    = place
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "yard" {
  type = place
}
entity "hero" {
  type     = being
  location = yard
}
entity "warden" {
  type     = being
  location = yard
}
"#;

fn load(encounters: &str) -> Result<GameDefinition, String> {
    charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", SYSTEM),
            ("scenario.charmrpg", SCENARIO),
            ("encounters.charmrpg", encounters),
        ],
        true,
    )
    .map_err(|f| f.render())
}

const HALL: &str = r#"
encounter "hall_of_bones" {
  label = "The Hall of Bones"
  place = entity.crypt
  notes = "The warden waits."
  read_aloud = "Bones rattle in the dark."
  treasure = "The warden's ring."

  creature "skeletons" {
    definition = definition.skeleton
    at         = [point(4, 5), point(5, 5), point(6, 5)]
    group      = true
  }
  creature "warden" {
    entity = entity.warden
    at     = point(2, 2)
    facing = 180
  }
}

rule "ambush" {
  on = engine.turn_started
  effect "start_encounter" {
    encounter = encounter.hall_of_bones
  }
}
"#;

#[test]
fn an_encounter_is_read() {
    let game = load(HALL).unwrap();
    let hall = game.encounter("hall_of_bones").unwrap();
    assert_eq!(hall.label(), "The Hall of Bones");
    assert_eq!(
        hall.notes.as_ref().and_then(|w| w.literal()),
        Some("The warden waits.")
    );
    assert_eq!(
        hall.read_aloud.as_ref().and_then(|w| w.literal()),
        Some("Bones rattle in the dark.")
    );
    assert_eq!(
        hall.treasure.as_ref().and_then(|w| w.literal()),
        Some("The warden's ring.")
    );
    assert_eq!(hall.creatures.len(), 2);
    assert!(hall.creatures[0].group);
    assert!(hall.creatures[0].definition.is_some());
    assert!(hall.creatures[1].entity.is_some());
}

#[test]
fn the_graph_draws_what_it_makes_and_what_starts_it() {
    let game = load(HALL).unwrap();
    let graph = Graph::of(&game);
    let wired = |from: &str, to: &str, kind: &str| {
        graph
            .wires
            .iter()
            .any(|w| w.from == from && w.to == to && w.kind.word() == kind)
    };
    assert!(wired(
        "encounter:hall_of_bones",
        "definition:skeleton",
        "makes"
    ));
    assert!(wired("rule:ambush", "encounter:hall_of_bones", "starts"));
    // Each made at the creature which makes it, for the workshop's blocks
    let makes = graph
        .touching("encounter:hall_of_bones")
        .into_iter()
        .find(|t| t.name == "skeleton")
        .unwrap();
    assert_eq!(makes.lines, [9]);
}

#[test]
fn an_encounter_is_held_to_its_form() {
    for (text, error) in [
        (
            r#"encounter "e" {
  place = entity.crypt
  creature "x" {
    definition = definition.skeleton
    entity     = entity.warden
  }
}"#,
            "needs one of `definition`, to make it from, and `entity`",
        ),
        (
            r#"encounter "e" {
  place = entity.crypt
  creature "x" {
    definition = definition.sword
  }
}"#,
            "is made from a item, and only a being takes part in Encounters",
        ),
        (
            r#"encounter "e" {
  place = entity.crypt
  creature "a" {
    entity = entity.warden
  }
  creature "b" {
    entity = entity.warden
  }
}"#,
            "`entity.warden` is in another creature of encounter `e`",
        ),
        (
            r#"encounter "e" {
  place = entity.yard
  creature "x" {
    definition = definition.skeleton
    at         = point(1, 1)
  }
}"#,
            "`yard` has no map, so creature `x` of encounter `e` takes no `at`",
        ),
        (
            r#"encounter "e" {
  place = entity.crypt
  creature "x" {
    definition = definition.skeleton
    at         = [point(1, 1), point(12, 1)]
  }
}"#,
            "this point is not on `crypt`'s map",
        ),
        (
            r#"encounter "e" {
  place = entity.crypt
  creature "x" {
    definition = definition.skeleton
    at         = 3
  }
}"#,
            "`at` must be a point",
        ),
        (
            r#"rule "r" {
  on = engine.turn_started
  effect "start_encounter" {
    encounter = encounter.hall
  }
}"#,
            "unknown encounter `hall`",
        ),
        (
            r#"encounter "e" {
  place = entity.crypt
  creature "x" {
    definition = definition.skeleton
  }
}
rule "r" {
  on = engine.turn_started
  effect "start_encounter" {
    encounter = encounter.e
    with      = [entity.hero]
  }
}"#,
            "`with` and `encounter` cannot both be given",
        ),
        (
            r#"encounter "e" {
  place      = entity.crypt
  read_aloud = 3
  creature "x" {
    definition = definition.skeleton
  }
}"#,
            "expected text in quotes",
        ),
    ] {
        let e = load(text).unwrap_err();
        assert!(e.contains(error), "{text}\n{e}");
    }
}

#[test]
fn an_encounter_needs_a_game_system_with_encounters() {
    let system = SYSTEM.replace("mode  = \"encounter\"", "mode  = \"always\"");
    let e = charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", SCENARIO),
            ("encounters.charmrpg", HALL.split("rule").next().unwrap()),
        ],
        true,
    )
    .map_err(|f| f.render())
    .unwrap_err();
    assert!(
        e.contains(
            "needs a game system with Encounters: a `turns` block with `mode = \"encounter\"`"
        ),
        "{e}"
    );
}

/// The game system with a `party` block in its `turns`.
fn with_party(party: &str) -> Result<GameDefinition, String> {
    let system = SYSTEM
        .replace(
            "entity_type \"being\" {}",
            "entity_type \"being\" {\n  attribute \"LEVEL\" {\n    type    = number\n    default = 1\n  }\n  attribute \"NAME\" {\n    type    = string\n    default = \"\"\n  }\n}",
        )
        .replace(
            "    roll \"initiative\" {",
            &format!("{party}\n    roll \"initiative\" {{"),
        );
    charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", SCENARIO),
        ],
        true,
    )
    .map_err(|f| f.render())
}

#[test]
fn a_party_stands_in_for_the_builder() {
    let game = with_party(
        "    party {\n      definition = definition.skeleton\n      vary       = [\"LEVEL\"]\n    }",
    )
    .unwrap();
    let party = game.system.turns.as_ref().unwrap().party.as_ref().unwrap();
    assert_eq!(party.definition, "skeleton");
    assert_eq!(party.vary, ["LEVEL"]);
}

#[test]
fn a_party_is_held_to_its_form() {
    for (party, error) in [
        (
            "party {\n  definition = definition.sword\n}",
            "`party` is made from definition `sword`, of type `item`, but it stands in for those who take part in turns, of type `being`",
        ),
        (
            "party {\n  definition = definition.skeleton\n  vary = [\"NAME\"]\n}",
            "`vary` names `NAME`, which is text, but only a number can vary",
        ),
        (
            "party {\n  definition = definition.skeleton\n  vary = [\"SPEED\"]\n}",
            "`vary` names `SPEED`, which is not a stored attribute of type `being`",
        ),
        ("party {\n  vary = [\"LEVEL\"]\n}", "needs `definition`"),
        (
            "party {\n  definition = definition.skeleton\n  vary = LEVEL\n}",
            "`vary` must be a list of text in quotes",
        ),
        (
            "party {\n  definition = definition.skeleton\n}\nparty {\n  definition = definition.skeleton\n}",
            "at most one `party` block",
        ),
    ] {
        let e = with_party(party).unwrap_err();
        assert!(e.contains(error), "{party}\n{e}");
    }
}

/// The game system with a `worth` block in its `turns`, and a `monster`
/// type extending `being` with what it is worth.
fn with_worth(worth: &str) -> Result<GameDefinition, String> {
    let system = SYSTEM
        .replace(
            "entity_type \"item\" {}",
            "entity_type \"item\" {}\nentity_type \"monster\" {\n  extends = being\n  attribute \"XP\" {\n    type    = number\n    default = 10\n  }\n  attribute \"CR\" {\n    type    = string\n    default = \"1\"\n  }\n}\ndefinition \"ghoul\" {\n  type = monster\n  name = \"Ghoul\"\n  XP   = 200\n}\nfunction \"purse\" {\n  param \"party\" {}\n  value = [length(param.party) * 50]\n}\nfunction \"pair\" {\n  param \"a\" {}\n  param \"b\" {}\n  value = 0\n}",
        )
        .replace(
            "    roll \"initiative\" {",
            &format!("{worth}\n    roll \"initiative\" {{"),
        );
    charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", &system),
            ("scenario.charmrpg", SCENARIO),
        ],
        true,
    )
    .map_err(|f| f.render())
}

#[test]
fn what_each_is_worth_is_declared_for_the_builder() {
    let game = with_worth(
        "    worth {\n      value  = \"XP\"\n      rating = \"CR\"\n      budget = purse\n      tiers  = [\"Fair\"]\n    }",
    )
    .unwrap();
    let worth = game.system.turns.as_ref().unwrap().worth.as_ref().unwrap();
    assert_eq!(worth.value, "XP");
    assert_eq!(worth.rating.as_deref(), Some("CR"));
    assert_eq!(worth.budget.as_deref(), Some("purse"));
    assert_eq!(worth.tiers, ["Fair"]);
    // Named by `budget`, `purse` is used
    let graph = Graph::of(&game);
    let unused: Vec<String> = charming_rpg_dsl::graph::findings(&game)
        .into_iter()
        .map(|f| f.node)
        .filter(|n| n.starts_with("function:"))
        .collect();
    assert!(!unused.iter().any(|n| n == "function:purse"), "{unused:?}");
    assert!(unused.iter().any(|n| n == "function:pair"), "{unused:?}");
    // The catalogue gives each monster's, as written or by default; a
    // being has none of its own, and the sword takes no part
    let kinds = charming_rpg_dsl::design::kinds(&game, &graph);
    let monsters = kinds.iter().find(|k| k.entity_type == "monster").unwrap();
    let entries = charming_rpg_dsl::design::entries(&game, &graph, monsters, &|_| false);
    let ghoul = entries.iter().find(|e| e.key == "ghoul").unwrap();
    assert_eq!(ghoul.worth.as_deref(), Some("200"));
    assert_eq!(ghoul.rating.as_deref(), Some("1"));
    let beings = kinds.iter().find(|k| k.entity_type == "being").unwrap();
    let entries = charming_rpg_dsl::design::entries(&game, &graph, beings, &|_| false);
    let skeleton = entries.iter().find(|e| e.key == "skeleton").unwrap();
    assert_eq!(skeleton.worth, None);
    let items = kinds.iter().find(|k| k.entity_type == "item").unwrap();
    let entries = charming_rpg_dsl::design::entries(&game, &graph, items, &|_| false);
    assert!(
        entries
            .iter()
            .all(|e| e.worth.is_none() && e.rating.is_none())
    );
}

#[test]
fn what_each_is_worth_is_held_to_its_form() {
    for (worth, error) in [
        ("worth {\n  rating = \"CR\"\n}", "needs `value`"),
        (
            "worth {\n  value = \"CR\"\n}",
            "`value` names `CR`, which is text, but what each is worth is a number",
        ),
        (
            "worth {\n  value = \"GOLD\"\n}",
            "`value` names `GOLD`, which is not a stored attribute of type `being`, nor of one which extends it",
        ),
        (
            "worth {\n  value  = \"XP\"\n  rating = \"RANK\"\n}",
            "`rating` names `RANK`, which is not a stored attribute",
        ),
        (
            "worth {\n  value  = \"XP\"\n  budget = pair\n}",
            "function `pair` is the `worth` block's `budget`, so it takes one parameter, the party, but it takes 2",
        ),
        (
            "worth {\n  value  = \"XP\"\n  budget = pruse\n}",
            "`budget` names function `pruse`, which there is not",
        ),
        (
            "worth {\n  value  = \"XP\"\n  budget = \"purse\"\n}",
            "`budget` names a function of the party",
        ),
        (
            "worth {\n  value = \"XP\"\n  tiers = [\"Fair\"]\n}",
            "`tiers` names the budget's, so it needs `budget`",
        ),
        (
            "worth {\n  value  = \"XP\"\n  budget = purse\n  tiers  = \"Fair\"\n}",
            "`tiers` must be a list of text in quotes",
        ),
        (
            "worth {\n  value = \"XP\"\n}\nworth {\n  value = \"XP\"\n}",
            "at most one `worth` block",
        ),
    ] {
        let e = with_worth(worth).unwrap_err();
        assert!(e.contains(error), "{worth}\n{e}");
    }
}

#[test]
fn an_encounter_with_nobody_loads_and_check_warns_of_it() {
    let game = load("encounter \"empty\" {\n  place = entity.crypt\n}\n").unwrap();
    assert!(game.encounters[0].creatures.is_empty());
    let warnings = charming_rpg_dsl::warnings_of(&game);
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("encounter `empty` has no `creature`, so it starts nothing")),
        "{warnings:?}"
    );
    // One with a creature is not warned of
    let game = load(HALL).unwrap();
    assert!(
        !charming_rpg_dsl::warnings_of(&game)
            .iter()
            .any(|w| w.contains("starts nothing"))
    );
}

/// A creature's `count`: a whole number from 0 to 100, or dice summed
/// whole, which can roll no more than 100; only of one made from a
/// definition.
#[test]
fn a_creatures_count_is_a_number_or_dice_it_can_make() {
    let with = |count: &str| {
        format!(
            r#"encounter "e" {{
  place = entity.crypt
  creature "x" {{
    definition = definition.skeleton
    at         = point(1, 1)
    count      = {count}
  }}
}}"#
        )
    };
    for fine in ["3", "0", "\"1d4\"", "\"2d6 + 1d4\"", "\"1d[few]\""] {
        let text = with(fine);
        let system_few = SYSTEM.replace(
            "entity_type \"item\" {}",
            "entity_type \"item\" {}\ndie \"few\" {\n  faces = [0, 1, 2]\n}",
        );
        let loaded = charming_rpg_dsl::load_sources(
            &[
                ("system.charmrpg", system_few.as_str()),
                ("scenario.charmrpg", SCENARIO),
                ("encounters.charmrpg", text.as_str()),
            ],
            true,
        );
        assert!(loaded.is_ok(), "{fine}: {}", loaded.err().unwrap().render());
    }
    for (count, error) in [
        ("-1", "a whole number from 0 to 100"),
        ("1.5", "a whole number from 0 to 100"),
        ("101", "a whole number from 0 to 100"),
        ("\"1q4\"", "is a number, or dice rolled as it starts"),
        (
            "\"2d20kh1\"",
            "keeps or explodes dice; a count adds its dice whole",
        ),
        ("\"1d6!\"", "keeps or explodes dice"),
        (
            "\"2d100\"",
            "from 2 to 200, and a creature makes from 0 to 100",
        ),
        ("true", "is a number, or dice, e.g. `\"1d4\"`, but this is"),
    ] {
        let found = load(&with(count)).err().unwrap_or_default();
        assert!(found.contains(error), "{count}: {found}");
    }
    let found = load(
        r#"encounter "e" {
  place = entity.crypt
  creature "x" {
    entity = entity.warden
    count  = 2
  }
}"#,
    )
    .err()
    .unwrap_or_default();
    assert!(
        found.contains("is one of the scenario's entities, which is one, so it takes no `count`"),
        "{found}"
    );
    let game = load(&with("\"1d4\"")).unwrap();
    assert!(game.encounters[0].creatures[0].count.is_some());
}

/// A table of wandering creatures, whose rows name the scenario's
/// encounters, and an action which starts the one rolled (see Random tables in
/// DSL.md).
const WANDERING: &str = r#"
table "wandering" {
  dice  = "1d4"
  key   = "ROLL"
  label = "Wandering creatures"
  rows = [
    { ROLL = "1-3" },
    { ROLL = "4", COMES = encounter.hall_of_bones },
  ]
  column "ROLL" {
    type = range
  }
  column "COMES" {
    type    = encounter
    default = null
  }
}
action "wander" {
  label = "Listen in the dark"
  actor = being
  roll "who" {
    table = table.wandering
  }
  effect "start_encounter" {
    encounter = roll.who.row.COMES
  }
}
"#;

#[test]
fn a_tables_column_names_an_encounter_an_action_starts() {
    let text = format!("{HALL}{WANDERING}");
    let game = load(&text).unwrap();
    assert!(game.table("wandering").is_some());
    let out = load(&text.replace(
        "COMES = encounter.hall_of_bones",
        "COMES = encounter.hall_of_bone",
    ))
    .unwrap_err();
    assert!(out.contains("unknown encounter `hall_of_bone`"), "{out}");
    assert!(out.contains("did you mean `hall_of_bones`?"), "{out}");
    let out = load(&text.replace("COMES = encounter.hall_of_bones", "COMES = 4")).unwrap_err();
    assert!(out.contains("expected an encounter"), "{out}");
    // Another column, of text, is no encounter to start
    let out = load(&text.replace("roll.who.row.COMES", "roll.who.row.ROLL")).unwrap_err();
    assert!(
        out.contains("`encounter` must be a prepared encounter"),
        "{out}"
    );
    // Only a table's column holds one
    let out = load(&format!(
        "{HALL}\nentity_type \"lair\" {{\n  attribute \"COMES\" {{\n    type = encounter\n  }}\n}}\n"
    ))
    .unwrap_err();
    assert!(
        out.contains("only a table's column holds an encounter"),
        "{out}"
    );
}

#[test]
fn a_creature_may_have_a_label_and_not_an_entity() {
    let game = load(
        "encounter \"lab\" {\n  place = entity.crypt\n  creature \"guards\" {\n    label      = \"Crypt guard\"\n    definition = definition.skeleton\n  }\n  creature \"plain\" {\n    definition = definition.skeleton\n  }\n}\n",
    )
    .unwrap();
    let creatures = &game.encounters[0].creatures;
    assert_eq!(creatures[0].label.as_deref(), Some("Crypt guard"));
    assert_eq!(creatures[1].label, None);
    let e = load(
        "encounter \"lab\" {\n  place = entity.crypt\n  creature \"w\" {\n    label  = \"Old man\"\n    entity = entity.warden\n  }\n}\n",
    )
    .unwrap_err();
    assert!(e.contains("an entity has a name of its own"), "{e}");
    let e = load(
        "encounter \"lab\" {\n  place = entity.crypt\n  creature \"w\" {\n    label      = 3\n    definition = definition.skeleton\n  }\n}\n",
    )
    .unwrap_err();
    assert!(e.contains("label"), "{e}");
}

const AWARD: &str = r#"
command "award" {
  label = "Award"
  for   = being
  param "amount" {
    type    = number
    label   = "Worth"
    default = last_encounter_worth()
  }
  param "which" {
    type    = string
    label   = "Which"
    default = last_encounter_label()
  }
  effect "change" {
    attribute = self.THREAT
    by        = param.amount
  }
}
"#;

fn with_award(system: &str) -> Result<GameDefinition, String> {
    charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", system),
            ("scenario.charmrpg", SCENARIO),
            ("award.charmrpg", AWARD),
        ],
        true,
    )
    .map_err(|f| f.render())
}

/// The fight which ended last is read as a default (see Commands in docs/dsl/commands.md):
/// the label always, the worth only where the game system says what a
/// creature is worth, as it can never be read otherwise.
#[test]
fn the_fight_which_ended_is_read_where_the_game_says_what_a_creature_is_worth() {
    let worth = "    worth {\n      value = \"THREAT\"\n    }\n    roll \"initiative\" {";
    let system = SYSTEM
        .replace("    roll \"initiative\" {", worth)
        .replace(
            "entity_type \"being\" {}",
            "entity_type \"being\" {\n  attribute \"THREAT\" {\n    type    = number\n    default = 0\n  }\n}",
        );
    with_award(&system).unwrap();
    let plain = SYSTEM.replace(
        "entity_type \"being\" {}",
        "entity_type \"being\" {\n  attribute \"THREAT\" {\n    type    = number\n    default = 0\n  }\n}",
    );
    let said = with_award(&plain).unwrap_err();
    assert!(
        said.contains("`last_encounter_worth`") && said.contains("has no `worth`"),
        "{said}"
    );
}

const TREASURE_GAME: &str = r#"
entity_type "pack" {
  attribute "GOLD" {
    type    = number
    default = 0
  }
}
"#;

fn with_treasure(effects: &str) -> Result<GameDefinition, String> {
    load(&format!(
        r#"{TREASURE_GAME}
encounter "hall" {{
  place    = entity.crypt
  treasure = "Grave goods."
  rewards  = "30 gold"
{effects}
  creature "skeletons" {{
    definition = definition.skeleton
  }}
}}
"#
    ))
}

/// Its effects give its treasure as an ending's give its rewards: they read
/// the world, as `entity.<key>` and `seated()`, and never `self`.
#[test]
fn an_encounters_treasure_is_effects_which_read_no_self() {
    let game = with_treasure(
        r#"
  effect "change" {
    for_each  = seated()
    attribute = each.GOLD
    by        = 30
  }"#,
    )
    .unwrap();
    let hall = game.encounter("hall").unwrap();
    assert_eq!(hall.effects.len(), 1);
    assert_eq!(
        hall.rewards.as_ref().and_then(|w| w.literal()),
        Some("30 gold")
    );
    let out = with_treasure(
        r#"
  effect "change" {
    attribute = self.GOLD
    by        = 30
  }"#,
    )
    .unwrap_err();
    assert!(out.contains("`self`"), "{out}");
}
