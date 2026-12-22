//! What a definition gives: `grant` blocks, a labelled function as a
//! condition the workshop offers, and a roll modifier's `scale`, `round`
//! and `at_least`, as `charming-rpg check` holds them (see What a definition
//! gives, and A roll scaled, in docs/dsl/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{GameDefinition, Given};

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "ring" {
  attribute "ATTUNED" {
    type    = bool
    default = false
  }
}
entity_type "loose" {}
entity_type "being" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "AC" {
    type    = number
    default = 10
  }
  slot "finger" {
    holds = ring
  }
  container "pack" {
    holds = loose
  }
}
entity_type "knack" {
  ability {
    holder = being
    label  = "Knacks"
  }
}
definition "radiance" {
  type = knack
  name = "Radiance"
}
status "ward" {
  applies_to = being
  label      = "Ward"
  bonus {
    AC = 2
  }
}
roll_tag "healing" {}
function "while_attuned" {
  label = "While attuned"
  param "item" {}
  value = param.item.ATTUNED
}
function "from_level" {
  label = "From the bearer's level"
  param "item" {}
  param "bearer" {}
  param "level" {
    type  = number
    label = "Level"
  }
  value = param.bearer.LEVEL >= param.level
}
entity "field" {
  type = place
}
entity "hero" {
  type     = being
  location = field
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

fn load(extra: &str) -> Result<GameDefinition, String> {
    let text = format!("{SYSTEM}{extra}");
    load_sources(&[("game.charmrpg", &text)], true).map_err(|f| f.render())
}

fn errors(extra: &str) -> String {
    load(extra).err().unwrap_or_default()
}

fn warnings(extra: &str) -> String {
    let game = load(extra).unwrap();
    charming_rpg_dsl::warnings(&game)
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_grant_gives_a_status_or_an_ability_with_its_condition_and_label() {
    let game = load(
        r#"
definition "everbright" {
  type = ring
  name = "Everbright"
  grant "ward" {
    status = ward
    label  = "While attuned: +2 AC"
    when   = while_attuned(self)
  }
  grant "radiance" {
    ability = radiance
    when    = while_attuned(self) && from_level(self, bearer, 12)
    hidden  = true
  }
}
"#,
    )
    .unwrap();
    let d = game.definition("everbright").unwrap();
    assert_eq!(d.gives.len(), 2);
    assert_eq!(d.gives[0].gives, Given::Status("ward".into()));
    assert!(d.gives[0].label.is_some() && !d.gives[0].hidden);
    assert_eq!(d.gives[1].gives, Given::Ability("radiance".into()));
    assert!(d.gives[1].hidden);
    // A labelled function, its parameter's label
    let f = game.function("from_level").unwrap();
    assert_eq!(f.label.as_deref(), Some("From the bearer's level"));
    assert_eq!(f.params[2].label.as_deref(), Some("Level"));
}

#[test]
fn a_grant_gives_one_thing() {
    let both = errors(
        r#"
definition "everbright" {
  type = ring
  grant "ward" {
    status  = ward
    ability = radiance
  }
}
"#,
    );
    assert!(
        both.contains("grant `ward` of `everbright` gives one `status` or one `ability`"),
        "{both}"
    );
    let neither = errors(
        r#"
definition "everbright" {
  type = ring
  grant "ward" {
    label = "Nothing"
  }
}
"#,
    );
    assert!(
        neither.contains("gives one `status` or one `ability`"),
        "{neither}"
    );
    let twice = errors(
        r#"
definition "everbright" {
  type = ring
  grant "ward" {
    status = ward
  }
  grant "ward" {
    status = ward
  }
}
"#,
    );
    assert!(twice.contains("has two grants named `ward`"), "{twice}");
}

#[test]
fn what_a_grant_gives_must_reach_someone_who_can_have_it() {
    // A loose thing is held only in a pack, which does not grant
    let e = errors(
        r#"
definition "pebble" {
  type = loose
  grant "ward" {
    status = ward
  }
}
"#,
    );
    assert!(
        e.contains("grant `ward` of `pebble` gives `ward`, which only being can have, and no being can hold loose in a slot, or a container which grants"),
        "{e}"
    );
}

#[test]
fn a_grants_condition_reads_self_and_bearer_and_is_a_condition() {
    let e = errors(
        r#"
definition "everbright" {
  type = ring
  grant "ward" {
    status = ward
    when   = bearer.LEVEL
  }
}
"#,
    );
    assert!(e.contains("`when`"), "{e}");
    let e = errors(
        r#"
definition "everbright" {
  type = ring
  grant "ward" {
    status = ward
    when   = bearer.NOPE > 1
  }
}
"#,
    );
    assert!(e.contains("NOPE"), "{e}");
}

#[test]
fn a_hidden_grant_with_no_condition_is_warned_of() {
    let w = warnings(
        r#"
definition "everbright" {
  type = ring
  grant "ward" {
    status = ward
    hidden = true
  }
}
"#,
    );
    assert!(
        w.contains("grant `ward` of `everbright` is hidden, and has no `when`"),
        "{w}"
    );
}

#[test]
fn a_scale_needs_its_rounding_and_goes_without_a_flag() {
    let fine = load(
        r#"
roll_modifier "halved" {
  applies_to = being
  rolls      = [healing]
  scale      = 0.5
  round      = "down"
  at_least   = 0
}
"#,
    )
    .unwrap();
    let m = &fine.roll_modifiers[0];
    assert!(m.scale.is_some() && m.at_least.is_some());
    let e = errors(
        r#"
roll_modifier "halved" {
  applies_to = being
  rolls      = [healing]
  scale      = 0.5
}
"#,
    );
    assert!(
        e.contains("scales the total, and needs `round`, as nothing is rounded by a default"),
        "{e}"
    );
    let e = errors(
        r#"
roll_modifier "halved" {
  applies_to = being
  rolls      = [healing]
  scale      = 0.5
  round      = "sideways"
}
"#,
    );
    assert!(
        e.contains("`round` must be \"down\", \"up\" or \"nearest\", not \"sideways\""),
        "{e}"
    );
    let e = errors(
        r#"
roll_modifier "halved" {
  applies_to = being
  rolls      = [healing]
  round      = "down"
  add        = 1
}
"#,
    );
    assert!(e.contains("has `round`, which is only for `scale`"), "{e}");
    let e = errors(
        r#"
status "weak" {
  applies_to = being
  label      = "Weak"
  roll_modifier {
    rolls = [healing]
    scale = "half"
    round = "down"
  }
}
"#,
    );
    assert!(e.contains("`scale`"), "{e}");
}

#[test]
fn a_grant_written_apart_joins_the_definition_it_is_of() {
    // A row's definition takes a grant beside it, as a spell's row takes
    // an action which names it
    let table = r#"
table "rings" {
  key  = "id"
  type = ring
  rows = [
    { id = "plain_ring", name = "Plain ring" },
  ]
}
definition "ring" {
  for_each   = table.rings
  type       = ring
  attributes = row
}
grant "ward" {
  of     = definition.plain_ring
  status = ward
  label  = "While attuned: +2 AC"
  when   = while_attuned(self)
}
"#;
    let game = load(table).unwrap();
    let d = game.definition("plain_ring").unwrap();
    assert_eq!(d.gives.len(), 1);
    assert_eq!(d.gives[0].name, "ward");
    assert_eq!(d.gives[0].gives, Given::Status("ward".into()));
    // `of` is needed, and must name a definition
    let e = errors("grant \"ward\" {\n  status = ward\n}\n");
    assert!(e.contains("grant `ward` needs `of`"), "{e}");
    let e = errors("grant \"ward\" {\n  of     = definition.nowhere\n  status = ward\n}\n");
    assert!(e.contains("nowhere"), "{e}");
    // One of the same name as the definition's own is refused
    let e = errors(&format!(
        "{}\ndefinition \"loop\" {{\n  type = ring\n  grant \"ward\" {{\n    status = ward\n  }}\n}}\ngrant \"ward\" {{\n  of     = definition.loop\n  status = ward\n}}\n",
        ""
    ));
    assert!(
        e.contains("definition `loop` has two grants named `ward`"),
        "{e}"
    );
    // Checked as its definition's own are
    let e = errors(
        "definition \"pebble\" {\n  type = loose\n}\ngrant \"ward\" {\n  of     = definition.pebble\n  status = ward\n}\n",
    );
    assert!(e.contains("no being can hold loose"), "{e}");
}

#[test]
fn a_holder_may_be_a_record_of_what_something_was_made_by() {
    // A slot or a container, false unless written
    let game = load(
        r#"
entity_type "origin" {}
entity_type "maker" {
  slot "birthplace" {
    holds  = origin
    record = true
  }
  container "kin" {
    holds  = origin
    record = true
  }
  container "bag" {
    holds = loose
  }
}
"#,
    )
    .unwrap();
    let maker = game.entity_type("maker").unwrap();
    let record = |name: &str| {
        maker
            .slots
            .iter()
            .chain(&maker.containers)
            .find(|h| h.name == name)
            .unwrap()
            .record
    };
    assert!(record("birthplace") && record("kin"));
    assert!(!record("bag"));
}

#[test]
fn a_record_is_not_a_deck_and_must_be_true_or_false() {
    let e = errors(
        r#"
entity_type "origin" {}
entity_type "maker" {
  container "kin" {
    holds   = origin
    ordered = true
    record  = true
  }
}
"#,
    );
    assert!(
        e.contains("`kin` is a record of what an entity was made by, and a deck is not one"),
        "{e}"
    );
    let e = errors(
        r#"
entity_type "origin" {}
entity_type "maker" {
  slot "birthplace" {
    holds  = origin
    record = "yes"
  }
}
"#,
    );
    assert!(e.contains("expected `true` or `false`"), "{e}");
}
