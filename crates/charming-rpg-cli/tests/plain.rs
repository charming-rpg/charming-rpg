//! What the TTY shows of a name with control characters in it: they are
//! shown, not acted on (see Control characters in docs/server/terminal.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::Write;
use std::process::{Command, Stdio};

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {}
panel "status" {
  kind  = "summary"
  title = subject.name
  text  = "Hello."
}
view "play" {
  subject = viewer
  panels  = [panel.status]
}
"#;

const SCENARIO: &str = r#"entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = being
  name     = "Hero\u001b[2J\u001b]52;c;eA==\u0007!"
  location = field
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

#[test]
fn a_name_with_an_escape_in_it_is_not_sent_to_the_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = (dir.path().join("sys"), dir.path().join("scn"));
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), SCENARIO).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("new")
        .args([&system, &scenario, &dir.path().join("world.db")])
        .env("CHARMING_FIXED_TIME", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"quit\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let shown = String::from_utf8(output.stdout).unwrap();
    assert!(shown.contains("Hero"), "{shown}");
    assert!(shown.contains("]52;c;eA=="), "{shown}");
    assert!(
        !shown
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t'),
        "{shown:?}"
    );
}
