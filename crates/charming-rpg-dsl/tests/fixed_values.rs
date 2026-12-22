//! `values` on a `set(string)` or `list(string)`: each item must be one of
//! them (see Fixed values in docs/dsl/entity-types.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{AttrType, GameDefinition};

const SKILLS: &str = r#"["Acrobatics", "Arcana", "Perception"]"#;

fn system(attribute: &str, rest: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "being" {{
  attribute "SKILLS" {{
    {attribute}
  }}
}}
{rest}
entity_type "place" {{}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = hero
}}
entity "home" {{
  type = place
}}
entity "hero" {{
  type     = being
  location = home
}}
"#
    )
}

fn table(columns: &str) -> String {
    format!(
        r#"
table "monsters" {{
  source = "monsters.csv"
  key    = "id"
  type   = being
  column "id" {{
    type = string
  }}
  {columns}
}}
"#
    )
}

fn load(system: &str, csv: &str) -> Result<GameDefinition, String> {
    load_sources(
        &[("s/game.charmrpg", system), ("s/monsters.csv", csv)],
        true,
    )
    .map_err(|f| f.render())
}

fn valued(ty: &str) -> String {
    system(
        &format!("type = {ty}\n    values = {SKILLS}\n    default = []"),
        &table(""),
    )
}

#[test]
fn a_set_of_text_with_values_holds_each_item_to_them() {
    for ty in ["set(string)", "list(string)"] {
        let game = load(&valued(ty), "id,SKILLS\nowl,Arcana;Perception\n").unwrap();
        let a = &game.entity_type("being").unwrap().attributes[0];
        let (AttrType::Set(inner) | AttrType::List(inner)) = &a.ty else {
            panic!("{ty} is not a collection");
        };
        assert_eq!(
            **inner,
            AttrType::Enum(vec![
                "Acrobatics".into(),
                "Arcana".into(),
                "Perception".into()
            ])
        );
    }
}

#[test]
fn a_cell_not_among_the_values_is_refused_with_the_nearest() {
    let out = load(&valued("set(string)"), "id,SKILLS\nowl,Arcana;Percepton\n").unwrap_err();
    assert!(
        out.contains(
            "s/monsters.csv:2:5: error: `Percepton` is not one of Acrobatics, Arcana, Perception (column `SKILLS`)"
        ),
        "{out}"
    );
    assert!(out.contains("did you mean `Perception`?"), "{out}");
}

#[test]
fn case_counts() {
    let out = load(&valued("set(string)"), "id,SKILLS\nowl,arcana\n").unwrap_err();
    assert!(out.contains("`arcana` is not one of"), "{out}");
}

#[test]
fn a_long_list_is_not_said_in_the_message() {
    let many: Vec<String> = (0..12).map(|i| format!("\"V{i}\"")).collect();
    let sys = system(
        &format!(
            "type = set(string)\n    values = [{}]\n    default = []",
            many.join(", ")
        ),
        &table(""),
    );
    let out = load(&sys, "id,SKILLS\nowl,V99\n").unwrap_err();
    assert!(
        out.contains("`V99` is not one of the values of column `SKILLS`"),
        "{out}"
    );
}

#[test]
fn a_column_with_no_attribute_may_say_values_too() {
    let sys = system(
        "type = number\n    default = 0",
        &table(&format!(
            "column \"NOTES\" {{\n    type = set(string)\n    values = {SKILLS}\n  }}"
        )),
    );
    assert!(load(&sys, "id,NOTES\nowl,Arcana\n").is_ok());
    let out = load(&sys, "id,NOTES\nowl,Arcanum\n").unwrap_err();
    assert!(out.contains("`Arcanum` is not one of"), "{out}");
    assert!(out.contains("did you mean `Arcana`?"), "{out}");
}

#[test]
fn values_are_refused_on_another_type() {
    for ty in ["number", "string", "set(number)", "bool"] {
        let sys = system(&format!("type = {ty}\n    values = {SKILLS}"), "");
        let out = load(&sys, "").unwrap_err();
        assert!(
            out.contains(
                "`values` is only allowed for an enum, or a `set(string)` or `list(string)`"
            ),
            "{ty}: {out}"
        );
    }
    let sys = system(
        "type = number\n    default = 0",
        &table(&format!(
            "column \"N\" {{\n    type = number\n    values = {SKILLS}\n  }}"
        )),
    );
    let out = load(&sys, "id,N\nowl,1\n").unwrap_err();
    assert!(
        out.contains("`values` is only for a column whose type is"),
        "{out}"
    );
}

#[test]
fn a_value_listed_twice_is_refused() {
    let sys = system(
        "type = set(string)\n    values = [\"a\", \"b\", \"a\"]\n    default = []",
        "",
    );
    let out = load(&sys, "").unwrap_err();
    assert!(
        out.contains("\"a\" is in the `values` of `SKILLS` twice"),
        "{out}"
    );
}

#[test]
fn a_value_written_in_a_definition_is_held_to_them() {
    let rest = r#"
definition "owl" {
  type   = being
  SKILLS = ["Arcana", "Percepton"]
}
"#;
    let sys = system(
        &format!("type = set(string)\n    values = {SKILLS}\n    default = []"),
        rest,
    );
    let out = load(&sys, "").unwrap_err();
    assert!(
        out.contains("\"Percepton\" is not one of Acrobatics, Arcana, Perception; did you mean \"Perception\"?"),
        "{out}"
    );
}

#[test]
fn an_effect_setting_an_item_not_among_them_is_refused() {
    let rest = r#"
action "train" {
  label = "Train"
  actor = being
  effect "set" {
    attribute = self.SKILLS
    value     = ["Arcana", "Percepton"]
  }
}
"#;
    let sys = system(
        &format!("type = set(string)\n    values = {SKILLS}\n    default = []"),
        rest,
    );
    let out = load(&sys, "").unwrap_err();
    assert!(
        out.contains("\"Percepton\" is not one of Acrobatics, Arcana, Perception; did you mean \"Perception\"?"),
        "{out}"
    );
}
