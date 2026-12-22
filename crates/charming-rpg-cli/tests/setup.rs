//! What `scripts/setup.sh` keeps about each user, in `scripts/users.sh`. The
//! script itself needs Docker, so this runs only its helpers.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::{Path, PathBuf};
use std::process::Command;

fn helpers() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/users.sh")
}

/// Runs a helper in bash, and gives what it printed.
fn call(function: &str, args: &[&str]) -> String {
    let output = Command::new("bash")
        .arg("-c")
        .arg(format!("source \"$0\"; {function} \"$@\""))
        .arg(helpers())
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// `connectors_of`, given what is in .env: whether it succeeded, and what it
/// printed and complained of.
fn connectors(env: &str) -> (bool, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("env");
    std::fs::write(&file, env).unwrap();
    let templates = helpers().with_file_name("../deploy/dex");
    let output = Command::new("bash")
        .arg("-c")
        .arg("source \"$0\"; connectors_of \"$@\"")
        .arg(helpers())
        .args([text(&file), text(&templates)])
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// What .env needs to turn on a connector, by its prefix and id.
fn turned_on(prefix: &str, id: &str) -> String {
    format!(
        "{prefix}_CLIENT_ID=id\n{prefix}_CLIENT_SECRET=secret\nCHARMING_OIDC_ALLOWED=@example.org\nCHARMING_OIDC_SIGN_IN_WITH={id}=Them\n"
    )
}

#[test]
fn no_connector_is_on_until_it_is_given_a_client_id() {
    let (ok, connector, _) =
        connectors("CHARMING_PORT=7878\nCHARMING_OIDC_ALLOWED=ann@example.org\n");
    assert!(ok);
    assert_eq!(connector, "");
    for env in ["GOOGLE_CLIENT_ID=\n", "DISCORD_CLIENT_ID=\n"] {
        let (ok, connector, _) = connectors(env);
        assert!(ok, "{env}");
        assert_eq!(connector, "", "{env}");
    }
}

#[test]
fn google_goes_on_with_its_secret_and_a_list_of_who_may_sign_in() {
    let (ok, connector, _) = connectors(&turned_on("GOOGLE", "google"));
    assert!(ok);
    assert!(connector.starts_with("connectors:\n"), "{connector}");
    assert!(connector.contains("type: google"), "{connector}");
    assert!(!connector.contains("discord"), "{connector}");
    // Dex fills these in, so no secret is in the generated file.
    assert!(connector.contains("$GOOGLE_CLIENT_SECRET"), "{connector}");
}

#[test]
fn discord_goes_on_with_its_secret_and_a_list_of_who_may_sign_in() {
    let (ok, connector, _) = connectors(&turned_on("DISCORD", "discord"));
    assert!(ok);
    assert!(connector.starts_with("connectors:\n"), "{connector}");
    assert!(connector.contains("id: discord"), "{connector}");
    assert!(!connector.contains("type: google"), "{connector}");
    assert!(connector.contains("$DISCORD_CLIENT_SECRET"), "{connector}");
    // Charming counts an email only if the provider says it is verified.
    assert!(
        connector.contains("emailVerifiedKey: verified"),
        "{connector}"
    );
}

#[test]
fn google_and_discord_are_one_list_of_connectors() {
    let env = "GOOGLE_CLIENT_ID=id\nGOOGLE_CLIENT_SECRET=secret\nDISCORD_CLIENT_ID=id\nDISCORD_CLIENT_SECRET=secret\nCHARMING_OIDC_ALLOWED=@example.org\nCHARMING_OIDC_SIGN_IN_WITH=discord=Discord,google=Google\n";
    let (ok, connector, _) = connectors(env);
    assert!(ok);
    assert_eq!(connector.matches("connectors:").count(), 1, "{connector}");
    assert!(connector.contains("type: google"), "{connector}");
    assert!(connector.contains("id: discord"), "{connector}");
}

#[test]
fn one_refused_turns_none_on() {
    // Discord is not offered on the page, so Google is not added either.
    let env = "GOOGLE_CLIENT_ID=id\nGOOGLE_CLIENT_SECRET=secret\nDISCORD_CLIENT_ID=id\nDISCORD_CLIENT_SECRET=secret\nCHARMING_OIDC_ALLOWED=@example.org\nCHARMING_OIDC_SIGN_IN_WITH=google=Google\n";
    let (ok, connector, complaint) = connectors(env);
    assert!(!ok);
    assert_eq!(connector, "");
    assert!(complaint.contains("offer Discord"), "{complaint}");
}

#[test]
fn anyone_with_an_account_may_sign_in_unless_the_list_says_who_may() {
    for (prefix, id, name) in [
        ("GOOGLE", "google", "Google"),
        ("DISCORD", "discord", "Discord"),
    ] {
        let on = format!("{prefix}_CLIENT_ID=id\n{prefix}_CLIENT_SECRET=secret\n");
        let ways = format!("CHARMING_OIDC_SIGN_IN_WITH={id}={name}\n");
        // No list is anyone, which is how a server is shipped.
        for allowed in [
            "",
            "CHARMING_OIDC_ALLOWED=\n",
            "CHARMING_OIDC_ALLOWED= , \n",
            "CHARMING_OIDC_ALLOWED=ann@example.org\n",
        ] {
            let env = format!("{on}{allowed}{ways}");
            assert!(connectors(&env).0, "{env}");
        }
        // Unless .env says nobody may, with no list to say who.
        for allowed in ["", "CHARMING_OIDC_ALLOWED=\n"] {
            let env = format!("{on}{allowed}{ways}{prefix}_ANYONE=no\n");
            let (ok, connector, complaint) = connectors(&env);
            assert!(!ok, "{env}");
            assert_eq!(connector, "");
            assert!(complaint.contains("CHARMING_OIDC_ALLOWED"), "{complaint}");
        }
        let env = format!("{on}{ways}CHARMING_OIDC_ALLOWED=ann@example.org\n{prefix}_ANYONE=no\n");
        assert!(connectors(&env).0, "{env}");
    }
}

#[test]
fn neither_will_go_on_where_nobody_would_see_it() {
    for (prefix, id, name) in [
        ("GOOGLE", "google", "Google"),
        ("DISCORD", "discord", "Discord"),
    ] {
        let list = format!(
            "{prefix}_CLIENT_ID=id\n{prefix}_CLIENT_SECRET=secret\nCHARMING_OIDC_ALLOWED=@example.org\n"
        );
        for ways in ["", "CHARMING_OIDC_SIGN_IN_WITH=local=Email\n"] {
            let (ok, connector, complaint) = connectors(&format!("{list}{ways}"));
            assert!(!ok, "{prefix} {ways}");
            assert_eq!(connector, "");
            assert!(
                complaint.contains("CHARMING_OIDC_SIGN_IN_WITH"),
                "{complaint}"
            );
        }
        let ways = format!("CHARMING_OIDC_SIGN_IN_WITH=local=Email,{id}={name}\n");
        assert!(connectors(&format!("{list}{ways}")).0, "{prefix}");
    }
}

#[test]
fn each_needs_its_secret() {
    for (prefix, id) in [("GOOGLE", "google"), ("DISCORD", "discord")] {
        let (ok, _, complaint) = connectors(&format!(
            "{prefix}_CLIENT_ID=id\nCHARMING_OIDC_ALLOWED=@example.org\nCHARMING_OIDC_SIGN_IN_WITH={id}=Them\n"
        ));
        assert!(!ok, "{prefix}");
        assert!(
            complaint.contains(&format!("{prefix}_CLIENT_SECRET")),
            "{complaint}"
        );
    }
}

#[test]
fn a_password_is_found_by_the_whole_email() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("credentials");
    std::fs::write(&file, "jimbob@example.org: secret\n").unwrap();

    assert_eq!(
        call("password_of", &["jimbob@example.org", text(&file)]),
        "secret"
    );
    assert_eq!(call("password_of", &["bob@example.org", text(&file)]), "");
}

#[test]
fn a_user_keeps_their_id_when_their_email_changes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ids");
    std::fs::write(&file, "").unwrap();

    let id = call("user_id_of", &["ann", "ann@example.org", text(&file)]);
    assert_eq!(
        call("user_id_of", &["ann", "ann@example.org", text(&file)]),
        id
    );
    assert_eq!(
        call("user_id_of", &["ann", "ann@example.com", text(&file)]),
        id
    );
    assert_ne!(
        call("user_id_of", &["bob", "bob@example.org", text(&file)]),
        id
    );
}

#[test]
fn a_user_made_before_ids_were_kept_keeps_the_id_they_had() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ids");
    std::fs::write(&file, "").unwrap();

    // What setup.sh gave admin@example.org when ids came from the email alone.
    assert_eq!(
        call("user_id_of", &["admin", "admin@example.org", text(&file)]),
        expected_id("admin@example.org")
    );
}

fn expected_id(email: &str) -> String {
    let hash = Command::new("bash")
        .arg("-c")
        .arg("printf '%s' \"$0\" | sha256sum | cut -c1-32")
        .arg(email)
        .output()
        .unwrap();
    let hash = String::from_utf8(hash.stdout).unwrap();
    let hash = hash.trim();
    format!(
        "{}-{}-{}-{}-{}",
        &hash[..8],
        &hash[8..12],
        &hash[12..16],
        &hash[16..20],
        &hash[20..32]
    )
}

/// What `passwords_why` says for an env file: why Dex's passwords are on, or
/// nothing.
fn passwords(env: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("env");
    std::fs::write(&file, env).unwrap();
    call("passwords_why", &[text(&file)])
}

#[test]
fn passwords_are_on_where_there_is_no_provider_so_nobody_is_locked_out() {
    for env in [
        "",
        "CHARMING_PORT=7878\n",
        "GOOGLE_CLIENT_ID=\nDISCORD_CLIENT_ID=\n",
    ] {
        assert_eq!(passwords(env), "no-provider", "{env}");
    }
}

#[test]
fn passwords_are_off_with_a_provider_unless_asked_for_or_named() {
    let google = "GOOGLE_CLIENT_ID=id\nGOOGLE_CLIENT_SECRET=s\n";
    assert_eq!(passwords(google), "");
    assert_eq!(passwords(&format!("{google}DISCORD_CLIENT_ID=id\n")), "");
    assert_eq!(
        passwords(&format!("{google}CHARMING_LOCAL_SIGN_IN=yes\n")),
        "asked"
    );
    // Anything but yes is no.
    assert_eq!(
        passwords(&format!("{google}CHARMING_LOCAL_SIGN_IN=no\n")),
        ""
    );
    // A server which offers passwords on its page goes on offering them.
    assert_eq!(
        passwords(&format!(
            "{google}CHARMING_OIDC_SIGN_IN_WITH=google=Google,local=Email\n"
        )),
        "listed"
    );
    assert_eq!(
        passwords(&format!(
            "{google}CHARMING_OIDC_SIGN_IN_WITH=google=Google\n"
        )),
        ""
    );
}

/// The ways to sign in setup works out, from an env file.
fn ways(env: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("env");
    std::fs::write(&file, env).unwrap();
    call("default_ways", &[text(&file)])
}

#[test]
fn the_page_offers_each_provider_and_the_passwords_if_they_are_on() {
    let google = "GOOGLE_CLIENT_ID=id\n";
    let discord = "DISCORD_CLIENT_ID=id\n";
    assert_eq!(ways(""), "");
    assert_eq!(ways(google), "google=Google");
    assert_eq!(ways(discord), "discord=Discord");
    assert_eq!(
        ways(&format!("{google}{discord}")),
        "google=Google,discord=Discord"
    );
    assert_eq!(
        ways(&format!("{discord}CHARMING_LOCAL_SIGN_IN=yes\n")),
        "discord=Discord,local=Email"
    );
}

/// Runs `scripts/setup.sh --no-start` on a copy of what it reads, with a
/// stand-in for Docker's `htpasswd`, given an env file and users, and gives
/// what it printed, the Dex configuration it made, and the env file after.
fn set_up(env: &str, users: &str) -> (bool, String, String, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = tempfile::tempdir().unwrap();
    let copy = |from: &str| {
        let to = dir.path().join(from);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(root.join(from), to).unwrap();
    };
    for file in [
        "scripts/setup.sh",
        "scripts/users.sh",
        "scripts/generate-certs.sh",
        "deploy/dex/config.yaml",
        "deploy/dex/google.yaml",
        "deploy/dex/discord.yaml",
    ] {
        copy(file);
    }
    std::fs::write(dir.path().join("deploy/dex/users.txt"), users).unwrap();
    std::fs::write(dir.path().join(".env"), env).unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let docker = bin.join("docker");
    // `docker run ... htpasswd -inBC 10 <user>` gives `<user>:<hash>`
    std::fs::write(&docker, "#!/bin/sh\nread -r _\necho \"$8:hashed\"\n").unwrap();
    Command::new("chmod")
        .arg("+x")
        .arg(&docker)
        .status()
        .unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let output = Command::new("bash")
        .arg("scripts/setup.sh")
        .arg("--no-start")
        .current_dir(dir.path())
        .env("PATH", path)
        .output()
        .unwrap();
    let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap_or_default();
    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        read("deploy/dex/config.generated.yaml"),
        read(".env"),
    )
}

const USERS: &str = "ann@example.org ann\n";
const GOOGLE_ENV: &str = "CHARMING_PORT=7878\nDEX_PORT=5556\nDEX_DB_PASSWORD=x\nCHARMING_OIDC_CLIENT_SECRET=x\nCHARMING_SESSION_SECRET=x\nCHARMING_DB_PASSWORD=x\nGOOGLE_CLIENT_ID=id\nGOOGLE_CLIENT_SECRET=secret\n";

#[test]
fn setup_with_google_alone_has_no_passwords_and_says_so() {
    let (ok, said, config, env) = set_up(GOOGLE_ENV, USERS);
    assert!(ok, "{said}");
    assert!(config.contains("enablePasswordDB: false"), "{config}");
    assert!(!config.contains("staticPasswords"), "{config}");
    assert!(!config.contains("ann@example.org"), "{config}");
    assert!(config.contains("type: google"), "{config}");
    assert!(!config.contains("id: discord"), "{config}");
    // The page offers the one provider, and .env keeps the choice
    assert!(
        env.contains("CHARMING_OIDC_SIGN_IN_WITH=google=Google\n"),
        "{env}"
    );
    assert!(
        said.contains("Google: on, for anyone with a Google account"),
        "{said}"
    );
    assert!(said.contains("Dex's passwords: off"), "{said}");
    assert!(said.contains("CHARMING_LOCAL_SIGN_IN=yes"), "{said}");
    assert!(said.contains("CHARMING_OIDC_ADMINS"), "{said}");
    assert!(said.contains("your own Google or Discord email"), "{said}");
    assert!(said.contains("CHARMING_OIDC_GMS"), "{said}");
}

#[test]
fn setup_with_both_turns_on_both_and_names_the_list_if_there_is_one() {
    let env = format!(
        "{GOOGLE_ENV}DISCORD_CLIENT_ID=id\nDISCORD_CLIENT_SECRET=s\nCHARMING_OIDC_ALLOWED=ann@example.org\nCHARMING_OIDC_ADMINS=ann@example.org\nCHARMING_OIDC_GMS=bob@example.org\n"
    );
    let (ok, said, config, env) = set_up(&env, USERS);
    assert!(ok, "{said}");
    assert!(config.contains("type: google"), "{config}");
    assert!(config.contains("id: discord"), "{config}");
    assert!(config.contains("enablePasswordDB: false"), "{config}");
    assert!(
        env.contains("CHARMING_OIDC_SIGN_IN_WITH=google=Google,discord=Discord\n"),
        "{env}"
    );
    assert!(
        said.contains("Discord: on, for ann@example.org only"),
        "{said}"
    );
    assert!(said.contains("Operators: ann@example.org"), "{said}");
    assert!(!said.contains("an address nobody has"), "{said}");
    assert!(said.contains("GMs: bob@example.org"), "{said}");
}

#[test]
fn setup_with_passwords_asked_for_keeps_the_users_and_offers_them() {
    let env = format!("{GOOGLE_ENV}CHARMING_LOCAL_SIGN_IN=yes\n");
    let (ok, said, config, env) = set_up(&env, USERS);
    assert!(ok, "{said}");
    assert!(config.contains("enablePasswordDB: true"), "{config}");
    assert!(config.contains("staticPasswords:"), "{config}");
    assert!(config.contains("ann@example.org"), "{config}");
    assert!(config.contains("type: google"), "{config}");
    assert!(
        env.contains("CHARMING_OIDC_SIGN_IN_WITH=google=Google,local=Email\n"),
        "{env}"
    );
    assert!(
        said.contains("Dex's passwords: on, as CHARMING_LOCAL_SIGN_IN=yes asks"),
        "{said}"
    );
}

#[test]
fn setup_with_no_provider_keeps_passwords_so_nobody_is_locked_out() {
    let env = "CHARMING_PORT=7878\nDEX_PORT=5556\nDEX_DB_PASSWORD=x\nCHARMING_OIDC_CLIENT_SECRET=x\nCHARMING_SESSION_SECRET=x\nCHARMING_DB_PASSWORD=x\n";
    let (ok, said, config, env) = set_up(env, USERS);
    assert!(ok, "{said}");
    assert!(config.contains("enablePasswordDB: true"), "{config}");
    assert!(config.contains("ann@example.org"), "{config}");
    assert!(!config.contains("connectors:"), "{config}");
    // Nothing of the page's ways is written, as the page offers one button
    assert!(!env.contains("CHARMING_OIDC_SIGN_IN_WITH"), "{env}");
    assert!(said.contains("Neither Google nor Discord is on"), "{said}");
    assert!(said.contains("Dex's own"), "{said}");
}

#[test]
fn setup_which_names_local_keeps_passwords_beside_a_provider() {
    let env = format!("{GOOGLE_ENV}CHARMING_OIDC_SIGN_IN_WITH=google=Google,local=Email\n");
    let (ok, said, config, _) = set_up(&env, USERS);
    assert!(ok, "{said}");
    assert!(config.contains("enablePasswordDB: true"), "{config}");
    assert!(config.contains("ann@example.org"), "{config}");
    assert!(said.contains("names local"), "{said}");
}

#[test]
fn setup_refused_leaves_the_env_file_as_it_was() {
    let env = format!("{GOOGLE_ENV}GOOGLE_ANYONE=no\n");
    let (ok, said, config, after) = set_up(&env, USERS);
    assert!(!ok, "{said}");
    assert!(said.contains("GOOGLE_ANYONE=no"), "{said}");
    assert_eq!(config, "");
    assert!(!after.contains("CHARMING_OIDC_SIGN_IN_WITH"), "{after}");
}
