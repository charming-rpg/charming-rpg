//! The "Uugh!" files are kept formatted (see Tests in AGENTS.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use std::path::PathBuf;

#[test]
fn uugh_content_is_formatted() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut checked = 0;
    for dir in [
        "systems/uugh",
        "systems/dicey",
        "systems/lanterns",
        "scenarios/morning_bonk",
        "scenarios/bunny_trouble",
        "scenarios/next_morning",
        "scenarios/dicey_start",
        "scenarios/lanterns_quay",
        "scenarios/woolly_morning",
        "systems/vigil",
        "scenarios/vigil_night",
        "systems/whiskers",
        "scenarios/cheese_run",
    ] {
        let mut paths: Vec<_> = std::fs::read_dir(root.join(dir))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        paths.sort();
        for path in paths
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "charmrpg"))
        {
            let text = std::fs::read_to_string(path).unwrap();
            let formatted = charming_rpg_dsl::fmt::format(&text);
            if formatted != text {
                let first = text
                    .lines()
                    .zip(formatted.lines())
                    .position(|(a, b)| a != b);
                panic!(
                    "{} is not formatted (first difference at line {:?})",
                    path.display(),
                    first.map(|i| i + 1)
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 57);
}
