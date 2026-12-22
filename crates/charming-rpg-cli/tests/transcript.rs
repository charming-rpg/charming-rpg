//! The walkthrough played through the TTY, compared with an expected
//! transcript (see Walkthrough in content/systems/uugh/GAME.md). Real time
//! is fixed, so the output is the same on every run.
//!
//! To update the expected output after an intended change, run the command in
//! `run` by hand and review the difference before replacing the `.out` file.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(input: &str, world: &std::path::Path) -> String {
    run_scenario("morning_bonk", input, world)
}

fn run_scenario(scenario: &str, input: &str, world: &std::path::Path) -> String {
    // Seed 3, carrying the Shiny shell: the first throw has advantage and
    // misses (54 and 62, keeping 54); the second has advantage and
    // disadvantage, which cancel, and hits with 30 (see Before the roll: roll modifiers in docs/dsl/rolls.md). The actions
    // are typed by number and by name.
    run_game("uugh", scenario, "3", input, world)
}

fn run_game(
    system: &str,
    scenario: &str,
    seed: &str,
    input: &str,
    world: &std::path::Path,
) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .args([
            "new",
            &format!("content/systems/{system}"),
            &format!("content/scenarios/{scenario}"),
        ])
        .arg(world)
        .env("CHARMING_FIXED_TIME", "0")
        .env("CHARMING_SEED", seed)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// A world file's path, in a folder of its own, removed when the folder given
/// with it is dropped, as the test ends, passed or not.
fn temp_world() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world.db");
    (dir, world)
}

#[test]
fn morning_bonk_transcript() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/transcripts");
    let input = std::fs::read_to_string(dir.join("morning_bonk.in")).unwrap();
    let expected = std::fs::read_to_string(dir.join("morning_bonk.out")).unwrap();
    let (_tmp, world) = temp_world();
    let actual = run(&input, &world);
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, b)| a != b);
        panic!(
            "the transcript differs from morning_bonk.out, first at line {:?}:\n{actual}",
            line.map(|l| l + 1)
        );
    }
}

#[test]
fn woolly_morning_transcript() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/transcripts");
    let input = std::fs::read_to_string(dir.join("woolly_morning.in")).unwrap();
    let expected = std::fs::read_to_string(dir.join("woolly_morning.out")).unwrap();
    let (_tmp, world) = temp_world();
    let actual = run_scenario("woolly_morning", &input, &world);
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, b)| a != b);
        panic!(
            "the transcript differs from woolly_morning.out, first at line {:?}:\n{actual}",
            line.map(|l| l + 1)
        );
    }
}

/// The game docs/TUTORIAL.md builds, played as it shows it: with seed 2, Pip
/// squeaks twice and gets home with the cheese, with Biscuit one noise from
/// waking.
#[test]
fn cheese_run_transcript() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/transcripts");
    let input = std::fs::read_to_string(dir.join("cheese_run.in")).unwrap();
    let expected = std::fs::read_to_string(dir.join("cheese_run.out")).unwrap();
    let (_tmp, world) = temp_world();
    let actual = run_game("whiskers", "cheese_run", "2", &input, &world);
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, b)| a != b);
        panic!(
            "the transcript differs from cheese_run.out, first at line {:?}:\n{actual}",
            line.map(|l| l + 1)
        );
    }
}

/// Copies a folder and what is in it.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The Dinner Bell (Pipsqueak's table, see content/systems/pipsqueak/PLAN.md, stage 5), played
/// through its key beats in the cellar: Nettle lights a torch, casts Magic Missile at a rat with
/// a miscast, strikes the spider, and spends three Turns searching, which burn the torch and
/// roll the check of the third. The terminal has no GM and no way between maps, so the scenario is
/// played from a copy which the GM does not run (`gm = "auto"`, as a table's time is then
/// approved as asked) and which starts the three mice at the drain, a rat and the spider in the
/// light of a torch. Seed 1 is the one whose casting shows a 6.
#[test]
fn pipsqueak_bell_transcript() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/transcripts");
    let input = std::fs::read_to_string(dir.join("pipsqueak_bell.in")).unwrap();
    let expected = std::fs::read_to_string(dir.join("pipsqueak_bell.out")).unwrap();
    let (tmp, world) = temp_world();
    let scenario = tmp.path().join("scenario");
    copy_dir(&root().join("content/scenarios/pipsqueak_bell"), &scenario);
    let file = scenario.join("scenario.charmrpg");
    let mut text = std::fs::read_to_string(&file).unwrap();
    for (from, to) in [
        (
            "gm                 = \"manual\"",
            "gm                 = \"auto\"",
        ),
        (
            "location   = thimble_green\n  at         = point(3, 8)",
            "location   = toolshed\n  at         = point(2, 21)",
        ),
        (
            "location   = thimble_green\n  at         = point(4, 10)",
            "location   = toolshed\n  at         = point(3, 21)",
        ),
        (
            "location   = thimble_green\n  at         = point(5, 7)",
            "location   = toolshed\n  at         = point(2, 22)",
        ),
        ("at         = point(16, 19)", "at         = point(5, 21)"),
        ("at         = point(31, 13)", "at         = point(6, 23)"),
    ] {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(&file, text).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .arg("new")
        .arg("content/systems/pipsqueak")
        .arg(&scenario)
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .env("CHARMING_SEED", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual = String::from_utf8(output.stdout).unwrap();
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, b)| a != b);
        panic!(
            "the transcript differs from pipsqueak_bell.out, first at line {:?}:\n{actual}",
            line.map(|l| l + 1)
        );
    }
}

#[test]
fn quitting_and_resuming_with_play() {
    let (_tmp, world) = temp_world();
    run("1\n2\nquit\n", &world);
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["play"])
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Uugh pick up Tree branch."), "{text}");
    assert!(text.contains("3. Drop Tree branch"), "{text}");
}

#[test]
fn check_loads_layers_under_and_over_the_scenario() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let at = |p: &str| content.join(p).display().to_string();
    let (system, scenario) = (at("systems/uugh"), at("scenarios/morning_bonk"));
    let (house, rabbit) = (at("layers/house_rules"), at("layers/fierce_rabbit"));
    let (code, out, err) = charming(&[
        "check", &system, &scenario, "--under", &house, "--over", &rabbit,
    ]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("No errors found."), "{out}");

    // A layer for one scenario goes over it, and changes what is beneath it
    let (code, _, err) = charming(&["check", &system, &scenario, "--under", &rabbit]);
    assert_eq!(code, Some(1), "{err}");
    assert!(
        err.contains(
            "layer `fierce_rabbit` is for scenario `morning_bonk`, so it goes over it, not under it"
        ),
        "{err}"
    );
    assert!(
        err.contains("patch `stronger_rabbit` changes `entity.rabbit`, which is in the scenario, not beneath it"),
        "{err}"
    );
}

#[test]
fn next_morning_checks_as_the_chapter_after_morning_bonk() {
    let (_tmp, dir) = temp_world();
    let dir = dir.parent().unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    std::fs::write(
        dir.join("scenario.charmrpg"),
        std::fs::read_to_string(content.join("scenarios/next_morning/scenario.charmrpg"))
            .unwrap()
            .replace("name        = \"Cave\"", "name        = \"Ice Cave\""),
    )
    .unwrap();
    let check = |scenario: &Path, strict: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_charming-rpg"));
        command
            .arg("check")
            .arg("--after")
            .arg(content.join("scenarios/morning_bonk"))
            .arg(content.join("systems/uugh"))
            .arg(scenario);
        if strict {
            command.arg("--warnings-as-errors");
        }
        command.output().unwrap()
    };

    let clean = check(&content.join("scenarios/next_morning"), true);
    assert!(clean.status.success(), "{clean:?}");

    let warned = check(dir, false);
    let text = String::from_utf8(warned.stderr).unwrap();
    assert!(warned.status.success(), "a warning does not fail it");
    assert!(
        text.contains(
            "warning: `cave` is a place named Cave in morning_bonk, and a place named Ice Cave here"
        ),
        "{text}"
    );
    assert!(!check(dir, true).status.success(), "unless it is strict");
}

/// A warning passes the check, unless it is asked to fail on one, as GCC's
/// `-Werror` does.
#[test]
fn warnings_as_errors_fails_a_check_on_a_warning() {
    let (_tmp, dir) = temp_world();
    let dir = dir.parent().unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    std::fs::write(
        dir.join("twice.charmrpg"),
        "action \"twice\" {\n  label = \"Twice\"\n  actor = being\n  effect \"set\" {\n    attribute = self.LIF\n    value     = 1\n  }\n  effect \"set\" {\n    attribute = self.LIF\n    value     = 2\n  }\n}\n",
    )
    .unwrap();
    let check = |flag: Option<&str>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_charming-rpg"));
        command.arg("check");
        command.args(flag);
        command
            .arg(content.join("systems/uugh"))
            .arg(content.join("scenarios/morning_bonk"))
            .arg(dir);
        command.output().unwrap()
    };

    let warned = check(None);
    assert!(warned.status.success(), "a warning does not fail it");
    let text = String::from_utf8(warned.stderr).unwrap();
    assert!(text.contains("warning: this sets `self.LIF`"), "{text}");

    for flag in ["--warnings-as-errors", "--werror"] {
        let failed = check(Some(flag));
        assert!(!failed.status.success(), "{flag} fails it");
        let said = String::from_utf8(failed.stdout).unwrap();
        assert_eq!(
            said,
            "No errors found, but 1 warning, which --warnings-as-errors makes errors.\n"
        );
    }
}

/// With a scenario, `charming-rpg check` gives what the graph finds as
/// warnings; a game system alone does not, as a scenario could hear what
/// it sends (see What the graph answers in MVP44.md).
#[test]
fn check_gives_what_the_graph_finds_only_with_a_scenario() {
    let (_tmp, dir) = temp_world();
    let dir = dir.parent().unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    std::fs::write(
        dir.join("dawn.charmrpg"),
        "event \"dawn\" {}\nrule \"wake_at_dawn\" {\n  on         = dawn\n  applies_to = being\n  message    = \"Up.\"\n}\n",
    )
    .unwrap();
    let check = |dirs: &[&Path]| {
        Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .args(["check", "--warnings-as-errors"])
            .args(dirs)
            .output()
            .unwrap()
    };
    let system = content.join("systems/uugh");
    let scenario = content.join("scenarios/morning_bonk");
    let found = check(&[&system, &scenario, dir]);
    assert!(!found.status.success());
    let text = String::from_utf8(found.stderr).unwrap();
    assert!(
        text.contains("warning: event `dawn` is heard, but nothing sends it"),
        "{text}"
    );
    assert!(check(&[&system, dir]).status.success());
}

#[test]
fn no_arguments_shows_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
}

#[test]
fn fmt_leaves_files_with_syntax_errors_alone() {
    let (_tmp, world) = temp_world();
    let dir = world.parent().unwrap();
    let file = dir.join("broken.charmrpg");
    let text = "a {\nb = 1 }\n";
    std::fs::write(&file, text).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("fmt")
        .arg(dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("was not formatted"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}

/// `charming-rpg fmt --check` warns of comments not written as the conventions
/// say, and the warnings fail nothing (see Write comments as terraform-docs
/// reads them in docs/SCENARIO_DESIGN.md).
#[test]
fn fmt_check_warns_of_comments_and_fails_nothing() {
    let (_tmp, world) = temp_world();
    let dir = world.parent().unwrap();
    std::fs::write(
        dir.join("walk.charmrpg"),
        "action \"walk\" {\n  label = \"Walk\"\n}\n\n# Run fast\n\naction \"run\" {\n  label = \"Run\"\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["fmt", "--check"])
        .arg(dir)
        .output()
        .unwrap();
    assert!(output.status.success());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains(
            "walk.charmrpg:1: warning: this file starts with no comment saying what it holds"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "walk.charmrpg:5: warning: this comment is set apart from the block below it"
        ),
        "{said}"
    );
}

/// `charming-rpg design` says what a scenario may add, and each kind's form,
/// worked out from the game's own definitions (see Forms derived from the
/// game system in MVP44.md).
#[test]
fn design_shows_what_a_scenario_may_add_and_its_form() {
    let design = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .arg("design")
            .args(args)
            .arg(root().join("content/systems/uugh"))
            .arg(root().join("content/scenarios/morning_bonk"))
            .output()
            .unwrap()
    };
    let all = design(&[]);
    assert!(all.status.success());
    assert_eq!(
        String::from_utf8_lossy(&all.stdout),
        "items - Item: 3 rows of table items\n"
    );
    let items = String::from_utf8_lossy(&design(&["--kind", "items"]).stdout).into_owned();
    assert!(
        items.contains("  Basics\n    id - Key (string, the key)\n    name - Name (string)\n"),
        "{items}"
    );
    assert!(items.contains("BONK - "), "{items}");
    let none = design(&["--kind", "monsters"]);
    assert!(!none.status.success());
    assert!(
        String::from_utf8_lossy(&none.stderr)
            .contains("`monsters` is no kind this game offers; the kinds are items")
    );
}

#[test]
fn look_matches_names_loosely_and_shows_characters_and_places() {
    let (_tmp, world) = temp_world();
    let out = run(
        "look   TREE\nlook uugh\nlook cave\nlook nothing here\nlook stone\nquit\n",
        &world,
    );
    assert!(
        out.contains("== Tree branch ==\nLong stick. Good for bonk. Bonk 2."),
        "{out}"
    );
    assert!(
        out.contains("== Uugh ==\nBig. Hairy. Hungry.\nStrength: 3"),
        "{out}"
    );
    assert!(
        out.contains("== Carrying =="),
        "a character's view shows what it carries: {out}"
    );
    assert!(
        out.contains(
            "== Cave ==\nDark. Smell of old fire. Light come from outside.\nExits: Outside"
        ),
        "{out}"
    );
    assert!(
        out.contains("Error: There is nothing called \"nothing here\" here."),
        "{out}"
    );
    assert!(
        out.contains("Error: There is nothing called \"stone\" here."),
        "the Stone is Outside, out of sight of the Cave: {out}"
    );
}

#[test]
fn actions_can_be_typed_by_name() {
    let (_tmp, world) = temp_world();
    let out = run("WAKE\npick up\npick up tree\ngo to\nquit\n", &world);
    assert!(out.contains("Uugh wake up."), "{out}");
    assert!(
        out.contains("Error: \"pick up\" could be any of these; type its number:\n  2. Pick up Tree branch\n  3. Pick up Shiny shell"),
        "{out}"
    );
    assert!(out.contains("Uugh pick up Tree branch."), "{out}");
    assert!(
        out.contains("Uugh go to Outside."),
        "the only match is taken: {out}"
    );
}

#[test]
fn why_says_how_a_value_was_worked_out() {
    let (_tmp, world) = temp_world();
    let out = run(
        "1\npick up tree\nwhy hit bonk\nwhy lif\nwhy nothing\nwhy\nquit\n",
        &world,
    );
    // The branch in hand is read through `bonk_of`, by name or label, and
    // it adds up, a term to a line, split through the function to the Bonk
    // it adds
    assert!(
        out.contains("Hit Bonk (with what is in hand) 5\n  5, adding up\n    3 Uugh's Strength\n    + 2 Tree branch's Bonk\n"),
        "{out}"
    );
    assert!(out.contains("Life 5\n  5, stored, as it started"), "{out}");
    assert!(
        out.contains("Error: Uugh has no value called \"nothing\" you can see."),
        "{out}"
    );
    assert!(out.contains("Error: Why what?"), "{out}");
}

#[test]
fn restart_asks_first_unless_the_game_has_ended() {
    let (_tmp, world) = temp_world();
    // Another command between the two cancels the restart.
    let out = run("1\nrestart\nsheet\nrestart\nquit\n", &world);
    assert_eq!(
        out.matches("Type restart again to confirm.").count(),
        2,
        "{out}"
    );
    assert!(
        !out.contains("Actions:\n  1. Wake up\n\nLog:\n\n> Goodbye"),
        "{out}"
    );
    let (_tmp, world) = temp_world();
    let out = run("1\nrestart\nrestart\nquit\n", &world);
    assert!(
        out.ends_with("Actions:\n  1. Wake up\n\nLog:\n\n> Goodbye. The game is saved; carry on with: charming-rpg play <world file>\n"),
        "{out}"
    );
}

#[test]
fn problems_are_reported_with_the_error_prefix() {
    let (_tmp, world) = temp_world();
    let out = run("9\nfly\nlook\nquit\n", &world);
    assert!(out.contains("Error: There is no action 9."), "{out}");
    assert!(out.contains("Error: Unknown command \"fly\"."), "{out}");
    assert!(
        out.matches("== Cave ==").count() >= 2,
        "look on its own shows the room again: {out}"
    );
    assert!(out.contains("Goodbye. The game is saved"), "{out}");
}

#[test]
fn input_which_is_not_utf8_does_not_end_the_session() {
    let (_tmp, world) = temp_world();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .args([
            "new",
            "content/systems/uugh",
            "content/scenarios/morning_bonk",
        ])
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"\xff\xfe\n1\nquit\n")
        .unwrap();
    let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        out.contains("Uugh wake up."),
        "the session carried on after the bad line: {out}"
    );
}

#[test]
fn choosing_between_entities_with_the_same_name() {
    let (_tmp, world) = temp_world();
    let dir = world.parent().unwrap();
    // A copy of the scenario with a second stone, in the Cave, which Uugh
    // picks up and carries Outside, where the first stone is.
    let scenario = dir.join("scenario");
    std::fs::create_dir_all(&scenario).unwrap();
    let text =
        std::fs::read_to_string(root().join("content/scenarios/morning_bonk/scenario.charmrpg"))
            .unwrap();
    let extra = "\nentity \"cave_stone\" {\n  definition = stone\n  location   = cave\n}\n";
    std::fs::write(scenario.join("scenario.charmrpg"), text + extra).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .args(["new", "content/systems/uugh"])
        .arg(&scenario)
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            b"wake up\npick up stone\ngo to outside\nlook stone\n2\nlook stone\nsheet\nquit\n",
        )
        .unwrap();
    let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        out.contains("Which one? Type its number.\n  1. Stone (Outside)\n  2. Stone (Uugh's hand)"),
        "{out}"
    );
    assert!(
        out.contains("== Stone =="),
        "choosing 2 shows the stone: {out}"
    );
    assert!(
        out.contains("== Carrying =="),
        "a command instead of a number is run: {out}"
    );
}

#[test]
fn help_shows_usage_and_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Usage:"));
}

/// Plays Next Morning alone. It is written as a chapter, and must still be a
/// whole scenario (see Chapters in docs/engine/worlds.md).
fn play_next_morning(seed: &str, input: &[u8]) -> String {
    let (_tmp, world) = temp_world();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .args([
            "new",
            "content/systems/uugh",
            "content/scenarios/next_morning",
        ])
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .env("CHARMING_SEED", seed)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn next_morning_ends_with_the_rabbit_bonked() {
    // Seed 2: the first throw hits.
    let out = play_next_morning("2", b"wake\ngo outside\npick up stone\nthrow\nquit\n");
    assert!(!out.contains("Error"), "{out}");
    assert!(out.contains("Uugh eat again tonight!"), "{out}");
}

#[test]
fn next_morning_ends_with_the_rabbit_running_away() {
    // Seed 1: two throws miss, and the second scares the Rabbit away.
    let out = play_next_morning(
        "1",
        b"wake\ngo outside\npick up stone\nthrow\npick up stone\nthrow\nquit\n",
    );
    assert!(!out.contains("Error"), "{out}");
    assert!(
        out.contains("Uugh hungry tonight. Maybe tomorrow."),
        "{out}"
    );
}

#[test]
fn a_prompt_is_answered_with_yes_or_no() {
    // Bunny Trouble, seed 1: the hit misses, and in the round after it the
    // Bunny rolls 20 to bite, so Uugh is asked whether to Duck.
    let (_tmp, world) = temp_world();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .args([
            "new",
            "content/systems/uugh",
            "content/scenarios/bunny_trouble",
        ])
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .env("CHARMING_SEED", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"wake\npick up tree\ngo outside\nhit vorpal\nwait\ny\nquit\n")
        .unwrap();
    let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        out.contains("Waiting for you: Duck? Vorpal Bunny rolled 20 to bite. Type yes or no."),
        "{out}"
    );
    assert!(
        out.contains(
            "Error: Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite. Answer first."
        ),
        "an action is not taken while waiting: {out}"
    );
    assert!(
        out.contains("Vorpal Bunny bite Uugh: rolled 20, total 40, needed 30 or less. Miss!"),
        "{out}"
    );
}

/// Runs `charming-rpg` with `args`, and gives its exit status, output and errors.
fn charming(args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(args)
        .env_remove("CHARMING_SEED")
        .env_remove("CHARMING_URL")
        .env_remove("CHARMING_TOKEN")
        .env_remove("CHARMING_SERVER_TOKEN")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn options_belong_to_their_command() {
    let (status, _, err) = charming(&["check", "--seed", "3", "content/systems/uugh"]);
    assert_eq!(status, Some(2));
    assert!(err.contains("unexpected argument '--seed'"), "{err}");
    let (status, _, err) = charming(&["remote", "worlds", "--seed", "3"]);
    assert_eq!(status, Some(2));
    assert!(err.contains("unexpected argument '--seed'"), "{err}");
}

#[test]
fn a_seed_which_is_not_a_number_is_explained() {
    let (status, _, err) = charming(&["new", "s", "c", "w.db", "--seed", "lucky"]);
    assert_eq!(status, Some(2));
    assert!(
        err.contains("the seed must be a whole number from 0 to 18446744073709551615"),
        "{err}"
    );
}

#[test]
fn each_command_has_its_own_help() {
    let (status, out, _) = charming(&["remote", "new", "--help"]);
    assert_eq!(status, Some(0));
    assert!(
        out.contains("Usage: charming-rpg remote new [OPTIONS] <WORLD> <SYSTEM> <SCENARIO>"),
        "{out}"
    );
    assert!(out.contains("[env: CHARMING_SERVER_TOKEN]"), "{out}");
    let (status, out, _) = charming(&["help", "serve"]);
    assert_eq!(status, Some(0));
    assert!(out.contains("--idle <SECONDS>"), "{out}");
    let (status, out, _) = charming(&["version"]);
    assert_eq!(status, Some(0));
    assert!(out.starts_with("charming-rpg "), "{out}");
}

#[test]
fn the_tty_shows_positions_and_goes_to_a_point() {
    let (_tmp, world) = temp_world();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .current_dir(root())
        .args([
            "new",
            "content/systems/uugh",
            "content/scenarios/bonk_field",
        ])
        .arg(&world)
        .env("CHARMING_FIXED_TIME", "0")
        .env("CHARMING_SEED", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"wake up\nwalk 3 4\nwalk 15 7\nquit\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.contains("Uugh at (2, 4)"), "{out}");
    assert!(out.contains("Uugh at (3, 4)"), "{out}");
    assert!(out.contains("Error: Walk cannot get to (15, 7)."), "{out}");
}

/// `charming-rpg graph` writes Uugh!'s content, focused on Life, as Mermaid,
/// and says plainly when a focus names nothing (see The graph in MVP44.md).
#[test]
fn graph_draws_what_reads_and_changes_life() {
    let graph = |focus: &str| {
        Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .args(["graph", "--format", "mermaid", "--focus", focus])
            .arg(root().join("content/systems/uugh"))
            .arg(root().join("content/scenarios/morning_bonk"))
            .output()
            .unwrap()
    };
    let output = graph("LIF");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with("flowchart LR\n"));
    assert!(text.contains("[(\"attribute being.LIF\")]"));
    assert!(text.contains("==>|changes|"));
    let svg = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["graph", "--format", "svg", "--focus", "LIF"])
        .arg(root().join("content/systems/uugh"))
        .arg(root().join("content/scenarios/morning_bonk"))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&svg.stdout).starts_with("<svg "));
    // Looking up from Life, and the way from Throw to it
    let ask = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .args(["graph", "--format", "dot"])
            .args(args)
            .arg(root().join("content/systems/uugh"))
            .arg(root().join("content/scenarios/morning_bonk"))
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let up = ask(&["--focus", "LIF", "--up"]);
    assert!(up.contains("\"procedure:bonk\" -> \"attribute:being.LIF\" [label=\"changes\""));
    assert!(!up.contains("rule:become_bonked"));
    let path = ask(&["--path", "action:throw", "LIF"]);
    assert!(path.contains("\"action:throw\" -> \"procedure:bonk\" [label=\"calls\""));
    // What can affect Throw's roll, made in the procedures it calls
    let roll = ask(&["--roll", "action:throw"]);
    for wire in [
        "\"outcome:skill\" -> \"procedure:check\" [label=\"grades\"",
        "\"rule:lucky_reroll\" -> \"roll_tag:skill\" [label=\"modifies\"",
        "\"roll_modifier:unaware\" -> \"roll_tag:throw\" [label=\"modifies\"",
        "\"reaction:duck\" -> \"procedure:check\" [label=\"modifies\"",
    ] {
        assert!(roll.contains(wire), "{wire} in {roll}");
    }
    // Bonked, as states: once true, never false again
    let states = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args([
            "graph", "--states", "--focus", "BONKED", "--format", "mermaid",
        ])
        .arg(root().join("content/systems/uugh"))
        .arg(root().join("content/scenarios/morning_bonk"))
        .output()
        .unwrap();
    let states = String::from_utf8_lossy(&states.stdout);
    assert!(states.starts_with("stateDiagram-v2\n"), "{states}");
    assert!(states.contains("state \"true (no way out)\" as m0_true"));
    assert!(states.contains("m0_false --> m0_true : procedure#58;knock_out"));
    let output = graph("LIFE");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("nothing in the game is called `LIFE`")
    );
}

/// `charming-rpg sheet --draft` writes a sheet made from a type's sections, which
/// the game loads with it.
#[test]
fn sheet_draft_writes_a_sheet_the_game_loads() {
    let sheet = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .arg("sheet")
            .args(args)
            .arg(root().join("content/systems/whiskers"))
            .output()
            .unwrap()
    };
    let made = sheet(&["--draft", "food"]);
    assert!(made.status.success());
    let text = String::from_utf8_lossy(&made.stdout).into_owned();
    assert!(
        text.contains("sheet \"food\" {\n  subject_type = food\n"),
        "{text}"
    );
    assert!(
        text.contains("  card {\n    row {\n      value = subject.BULK\n"),
        "{text}"
    );
    // Written into the game, it loads
    let dir = tempfile::tempdir().unwrap();
    let system = dir.path().join("systems/whiskers");
    std::fs::create_dir_all(&system).unwrap();
    for entry in std::fs::read_dir(root().join("content/systems/whiskers")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, system.join(path.file_name().unwrap())).unwrap();
        }
    }
    std::fs::write(system.join("food_sheet.charmrpg"), &text).unwrap();
    let check = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("check")
        .arg(&system)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );

    let wrong = sheet(&["--draft", "dragon"]);
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("they are food"));
}
