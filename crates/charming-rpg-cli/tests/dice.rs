//! `charming-rpg dice`: the chances of dice, counted exactly (see The command
//! line in docs/server/command-line.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn dicey() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/systems/dicey")
}

/// What `charming-rpg dice` with `args` writes, and whether it succeeded.
fn dice(args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("dice")
        .args(args)
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn chances_of_each_total() {
    let (ok, out, _) = dice(&["2d20kh1", "--at-least", "15"]);
    assert!(ok);
    assert!(
        out.starts_with("2d20kh1\nLeast 1, most 20, average 13.83\nAt least 15: 51.00%\n"),
        "{out}"
    );
    assert!(
        out.contains("\nTotal  Chance  At least  At most\n"),
        "{out}"
    );
    assert!(
        out.contains("\n   20   9.75%     9.75%  100.00%\n"),
        "{out}"
    );
}

#[test]
fn exploding_dice_say_what_is_beyond() {
    let (ok, out, _) = dice(&["1d6!", "--at-least", "70"]);
    assert!(ok);
    assert!(
        out.contains("Each die is followed to 10 explosions; under 0.01% of the ways go further"),
        "{out}"
    );
    assert!(
        out.contains("no most, as dice explode, average 4.20"),
        "{out}"
    );
    assert!(
        out.contains("At least 70: between 0.00% and 0.01%"),
        "{out}"
    );
    let seven = out
        .lines()
        .find(|l| l.trim_start().starts_with("7 "))
        .unwrap();
    assert!(seven.contains(" 2.78%"), "{out}");
}

#[test]
fn a_games_dice_and_symbols() {
    let system = dicey();
    let system = system.to_str().unwrap();
    let (ok, out, _) = dice(&["3d[omen]", "--system", system, "--format", "json"]);
    assert!(ok);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ways"], "216");
    assert_eq!(v["average"]["shown"], "10.50");
    // Three skulls is every die a 1: one way in 216.
    let skulls = &v["symbols"][0];
    assert_eq!(skulls["symbol"], "skull");
    assert_eq!(skulls["counts"][3]["chance"]["ways"], "1");
    assert_eq!(skulls["counts"][3]["chance"]["shown"], "0.46%");
    // A chart's bar for each total, 3 to 18.
    assert_eq!(v["bars"].as_array().map(Vec::len), Some(16));
    assert_eq!(v["bars"][7]["label"], "10");

    let (ok, _, err) = dice(&["3d[omen]"]);
    assert!(!ok);
    assert!(err.contains("no die called `omen`"), "{err}");
    assert!(err.contains("--system"), "{err}");

    let (ok, _, err) = dice(&["1d6", "--less", "skull,success", "--system", system]);
    assert!(!ok);
    assert!(
        err.contains("no die of `1d6` shows `skull`; they show no symbols"),
        "{err}"
    );
}

#[test]
fn what_is_not_counted_gives_no_number() {
    let (ok, out, err) = dice(&["6d10kh3!"]);
    assert!(!ok);
    assert!(out.is_empty());
    assert!(
        err.contains("keeps the highest or lowest and explodes"),
        "{err}"
    );
    assert!(err.contains("no chance is given"), "{err}");
}

#[test]
fn large_pools_are_counted() {
    let (ok, out, _) = dice(&["100d100", "--at-least", "5050"]);
    assert!(ok);
    assert!(
        out.contains("Least 100, most 10000, average 5050.00"),
        "{out}"
    );
}
