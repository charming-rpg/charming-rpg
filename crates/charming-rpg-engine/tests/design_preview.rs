//! A definition as its sheet's card shows it, made alone, for the editor's
//! preview, with Explain on its values (see The editor in MVP44.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::graph::Graph;
use charming_rpg_engine::draft::{definition_card, definition_sheet, explain_definition};

/// Whiskers, with a sheet made from Food's sections.
fn whiskers() -> charming_rpg_dsl::model::GameDefinition {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/systems/whiskers");
    let game = charming_rpg_dsl::load_system(&dir).unwrap();
    let kinds = charming_rpg_dsl::design::kinds(&game, &Graph::of(&game));
    let food = kinds.iter().find(|k| k.entity_type == "food").unwrap();
    let sheet = charming_rpg_dsl::design::draft_sheet(&game, food, "draft_food");
    let mut files: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "charmrpg" || e == "csv"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    files.push(("draft_sheet.charmrpg".into(), sheet));
    let all: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    charming_rpg_dsl::load_sources(&all, false).unwrap_or_else(|f| panic!("{}", f.render()))
}

#[test]
fn a_definitions_card_shows_its_values_worked_out() {
    let game = whiskers();
    let card = definition_card(&game, "cheese", "draft_food").unwrap();
    assert_eq!(card.title, "Cheese");
    let json = serde_json::to_string(&card).unwrap();
    assert!(json.contains("\"Bulk\""), "{json}");
    assert!(json.contains("\"2\""), "{json}");
    // The crumb's Bulk is its type's default
    let crumb =
        serde_json::to_string(&definition_card(&game, "crumb", "draft_food").unwrap()).unwrap();
    assert!(crumb.contains("\"0\""), "{crumb}");
    assert!(definition_card(&game, "cheese", "nothing").is_err());
    assert!(definition_card(&game, "nothing", "draft_food").is_err());
}

#[test]
fn a_value_of_the_card_is_explained() {
    let game = whiskers();
    let e = serde_json::to_string(&explain_definition(&game, "cheese", "BULK").unwrap()).unwrap();
    assert!(e.contains("BULK") || e.contains("Bulk"), "{e}");
    assert!(explain_definition(&game, "cheese", "NOTHING").is_err());
}

/// The whole sheet, every page, as a stat block: its first page, or the
/// one asked for, each value worked out as on its card.
#[test]
fn a_definitions_whole_sheet_shows_each_page() {
    let game = whiskers();
    let sheet = definition_sheet(&game, "cheese", "draft_food", None).unwrap();
    assert_eq!(sheet.title, "Cheese");
    assert_eq!(sheet.page, sheet.pages[0].name);
    let json = serde_json::to_string(&sheet).unwrap();
    assert!(json.contains("\"Bulk\""), "{json}");
    assert!(json.contains("\"2\""), "{json}");
    let page = sheet.pages[0].name.clone();
    assert_eq!(
        definition_sheet(&game, "cheese", "draft_food", Some(&page))
            .unwrap()
            .page,
        page
    );
    assert!(definition_sheet(&game, "cheese", "draft_food", Some("nothing")).is_err());
    assert!(definition_sheet(&game, "nothing", "draft_food", None).is_err());
}
