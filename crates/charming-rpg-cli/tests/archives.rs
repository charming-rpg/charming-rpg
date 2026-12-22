//! Archives on the command line (see Archives in docs/server/api-server.md): a scenario's
//! folder packed, verified, unpacked and checked as an archive, the same
//! archive each time, its lineage kept in the folder.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn content(rest: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(rest)
}

fn charming(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(args)
        .output()
        .unwrap()
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A copy of a scenario's folder, so packing it writes nothing in the tree.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let into = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copied(&path, &into);
        } else {
            std::fs::copy(&path, &into).unwrap();
        }
    }
}

#[test]
fn a_scenario_is_packed_verified_unpacked_and_checked() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("morning_bonk");
    copied(&content("scenarios/morning_bonk"), &folder);
    let archive = dir.path().join("morning_bonk.charm");
    let system = content("systems/uugh");
    let pack = |to: &Path| {
        charming(&[
            "pack".as_ref(),
            folder.as_os_str(),
            to.as_os_str(),
            "--author".as_ref(),
            "Ann Example".as_ref(),
            "--licence".as_ref(),
            "CC-BY-4.0".as_ref(),
            "--system".as_ref(),
            system.as_os_str(),
        ])
    };
    let packed = pack(&archive);
    assert!(packed.status.success(), "{}", said(&packed));
    let words = said(&packed);
    assert!(words.starts_with("Morning Bonk"), "{words}");
    assert!(
        words.contains("a scenario by Ann Example, CC-BY-4.0"),
        "{words}"
    );
    assert!(words.contains("Plays with uugh"), "{words}");
    // Its lineage kept in the folder, so packed again it is the same
    assert!(folder.join(".charming-lineage").is_file());
    let again = dir.path().join("again.charm");
    assert!(pack(&again).status.success());
    assert_eq!(
        std::fs::read(&archive).unwrap(),
        std::fs::read(&again).unwrap()
    );

    let verified = charming(&["verify".as_ref(), archive.as_os_str()]);
    assert!(verified.status.success(), "{}", said(&verified));
    assert!(said(&verified).contains("each as the manifest says"));

    // Checked as the folder it holds, beside its game system
    let checked = charming(&["check".as_ref(), system.as_os_str(), archive.as_os_str()]);
    assert!(checked.status.success(), "{}", said(&checked));

    let out = dir.path().join("out");
    let unpacked = charming(&["unpack".as_ref(), archive.as_os_str(), out.as_os_str()]);
    assert!(unpacked.status.success(), "{}", said(&unpacked));
    assert!(out.join("charming-archive.json").is_file());
    assert!(out.join("scenario/scenario.charmrpg").is_file());
    // Not into a folder with something in it
    let refused = charming(&["unpack".as_ref(), archive.as_os_str(), out.as_os_str()]);
    assert!(!refused.status.success());
    assert!(said(&refused).contains("not empty"), "{}", said(&refused));

    // Changed on the way, it is refused
    let mut bytes = std::fs::read(&archive).unwrap();
    let name = b"scenario/scenario.charmrpg";
    let at = bytes.windows(name.len()).position(|w| w == name).unwrap() + name.len();
    bytes[at + 2] ^= 0xff;
    let broken = dir.path().join("broken.charm");
    std::fs::write(&broken, bytes).unwrap();
    let refused = charming(&["verify".as_ref(), broken.as_os_str()]);
    assert!(!refused.status.success());
    assert!(
        said(&refused).contains("is not taken"),
        "{}",
        said(&refused)
    );
}

#[test]
fn a_lineage_which_cannot_be_read_is_not_made_again() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("morning_bonk");
    copied(&content("scenarios/morning_bonk"), &folder);
    let lineage = folder.join(".charming-lineage");
    std::fs::write(&lineage, b"\xff\xfe not text\n").unwrap();
    let archive = dir.path().join("morning_bonk.charm");
    let packed = charming(&[
        "pack".as_ref(),
        folder.as_os_str(),
        archive.as_os_str(),
        "--system".as_ref(),
        content("systems/uugh").as_os_str(),
    ]);
    assert!(!packed.status.success(), "{}", said(&packed));
    assert!(
        said(&packed).contains("cannot read the lineage"),
        "{}",
        said(&packed)
    );
    assert_eq!(std::fs::read(&lineage).unwrap(), b"\xff\xfe not text\n");
}

/// A content directory made new, with the themes and the one tile set which
/// Pipsqueak's scenarios use, as the server finds them.
fn fresh_content(under: &Path) -> PathBuf {
    let content = under.join("content");
    copied(&content_dir("themes"), &content.join("themes"));
    copied(
        &content_dir("tilesets/undergrowth"),
        &content.join("tilesets/undergrowth"),
    );
    content
}

fn content_dir(rest: &str) -> PathBuf {
    content(rest)
}

/// Every file under `dir` with its bytes, by its path, but for lineages.
fn tree(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                out.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Pipsqueak and a scenario of it, copied into a content directory of their
/// own with the themes and tile set they use, so packing writes nothing in
/// the tree, and finds them as a designer's own tree does: their folders.
fn pipsqueak_copies(dir: &Path) -> (PathBuf, PathBuf) {
    let tree = fresh_content(dir);
    let system = tree.join("systems/pipsqueak");
    let scenario = tree.join("scenarios/pipsqueak_cat");
    copied(&content("systems/pipsqueak"), &system);
    copied(&content("scenarios/pipsqueak_cat"), &scenario);
    (system, scenario)
}

fn pack_system(system: &Path, scenario: &Path, to: &Path) -> Output {
    charming(&[
        "pack".as_ref(),
        system.as_os_str(),
        to.as_os_str(),
        "--with".as_ref(),
        scenario.as_os_str(),
        "--author".as_ref(),
        "Ann Example".as_ref(),
        "--licence".as_ref(),
        "CC-BY-4.0".as_ref(),
        "--attribution".as_ref(),
        "Built on the SRD.".as_ref(),
    ])
}

fn install(archive: &Path, content: &Path, more: &[&str]) -> Output {
    let mut args: Vec<&std::ffi::OsStr> = vec![
        "install".as_ref(),
        archive.as_os_str(),
        "--content".as_ref(),
        content.as_os_str(),
    ];
    args.extend(more.iter().map(std::ffi::OsStr::new));
    charming(&args)
}

#[test]
fn a_game_system_is_packed_the_same_each_time_and_installed_with_its_scenario() {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = pipsqueak_copies(&dir.path().join("designer"));
    let archive = dir.path().join("pipsqueak.charm");
    let packed = pack_system(&system, &scenario, &archive);
    assert!(packed.status.success(), "{}", said(&packed));
    let words = said(&packed);
    assert!(words.starts_with("Pipsqueak"), "{words}");
    assert!(
        words.contains("a game system by Ann Example, CC-BY-4.0"),
        "{words}"
    );
    assert!(words.contains("Built on the SRD."), "{words}");
    assert!(
        words.contains("Carries the scenarios pipsqueak_cat"),
        "{words}"
    );
    // What it relies on and does not carry, from what its content names
    assert!(
        words.contains("Needs the tile set undergrowth and the theme pipsqueak\n"),
        "{words}"
    );
    assert!(system.join(".charming-lineage").is_file());
    // The same archive again
    let again = dir.path().join("again.charm");
    assert!(pack_system(&system, &scenario, &again).status.success());
    assert_eq!(
        std::fs::read(&archive).unwrap(),
        std::fs::read(&again).unwrap()
    );
    let verified = charming(&["verify".as_ref(), archive.as_os_str()]);
    assert!(verified.status.success(), "{}", said(&verified));
    let out = dir.path().join("out");
    let unpacked = charming(&["unpack".as_ref(), archive.as_os_str(), out.as_os_str()]);
    assert!(unpacked.status.success(), "{}", said(&unpacked));
    assert!(out.join("system/system.charmrpg").is_file());
    assert!(out.join("system/LICENCE.md").is_file());
    assert!(
        out.join("scenarios/pipsqueak_cat/scenario.charmrpg")
            .is_file()
    );

    // Installed into a content directory with the themes and tile sets
    let content = fresh_content(&dir.path().join("server"));
    let done = install(&archive, &content, &[]);
    assert!(done.status.success(), "{}", said(&done));
    let words = said(&done);
    assert!(
        words.starts_with("Installed Pipsqueak 0.1.0, a game system with 1 scenario"),
        "{words}"
    );
    assert!(
        words.contains("pipsqueak, which is new") || words.contains("pipsqueak is in"),
        "{words}"
    );
    let mut held = tree(&content.join("systems/pipsqueak"));
    let lineage = held.remove(".charming-lineage").unwrap();
    let mut source = tree(&system);
    source.remove(".charming-lineage");
    assert_eq!(held, source);
    let mut held = tree(&content.join("scenarios/pipsqueak_cat"));
    assert_eq!(held.remove(".charming-lineage").unwrap(), lineage);
    assert_eq!(held, tree(&scenario));
    // Nothing is left beside them
    for folder in ["systems", "scenarios"] {
        let names: Vec<_> = std::fs::read_dir(content.join(folder))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }
    // The server's own check of what is installed
    let checked = charming(&[
        "check".as_ref(),
        content.join("systems/pipsqueak").as_os_str(),
        content.join("scenarios/pipsqueak_cat").as_os_str(),
    ]);
    assert!(checked.status.success(), "{}", said(&checked));
}

#[test]
fn a_scenario_packed_with_its_game_system_says_the_tile_sets_its_maps_name() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("bonk_field");
    copied(&content("scenarios/bonk_field"), &folder);
    let archive = dir.path().join("bonk_field.charm");
    let system = content("systems/uugh");
    let packed = charming(&[
        "pack".as_ref(),
        folder.as_os_str(),
        archive.as_os_str(),
        "--system".as_ref(),
        system.as_os_str(),
    ]);
    assert!(packed.status.success(), "{}", said(&packed));
    assert!(
        said(&packed).contains("Needs the tile sets dungeon, plains\n"),
        "{}",
        said(&packed)
    );
}

#[test]
fn a_game_system_needing_a_tile_set_the_content_lacks_is_refused_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = pipsqueak_copies(&dir.path().join("designer"));
    let archive = dir.path().join("pipsqueak.charm");
    assert!(pack_system(&system, &scenario, &archive).status.success());
    let verified = charming(&["verify".as_ref(), archive.as_os_str()]);
    assert!(
        said(&verified).contains("Needs the tile set undergrowth and the theme pipsqueak"),
        "{}",
        said(&verified)
    );
    // A content directory with the theme, but not the tile set; and with
    // neither
    for (keep_theme, named) in [
        (true, "the tile set undergrowth"),
        (false, "the tile set undergrowth and the theme pipsqueak"),
    ] {
        let content = dir.path().join(format!("server_{keep_theme}"));
        std::fs::create_dir_all(content.join("tilesets/dungeon")).unwrap();
        std::fs::write(content.join("tilesets/dungeon/tileset.charmrpg"), "").unwrap();
        if keep_theme {
            copied(&content_dir("themes"), &content.join("themes"));
        }
        let before = tree(&content);
        let done = install(&archive, &content, &[]);
        assert!(!done.status.success(), "{}", said(&done));
        let words = said(&done);
        assert!(words.contains(named), "{words}");
        assert!(words.contains("content/tilesets/"), "{words}");
        assert_eq!(tree(&content), before, "nothing is written");
        assert!(!content.join("systems").exists());
        assert!(!content.join("scenarios").exists());
    }
}

#[test]
fn a_newer_version_replaces_the_older_and_a_hand_made_folder_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = pipsqueak_copies(&dir.path().join("designer"));
    let older = dir.path().join("older.charm");
    assert!(pack_system(&system, &scenario, &older).status.success());
    let content = fresh_content(&dir.path().join("server"));
    assert!(install(&older, &content, &[]).status.success());

    // The next version of the same folder, so of the same lineage
    let file = system.join("system.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("version     = \"0.1.0\""));
    std::fs::write(
        &file,
        text.replace("version     = \"0.1.0\"", "version     = \"0.2.0\""),
    )
    .unwrap();
    let newer = dir.path().join("newer.charm");
    assert!(pack_system(&system, &scenario, &newer).status.success());
    let done = install(&newer, &content, &[]);
    assert!(done.status.success(), "{}", said(&done));
    let words = said(&done);
    assert!(words.contains("replacing its version 0.1.0"), "{words}");
    let installed =
        std::fs::read_to_string(content.join("systems/pipsqueak/system.charmrpg")).unwrap();
    assert!(installed.contains("version     = \"0.2.0\""));
    for folder in ["systems", "scenarios"] {
        let names: Vec<_> = std::fs::read_dir(content.join(folder))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    // A folder made by hand is not replaced, unless it is asked for
    let by_hand = tempfile::tempdir().unwrap();
    let content = fresh_content(&by_hand.path().join("server"));
    let mine = content.join("systems/pipsqueak");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(mine.join("mine.txt"), "my own rules").unwrap();
    let refused = install(&newer, &content, &[]);
    assert!(!refused.status.success());
    let words = said(&refused);
    assert!(
        words.contains("was not installed from an archive"),
        "{words}"
    );
    assert!(words.contains("--replace"), "{words}");
    assert_eq!(
        std::fs::read_to_string(mine.join("mine.txt")).unwrap(),
        "my own rules"
    );
    assert!(!content.join("scenarios/pipsqueak_cat").exists());
    let done = install(&newer, &content, &["--replace"]);
    assert!(done.status.success(), "{}", said(&done));
    assert!(!mine.join("mine.txt").exists());
    assert!(mine.join("system.charmrpg").is_file());

    // A folder of another lineage is not replaced either
    let (other, other_scenario) = pipsqueak_copies(&by_hand.path().join("designer"));
    let archive = by_hand.path().join("other.charm");
    assert!(
        pack_system(&other, &other_scenario, &archive)
            .status
            .success()
    );
    let refused = install(&archive, &content, &[]);
    assert!(!refused.status.success());
    assert!(
        said(&refused).contains("another lineage"),
        "{}",
        said(&refused)
    );
}

#[test]
fn an_archive_changed_or_of_another_kind_is_refused_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = pipsqueak_copies(&dir.path().join("designer"));
    let archive = dir.path().join("pipsqueak.charm");
    assert!(pack_system(&system, &scenario, &archive).status.success());
    let content = fresh_content(&dir.path().join("server"));
    let before = tree(&content);

    let mut bytes = std::fs::read(&archive).unwrap();
    let name = b"system/system.charmrpg";
    let at = bytes.windows(name.len()).position(|w| w == name).unwrap() + name.len();
    bytes[at + 2] ^= 0xff;
    let broken = dir.path().join("broken.charm");
    std::fs::write(&broken, bytes).unwrap();
    let refused = install(&broken, &content, &[]);
    assert!(!refused.status.success());
    assert!(
        said(&refused).contains("is not installed"),
        "{}",
        said(&refused)
    );
    assert_eq!(tree(&content), before);
    assert!(!content.join("systems").exists());

    // A scenario's archive is a GM's to import
    let folder = dir.path().join("morning_bonk");
    copied(&content_dir("scenarios/morning_bonk"), &folder);
    let scenario_archive = dir.path().join("morning_bonk.charm");
    let packed = charming(&[
        "pack".as_ref(),
        folder.as_os_str(),
        scenario_archive.as_os_str(),
        "--system".as_ref(),
        content_dir("systems/uugh").as_os_str(),
    ]);
    assert!(packed.status.success(), "{}", said(&packed));
    let refused = install(&scenario_archive, &content, &[]);
    assert!(!refused.status.success());
    let words = said(&refused);
    assert!(
        words.contains("not a game system") && words.contains("Import"),
        "{words}"
    );
    assert_eq!(tree(&content), before);

    // Into a content directory without the themes and tile sets they use, it
    // does not check as the server would load it, and nothing is left
    let bare = dir.path().join("bare");
    std::fs::create_dir_all(&bare).unwrap();
    let refused = install(&archive, &bare, &[]);
    assert!(!refused.status.success(), "{}", said(&refused));
    assert!(!bare.join("systems/pipsqueak").exists());
    assert!(!bare.join("scenarios/pipsqueak_cat").exists());
    let leftovers: Vec<_> = tree(&bare).into_keys().collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn a_scenario_of_another_game_system_is_not_carried() {
    let dir = tempfile::tempdir().unwrap();
    let (system, _) = pipsqueak_copies(&dir.path().join("designer"));
    let folder = dir.path().join("morning_bonk");
    copied(&content("scenarios/morning_bonk"), &folder);
    let packed = pack_system(&system, &folder, &dir.path().join("x.charm"));
    assert!(!packed.status.success());
    assert!(
        said(&packed).contains("plays with `uugh`, not with `pipsqueak`"),
        "{}",
        said(&packed)
    );
    assert!(!dir.path().join("x.charm").exists());
}
