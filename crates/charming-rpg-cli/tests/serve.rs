//! `charming-rpg serve`, on a real port, and `charming-rpg remote`, its client (see
//! `charming-rpg serve` in docs/server/command-line.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::ChildStdin;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn content() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// A running `charming-rpg serve`, stopped when dropped.
struct Served {
    child: Child,
    address: String,
    content: PathBuf,
    dir: tempfile::TempDir,
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn serve(extra: &[&str]) -> Served {
    serve_content(content(), extra)
}

fn serve_content(content: PathBuf, extra: &[&str]) -> Served {
    let dir = tempfile::tempdir().unwrap();
    let (child, address) = start(&content, dir.path(), "127.0.0.1:0", extra);
    Served {
        child,
        address,
        content,
        dir,
    }
}

/// Starts `charming-rpg serve`, and gives its address once it is listening.
fn start(content: &Path, dir: &Path, listen: &str, extra: &[&str]) -> (Child, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["serve", "--content"])
        .arg(content)
        .arg("--worlds")
        .arg(dir.join("worlds"))
        .args(["--listen", listen])
        .args(extra)
        .env("CHARMING_FIXED_TIME", "0")
        .env_remove("CHARMING_SERVER_TOKEN")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    // "Charming is serving on http://127.0.0.1:<port>/ ..."
    let address = line
        .split("http://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_else(|| panic!("no address in {line:?}"))
        .to_string();
    (child, address)
}

impl Served {
    /// One HTTP/1.1 request, written by hand, so the test needs no client.
    fn request(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
        write!(
            stream,
            "{method} /api/v1{path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            self.address,
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap())
    }
}

#[test]
fn a_world_is_created_and_played_over_http() {
    let served = serve(&[]);
    let (status, content) = served.request("GET", "/content", None, None);
    assert_eq!(status, 200);
    let systems = content["systems"].as_array().unwrap();
    assert!(systems.iter().any(|s| s["id"] == "uugh"), "{content}");

    let (status, created) = served.request(
        "POST",
        "/worlds",
        None,
        Some(json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": "0" })),
    );
    assert_eq!(status, 201, "{created}");
    let player = created["tokens"]["player"].as_str().unwrap();

    let (status, outcome) = served.request(
        "POST",
        "/worlds/bonk/actions",
        Some(player),
        Some(json!({ "action": "wake_up" })),
    );
    assert_eq!(
        (status, outcome),
        (200, json!({ "kind": "accepted", "tick": 1 }))
    );
    let (_, summary) = served.request("GET", "/worlds/bonk", Some(player), None);
    assert_eq!(summary["time"]["text"], "1 round");

    let (status, _) = served.request("GET", "/worlds/bonk/timeline", Some(player), None);
    assert_eq!(status, 403, "the player's token cannot read the Timeline");
}

/// A server's token short enough to guess stops the server starting, as a
/// short session secret does.
#[test]
fn a_short_server_token_is_refused() {
    let content = content();
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["serve", "--content"])
        .arg(&content)
        .arg("--worlds")
        .arg(dir.path().join("worlds"))
        .args(["--listen", "127.0.0.1:0", "--token", "short"])
        .env_remove("CHARMING_SERVER_TOKEN")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("32 characters or more"), "{err}");
}

/// Plain HTTP which other computers can reach is warned of, as everything
/// sent, tokens too, crosses the network as it is.
#[test]
fn plain_http_beyond_this_computer_is_warned_of() {
    let content = content();
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["serve", "--content"])
        .arg(&content)
        .arg("--worlds")
        .arg(dir.path().join("worlds"))
        .args([
            "--listen",
            "0.0.0.0:0",
            "--token",
            "server-secret-of-thirty-two-chars",
        ])
        .env_remove("CHARMING_SERVER_TOKEN")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let _ = child.kill();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    let _ = child.wait();
    assert!(err.contains("over plain HTTP"), "{err}");
    assert!(!err.contains("no server token"), "{err}");
}

#[test]
fn a_server_token_guards_creating_worlds() {
    let served = serve(&["--token", "server-secret-of-thirty-two-chars"]);
    let (status, _) = served.request("GET", "/worlds", None, None);
    assert_eq!(status, 401);
    let (status, worlds) = served.request(
        "GET",
        "/worlds",
        Some("server-secret-of-thirty-two-chars"),
        None,
    );
    assert_eq!((status, worlds), (200, json!({ "worlds": [] })));
}

#[test]
fn serve_explains_what_it_needs() {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["serve", "--worlds", "w"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.starts_with(
            "Error: --content is needed: the directory with systems/ and scenarios/, e.g. --content content"
        ),
        "{error}"
    );
}

/// What `charming-rpg serve --content c --worlds w` with `args` says, and no
/// sign-in settings from the environment.
fn serve_error(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["serve", "--content", "c", "--worlds", "w"])
        .args(args)
        .env_remove("CHARMING_OIDC_CLIENT_SECRET")
        .env_remove("CHARMING_SESSION_SECRET")
        .env_remove("CHARMING_DATABASE_URL")
        .env_remove("CHARMING_TLS_CERT")
        .env_remove("CHARMING_TLS_KEY")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn serve_explains_what_sign_in_and_tls_need() {
    let error = serve_error(&["--oidc-issuer", "https://dex.test"]);
    assert!(
        error.starts_with("Error: --oidc-issuer needs --oidc-client-secret"),
        "{error}"
    );
    let error = serve_error(&[
        "--oidc-issuer",
        "https://dex.test",
        "--oidc-client-secret",
        "s",
    ]);
    assert!(
        error.starts_with("Error: --oidc-issuer needs --session-secret"),
        "{error}"
    );
    let error = serve_error(&[
        "--oidc-issuer",
        "https://dex.test",
        "--oidc-client-secret",
        "s",
        "--session-secret",
        "s",
    ]);
    assert!(
        error.starts_with("Error: --oidc-issuer needs --database-url"),
        "{error}"
    );
    let error = serve_error(&["--tls-cert", "c.pem"]);
    assert!(
        error.starts_with("Error: --tls-cert and --tls-key are needed together"),
        "{error}"
    );
}

impl Served {
    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Runs `charming-rpg remote <args> --server <this server>`, with `input`.
    fn remote(&self, args: &[&str], input: &str) -> (bool, String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .arg("remote")
            .args(args)
            .args(["--server", &self.url()])
            .env_remove("CHARMING_TOKEN")
            .env_remove("CHARMING_SERVER_TOKEN")
            .env_remove("CHARMING_URL")
            .env_remove("CHARMING_SEED")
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
        (
            output.status.success(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }

    /// Creates a world with `charming-rpg remote new`, and gives its player and
    /// GM tokens.
    fn new_world(&self, world: &str, scenario: &str, seed: &str) -> (String, String) {
        self.new_world_of(world, "uugh", scenario, seed)
    }

    fn new_world_of(
        &self,
        world: &str,
        system: &str,
        scenario: &str,
        seed: &str,
    ) -> (String, String) {
        let (ok, out, err) = self.remote(&["new", world, system, scenario, "--seed", seed], "");
        assert!(ok, "{err}");
        let token = |label: &str| {
            out.lines()
                .find_map(|l| l.strip_prefix(label))
                .unwrap_or_else(|| panic!("no {label} in {out}"))
                .trim()
                .to_string()
        };
        (token("Player token:"), token("GM token:"))
    }
}

fn transcripts() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/transcripts")
}

#[test]
fn remote_play_gives_the_ttys_transcript() {
    let served = serve(&[]);
    let (_, gm) = served.new_world("bonk", "morning_bonk", "3");
    let input = std::fs::read_to_string(transcripts().join("morning_bonk.in")).unwrap();
    // The GM's token, since the script restarts the scenario.
    let (ok, actual, err) = served.remote(&["play", "bonk", "--token", &gm], &input);
    assert!(ok, "{err}");
    let expected = std::fs::read_to_string(transcripts().join("morning_bonk.out"))
        .unwrap()
        .replace(
            "Goodbye. The game is saved; carry on with: charming-rpg play <world file>",
            "Goodbye. The game is saved on the server; carry on with: charming-rpg remote play bonk",
        );
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, b)| a != b);
        panic!(
            "the remote transcript differs from morning_bonk.out, first at line {:?}:\n{actual}",
            line.map(|l| l + 1)
        );
    }
}

/// "Uugh!" with a copy of Morning Bonk whose GM answers requests for time.
fn manual_content(dir: &Path) -> PathBuf {
    let root = dir.join("content");
    // Folders and all, as a game system's `text` is one
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for f in std::fs::read_dir(from).unwrap() {
            let f = f.unwrap();
            if f.path().is_dir() {
                copy(&f.path(), &to.join(f.file_name()));
            } else {
                std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
            }
        }
    }
    copy(&content().join("systems/uugh"), &root.join("systems/uugh"));
    let scenario = root.join("scenarios/manual_bonk");
    copy(&content().join("scenarios/morning_bonk"), &scenario);
    let file = scenario.join("scenario.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap().replacen(
        "\n  player",
        "\n  gm = \"manual\"\n  player",
        1,
    );
    assert!(text.contains("gm = \"manual\""), "no player line to follow");
    std::fs::write(&file, text).unwrap();
    root
}

#[test]
fn the_gm_answers_requests_for_time_from_the_remote_client() {
    let dir = tempfile::tempdir().unwrap();
    let served = serve_content(manual_content(dir.path()), &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let (ok, out, err) = served.remote(
        &["play", "bonk", "--token", &player],
        "wake up\ngm approve\n",
    );
    assert!(ok, "{err}");
    assert!(
        out.contains("Waiting for the GM: Uugh asks for 1 round (Wake up)."),
        "{out}"
    );
    assert!(
        out.contains("Error: only the GM can do this; send the GM's token"),
        "{out}"
    );
    let (ok, out, err) = served.remote(
        &["play", "bonk", "--token", &gm],
        "gm approve\ngm advance 2\ngm advance soon\ngm hold\ngm dance\n",
    );
    assert!(ok, "{err}");
    // Rounds passed: one approved, then two more.
    assert!(out.contains("Round 1."), "{out}");
    assert!(out.contains("Round 3."), "{out}");
    assert!(
        out.contains("Error: gm advance needs a whole number of units, e.g. gm advance 3."),
        "{out}"
    );
    assert!(out.contains("Error: No time has been requested."), "{out}");
    assert!(
        out.contains("Error: Unknown GM command \"gm dance\"."),
        "{out}"
    );
}

#[test]
fn the_gm_rolls_on_a_random_table_from_the_remote_client() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let served = serve_content(content, &[]);
    let (player, gm) = served.new_world_of("night", "duel", "duel_night", "0");
    let (ok, out, err) = served.remote(
        &["play", "night", "--token", &gm],
        "gm table\ngm table crowd\ngm table crowd secret\ngm table cr/owd\n",
    );
    assert!(ok, "{err}");
    assert!(
        out.contains("  crowd (What the crowd shouts, 1d6)"),
        "{out}"
    );
    // The Log says the roll in the open, then both
    assert_eq!(
        out.matches("The GM rolls on What the crowd shouts: ")
            .count(),
        3,
        "{out}"
    );
    assert!(
        out.contains("Error: gm table needs a table's name"),
        "{out}"
    );
    // A player is refused, and sees only the roll made in the open
    let (ok, out, err) = served.remote(&["play", "night", "--token", &player], "gm table crowd\n");
    assert!(ok, "{err}");
    assert!(out.contains("Error: only the GM can do this"), "{out}");
    assert_eq!(
        out.matches("The GM rolls on What the crowd shouts: ")
            .count(),
        1,
        "{out}"
    );
}

#[test]
fn a_held_request_is_shown_as_held_and_answered_later() {
    let dir = tempfile::tempdir().unwrap();
    let served = serve_content(manual_content(dir.path()), &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let (ok, _, err) = served.remote(&["play", "bonk", "--token", &player], "wake up\n");
    assert!(ok, "{err}");
    let (ok, out, err) = served.remote(
        &["play", "bonk", "--token", &gm],
        "gm hold\ngm hold\ngm approve\n",
    );
    assert!(ok, "{err}");
    assert!(
        out.contains("Held by the GM: Uugh asks for 1 round (Wake up)."),
        "{out}"
    );
    assert!(out.contains("gm approve"), "{out}");
    // Holding it again is refused, and approving answers it.
    assert!(out.contains("Error:"), "{out}");
    assert!(out.contains("Round 1."), "{out}");
}

#[test]
fn the_remote_gm_says_they_are_sure_to_pass_more_than_a_hundred_rounds() {
    let dir = tempfile::tempdir().unwrap();
    let served = serve_content(manual_content(dir.path()), &[]);
    let (_player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let (ok, out, err) = served.remote(
        &["play", "bonk", "--token", &gm],
        "gm advance 150\ngm advance 150 sure\ngm advance 10001 sure\n",
    );
    assert!(ok, "{err}");
    // Asked first: the error says how much and that being sure is needed
    assert!(
        out.contains("Error: 150 rounds would pass, which is more than the 100 rounds which pass at once without saying you are sure"),
        "{out}"
    );
    assert!(out.contains("Round 150."), "{out}");
    assert!(!out.contains("Round 151."), "{out}");
    assert!(out.contains("at most 10000 rounds"), "{out}");
}

#[test]
fn walking_on_a_map_from_the_remote_client_asks_the_server_for_a_route() {
    let served = serve(&[]);
    let (player, _) = served.new_world("field", "bonk_field", "0");
    let (ok, out, err) = served.remote(
        &["play", "field", "--token", &player],
        "wake up\nwalk 3 4\nwalk 15 7\nquit\n",
    );
    assert!(ok, "{err}");
    assert!(out.contains("Uugh at (2, 4)"), "{out}");
    assert!(out.contains("Uugh at (3, 4)"), "{out}");
    assert!(out.contains("Error: Walk cannot get to (15, 7)."), "{out}");
}

#[test]
fn remote_lists_and_explains() {
    let served = serve(&["--token", "server-secret-of-thirty-two-chars"]);
    let (ok, _, err) = served.remote(&["worlds"], "");
    assert!(!ok);
    assert!(err.contains("this needs the server's token"), "{err}");
    let (ok, out, err) = served.remote(
        &[
            "content",
            "--server-token",
            "server-secret-of-thirty-two-chars",
        ],
        "",
    );
    assert!(ok, "{err}");
    assert!(out.contains("  uugh: Uugh! 0.1.0"), "{out}");
    assert!(
        out.contains("  morning_bonk: Morning Bonk 0.1.0 (uugh 0.1.0 or later)"),
        "{out}"
    );
    let (ok, out, err) = served.remote(
        &[
            "new",
            "bonk",
            "uugh",
            "morning_bonk",
            "--server-token",
            "server-secret-of-thirty-two-chars",
        ],
        "",
    );
    assert!(ok, "{err}");
    assert!(
        out.starts_with("Created world bonk.\nPlayer token: "),
        "{out}"
    );
    let (ok, out, _) = served.remote(
        &[
            "worlds",
            "--server-token",
            "server-secret-of-thirty-two-chars",
        ],
        "",
    );
    assert!(ok);
    assert_eq!(out, "bonk  Morning Bonk\n");

    let (ok, _, err) = served.remote(&["play", "bonk"], "");
    assert!(!ok);
    assert_eq!(
        err,
        "Error: play needs one of the world's tokens: --token <token>, or CHARMING_TOKEN\n"
    );
    let (ok, out, _) = served.remote(&["play", "bonk", "--token", "wrong"], "quit\n");
    assert!(ok);
    assert!(
        out.starts_with("Error: that token is not one of world `bonk`'s tokens"),
        "{out}"
    );
}

#[test]
fn versions_say_the_semver_and_the_commit() {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("--version")
        .output()
        .unwrap();
    let version = String::from_utf8(output.stdout).unwrap();
    let expected = format!("{}\n", charming_rpg_server::VersionInfo::this().text());
    let short: String = charming_rpg_server::COMMIT.chars().take(7).collect();
    assert!(expected.contains(&format!("(commit {short}")), "{expected}");
    assert_eq!(expected.contains(", dirty)"), charming_rpg_server::DIRTY);
    assert_eq!(version, expected);

    let served = serve(&[]);
    let (ok, out, err) = served.remote(&["version"], "");
    assert!(ok, "{err}");
    assert_eq!(
        out,
        format!("This client: {expected}The server:  {expected}")
    );
}

#[test]
fn remote_says_when_there_is_no_server() {
    let output = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["remote", "version", "--server", "http://127.0.0.1:9"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.starts_with("Error: cannot reach the server at http://127.0.0.1:9/api/v1"),
        "{err}"
    );
}

#[test]
fn prompts_are_answered_from_the_remote_client() {
    let served = serve(&[]);
    let (player, _) = served.new_world("bunny", "bunny_trouble", "1");
    let setup = "wake up\npick up tree\ngo outside\nhit vorpal\n";
    let (ok, out, err) = served.remote(
        &["play", "bunny", "--token", &player],
        &format!("{setup}yes\n"),
    );
    assert!(ok, "{err}");
    assert!(
        out.contains("Waiting for you: Duck? Vorpal Bunny rolled 20 to bite. Type yes or no."),
        "{out}"
    );
    assert!(out.contains("Uugh duck!"), "{out}");

    let (_, gm) = served.new_world("other", "bunny_trouble", "1");
    let (ok, out, err) = served.remote(
        &["play", "other", "--token", &gm],
        &format!("{setup}gm cancel\nlog\n"),
    );
    assert!(ok, "{err}");
    assert!(out.contains("(GM answered no for Uugh: duck)"), "{out}");
}

/// An ask the GM can put to Uugh, for the remote client to answer (see
/// Asks in docs/dsl/asks.md).
const ASK: &str = r#"
ask "peer" {
  label    = "Peer"
  for      = being
  question = "What do you see?"

  input "with" {
    label   = "Which eye?"
    options = ["Left", "Right"]
  }

  roll "peer" {
    dice = "1d20"
  }

  message = "${self.name} peers with the ${input.with} eye: ${roll.peer.total}."
}
"#;

#[test]
fn asks_are_answered_from_the_remote_client_with_the_players_own_dice() {
    let dir = tempfile::tempdir().unwrap();
    let content = manual_content(dir.path());
    std::fs::write(content.join("systems/uugh/peer.charmrpg"), ASK).unwrap();
    let served = serve_content(content, &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let ask = json!({ "ask": "peer", "on": ["uugh"] });
    let (status, asked) = served.request("POST", "/worlds/bonk/asks", Some(&gm), Some(ask));
    assert_eq!(status, 200, "{asked}");
    let (ok, out, err) = served.remote(
        &["play", "bonk", "--token", &player],
        "answer 1\nanswer 1 own 2\nfaces 30\nfaces 14\nquit\n",
    );
    assert!(ok, "{err}");
    assert!(out.contains("1. What do you see?"), "{out}");
    assert!(out.contains("Choose one more, e.g. answer 1 1:"), "{out}");
    assert!(
        out.contains("Waiting for you: Roll 1d20 for peer\nType faces and what you rolled, e.g. faces 1, or roll for the computer to roll."),
        "{out}"
    );
    assert!(
        out.contains("Error: Die 1 is a d20, which has no face 30"),
        "{out}"
    );
    assert!(out.contains("Uugh peers with the Right eye: 14."), "{out}");
}

/// A seat's own dice from the remote client (see Own dice in docs/engine/randomness.md):
/// every roll of Uugh's is thrown by hand, an ask's too, though answered
/// without `own`, and the GM turns accepting on.
#[test]
fn own_dice_are_turned_on_from_the_remote_client() {
    let dir = tempfile::tempdir().unwrap();
    let content = manual_content(dir.path());
    std::fs::write(content.join("systems/uugh/peer.charmrpg"), ASK).unwrap();
    let served = serve_content(content, &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let (ok, out, err) =
        served.remote(&["play", "bonk", "--token", &player], "own dice on\nquit\n");
    assert!(ok, "{err}");
    assert!(!out.contains("Error"), "{out}");
    let (_, seats) = served.request("GET", "/worlds/bonk/seats", Some(&player), None);
    assert_eq!(seats[0]["own_dice"], true, "{seats}");

    let ask = json!({ "ask": "peer", "on": ["uugh"] });
    let (status, asked) = served.request("POST", "/worlds/bonk/asks", Some(&gm), Some(ask));
    assert_eq!(status, 200, "{asked}");
    let (ok, out, err) = served.remote(
        &["play", "bonk", "--token", &player],
        "answer 1 2\nfaces 14\nquit\n",
    );
    assert!(ok, "{err}");
    assert!(out.contains("Waiting for you: Roll 1d20 for peer"), "{out}");
    assert!(out.contains("Uugh peers with the Right eye: 14."), "{out}");

    let (ok, out, err) = served.remote(&["play", "bonk", "--token", &gm], "gm accept on\nquit\n");
    assert!(ok, "{err}");
    assert!(!out.contains("Error"), "{out}");
    let (_, summary) = served.request("GET", "/worlds/bonk", Some(&gm), None);
    assert_eq!(summary["accept_dice"], true, "{summary}");
}

impl Served {
    /// Stops the server and starts it again on the same address, with the
    /// same worlds, as an operator restarting it would.
    fn restart(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let (child, address) = start(&self.content, self.dir.path(), &self.address, &[]);
        assert_eq!(address, self.address);
        self.child = child;
    }

    /// A `charming-rpg remote play` which keeps running, typed into line by line.
    fn live(&self, world: &str, token: &str) -> Live {
        let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
            .args([
                "remote",
                "play",
                world,
                "--token",
                token,
                "--server",
                &self.url(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = Arc::new(Mutex::new(String::new()));
        let mut stdout = child.stdout.take().unwrap();
        let shared = Arc::clone(&out);
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = stdout.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                shared
                    .lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
        });
        Live {
            stdin: child.stdin.take(),
            child,
            out,
        }
    }
}

/// A running remote client.
struct Live {
    child: Child,
    stdin: Option<ChildStdin>,
    out: Arc<Mutex<String>>,
}

impl Live {
    fn output(&self) -> String {
        self.out.lock().unwrap().clone()
    }

    fn wait_for(&self, text: &str) {
        let start = Instant::now();
        while !self.output().contains(text) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{text:?} never came:\n{}",
                self.output()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn type_line(&mut self, line: &str) {
        writeln!(self.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    /// Ends the input, and gives everything the client wrote.
    fn finish(mut self) -> String {
        drop(self.stdin.take());
        let status = self.child.wait().unwrap();
        assert!(status.success());
        // The reader thread may still be catching up.
        std::thread::sleep(Duration::from_millis(50));
        self.output()
    }
}

#[test]
fn the_player_is_shown_what_the_gm_does() {
    let dir = tempfile::tempdir().unwrap();
    let served = serve_content(manual_content(dir.path()), &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let mut live = served.live("bonk", &player);
    live.wait_for("> ");
    live.type_line("wake up");
    live.wait_for("Waiting for the GM: Uugh asks for 1 round (Wake up).");

    let (status, _) = served.request(
        "POST",
        "/worlds/bonk/time",
        Some(&gm),
        Some(json!({ "kind": "approve" })),
    );
    assert_eq!(status, 200);
    live.wait_for("Meanwhile: an answer to a request for time, time passed.");
    live.wait_for("Round 1.");
    let out = live.finish();
    // The player's own Wake up was shown at once, not as news.
    assert_eq!(out.matches("Meanwhile").count(), 1, "{out}");
}

#[test]
fn the_gm_is_shown_what_the_player_does() {
    let dir = tempfile::tempdir().unwrap();
    let served = serve_content(manual_content(dir.path()), &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let live = served.live("bonk", &gm);
    live.wait_for("> ");
    let (status, _) = served.request(
        "POST",
        "/worlds/bonk/actions",
        Some(&player),
        Some(json!({ "action": "wake_up" })),
    );
    assert_eq!(status, 200);
    live.wait_for("Meanwhile: an action, a request for time.");
    live.wait_for("Waiting for the GM: Uugh asks for 1 round (Wake up).");
    // A refused action changes nothing, so it is not news.
    served.request(
        "POST",
        "/worlds/bonk/actions",
        Some(&player),
        Some(json!({ "action": "throw" })),
    );
    let out = live.finish();
    assert_eq!(out.matches("Meanwhile").count(), 1, "{out}");
}

#[test]
fn notices_carry_on_after_the_server_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let mut served = serve_content(manual_content(dir.path()), &[]);
    let (player, gm) = served.new_world("bonk", "manual_bonk", "0");
    let mut live = served.live("bonk", &player);
    live.wait_for("> ");
    live.type_line("wake up");
    live.wait_for("Waiting for the GM: Uugh asks for 1 round (Wake up).");

    served.restart();
    let (status, _) = served.request(
        "POST",
        "/worlds/bonk/time",
        Some(&gm),
        Some(json!({ "kind": "approve" })),
    );
    assert_eq!(status, 200);
    // Connected again, from the last notice it had, so the change is not
    // missed even if it came before the client reconnected.
    live.wait_for("Meanwhile: an answer to a request for time, time passed.");
    live.finish();
}

#[test]
fn remote_removes_a_world_when_told_to() {
    let served = serve(&[]);
    let (player, gm) = served.new_world("bonk", "morning_bonk", "0");
    let (ok, _, err) = served.remote(&["remove", "bonk", "--token", &gm], "");
    assert!(!ok);
    assert_eq!(
        err,
        "Error: this removes world `bonk` and its whole Timeline, for good; add --yes to remove it\n"
    );
    let (ok, _, err) = served.remote(&["remove", "bonk", "--yes"], "");
    assert!(!ok);
    assert!(
        err.starts_with("Error: remove needs the world's GM token"),
        "{err}"
    );
    let (ok, _, err) = served.remote(&["remove", "bonk", "--yes", "--token", &player], "");
    assert!(!ok);
    assert!(err.contains("only the GM can do this"), "{err}");
    let (_, out, _) = served.remote(&["worlds"], "");
    assert_eq!(
        out, "bonk  Morning Bonk\n",
        "nothing was removed yet, and it is named"
    );

    let (ok, out, err) = served.remote(&["remove", "bonk", "--yes", "--token", &gm], "");
    assert!(ok, "{err}");
    assert_eq!(out, "Removed world bonk.\n");
    let (_, out, _) = served.remote(&["worlds"], "");
    assert_eq!(out, "");
}

#[cfg(unix)]
#[test]
fn a_server_told_to_terminate_finishes_what_it_has_and_takes_nothing_new() {
    // `docker stop` sends SIGTERM. The server stops listening, ends its event
    // streams, answers the requests it has, closes the worlds, says so, and
    // exits well.
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .args(["serve", "--content"])
        .arg(content())
        .arg("--worlds")
        .arg(dir.path().join("worlds"))
        .args(["--listen", "127.0.0.1:0"])
        .env("CHARMING_FIXED_TIME", "0")
        .env_remove("CHARMING_SERVER_TOKEN")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let address = line
        .split("http://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap()
        .to_string();
    let mut stderr = child.stderr.take().unwrap();
    let mut served = Served {
        child,
        address,
        content: content(),
        dir,
    };
    let (status, created) = served.request(
        "POST",
        "/worlds",
        None,
        Some(json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": "0" })),
    );
    assert_eq!(status, 201, "{created}");
    let player = created["tokens"]["player"].as_str().unwrap().to_string();

    // An event stream, open until the server stops.
    let mut events = TcpStream::connect(&served.address).unwrap();
    events
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        events,
        "GET /api/v1/worlds/bonk/events HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {player}\r\n\r\n",
        served.address
    )
    .unwrap();
    let mut opened = [0u8; 12];
    events.read_exact(&mut opened).unwrap();
    assert_eq!(&opened, b"HTTP/1.1 200");

    // A request under way: everything but its body is sent.
    let body = json!({ "action": "wake_up" }).to_string();
    let mut acting = TcpStream::connect(&served.address).unwrap();
    acting
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        acting,
        "POST /api/v1/worlds/bonk/actions HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {player}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        served.address,
        body.len()
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));

    let pid = served.child.id().to_string();
    let sent = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(sent.success());
    std::thread::sleep(Duration::from_millis(300));

    // Nothing new is taken.
    assert!(
        TcpStream::connect(&served.address).is_err(),
        "a stopping server still takes connections"
    );
    // The event stream ends, so it holds nothing up.
    let mut rest = Vec::new();
    events.read_to_end(&mut rest).unwrap();
    // The request under way is answered.
    acting.write_all(body.as_bytes()).unwrap();
    let mut response = String::new();
    acting.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains(r#""kind":"accepted""#), "{response}");

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = served.child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "it did not stop");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(status.code(), Some(0), "{status:?}");
    let mut said = String::new();
    stderr.read_to_string(&mut said).unwrap();
    assert!(
        said.contains("Stopping: no new requests are taken"),
        "{said}"
    );
    assert!(said.contains("every world is closed"), "{said}");
    assert!(
        !said.contains("Discord"),
        "nothing was waiting for it: {said}"
    );
    assert!(
        said.trim_end().ends_with("Charming stopped cleanly."),
        "{said}"
    );
}
