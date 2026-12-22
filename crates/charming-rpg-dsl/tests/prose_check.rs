//! What `charming-rpg check` warns of in prose: marks left open, and marks in a
//! name (see Prose in docs/dsl/text-templates.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

fn warnings(system_extra: &str, scenario_extra: &str, rest: &str) -> Vec<String> {
    let text = format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
  {system_extra}
}}
entity_type "hero" {{
  attribute "XP" {{
    type    = number
    default = 0
    {scenario_extra}
  }}
}}
entity "ann" {{
  type = hero
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
}}
{rest}"#
    );
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| {
            let line = d
                .span
                .map(|s| text[..s.start as usize].matches('\n').count() + 1)
                .unwrap_or(0);
            format!("{line}: {}", d.message)
        })
        .collect()
}

#[test]
fn good_marks_are_not_warned_of() {
    let w = warnings(
        "description = \"**Hi.** Roll 2d6 * 3, *really*.\"",
        "help = \"| a | b |\\n|---|---|\\n| 1 | 2 |\"",
        "",
    );
    assert_eq!(w, Vec::<String>::new());
}

#[test]
fn a_mark_left_open_is_warned_of_where_the_field_is_written() {
    let w = warnings("description = \"**Hi.\"", "", "");
    assert_eq!(w, vec!["5: a `**` is left open in `description`"]);
}

const FULL: &str = r#"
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
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 0
    help    = "| a |\n| b |"
  }
}
status "burning" {
  label       = "Burning"
  applies_to  = being
  description = "**oops"
}
definition "skeleton" {
  type        = being
  name        = "**Skeleton**"
  description = "x\n\n| a | b |\n|---|---|\n| 1 | 2 | 3 |"
  help        = "**open"
}
scenario "sc" {
  name        = "Sc"
  system      = s
  players     = [hero]
  description = "**open"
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
  type        = being
  location    = yard
  description = "**open"
}
encounter "hall" {
  label      = "Hall"
  place      = entity.crypt
  read_aloud = "**open"
  notes      = "**open"
  treasure   = "**open"
  creature "bones" {
    definition = definition.skeleton
  }
}
ending "end" {
  label      = "End"
  read_aloud = "**open"
  notes      = "**open"
}
"#;

#[test]
fn each_prose_field_is_checked() {
    let game = load_sources(&[("game.charmrpg", FULL)], true).unwrap();
    let all: Vec<String> = charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| {
            let line = d
                .span
                .map_or(0, |s| FULL[..s.start as usize].matches('\n').count() + 1);
            format!("{line}: {}", d.message)
        })
        .collect();
    let all = all.join("\n");
    // Each where it is written
    for want in [
        "21: a table needs a row of `---` under its header in `help`",
        "a `**` is left open in `description`",
        "a table's row has 3 cells, its header 2 in `description`",
        "a `**` is left open in `help`",
        "a `**` is left open in `read_aloud`",
        "a `**` is left open in `notes`",
        "a `**` is left open in `treasure`",
        "`name` has a `**`",
    ] {
        assert!(all.contains(want), "{want} not in\n{all}");
    }
    // Two of read_aloud, two of notes, four descriptions: three open, and a table row too long
    for (what, n) in [("read_aloud", 2), ("`notes`", 2), ("`description`", 4)] {
        assert_eq!(all.matches(what).count(), n, "{what} in\n{all}");
    }
}

#[test]
fn a_template_is_checked_with_a_stand_in_for_what_it_works_out() {
    let w = warnings("", "help = \"**${self.name}.** is fine\"", "");
    assert_eq!(w, Vec::<String>::new());
}

#[test]
fn a_mark_in_a_label_is_warned_of() {
    let w = warnings("", "label = \"- one\"", "");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].contains("`label` has a `**`, or a line starting `- ` or `|`"),
        "{w:?}"
    );
}
