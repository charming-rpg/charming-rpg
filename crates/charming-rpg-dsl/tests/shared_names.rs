//! The names of the shared tile sets, their grounds and walls, and the
//! shared themes in `content/`, which game systems and scenarios published
//! apart rely on (see Tile sets in docs/dsl/maps.md). Such a game, e.g. a fifth edition game
//! in a repository of its own, is installed with `charming-rpg install` and
//! finds them by name in the server's content directory, so renaming or
//! removing one breaks it, and no other test here would say so. The names are
//! pinned in `tests/shared_names.txt`: a name in it which the content lacks
//! fails this test. A name the content has and the list lacks does not.
//!
//! To add the new names to the list: `CHARMING_WRITE_TILESET_NAMES=1 cargo
//! test -p charming-rpg-dsl --test shared_names`. It only adds. To remove a
//! name, which is a breaking change, edit the list by hand.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeSet;
use std::path::PathBuf;

/// The names in `content/`, a line each: `tileset dungeon`, `ground
/// dungeon/flagstones`, `wall dungeon/brick` and `theme parchment`.
fn in_content() -> BTreeSet<String> {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut names = BTreeSet::new();
    for set in charming_rpg_dsl::load_tilesets(&content.join("tilesets"))
        .unwrap_or_else(|f| panic!("the tile sets do not load:\n{}", f.render()))
    {
        names.insert(format!("tileset {}", set.name));
        names.extend(
            set.grounds
                .iter()
                .map(|g| format!("ground {}/{}", set.name, g.name)),
        );
        names.extend(
            set.walls
                .iter()
                .map(|w| format!("wall {}/{}", set.name, w.name)),
        );
    }
    for entry in std::fs::read_dir(content.join("themes")).unwrap().flatten() {
        if entry.path().join("theme.charmrpg").is_file() {
            names.insert(format!("theme {}", entry.file_name().to_string_lossy()));
        }
    }
    names
}

/// What is pinned and is not in the content, with what to do about it.
fn gone(pinned: &BTreeSet<String>, now: &BTreeSet<String>) -> Option<String> {
    let gone: Vec<&String> = pinned.difference(now).collect();
    (!gone.is_empty()).then(|| {
        format!(
            "These shared names are no longer in content/: {gone:#?}\n\
             Game systems published apart (a fifth edition game, in its own repository) name shared tile \
             sets, grounds, walls and themes, so removing or renaming one breaks every such \
             game installed, and none of this repository's other tests would say so. If it \
             was removed by mistake, put it back. If it is meant, it is a breaking change: \
             record it in the API changelog in docs/API.md, with the version bump the API's \
             rules ask for, then remove its line from \
             crates/charming-rpg-dsl/tests/shared_names.txt by hand. To add the names of a \
             new tile set or theme to the list: CHARMING_WRITE_TILESET_NAMES=1 cargo test \
             -p charming-rpg-dsl --test shared_names"
        )
    })
}

#[test]
fn the_shared_names_game_systems_published_apart_rely_on_are_still_there() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/shared_names.txt");
    let now = in_content();
    let pinned: BTreeSet<String> = std::fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    if std::env::var_os("CHARMING_WRITE_TILESET_NAMES").is_some() {
        let mut text = String::from(
            "# The shared tile sets, grounds, walls and themes of content/ which game systems\n\
             # published apart rely on, by name. The test fails if one of these is gone from\n\
             # the content. Add names with CHARMING_WRITE_TILESET_NAMES=1; remove one only as\n\
             # a breaking change, by hand (see docs/dsl/maps.md).\n",
        );
        for line in pinned.iter().chain(&now).collect::<BTreeSet<_>>() {
            text.push_str(line);
            text.push('\n');
        }
        std::fs::write(&file, text).unwrap();
        return;
    }
    if let Some(said) = gone(&pinned, &now) {
        panic!("{said}");
    }
    let new: Vec<&String> = now.difference(&pinned).collect();
    if !new.is_empty() {
        eprintln!(
            "Note: these shared names are not pinned yet: {new:#?}\n\
             CHARMING_WRITE_TILESET_NAMES=1 cargo test -p charming-rpg-dsl --test shared_names adds them"
        );
    }
}

#[test]
fn a_pinned_name_the_content_lacks_is_said_and_a_new_one_is_not() {
    let now = in_content();
    assert!(now.contains("tileset dungeon"), "{now:?}");
    let mut pinned: BTreeSet<String> = ["tileset dungeon", "ground dungeon/atlantis"]
        .map(String::from)
        .into();
    let said = gone(&pinned, &now).unwrap();
    assert!(
        said.contains("ground dungeon/atlantis") && said.contains("breaking change"),
        "{said}"
    );
    assert!(!said.contains("tileset dungeon\""));
    pinned.remove("ground dungeon/atlantis");
    assert!(
        gone(&pinned, &now).is_none(),
        "a name added is not a failure"
    );
}
