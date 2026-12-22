//! The workshop block: the Editor's groups of kinds, each with its label,
//! its sentence and whether a GM makes it often, and what `charming-rpg check`
//! holds it to (see The workshop block in docs/dsl/workshop.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::design::{groups, kinds};
use charming_rpg_dsl::graph::Graph;
use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {}
entity_type "monster" {
  extends = being
  attribute "HP" {
    type    = number
    default = 1
    help    = "How much more it can take"
  }
}
entity_type "item" {}
entity_type "size" {}
definition "goblin" {
  type = monster
}
definition "stick" {
  type = item
}
definition "small" {
  type = size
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

fn load(extra: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    let text = format!("{BASE}{extra}");
    load_sources(&[("test.charmrpg", &text)], true).map_err(|f| f.render())
}

const WORKSHOP: &str = r#"
workshop "s" {
  group "creatures" {
    kind "monster" {
      label = "Beast"
      help  = "Something the party may fight."
      often = true
    }
  }
  group "things" {
    label = "Things to carry"
    kind "item" {}
  }
}
"#;

#[test]
fn the_workshop_gives_kinds_their_labels_sentences_and_groups() {
    let game = load(WORKSHOP).unwrap();
    let all = kinds(&game, &Graph::of(&game));
    let monster = all.iter().find(|k| k.id == "monster").unwrap();
    assert_eq!(monster.label, "Beast");
    assert_eq!(
        monster.help.as_deref(),
        Some("Something the party may fight.")
    );
    assert!(monster.often);
    assert_eq!(monster.group.as_deref(), Some("creatures"));
    let item = all.iter().find(|k| k.id == "item").unwrap();
    assert_eq!(item.label, "Item");
    assert!(!item.often);
    assert_eq!(item.group.as_deref(), Some("things"));
    // A kind no group names is listed with the rest, as before
    let size = all.iter().find(|k| k.id == "size").unwrap();
    assert_eq!(size.group, None);
    assert_eq!(size.help, None);

    let g = groups(&game);
    let said: Vec<(&str, &str, Vec<&str>)> = g
        .iter()
        .map(|g| {
            (
                g.name.as_str(),
                g.label.as_str(),
                g.kinds.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        said,
        vec![
            ("creatures", "Creatures", vec!["monster"]),
            ("things", "Things to carry", vec!["item"]),
        ]
    );
}

#[test]
fn a_game_with_no_workshop_has_no_groups() {
    let game = load("").unwrap();
    assert!(groups(&game).is_empty());
    assert!(
        kinds(&game, &Graph::of(&game))
            .iter()
            .all(|k| k.group.is_none() && !k.often)
    );
}

#[test]
fn a_kind_the_editor_does_not_list_is_refused_with_the_closest() {
    let errors = load(
        r#"
workshop "s" {
  group "creatures" {
    kind "monstr" {}
  }
}
"#,
    )
    .unwrap_err();
    assert!(
        errors.contains("kind `monstr` of group `creatures` is no kind the Editor lists"),
        "{errors}"
    );
    assert!(errors.contains("monster"), "{errors}");
}

#[test]
fn a_kind_in_two_groups_is_refused() {
    let errors = load(
        r#"
workshop "s" {
  group "creatures" {
    kind "monster" {}
  }
  group "others" {
    kind "monster" {}
  }
}
"#,
    )
    .unwrap_err();
    assert!(
        errors
            .contains("kind `monster` is in group `creatures` already, and a kind is in one group"),
        "{errors}"
    );
}

#[test]
fn a_group_named_twice_is_refused() {
    let errors = load(
        r#"
workshop "s" {
  group "creatures" {}
  group "creatures" {}
}
"#,
    )
    .unwrap_err();
    assert!(
        errors.contains("group `creatures` of workshop `s` is there twice"),
        "{errors}"
    );
    let errors = load(
        r#"
workshop "s" {
  group "creatures" {}
}
workshop "t" {
  group "creatures" {}
}
"#,
    )
    .unwrap_err();
    assert!(
        errors.contains("group `creatures` of workshop `t` is in workshop `s` already"),
        "{errors}"
    );
}

#[test]
fn what_a_kind_says_is_checked_for_its_values() {
    let errors = load(
        r#"
workshop "s" {
  group "creatures" {
    kind "monster" {
      often  = "yes"
      colour = "red"
    }
  }
}
"#,
    )
    .unwrap_err();
    assert!(errors.contains("expected `true` or `false`"), "{errors}");
    assert!(errors.contains("colour"), "{errors}");
}

/// A monster type with a kind of its own, and three monsters of two kinds.
fn with_kinds(workshop: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    load(&format!(
        r#"
entity_type "wild" {{
  attribute "KIND" {{
    type   = enum
    values = ["dragon", "beast"]
  }}
  attribute "TAGS" {{
    type    = set(string)
    default = []
  }}
}}
definition "red" {{
  type = wild
  KIND = "dragon"
  TAGS = ["fire", "old"]
}}
definition "blue" {{
  type = wild
  KIND = "dragon"
  TAGS = ["storm"]
}}
definition "wolf" {{
  type = wild
  KIND = "beast"
}}
{workshop}"#
    ))
}

#[test]
fn a_kind_within_a_kind_holds_its_parents_with_its_values() {
    let game = with_kinds(
        r#"
workshop "s" {
  group "creatures" {
    kind "wild" {
      kind "dragons" {
        label = "Dragon"
        where = { KIND = "dragon" }

        kind "fiery" {
          where = { TAGS = "fire" }
        }
      }
    }
  }
}
"#,
    )
    .unwrap();
    let graph = Graph::of(&game);
    let all = kinds(&game, &graph);
    let kind = |id: &str| all.iter().find(|k| k.id == id).unwrap();
    assert_eq!(kind("wild").count, 3);
    let dragons = kind("wild.dragons");
    assert_eq!(dragons.label, "Dragon");
    assert_eq!(dragons.parent.as_deref(), Some("wild"));
    assert_eq!(dragons.count, 2);
    // Within a kind within a kind: both its values, a set holding one
    let fiery = kind("wild.dragons.fiery");
    assert_eq!(fiery.label, "Fiery");
    assert_eq!(fiery.parent.as_deref(), Some("wild.dragons"));
    assert_eq!(
        fiery
            .narrows
            .iter()
            .map(|(f, v)| (f.as_str(), v.as_str()))
            .collect::<Vec<_>>(),
        vec![("KIND", "dragon"), ("TAGS", "fire")]
    );
    let entries = charming_rpg_dsl::design::entries(&game, &graph, fiery, &|_| false);
    assert_eq!(
        entries.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(),
        vec!["red"]
    );
    // The groups name the kind alone, the kinds within it under it
    assert_eq!(groups(&game)[0].kinds, vec!["wild".to_string()]);

    // Each entry says which kind directly within its own holds it: the
    // dragons Dragon, not Fiery, which is within Dragon, and the wolf none
    let mut wild = charming_rpg_dsl::design::entries(&game, &graph, kind("wild"), &|_| false);
    charming_rpg_dsl::design::within(&game, &all, kind("wild"), &mut wild);
    assert_eq!(
        wild.iter()
            .map(|e| (e.key.as_str(), e.within.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("blue", Some("wild.dragons")),
            ("red", Some("wild.dragons")),
            ("wolf", None)
        ]
    );
    let mut dragons = charming_rpg_dsl::design::entries(&game, &graph, dragons, &|_| false);
    charming_rpg_dsl::design::within(&game, &all, kind("wild.dragons"), &mut dragons);
    assert_eq!(
        dragons
            .iter()
            .map(|e| (e.key.as_str(), e.within.as_deref()))
            .collect::<Vec<_>>(),
        vec![("blue", None), ("red", Some("wild.dragons.fiery"))]
    );
}

/// The design's own, each once, under the narrowest kind which holds it,
/// for the Editor's Yours: a red dragon is fiery, a blue one a dragon, and
/// the wolf a wild one alone. The rest of the game is left out here.
#[test]
fn the_designs_own_are_each_under_the_narrowest_kind() {
    let game = with_kinds(
        r#"
workshop "s" {
  group "creatures" {
    kind "wild" {
      kind "dragons" {
        where = { KIND = "dragon" }

        kind "fiery" {
          where = { TAGS = "fire" }
        }
      }
    }
  }
}
"#,
    )
    .unwrap();
    let graph = Graph::of(&game);
    let all = kinds(&game, &graph);
    let entries: Vec<_> = all
        .iter()
        .map(|k| charming_rpg_dsl::design::entries(&game, &graph, k, &|_| true))
        .collect();
    let own = charming_rpg_dsl::design::own(&all, &entries);
    assert_eq!(
        own.iter()
            .filter(|o| o.kind.starts_with("wild"))
            .map(|o| (o.key.as_str(), o.kind.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("blue", "wild.dragons"),
            ("red", "wild.dragons.fiery"),
            ("wolf", "wild")
        ]
    );
    // None of the game's own
    let entries: Vec<_> = all
        .iter()
        .map(|k| charming_rpg_dsl::design::entries(&game, &graph, k, &|_| false))
        .collect();
    assert!(charming_rpg_dsl::design::own(&all, &entries).is_empty());
}

#[test]
fn a_kind_within_a_kind_is_held_to_its_parents_fields() {
    let errors = with_kinds(
        r#"
workshop "s" {
  group "creatures" {
    kind "wild" {
      kind "dragons" {
        where = { KND = "dragon" }
      }
      kind "fish" {
        where = { KIND = "fish" }
      }
      kind "nothing" {}
      kind "fish" {
        where = { KIND = "beast" }
      }
    }
  }
}
"#,
    )
    .unwrap_err();
    assert!(
        errors.contains(
            "kind `dragons` within `wild` narrows by `KND`, which `wild` has no field of"
        ),
        "{errors}"
    );
    assert!(errors.contains("did you mean `KIND`?"), "{errors}");
    assert!(
        errors.contains(
            "narrows by `KIND` = \"fish\", which `KIND` cannot be: it is one of dragon, beast"
        ),
        "{errors}"
    );
    assert!(
        errors.contains("is within a kind, so it needs `where`"),
        "{errors}"
    );
    assert!(
        errors.contains(
            "kind `fish` of kind `wild` of group `creatures` of workshop `s` is there twice"
        ),
        "{errors}"
    );
}
