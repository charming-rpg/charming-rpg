//! A file's structure, and edits made to it, which change only the text of
//! what they are for (see The text and the structure in MVP44.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::structure::{
    self, CsvEdit, Edit, Element, FileStructure, edit_csv, edit_hcl, grid, hcl, of_file,
};

/// Formatted, as `charming-rpg fmt` formats it.
const FILE: &str = r#"# The Old Mill's people

# Grok, who mills
entity "grok" {
  type     = character
  location = mill # by the wheel
  STR      = 3

  item "sack" {
    WEIGHT = 2
  }
}

entity "mill" {
  type = place
}
"#;

fn set(at: &[usize], value: &str) -> Edit {
    Edit::SetValue {
        at: at.to_vec(),
        value: value.into(),
    }
}

#[test]
fn a_file_is_its_blocks_and_attributes_with_their_comments_and_lines() {
    let elements = hcl(FILE).unwrap();
    assert_eq!(elements.len(), 2);
    let Element::Block {
        ident,
        labels,
        comment,
        line,
        end_line,
        body,
    } = &elements[0]
    else {
        panic!("{elements:?}")
    };
    assert_eq!(ident, "entity");
    assert_eq!(labels, &["grok"]);
    assert_eq!(comment.as_deref(), Some("Grok, who mills"));
    assert_eq!((*line, *end_line), (4, 12));
    assert_eq!(
        body[1],
        Element::Attribute {
            key: "location".into(),
            value: "mill".into(),
            comment: None,
            line: 6,
            end_line: 6,
        }
    );
    let Element::Block { ident, body, .. } = &body[3] else {
        panic!()
    };
    assert_eq!(ident, "item");
    assert_eq!(body.len(), 1);
    // The file's header is apart from the first block, so not its comment
    let Element::Block { comment, .. } = &elements[1] else {
        panic!()
    };
    assert_eq!(comment, &None);
}

#[test]
fn a_file_which_cannot_be_read_says_where() {
    let broken = FILE.replace("  type = place\n}", "  type = place\n");
    let e = hcl(&broken).unwrap_err();
    assert!(e.line >= 14, "{e:?}");
    let e = hcl("entity \"a {\n}\n").unwrap_err();
    assert_eq!(e.line, 1);
    assert!(e.message.contains("closing `\"`"), "{}", e.message);
}

#[test]
fn a_value_changed_changes_its_own_text_and_is_laid_out_as_the_rest() {
    let out = edit_hcl(FILE, &set(&[0, 2], "4")).unwrap();
    assert_eq!(out, FILE.replace("STR      = 3", "STR      = 4"));
    // A longer key's run is lined up again, as `charming-rpg fmt` does
    let out = edit_hcl(FILE, &set(&[0, 3, 0], "trigger.target.WEIGHT + 1")).unwrap();
    assert!(
        out.contains("    WEIGHT = trigger.target.WEIGHT + 1\n"),
        "{out}"
    );
    // The comment after a value stays
    let out = edit_hcl(FILE, &set(&[0, 1], "home")).unwrap();
    assert!(out.contains("location = home # by the wheel\n"), "{out}");
    // A value which is no value is refused, and the file is not changed
    let e = edit_hcl(FILE, &set(&[0, 2], "3 +")).unwrap_err();
    assert!(e.contains("cannot be a value"), "{e}");
    assert!(!e.contains("in quotes"), "{e}");
    // Plain words are told to go in quotes, as text, and not quoted for
    // the author, as they may be meant as names
    let e = edit_hcl(FILE, &set(&[0, 2], "A pit opens!")).unwrap_err();
    assert!(
        e.contains("if it is text, it goes in quotes, e.g. `\"A pit opens!\"`"),
        "{e}"
    );
    let e = edit_hcl(FILE, &set(&[0], "3")).unwrap_err();
    assert!(e.contains("only an attribute"), "{e}");
    let e = edit_hcl(FILE, &set(&[0, 9], "3")).unwrap_err();
    assert!(e.contains("no longer in the file"), "{e}");
}

#[test]
fn a_file_not_formatted_is_changed_only_where_it_was_changed() {
    let messy = "entity \"a\" {\n  type=place\n    STR =   3\n}\n";
    let out = edit_hcl(messy, &set(&[0, 1], "5")).unwrap();
    assert_eq!(out, "entity \"a\" {\n  type=place\n    STR =   5\n}\n");
}

#[test]
fn an_attribute_is_added_after_the_others_and_before_the_blocks() {
    let add = |at: &[usize], key: &str, value: &str| {
        edit_hcl(
            FILE,
            &Edit::AddAttribute {
                at: at.to_vec(),
                key: key.into(),
                value: value.into(),
            },
        )
    };
    let out = add(&[0], "INT", "1").unwrap();
    assert!(
        out.contains("  STR      = 3\n  INT      = 1\n\n  item \"sack\" {"),
        "{out}"
    );
    // Into a block written `{}`, opened out
    let out = edit_hcl(
        "entity_type \"place\" {}\n",
        &Edit::AddAttribute {
            at: vec![0],
            key: "label".into(),
            value: "\"Place\"".into(),
        },
    )
    .unwrap();
    assert_eq!(out, "entity_type \"place\" {\n  label = \"Place\"\n}\n");
    assert!(add(&[0], "STR", "1").unwrap_err().contains("already"));
    assert!(
        add(&[0], "2X", "1")
            .unwrap_err()
            .contains("cannot be a name")
    );
    assert!(add(&[0, 0], "X", "1").unwrap_err().contains("not a block"));
}

#[test]
fn a_block_is_added_in_a_block_or_at_the_end_of_the_file() {
    let out = edit_hcl(
        FILE,
        &Edit::AddBlock {
            at: vec![],
            ident: "entity".into(),
            labels: vec!["wheel".into()],
        },
    )
    .unwrap();
    assert!(out.ends_with("}\n\nentity \"wheel\" {}\n"), "{out}");
    let out = edit_hcl(
        FILE,
        &Edit::AddBlock {
            at: vec![1],
            ident: "item".into(),
            labels: vec!["a \"b\" ${c}".into()],
        },
    )
    .unwrap();
    assert!(
        out.contains("  type = place\n\n  item \"a \\\"b\\\" $${c}\" {}\n}\n"),
        "{out}"
    );
    // What was added reads back as given
    let Element::Block { body, .. } = &hcl(&out).unwrap()[1] else {
        panic!()
    };
    let Element::Block { labels, .. } = &body[1] else {
        panic!()
    };
    assert_eq!(labels, &["a \"b\" ${c}"]);
}

/// A block written whole replaces the block at its place, keeping the
/// comment above it, or goes after the others.
#[test]
fn a_block_written_whole_is_put_in_place_or_at_the_end() {
    let text = "# The first\nending \"a\" {\n  label = \"A\"\n}\n\n# The second\nending \"b\" {\n  label = \"B\"\n}\n";
    let block = "ending \"b\" {\n  label = \"Bee\"\n\n  effect \"x\" {\n  }\n}\n";
    let out = edit_hcl(
        text,
        &Edit::SetBlock {
            at: vec![1],
            text: block.into(),
        },
    )
    .unwrap();
    assert_eq!(
        out,
        "# The first\nending \"a\" {\n  label = \"A\"\n}\n\n# The second\nending \"b\" {\n  label = \"Bee\"\n\n  effect \"x\" {\n  }\n}\n"
    );
    let out = edit_hcl(
        text,
        &Edit::SetBlock {
            at: vec![],
            text: block.into(),
        },
    )
    .unwrap();
    assert_eq!(out, format!("{}\n\n{block}", text.trim_end()));
    // Nothing unreadable goes in
    let broken = edit_hcl(
        text,
        &Edit::SetBlock {
            at: vec![],
            text: "ending {".into(),
        },
    );
    assert!(broken.unwrap_err().contains("cannot be read"));
}

#[test]
fn an_element_is_removed_with_its_comment_and_nothing_else() {
    let out = edit_hcl(FILE, &Edit::Remove { at: vec![0] }).unwrap();
    assert_eq!(
        out,
        "# The Old Mill's people\n\nentity \"mill\" {\n  type = place\n}\n"
    );
    let out = edit_hcl(FILE, &Edit::Remove { at: vec![0, 1] }).unwrap();
    assert!(!out.contains("by the wheel"));
    assert!(out.contains("  type = character\n  STR  = 3\n"), "{out}");
    // On a line it shares, only its own text goes
    let out = edit_hcl("a { x = 1 }\n", &Edit::Remove { at: vec![0, 0] }).unwrap();
    assert_eq!(out, "a {}\n");
}

#[test]
fn removing_an_element_changes_no_text_elsewhere() {
    // Two blank lines in a heredoc are its words, not spaces to tidy
    let text = "a {\n  x = 1\n}\n\nb {\n  y = 2\n}\n\nc {\n  t = <<EOT\none\n\n\ntwo\nEOT\n}\n";
    let out = edit_hcl(text, &Edit::Remove { at: vec![1] }).unwrap();
    assert_eq!(
        out,
        "a {\n  x = 1\n}\n\nc {\n  t = <<EOT\none\n\n\ntwo\nEOT\n}\n"
    );
}

#[test]
fn a_block_is_copied_after_itself_with_a_label_of_its_own() {
    let out = edit_hcl(
        FILE,
        &Edit::Copy {
            at: vec![1],
            label: "barn".into(),
        },
    )
    .unwrap();
    assert!(
        out.ends_with(
            "entity \"mill\" {\n  type = place\n}\n\nentity \"barn\" {\n  type = place\n}\n"
        ),
        "{out}"
    );
    // With its comment
    let out = edit_hcl(
        FILE,
        &Edit::Copy {
            at: vec![0],
            label: "grak".into(),
        },
    )
    .unwrap();
    assert_eq!(out.matches("# Grok, who mills").count(), 2);
    assert!(
        out.contains("}\n\n# Grok, who mills\nentity \"grak\" {"),
        "{out}"
    );
}

#[test]
fn an_element_moves_past_its_neighbour() {
    let out = edit_hcl(
        FILE,
        &Edit::Move {
            at: vec![1],
            by: -1,
        },
    )
    .unwrap();
    assert!(
        out.starts_with("# The Old Mill's people\n\nentity \"mill\" {\n  type = place\n}\n\n# Grok, who mills\nentity \"grok\""),
        "{out}"
    );
    assert_eq!(hcl(&out).unwrap().len(), 2);
    // And back again is the file as it was
    let back = edit_hcl(
        &out,
        &Edit::Move {
            at: vec![1],
            by: -1,
        },
    )
    .unwrap();
    assert_eq!(back, FILE);
    let out = edit_hcl(
        FILE,
        &Edit::Move {
            at: vec![0, 0],
            by: 1,
        },
    )
    .unwrap();
    assert!(
        out.contains("  location = mill # by the wheel\n  type     = character\n"),
        "{out}"
    );
    assert!(
        edit_hcl(
            FILE,
            &Edit::Move {
                at: vec![0],
                by: -1
            }
        )
        .unwrap_err()
        .contains("first")
    );
    assert!(
        edit_hcl(FILE, &Edit::Move { at: vec![1], by: 1 })
            .unwrap_err()
            .contains("last")
    );
}

#[test]
fn a_file_which_cannot_be_read_is_not_edited() {
    let e = edit_hcl("entity {", &set(&[0, 0], "1")).unwrap_err();
    assert!(e.contains("changed in the text"), "{e}");
}

const CSV: &str =
    "id,name,description,BONK\nclub,Club,\"A club, heavy\",2\n\nstone,Stone,A stone.,1\n";

#[test]
fn a_csv_file_is_its_columns_and_rows() {
    let g = grid(CSV).unwrap();
    assert_eq!(g.columns, ["id", "name", "description", "BONK"]);
    assert_eq!(g.rows.len(), 2);
    assert_eq!(g.rows[0].cells[2], "A club, heavy");
    assert_eq!(g.rows[1].line, 4);
    let e = grid("id\n\"open\n").unwrap_err();
    assert_eq!(e.line, 2);
    assert!(matches!(of_file("a.csv", CSV), Ok(FileStructure::Csv(_))));
    assert!(matches!(of_file("a.txt", "hi"), Ok(FileStructure::Text)));
}

#[test]
fn a_cell_changed_changes_only_itself_the_rest_as_written() {
    let out = edit_csv(
        CSV,
        &CsvEdit::SetCell {
            row: 1,
            column: 3,
            value: "5".into(),
        },
    )
    .unwrap();
    assert_eq!(out, CSV.replace("A stone.,1", "A stone.,5"));
    let out = edit_csv(
        CSV,
        &CsvEdit::SetCell {
            row: 1,
            column: 2,
            value: "Round, \"smooth\"".into(),
        },
    )
    .unwrap();
    assert!(
        out.contains("stone,Stone,\"Round, \"\"smooth\"\"\",1\n"),
        "{out}"
    );
    // The quoted cell elsewhere is kept as written
    assert!(out.contains("\"A club, heavy\""));
    assert!(
        edit_csv(
            CSV,
            &CsvEdit::SetCell {
                row: 1,
                column: 9,
                value: String::new()
            }
        )
        .unwrap_err()
        .contains("4 columns")
    );
}

#[test]
fn rows_are_added_removed_and_copied() {
    let out = edit_csv(
        CSV,
        &CsvEdit::AddRow {
            after: Some(0),
            cells: vec!["bone".into(), "Bone".into()],
        },
    )
    .unwrap();
    assert!(out.contains("heavy\",2\nbone,Bone,,\n\nstone"), "{out}");
    let out = edit_csv(
        "id,name\na,A",
        &CsvEdit::AddRow {
            after: None,
            cells: vec!["b".into(), "B".into()],
        },
    )
    .unwrap();
    assert_eq!(out, "id,name\na,A\nb,B\n");
    let out = edit_csv(CSV, &CsvEdit::RemoveRow { row: 0 }).unwrap();
    assert_eq!(out, "id,name,description,BONK\n\nstone,Stone,A stone.,1\n");
    let out = edit_csv(
        CSV,
        &CsvEdit::CopyRow {
            row: 0,
            key: "big_club".into(),
        },
    )
    .unwrap();
    assert!(
        out.contains("club,Club,\"A club, heavy\",2\nbig_club,Club,\"A club, heavy\",2\n"),
        "{out}"
    );
}

/// Every element of an element, with its place.
fn attributes(elements: &[Element], at: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, String)>) {
    for (i, e) in elements.iter().enumerate() {
        at.push(i);
        match e {
            Element::Attribute { value, .. } => out.push((at.clone(), value.clone())),
            Element::Block { body, .. } => attributes(body, at, out),
        }
        at.pop();
    }
}

/// Every HCL file of the content reads, and each attribute set to its own
/// value leaves its file as it was, to the byte.
#[test]
fn every_value_in_the_content_set_to_itself_changes_nothing() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut files = 0;
    let mut values = 0;
    let mut todo = vec![root];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
                continue;
            }
            let name = path.to_string_lossy().into_owned();
            if !(name.ends_with(".charmrpg") || name.ends_with(".csv")) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            if name.ends_with(".csv") {
                grid(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            }
            if !name.ends_with(".charmrpg") {
                continue;
            }
            files += 1;
            let elements = hcl(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let mut found = Vec::new();
            attributes(&elements, &mut Vec::new(), &mut found);
            // At most every seventh, as Kinetic Campus alone has thousands
            for (at, value) in found.iter().step_by(7) {
                let out = edit_hcl(&text, &set(at, value))
                    .unwrap_or_else(|e| panic!("{name} {at:?}: {e}"));
                assert!(out == text, "{name} {at:?} `{value}` changed the file");
                values += 1;
            }
        }
    }
    assert!(files > 50 && values > 500, "{files} files, {values} values");
}

/// A map written back from a world replaces the geometry of the design's
/// `map` block, its grid, walls, terrain and regions, and keeps the rest as
/// written: its name, layers, triggers and their comments (see Exporting a
/// map in docs/engine/maps.md). A wall still where it was keeps its comment.
#[test]
fn a_map_taken_back_keeps_what_is_not_its_geometry() {
    let design = r#"# The yard

# Where it starts
map "yard" {
  type    = place
  name    = "The yard"
  grid    = "square"
  columns = 10
  rows    = 8
  scale   = 5

  # The old wall
  wall {
    points = [point(0, 0), point(4, 0)]
  }

  # Notes for the GM
  layer "notes" {
    visible = false
  }

  # When someone comes in
  trigger "in" {
    cells = [point(1, 1)]
    on    = "enter"
  }
}

entity "ug" {
  type = being
}
"#;
    let written = r#"map "yard" {
  type    = place
  name    = "The yard"
  grid    = "square"
  columns = 12
  rows    = 8
  scale   = 5
  ambient = 2
  fog     = "off"

  wall {
    points = [point(0, 0), point(4, 0)]
    stops  = ["move", "senses"]
  }

  wall {
    points = [point(6, 0), point(6, 5)]
    stops  = ["move"]
  }

  region "pit" {
    cells = [point(2, 2)]
  }
}
"#;
    let taken = charming_rpg_dsl::structure::take_map(design, "yard", written)
        .unwrap()
        .unwrap();
    assert_eq!(
        taken,
        r#"# The yard

# Where it starts
map "yard" {
  type    = place
  name    = "The yard"
  grid    = "square"
  columns = 12
  rows    = 8
  scale   = 5

  # The old wall
  wall {
    points = [point(0, 0), point(4, 0)]
  }

  wall {
    points = [point(6, 0), point(6, 5)]
    stops  = ["move"]
  }

  region "pit" {
    cells = [point(2, 2)]
  }

  # Notes for the GM
  layer "notes" {
    visible = false
  }

  # When someone comes in
  trigger "in" {
    cells = [point(1, 1)]
    on    = "enter"
  }
}

entity "ug" {
  type = being
}
"#
    );
    // Nor is any text but the map's, in a file not formatted
    let unformatted = "map \"yard\" {\n  type = place\n  grid = \"square\"\n  columns = 12\n  rows = 8\n  scale = 5\n}\n\nentity \"ug\" {\n  type = being\n  note = <<EOT\none\n\n\ntwo\nEOT\n}\n";
    let taken = charming_rpg_dsl::structure::take_map(unformatted, "yard", written)
        .unwrap()
        .unwrap();
    assert!(taken.contains("<<EOT\none\n\n\ntwo\nEOT"), "{taken}");
    assert!(taken.contains("region \"pit\""), "{taken}");
    // A file without the map is not changed
    assert_eq!(
        charming_rpg_dsl::structure::take_map("entity \"ug\" {}\n", "yard", written).unwrap(),
        None
    );
}

const PARTY: &str = r#"# Pip, made by hand
entity "pip" {
  location = warren
  at       = point(1, 2)

  # Made in the workshop
  choices {
    version = "1"

    step "name" { text = "Pip" }
  }
}

entity "spare" {
  location = warren
}
"#;

const CHOICES: &str =
    "  choices {\n    version = \"2\"\n\n    step \"name\" { text = \"Pippa\" }\n  }\n";

/// The character maker's choices replace an entity's, and only them: its
/// place, its comments and the rest of the file stay as written.
#[test]
fn an_entitys_choices_are_replaced_and_nothing_else() {
    let out = structure::set_entity_choices(PARTY, "pip", CHOICES)
        .unwrap()
        .unwrap();
    assert_eq!(
        out,
        PARTY.replace(
            "  choices {\n    version = \"1\"\n\n    step \"name\" { text = \"Pip\" }\n  }\n",
            CHOICES
        )
    );
    assert!(
        out.contains("  # Made in the workshop\n  choices {"),
        "{out}"
    );
    // One with none has them added at its end
    let out = structure::set_entity_choices(PARTY, "spare", CHOICES)
        .unwrap()
        .unwrap();
    assert!(
        out.ends_with("entity \"spare\" {\n  location = warren\n\n  choices {\n    version = \"2\"\n\n    step \"name\" { text = \"Pippa\" }\n  }\n}\n"),
        "{out}"
    );
    // No such entity
    assert_eq!(
        structure::set_entity_choices(PARTY, "nobody", CHOICES).unwrap(),
        None
    );
}

/// What the GM gives a character beside its choices (see Given by the GM, in
/// For a design in docs/page/making-a-character.md): a value written among its attributes, before its
/// choices, written again in place and taken out; and an item written after it,
/// and taken back.
#[test]
fn a_value_and_an_item_are_given_beside_a_characters_choices() {
    let out = structure::set_entity_value(PARTY, "pip", "BRAWN", Some("3"))
        .unwrap()
        .unwrap();
    assert!(
        out.contains(
            "  at       = point(1, 2)\n  BRAWN    = 3\n\n  # Made in the workshop\n  choices {"
        ),
        "{out}"
    );
    let again = structure::set_entity_value(&out, "pip", "BRAWN", Some("4"))
        .unwrap()
        .unwrap();
    assert!(again.contains("  BRAWN    = 4\n"), "{again}");
    assert!(!again.contains("= 3"), "{again}");
    let gone = structure::set_entity_value(&again, "pip", "BRAWN", None)
        .unwrap()
        .unwrap();
    assert_eq!(gone, PARTY);
    // Taking out one not written changes nothing
    assert_eq!(
        structure::set_entity_value(PARTY, "pip", "BRAWN", None)
            .unwrap()
            .unwrap(),
        PARTY
    );
    assert_eq!(
        structure::set_entity_value(PARTY, "nobody", "BRAWN", Some("3")).unwrap(),
        None
    );
    // A file which cannot be read is said to be, as by its siblings, not
    // taken for one without the entity
    for broken in [
        structure::set_entity_value("entity {", "pip", "BRAWN", Some("3")),
        structure::set_entity_at("entity {", "pip", "point(1, 1)"),
    ] {
        assert!(broken.unwrap_err().contains("cannot be read"));
    }

    let item = "entity \"pip_cudgel\" {\n  definition = cudgel\n  location   = pip\n  holder     = \"weapon\"\n}\n";
    let out = structure::add_after_entity(PARTY, "pip", item)
        .unwrap()
        .unwrap();
    assert!(
        out.contains("  }\n}\n\nentity \"pip_cudgel\" {\n  definition = cudgel\n  location   = pip\n  holder     = \"weapon\"\n}\n\nentity \"spare\" {"),
        "{out}"
    );
    let back = structure::remove_entity(&out, "pip_cudgel")
        .unwrap()
        .unwrap();
    assert_eq!(back, PARTY);
    assert_eq!(
        structure::add_after_entity(PARTY, "nobody", item).unwrap(),
        None
    );
    assert_eq!(structure::remove_entity(PARTY, "nobody").unwrap(), None);
}

#[test]
fn a_character_is_added_to_the_players() {
    let scenario = "scenario \"warren\" {\n  name    = \"The Warren\"\n  system  = burrow\n  players = [pip, spare]\n}\n";
    let out = structure::add_player(scenario, "rook").unwrap().unwrap();
    assert!(out.contains("  players = [pip, spare, rook]\n"), "{out}");
    // One there already is not added twice
    assert_eq!(
        structure::add_player(scenario, "pip").unwrap().unwrap(),
        scenario
    );
    // `player` becomes `players`
    let one =
        "scenario \"warren\" {\n  name   = \"The Warren\"\n  system = burrow\n  player = pip\n}\n";
    let out = structure::add_player(one, "rook").unwrap().unwrap();
    assert!(out.contains("players = [pip, rook]\n"), "{out}");
    assert!(!out.contains("player ="), "{out}");
    // A scenario with none has them
    let none = "scenario \"warren\" {\n  name   = \"The Warren\"\n  system = burrow\n}\n";
    let out = structure::add_player(none, "rook").unwrap().unwrap();
    assert!(out.contains("players = [rook]\n"), "{out}");
    // A file with no scenario
    assert_eq!(structure::add_player(PARTY, "rook").unwrap(), None);
}

/// What the dice showed, or a designer's note, above a step is kept when
/// the choices are written again by a draft which does not know it.
#[test]
fn a_steps_comment_is_kept_when_its_choices_are_written_again() {
    let party = PARTY.replace(
        "    step \"name\" { text = \"Pip\" }\n",
        "    # Her mother's name\n    step \"name\" { text = \"Pip\" }\n",
    );
    let out = structure::set_entity_choices(&party, "pip", CHOICES)
        .unwrap()
        .unwrap();
    assert!(
        out.contains("    # Her mother's name\n    step \"name\" { text = \"Pippa\" }\n"),
        "{out}"
    );
    // One the new block says of its own replaces it
    let own = CHOICES.replace("    step \"name\"", "    # 1d6: 4\n    step \"name\"");
    let out = structure::set_entity_choices(&party, "pip", &own)
        .unwrap()
        .unwrap();
    assert!(!out.contains("mother"), "{out}");
}

#[test]
fn a_maps_block_is_given_the_blocks_a_recipe_made_inside_it() {
    let file = "scenario \"s\" {\n  system = x\n}\n\n# The yard\nmap \"yard\" {\n  grid = \"square\"\n\n  region \"pit\" {\n    cells = [point(1, 1)]\n  }\n}\n\nentity \"hero\" {}\n";
    let child = "region \"trap\" {\n  cells = [point(2, 2)]\n}\n".to_string();
    let (at, block) = structure::map_with(
        file,
        "yard",
        &[
            child.clone(),
            "trigger \"trap\" {\n  on = \"enter\"\n}\n".to_string(),
        ],
    )
    .unwrap()
    .unwrap();
    // The map is the second element of the file, as an edit counts them
    assert_eq!(at, 1);
    assert_eq!(
        block,
        "map \"yard\" {\n  grid = \"square\"\n\n  region \"pit\" {\n    cells = [point(1, 1)]\n  }\n\n  region \"trap\" {\n    cells = [point(2, 2)]\n  }\n\n  trigger \"trap\" {\n    on = \"enter\"\n  }\n}"
    );
    // Put in the file as the page does, in place of the block, with its
    // comment kept and the rest as it was
    let out = edit_hcl(
        file,
        &Edit::SetBlock {
            at: vec![at],
            text: block,
        },
    )
    .unwrap();
    assert!(out.contains("# The yard\nmap \"yard\" {"), "{out}");
    assert!(out.contains("trigger \"trap\""), "{out}");
    assert!(out.ends_with("entity \"hero\" {}\n"), "{out}");
    let elements = hcl(&out).unwrap();
    assert_eq!(elements.len(), 3);
    // A map the file does not have
    assert_eq!(structure::map_with(file, "cellar", &[child]).unwrap(), None);
    // A file which cannot be read
    assert!(structure::map_with("map \"yard\" {", "yard", &[]).is_err());
}

#[test]
fn a_map_taken_back_unchanged_stays_as_written() {
    // A comment on a value, one inside the block, and no `ambient`, `fog` or
    // wall `stops`, which the map writes where they are the usual
    let design = r#"# The yard
map "yard" {
  type = place
  name = "The yard"

  # Ten across, so the hall fits
  grid    = "square"
  columns = 10
  rows    = 8
  scale   = 5

  # Along the north
  wall {
    points = [point(0, 0), point(4, 0)]
  }

  # The pit
  region "pit" {
    cells = [point(2, 2)]
  }
}
"#;
    let written = r#"map "yard" {
  type    = place
  name    = "The yard"
  grid    = "square"
  columns = 10
  rows    = 8
  scale   = 5
  ambient = 2
  fog     = "off"

  wall {
    points = [point(0, 0), point(4, 0)]
    stops  = ["move", "senses"]
  }

  region "pit" {
    cells = [point(2, 2)]
  }
}
"#;
    let taken = charming_rpg_dsl::structure::take_map(design, "yard", written)
        .unwrap()
        .unwrap();
    assert_eq!(taken, design);
    // What the author wrote stays, the usual or not
    let kept = design
        .replace("scale   = 5\n", "scale   = 5\n  fog     = \"off\"\n")
        .replace(
            "(4, 0)]\n",
            "(4, 0)]\n    stops  = [\"move\", \"senses\"]\n",
        );
    let taken = charming_rpg_dsl::structure::take_map(&kept, "yard", written)
        .unwrap()
        .unwrap();
    assert_eq!(taken, kept);
    // A light which is not the usual, 2, is written though the design had none
    let dark = written.replace("ambient = 2", "ambient = 0");
    let taken = charming_rpg_dsl::structure::take_map(design, "yard", &dark)
        .unwrap()
        .unwrap();
    assert!(taken.contains("ambient = 0"), "{taken}");
}

/// Text in quotes which runs on to the next line is unreadable, as the
/// loader refuses it, where it opens
#[test]
fn text_in_quotes_which_runs_on_is_unreadable() {
    let unreadable = hcl("r {\n  l = \"one\ntwo\"\n}\n").unwrap_err();
    assert_eq!(
        (unreadable.line, unreadable.column),
        (2, 7),
        "{unreadable:?}"
    );
    assert!(unreadable.message.contains("no closing"), "{unreadable:?}");
}

/// A string with a line in it is read by HCL's parser, and its second line
/// may look like a comment above the next element: that element's lines
/// then start inside the string, and moving it past the string was a slice
/// from the end of the one to the start of the other.
#[test]
fn an_element_whose_lines_run_into_another_is_not_moved() {
    let text = "r {\n  l = \"\n#\"\n  e = (d)\n}\n";
    let moved = edit_hcl(
        text,
        &Edit::Move {
            at: vec![0, 1],
            by: -1,
        },
    );
    assert!(moved.is_err(), "{moved:?}");
}
