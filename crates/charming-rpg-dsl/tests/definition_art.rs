//! A definition's `image` is held to a file of its game system's `art` folder
//! when the system is read from disk (see Definitions in docs/dsl/definitions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::PathBuf;

const SYSTEM: &str = r#"
system "stall" {
  name    = "Stall"
  version = "1"
}
entity_type "path" {}
definition "witch" {
  type  = path
  name  = "Witch"
  image = "witch.webp"
}
"#;

fn system_on_disk(name: &str, pictures: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "charming-definition-art-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("stall");
    std::fs::create_dir_all(dir.join("art")).unwrap();
    std::fs::write(dir.join("system.charmrpg"), SYSTEM).unwrap();
    for picture in pictures {
        std::fs::write(dir.join("art").join(picture), b"RIFF").unwrap();
    }
    dir
}

#[test]
fn a_definitions_picture_missing_from_the_art_folder_is_warned_of() {
    let dir = system_on_disk("there", &["witch.webp"]);
    let game = charming_rpg_dsl::load_system(&dir).unwrap();
    assert_eq!(
        game.definition("witch").unwrap().image.as_deref(),
        Some("witch.webp")
    );
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();

    // A picture missing is a warning: the system still loads, as a server
    // must not lose a game system for one picture
    let dir = system_on_disk("missing", &["other.webp"]);
    let game = charming_rpg_dsl::load_system(&dir).unwrap();
    let warned = charming_rpg_dsl::warnings_of(&game).join("\n");
    assert!(
        warned.contains("there is no picture `witch.webp`"),
        "{warned}"
    );
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

#[test]
fn sources_given_without_a_disk_are_not_held_to_a_file() {
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false).unwrap();
    assert!(game.definition("witch").is_some());
}

fn with_focus(focus: &str, image: bool) -> String {
    format!(
        "system \"stall\" {{\n  name = \"Stall\"\n  version = \"1\"\n}}\nentity_type \"path\" {{}}\ndefinition \"witch\" {{\n  type = path\n  {}\n  image_focus = {focus}\n}}\n",
        if image { "image = \"witch.webp\"" } else { "" }
    )
}

/// A picture's focus is how far down it its subject is, 0 to 100, and needs a
/// picture (see Definitions in docs/dsl/definitions.md).
#[test]
fn a_pictures_focus_is_a_percentage_of_a_picture() {
    let game =
        charming_rpg_dsl::load_sources(&[("system.charmrpg", &with_focus("20", true))], false)
            .unwrap();
    assert_eq!(game.definition("witch").unwrap().image_focus, Some(20));
    for bad in ["101", "-1", "1.5", "\"top\""] {
        let said =
            charming_rpg_dsl::load_sources(&[("system.charmrpg", &with_focus(bad, true))], false)
                .err()
                .map(|e| e.render())
                .unwrap_or_default();
        assert!(said.contains("whole number from 0 to 100"), "{bad}: {said}");
    }
    let said =
        charming_rpg_dsl::load_sources(&[("system.charmrpg", &with_focus("20", false))], false)
            .err()
            .map(|e| e.render())
            .unwrap_or_default();
    assert!(said.contains("there is no `image`"), "{said}");
}

/// A `picture` step's `art` names files the game ships: one which is not in
/// its `art` folder is an error, with the file and line (see The game's
/// own pictures in docs/dsl/choice-processes.md).
#[test]
fn a_portrait_step_names_only_pictures_the_game_ships() {
    let with = |art: &str| {
        format!(
            r#"{SYSTEM}
entity_type "hero" {{}}
choice_process "creation" {{
  label   = "Make a hero"
  creates = hero
  sheet   = hero

  step "name" {{
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }}
  step "portrait" {{
    kind  = "picture"
    label = "Portrait"
    art   = {art}
  }}
}}
view "hero" {{
  subject = viewer
  panels  = []
}}
"#
        )
    };
    let on_disk = |name: &str, art: &str| {
        let dir = system_on_disk(name, &["witch.webp"]);
        std::fs::write(dir.join("system.charmrpg"), with(art)).unwrap();
        dir
    };
    let dir = on_disk("shipped", "[\"witch.webp\"]");
    let game = charming_rpg_dsl::load_system(&dir).unwrap();
    let step = &game.choice_process.as_ref().unwrap().steps[1];
    assert_eq!(step.pictures.as_ref().unwrap().art, ["witch.webp"]);
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();

    let dir = on_disk("unshipped", "[\"witch.webp\", \"ghost.webp\"]");
    let said = charming_rpg_dsl::load_system(&dir).unwrap_err().render();
    assert!(
        said.contains("`art` names `ghost.webp`, which the game does not ship"),
        "{said}"
    );
    assert!(said.contains("system.charmrpg:"), "{said}");
    assert!(!said.contains("`witch.webp`, which"), "{said}");
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}
