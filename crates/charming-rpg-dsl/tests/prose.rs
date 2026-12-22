//! The marks in prose, held to the cases the page's reader is held to as
//! well (see Prose in docs/dsl/text-templates.md).

use charming_rpg_dsl::prose::{self, Block};
use serde_json::Value;

fn cases() -> Value {
    serde_json::from_str(include_str!("prose_cases.json")).expect("cases are JSON")
}

#[test]
fn the_reader_gives_each_cases_blocks_and_plain() {
    let cases = cases();
    for case in cases["read"].as_array().expect("read cases") {
        let (name, text) = (
            case["name"].as_str().unwrap_or(""),
            case["text"].as_str().unwrap_or(""),
        );
        let read = serde_json::to_value(prose::read(text)).expect("blocks");
        assert_eq!(read, case["blocks"], "{name}: blocks");
        assert_eq!(
            prose::plain(text),
            case["plain"].as_str().unwrap_or(""),
            "{name}: plain"
        );
    }
}

#[test]
fn blocks_read_back_from_their_json() {
    let blocks = prose::read("A **b**.\n\n- x\n\n| a |\n|:-:|\n| 1 |");
    let json = serde_json::to_string(&blocks).expect("json");
    let back: Vec<Block> = serde_json::from_str(&json).expect("back");
    assert_eq!(blocks, back);
}

#[test]
fn escape_gives_each_cases_prose_which_reads_back_as_the_value() {
    let cases = cases();
    for case in cases["escape"].as_array().expect("escape cases") {
        let (name, value) = (
            case["name"].as_str().unwrap_or(""),
            case["value"].as_str().unwrap_or(""),
        );
        assert_eq!(
            prose::escape(value),
            case["prose"].as_str().unwrap_or(""),
            "{name}"
        );
        assert_eq!(
            prose::plain(&prose::escape(value)),
            value,
            "{name}: read back"
        );
    }
}

#[test]
fn escaped_values_are_never_marks_whatever_they_hold() {
    for value in ["**x**", "*x*", "| a |", "- one", "a * b * c", "\\*", "x\\"] {
        let read = prose::read(&format!("**{}.** and on.", prose::escape(value)));
        let [Block::P(spans)] = read.as_slice() else {
            panic!("{value}: not one paragraph: {read:?}");
        };
        let strong: String = spans
            .iter()
            .filter(|s| s.strong)
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(strong, format!("{value}."), "{value}");
        assert!(spans.iter().all(|s| !s.em), "{value}: no emphasis");
    }
}

#[test]
fn warnings_give_each_cases_messages() {
    let cases = cases();
    for case in cases["warn"].as_array().expect("warn cases") {
        let (name, text) = (
            case["name"].as_str().unwrap_or(""),
            case["text"].as_str().unwrap_or(""),
        );
        let want: Vec<&str> = case["warnings"]
            .as_array()
            .expect("warnings")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(prose::warnings(text), want, "{name}");
    }
}

#[test]
fn marks_in_a_name() {
    assert!(prose::has_marks("**Bold** name"));
    assert!(prose::has_marks("- first"));
    assert!(prose::has_marks("a\n| b"));
    assert!(!prose::has_marks("Brannoc the *Bold*"));
}
