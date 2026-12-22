//! Content Layers: patches of a game system or scenario, by layers under
//! and over the scenario, and by the scenario itself (see Content Layers in
//! DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::Place;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::load_sources_placed;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1.2.0"
}
entity_type "being" {
  attribute "hand" {
    type    = definition(item)
    default = null
  }
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 0
  }
  attribute "TAGS" {
    type    = set(string)
    default = []
  }
}
entity_type "place" {}
table "items" {
  source = "items.csv"
  key    = "id"

  column "id" {
    type = string
  }
  column "name" {
    type = string
  }
  column "BONK" {
    type    = number
    default = 0
  }
}
definition "item" {
  for_each   = table.items
  type       = item
  attributes = row
}
definition "club" {
  type = item
  name = "Club"
  BONK = 1
  TAGS = ["weapon", "wooden"]
}
action "swing" {
  label = "Swing"
  actor = being

  require {
    condition = self.hand != null
    reason    = "Nothing in hand"
  }

  message = "Swish."
}
"#;

const ITEMS: &str = "\
id,name,BONK
stone,Stone,1
feather,Feather,0
";

const SCENARIO: &str = r#"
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
  hand     = stone
}
entity "rabbit" {
  type     = being
  location = home
}
"#;

/// What a patch did: its name, what it did, to what, what it was, and
/// what it is.
type Did = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

fn layer(id: &str, body: &str) -> String {
    format!("layer \"{id}\" {{\n  name   = \"{id}\"\n  system = s\n}}\n{body}")
}

/// The game system and the scenario, with layers: each `(folder, place,
/// text)`, its `layer.charmrpg` the text.
fn load(scenario_extra: &str, layers: &[(&str, Place, &str)]) -> Result<GameDefinition, String> {
    let scenario = format!("{SCENARIO}{scenario_extra}");
    let paths: Vec<String> = layers
        .iter()
        .map(|(dir, _, _)| format!("{dir}layer.charmrpg"))
        .collect();
    let mut files: Vec<(&str, &str)> = vec![
        ("s/game.charmrpg", SYSTEM),
        ("s/items.csv", ITEMS),
        ("sc/scenario.charmrpg", &scenario),
    ];
    for (path, (_, _, text)) in paths.iter().zip(layers) {
        files.push((path, text));
    }
    let mut places: Vec<(&str, Place)> = vec![("s/", Place::System), ("sc/", Place::Scenario)];
    places.extend(layers.iter().map(|(dir, place, _)| (*dir, *place)));
    load_sources_placed(&files, &places, Place::System, true).map_err(|f| f.render())
}

fn loads(scenario_extra: &str, layers: &[(&str, Place, &str)]) -> GameDefinition {
    load(scenario_extra, layers).unwrap_or_else(|e| panic!("{e}"))
}

fn errors(scenario_extra: &str, layers: &[(&str, Place, &str)]) -> String {
    match load(scenario_extra, layers) {
        Ok(_) => panic!("loaded, where an error was expected"),
        Err(e) => e,
    }
}

fn value(game: &GameDefinition, definition: &str, name: &str) -> String {
    let d = game.definition(definition).unwrap();
    let (_, e) = d.values.iter().find(|(n, _)| n == name).unwrap();
    let text = game.sources.text(e.span.unwrap()).unwrap();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn written_at(game: &GameDefinition, span: Span) -> String {
    let at = game.sources.location(span).unwrap();
    format!("{}:{}", at.path, at.line)
}

#[test]
fn a_layer_sets_a_value_of_a_written_definition() {
    let house = layer(
        "house",
        "patch \"harder_clubs\" {\n  target = definition.club\n  set {\n    BONK = 3\n  }\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    assert_eq!(value(&game, "club", "BONK"), "3");
    // The rest of the club is as written
    assert_eq!(value(&game, "club", "TAGS"), r#"["weapon", "wooden"]"#);
    assert_eq!(game.layers.len(), 1);
    assert_eq!(game.layers[0].id, "house");
    assert!(!game.layers[0].over);
}

#[test]
fn what_a_patch_wrote_is_said_where_it_was_written() {
    let house = layer(
        "house",
        "patch \"harder_clubs\" {\n  target = definition.club\n  set {\n    BONK = 3\n  }\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let club = game.definition("club").unwrap();
    let bonk = &club.values.iter().find(|(n, _)| n == "BONK").unwrap().1;
    assert_eq!(
        written_at(&game, bonk.span.unwrap()),
        "layers/house/layer.charmrpg:8"
    );
    // And what it did not change, where the game system wrote it
    let tags = &club.values.iter().find(|(n, _)| n == "TAGS").unwrap().1;
    assert_eq!(written_at(&game, tags.span.unwrap()), "s/game.charmrpg:47");
}

#[test]
fn a_mistake_in_a_patched_block_is_said_where_it_was_written() {
    let house = layer(
        "house",
        "patch \"bad\" {\n  target = definition.club\n  set {\n    BONK = \"lots\"\n  }\n}\n",
    );
    let e = errors("", &[("layers/house/", Place::Under(0), &house)]);
    assert!(e.contains("layers/house/layer.charmrpg:8"), "{e}");
}

#[test]
fn a_layer_sets_a_cell_of_a_row_before_its_blocks_are_made() {
    let house = layer(
        "house",
        "patch \"harder_stones\" {\n  target = table.items[\"stone\"]\n  set {\n    BONK = 2\n  }\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let stone = game.definition("stone").unwrap();
    let bonk = &stone.values.iter().find(|(n, _)| n == "BONK").unwrap().1;
    assert_eq!(bonk.number().unwrap().to_string(), "2");
}

#[test]
fn a_block_made_from_a_row_is_patched_through_its_row() {
    let house = layer(
        "house",
        "patch \"harder_stones\" {\n  target = definition.stone\n  set {\n    BONK = 2\n  }\n}\n",
    );
    let e = errors("", &[("layers/house/", Place::Under(0), &house)]);
    assert!(
        e.contains("`definition.stone` is made from a row of table `items`"),
        "{e}"
    );
    assert!(
        e.contains("table.items[\\\"stone\\\"]") || e.contains("table.items[\"stone\"]"),
        "{e}"
    );
}

#[test]
fn a_row_may_be_removed() {
    let house = layer(
        "house",
        "patch \"no_feathers\" {\n  target = table.items[\"feather\"]\n  remove = true\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    assert!(game.definition("feather").is_none());
    assert!(game.definition("stone").is_some());
}

#[test]
fn items_are_added_to_a_list_and_taken_from_it() {
    let house = layer(
        "house",
        "patch \"wet\" {\n  target = definition.club\n  add {\n    TAGS = [\"wet\", \"weapon\"]\n  }\n  take {\n    TAGS = [\"wooden\"]\n  }\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    assert_eq!(value(&game, "club", "TAGS"), r#"["weapon", "wet"]"#);
}

#[test]
fn taking_what_a_list_does_not_hold_is_a_mistake_unless_optional() {
    let take = |optional: &str| {
        layer(
            "house",
            &format!(
                "patch \"dry\" {{\n  target = definition.club\n{optional}  take {{\n    TAGS = [\"metal\"]\n  }}\n}}\n"
            ),
        )
    };
    let e = errors("", &[("layers/house/", Place::Under(0), &take(""))]);
    assert!(
        e.contains("takes `\"metal\"` from `TAGS` of `definition.club`, which does not hold it"),
        "{e}"
    );
    let quiet = take("  optional = true\n");
    loads("", &[("layers/house/", Place::Under(0), &quiet)]);
}

#[test]
fn a_block_is_added_inside_another() {
    let house = layer(
        "house",
        "patch \"angry\" {\n  target = entity_type.being\n  add_block \"attribute\" \"ANGER\" {\n    type    = number\n    default = 0\n  }\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let being = game
        .entity_types
        .iter()
        .find(|t| t.name == "being")
        .unwrap();
    assert!(being.attributes.iter().any(|a| a.name == "ANGER"));
}

#[test]
fn blocks_inside_are_removed_and_replaced() {
    let house = layer(
        "house",
        "patch \"free_swing\" {\n  target       = action.swing\n  remove_block = [\"require\"]\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let swing = game.actions.iter().find(|a| a.name == "swing").unwrap();
    assert!(swing.requires.is_empty());
}

#[test]
fn a_whole_block_is_replaced_or_removed() {
    let house = layer(
        "house",
        "patch \"plain_club\" {\n  target = definition.club\n  replace {\n    type = item\n    name = \"Plain club\"\n  }\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let club = game.definition("club").unwrap();
    assert!(club.values.iter().all(|(n, _)| n != "TAGS" && n != "BONK"));
    let name = club.display_name.as_ref().unwrap();
    assert_eq!(
        game.sources.text(name.span.unwrap()),
        Some("\"Plain club\"")
    );
    let over = layer(
        "gone",
        "patch \"no_rabbit\" {\n  target = entity.rabbit\n  remove = true\n}\n",
    );
    let game = loads("", &[("over/gone/", Place::Over(0), &over)]);
    assert!(!game.entities.iter().any(|e| e.key == "rabbit"));
}

#[test]
fn a_layer_under_the_scenario_cannot_change_it() {
    let under = layer(
        "under",
        "patch \"no_rabbit\" {\n  target = entity.rabbit\n  remove = true\n}\n",
    );
    let e = errors("", &[("layers/under/", Place::Under(0), &under)]);
    assert!(
        e.contains("changes `entity.rabbit`, which is in the scenario, not beneath it"),
        "{e}"
    );
}

#[test]
fn a_scenario_patches_its_game_system() {
    let game = loads(
        "patch \"soft_clubs\" {\n  target = definition.club\n  set {\n    BONK = 0\n  }\n}\n",
        &[],
    );
    assert_eq!(value(&game, "club", "BONK"), "0");
}

#[test]
fn the_game_system_cannot_patch_itself() {
    let system = format!(
        "{SYSTEM}patch \"self\" {{\n  target = definition.club\n  set {{\n    BONK = 0\n  }}\n}}\n"
    );
    let e = load_sources_placed(
        &[
            ("s/game.charmrpg", &system),
            ("s/items.csv", ITEMS),
            ("sc/scenario.charmrpg", SCENARIO),
        ],
        &[("s/", Place::System), ("sc/", Place::Scenario)],
        Place::System,
        true,
    )
    .err()
    .unwrap()
    .render();
    assert!(
        e.contains("is in the game system, which cannot patch itself"),
        "{e}"
    );
}

#[test]
fn a_later_layer_wins_and_the_overlap_is_said() {
    let set = |id: &str, n: u32| {
        layer(
            id,
            &format!(
                "patch \"club_{id}\" {{\n  target = definition.club\n  set {{\n    BONK = {n}\n  }}\n}}\n"
            ),
        )
    };
    let (a, b) = (set("first", 2), set("second", 5));
    let game = loads(
        "",
        &[
            ("layers/first/", Place::Under(0), &a),
            ("layers/second/", Place::Under(1), &b),
        ],
    );
    assert_eq!(value(&game, "club", "BONK"), "5");
    let warnings = charming_rpg_dsl::warnings_of(&game).join("\n");
    assert!(
        warnings.contains("patch `club_second` in layer `second` sets `BONK` of `definition.club`, which patch `club_first` in layer `first` set already"),
        "{warnings}"
    );
}

#[test]
fn a_missing_target_is_a_mistake_with_a_guess() {
    let house = layer(
        "house",
        "patch \"clubs\" {\n  target = definition.clubb\n  set {\n    BONK = 2\n  }\n}\n",
    );
    let e = errors("", &[("layers/house/", Place::Under(0), &house)]);
    assert!(
        e.contains("changes `definition.clubb`, which there is not"),
        "{e}"
    );
    assert!(e.contains("did you mean `definition.club`?"), "{e}");
}

#[test]
fn a_layer_says_what_it_is_over() {
    let wrong = "layer \"w\" {\n  system = t\n}\n";
    let e = errors("", &[("layers/w/", Place::Under(0), wrong)]);
    assert!(
        e.contains("layer `w` is for game system `t`, but the game system is `s`"),
        "{e}"
    );

    let newer = "layer \"n\" {\n  system             = s\n  min_system_version = \"2.0.0\"\n}\n";
    let e = errors("", &[("layers/n/", Place::Under(0), newer)]);
    assert!(
        e.contains("layer `n` needs game system `s` 2.0.0 or later, and this is 1.2.0"),
        "{e}"
    );

    let for_one = "layer \"one\" {\n  system   = s\n  scenario = sc\n}\n";
    let e = errors("", &[("layers/one/", Place::Under(0), for_one)]);
    assert!(
        e.contains("is for scenario `sc`, so it goes over it, not under it"),
        "{e}"
    );
    loads("", &[("over/one/", Place::Over(0), for_one)]);

    let e = errors("", &[("layers/none/", Place::Under(0), "")]);
    assert!(
        e.contains("layers/none/ is given as a layer, but holds no `layer` block"),
        "{e}"
    );
}

#[test]
fn layers_keep_their_order_and_company() {
    let basics = layer("basics", "");
    let extra = "layer \"extra\" {\n  system = s\n  after  = [\"basics\"]\n}\n";
    loads(
        "",
        &[
            ("layers/basics/", Place::Under(0), &basics),
            ("layers/extra/", Place::Under(1), extra),
        ],
    );
    let e = errors(
        "",
        &[
            ("layers/extra/", Place::Under(0), extra),
            ("layers/basics/", Place::Under(1), &basics),
        ],
    );
    assert!(
        e.contains("layer `extra` must come after `basics`, which comes after it here"),
        "{e}"
    );

    let alone = "layer \"alone\" {\n  system   = s\n  not_with = [\"basics\"]\n}\n";
    let e = errors(
        "",
        &[
            ("layers/basics/", Place::Under(0), &basics),
            ("layers/alone/", Place::Under(1), alone),
        ],
    );
    assert!(
        e.contains("layer `alone` cannot be used with `basics`"),
        "{e}"
    );
}

#[test]
fn what_each_patch_did_is_kept_with_the_game() {
    let house = layer(
        "house",
        "patch \"harder_clubs\" {\n  target = definition.club\n  set {\n    BONK = 3\n  }\n}\npatch \"harder_stones\" {\n  target = table.items[\"stone\"]\n  set {\n    BONK = 2\n  }\n}\npatch \"no_feathers\" {\n  target = table.items[\"feather\"]\n  remove = true\n}\n",
    );
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let done: Vec<Did> = game
        .patched
        .iter()
        .map(|p| {
            (
                p.patch.clone(),
                p.did.clone(),
                p.key.clone(),
                p.was.clone(),
                p.now.clone(),
            )
        })
        .collect();
    assert_eq!(
        done,
        [
            (
                "harder_clubs".into(),
                "set".into(),
                Some("BONK".into()),
                Some("1".into()),
                Some("3".into())
            ),
            (
                "harder_stones".into(),
                "set".into(),
                Some("BONK".into()),
                Some("1".into()),
                Some("2".into())
            ),
            ("no_feathers".into(), "remove".into(), None, None, None),
        ]
    );
    assert!(
        game.patched
            .iter()
            .all(|p| p.layer.as_deref() == Some("house"))
    );

    // The value a patch wrote is known by it, wherever it went
    let span_of = |definition: &str| {
        let d = game.definition(definition).unwrap();
        d.values
            .iter()
            .find(|(n, _)| n == "BONK")
            .unwrap()
            .1
            .span
            .unwrap()
    };
    assert_eq!(game.set_by(span_of("club")).unwrap().patch, "harder_clubs");
    assert_eq!(
        game.set_by(span_of("stone")).unwrap().patch,
        "harder_stones"
    );
    let tags = game.definition("club").unwrap();
    let tags = tags
        .values
        .iter()
        .find(|(n, _)| n == "TAGS")
        .unwrap()
        .1
        .span
        .unwrap();
    assert!(game.set_by(tags).is_none());
}

#[test]
fn a_layer_says_where_it_was_and_which_version_of_its_files() {
    let house = layer("house", "");
    let game = loads("", &[("layers/house/", Place::Under(0), &house)]);
    let l = &game.layers[0];
    assert_eq!(l.folder, "layers/house/");
    assert_eq!(l.hash.len(), 64);
    let changed = layer("house", "# a comment\n");
    let again = loads("", &[("layers/house/", Place::Under(0), &changed)]);
    assert_ne!(again.layers[0].hash, l.hash);
}

#[test]
fn what_a_layer_adds_is_known_by_the_layer() {
    let house = layer(
        "house",
        r#"
definition "big_bone" {
  type = item
  name = "Big bone"
  BONK = 3
}
"#,
    );
    let game = loads("", &[("house/", Place::Under(0), &house)]);
    let bonk_of = |definition: &str| {
        let d = game.definition(definition).unwrap();
        d.values
            .iter()
            .find(|(n, _)| n == "BONK")
            .unwrap()
            .1
            .span
            .unwrap()
    };
    // Added, not patched: Explain names the layer, with no patch
    let added = game.added_by(bonk_of("big_bone")).unwrap();
    assert_eq!(added.id, "house");
    assert!(game.set_by(bonk_of("big_bone")).is_none());
    // What the game system wrote is no layer's
    assert!(game.added_by(bonk_of("club")).is_none());
}
