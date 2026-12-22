//! `charming-rpg remote`: each of its commands, asked of a charming server.

use std::process::ExitCode;

use crate::client;

use super::args::{RemoteCommand, ServerToken, WorldToken};

/// `charming-rpg remote`: a client of a charming server (see remote.rs).
pub(super) fn remote(server: &str, command: RemoteCommand) -> ExitCode {
    let result = match command {
        RemoteCommand::Version => remote_version(server),
        RemoteCommand::Content { token } => {
            remote_content(&client::Client::new(server, token.server_token))
        }
        RemoteCommand::Worlds { token } => {
            remote_worlds(&client::Client::new(server, token.server_token))
        }
        RemoteCommand::New {
            world,
            system,
            scenario,
            seed,
            under,
            over,
            token,
        } => remote_new(
            &client::Client::new(server, token.server_token),
            &world,
            &system,
            &scenario,
            &(under, over),
            seed,
        ),
        RemoteCommand::Remove {
            world,
            token,
            server_token,
            yes,
        } => remote_remove(server, &world, token, server_token, yes),
        RemoteCommand::Play { world, token } => remote_play(server, &world, token),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Plays a world on the server, line by line.
pub(super) fn remote_play(server: &str, world: &str, token: WorldToken) -> Result<(), String> {
    let Some(token) = token.token else {
        return Err(
            "play needs one of the world's tokens: --token <token>, or CHARMING_TOKEN".into(),
        );
    };
    let client = client::Client::new(server, Some(token));
    client.check_version()?;
    let stdin = std::io::BufReader::new(std::io::stdin());
    let mut stdout = std::io::stdout();
    crate::remote::play(&client, world, stdin, &mut stdout)
        .map_err(|e| crate::render::plain(&e.to_string()))
}

/// Removes a world, with the world's GM token if given, or else the
/// server's token.
pub(super) fn remote_remove(
    server: &str,
    world: &str,
    token: WorldToken,
    server_token: ServerToken,
    yes: bool,
) -> Result<(), String> {
    if !yes {
        return Err(format!(
            "this removes world `{world}` and its whole Timeline, for good; add --yes to remove it"
        ));
    }
    let Some(token) = token.token.or(server_token.server_token) else {
        return Err(
            "remove needs the world's GM token (--token, or CHARMING_TOKEN), or the server's token (--server-token, or CHARMING_SERVER_TOKEN)"
                .into(),
        );
    };
    let client = client::Client::new(server, Some(token));
    client.check_version()?;
    client.call::<serde_json::Value>("DELETE", &format!("/worlds/{world}"), &[], None)?;
    println!("Removed world {world}.");
    Ok(())
}

pub(super) fn remote_version(server: &str) -> Result<(), String> {
    let client = client::Client::new(server, None);
    println!(
        "This client: {}",
        charming_rpg_server::VersionInfo::this().text()
    );
    let theirs = client.check_version()?;
    println!("The server:  {}", theirs.text());
    Ok(())
}

pub(super) fn remote_content(client: &client::Client) -> Result<(), String> {
    client.check_version()?;
    let content: charming_rpg_server::Content = client.get("/content")?;
    println!("Game systems:");
    for s in content.systems {
        match (s.name, s.version, s.errors) {
            (Some(name), Some(version), _) => println!("  {}: {name} {version}", s.id),
            _ => println!("  {}: has errors; check it with charming-rpg check", s.id),
        }
    }
    println!("Scenarios:");
    for s in content.scenarios {
        match (s.name, s.system) {
            (Some(name), Some(system)) => {
                let version = s.version.map_or(String::new(), |v| format!(" {v}"));
                let least = s.min_system_version.map_or(String::new(), |v| {
                    match charming_rpg_dsl::version::Least::parse(&v) {
                        Some(least) => format!(" {}", least.words()),
                        None => format!(" {v}"),
                    }
                });
                println!("  {}: {name}{version} ({system}{least})", s.id);
            }
            _ => match s.errors {
                Some(errors) => println!("  {}: {errors}", s.id),
                None => println!("  {}: loads with no game system here", s.id),
            },
        }
    }
    Ok(())
}

pub(super) fn remote_worlds(client: &client::Client) -> Result<(), String> {
    client.check_version()?;
    #[derive(serde::Deserialize)]
    struct Worlds {
        worlds: Vec<String>,
        /// What each is called, for those with a name (see A world's name
        /// in SERVER.md).
        #[serde(default)]
        names: std::collections::BTreeMap<String, String>,
    }
    let listed = client.get::<Worlds>("/worlds")?;
    for world in &listed.worlds {
        // The id first, which every other command takes
        match listed.names.get(world) {
            Some(name) => println!("{world}  {name}"),
            None => println!("{world}"),
        }
    }
    Ok(())
}

pub(super) fn remote_new(
    client: &client::Client,
    world: &str,
    system: &str,
    scenario: &str,
    (under, over): &(Vec<String>, Vec<String>),
    seed: Option<u64>,
) -> Result<(), String> {
    client.check_version()?;
    #[derive(serde::Deserialize)]
    struct Created {
        tokens: charming_rpg_server::Tokens,
    }
    let mut body = serde_json::json!({
        "id": world, "system": system, "scenario": scenario, "under": under, "over": over,
    });
    if let Some(seed) = seed {
        body["seed"] = serde_json::Value::String(seed.to_string());
    }
    let created: Created = client.post("/worlds", body)?;
    println!("Created world {world}.");
    println!("Player token: {}", created.tokens.player);
    println!("GM token:     {}", created.tokens.gm);
    println!(
        "Keep them: they are shown only now. Play with: charming-rpg remote play {world} --token <token>"
    );
    Ok(())
}
