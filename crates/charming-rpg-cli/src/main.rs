//! The `charming-rpg` command: create, resume and check game worlds, play them
//! through the TTY (see Worlds in docs/engine/worlds.md, Command Line and Concrete UI), and serve
//! them over HTTP (see The API server in docs/server/api-server.md).

mod archives;
mod args;
mod client;
mod commands;
mod content;
mod install;
mod remote;
mod remoting;
mod render;
mod tty;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::{CommandFactory, Parser};

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::{Clock, FixedClock, SystemClock};
use charming_rpg_storage::SqliteStorage;

use archives::{archives_as_folders, backup, files_config, pack, sweep, unpack, verify};
use args::{Cli, Command, FilesCommand, SecureArgs};
use content::{
    Asked, check, check_after, design, dice, draft_sheet, fmt, graph, graph_findings, graph_states,
    look,
};
use install::install;
use remoting::remote;

/// Where `charming-rpg serve` listens unless told otherwise: this computer only.
const LISTEN: &str = "127.0.0.1:7878";

/// Where `charming-rpg remote` finds the server unless told otherwise.
const DEFAULT_SERVER: &str = "http://127.0.0.1:7878";

/// How long an open world waits for requests before it is closed.
const IDLE_SECONDS: u64 = 600;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        _ if cli.version => version(),
        Some(command) => run_command(command),
        None => {
            // With nothing to do, say what can be done.
            eprintln!("{}", Cli::command().render_help());
            ExitCode::from(2)
        }
    }
}

fn version() -> ExitCode {
    println!("{}", charming_rpg_server::VersionInfo::this().text());
    if let Some(note) = charming_rpg_server::modules_note() {
        eprintln!("{note}");
    }
    ExitCode::SUCCESS
}

fn run_command(command: Command) -> ExitCode {
    match command {
        Command::New {
            system,
            scenario,
            world,
            seed,
            under,
            over,
            times,
        } => new(
            &system,
            &scenario,
            &charming_rpg_dsl::Layers { under, over },
            &world,
            seed,
            &tty::Options { times },
        ),
        Command::Play { world, times } => play(&world, &tty::Options { times }),
        Command::Check {
            after,
            warnings_as_errors,
            under,
            over,
            dirs,
        } => {
            // An archive is checked as the folder it holds (see Archives in
            // docs/server/api-server.md), unpacked where it is removed after
            let (dirs, _unpacked) = match archives_as_folders(dirs) {
                Ok(found) => found,
                Err(e) => {
                    eprintln!("Error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match after {
                Some(after) => check_after(&after, &dirs, warnings_as_errors),
                None => check(
                    &dirs,
                    &charming_rpg_dsl::Layers { under, over },
                    warnings_as_errors,
                ),
            }
        }
        Command::Fmt { check, dirs } => fmt(&dirs, check),
        Command::Design { kind, format, dirs } => design(&dirs, kind.as_deref(), &format),
        Command::Sheet { draft, name, dirs } => draft_sheet(&dirs, &draft, name.as_deref()),
        Command::Dice {
            notation,
            system,
            at_least,
            at_most,
            less,
            format,
        } => dice(
            &notation,
            system.as_deref(),
            &Asked {
                at_least,
                at_most,
                less,
            },
            &format,
        ),
        Command::Graph {
            focus,
            up,
            down,
            steps,
            path,
            roll,
            hide,
            findings,
            states,
            format,
            dirs,
        } => {
            if findings {
                return graph_findings(&dirs);
            }
            if states {
                return graph_states(&dirs, focus.as_deref(), &format);
            }
            use charming_rpg_dsl::graph::Question;
            let question = match (focus, path, roll) {
                (Some(focus), ..) => Question::Around {
                    focus,
                    steps,
                    look: look(up, down),
                },
                (None, Some(path), _) => match <[String; 2]>::try_from(path) {
                    Ok([from, to]) => Question::Between { from, to },
                    Err(_) => Question::Whole,
                },
                (None, None, Some(focus)) => Question::Rolls { focus },
                (None, None, None) => Question::Whole,
            };
            graph(&dirs, &question, &hide, &format)
        }
        Command::Serve {
            content,
            worlds,
            listen,
            token,
            idle,
            base_path,
            discord,
            files,
            files_origin,
            link_hosts,
            no_links,
            limits,
            secure,
        } => match files_config(files.as_deref(), files_origin, &link_hosts, no_links) {
            Ok(files) => serve(
                content,
                worlds,
                &listen,
                token,
                idle,
                &base_path,
                &discord,
                files,
                limits.limits(),
                *secure,
            ),
            Err(e) => usage_error("serve", &e),
        },
        Command::Remote { server, command } => remote(&server, command),
        Command::Backup { worlds, files, to } => backup(&worlds, files.as_deref(), &to),
        Command::Verify { archive } => verify(&archive),
        Command::Pack {
            folder,
            archive,
            author,
            licence,
            attribution,
            system,
            with,
        } => pack(
            &folder,
            &archive,
            author,
            licence,
            attribution,
            system.as_deref(),
            &with,
        ),
        Command::Install {
            archive,
            content,
            replace,
        } => install(&archive, &content, replace),
        Command::Unpack { archive, folder } => unpack(&archive, &folder),
        Command::Files {
            command:
                FilesCommand::Sweep {
                    worlds,
                    files,
                    database_url,
                    dry_run,
                },
        } => sweep(&worlds, files.as_deref(), database_url.as_deref(), dry_run),
        Command::Version => version(),
    }
}

/// An error in what was asked for, as clap reports its own: with the usage
/// of `command`, and exit status 2.
fn usage_error(command: &str, e: &str) -> ExitCode {
    let mut cli = Cli::command();
    // Builds the full names of the commands, e.g. `charming-rpg serve`.
    cli.build();
    let usage = match cli.find_subcommand_mut(command) {
        Some(sub) => sub.render_usage(),
        None => cli.render_usage(),
    };
    eprintln!("Error: {e}\n\n{usage}");
    ExitCode::from(2)
}

/// Serves worlds over HTTP until interrupted.
#[allow(clippy::too_many_arguments)] // one for each of `charming-rpg serve`'s options
fn serve(
    content: Option<PathBuf>,
    worlds: Option<PathBuf>,
    listen: &str,
    token: Option<String>,
    idle: u64,
    base_path: &str,
    discord: &str,
    files: charming_rpg_server::FilesConfig,
    limits: charming_rpg_server::Limits,
    secure: SecureArgs,
) -> ExitCode {
    // Checked here, not by clap, so the error says what to give.
    let Some(content) = content else {
        return usage_error(
            "serve",
            "--content is needed: the directory with systems/ and scenarios/, e.g. --content content",
        );
    };
    let Some(worlds) = worlds else {
        return usage_error(
            "serve",
            "--worlds is needed: the directory for world files, e.g. --worlds worlds",
        );
    };
    let base = match charming_rpg_server::base_path(base_path) {
        Ok(base) => base,
        Err(e) => return usage_error("serve", &e),
    };
    let tls = match (secure.tls_cert.clone(), secure.tls_key.clone()) {
        (Some(cert), Some(key)) => Some(charming_rpg_server::Tls { cert, key }),
        (None, None) => None,
        _ => return usage_error("serve", "--tls-cert and --tls-key are needed together"),
    };
    if let Some(missing) = secure.missing() {
        return usage_error("serve", missing);
    }
    let oidc = match secure.oidc() {
        Ok(oidc) => oidc,
        Err(e) => {
            eprintln!("Error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let scheme = if tls.is_some() { "https" } else { "http" };
    let config = charming_rpg_server::Config {
        content,
        worlds,
        // 0 keeps worlds open.
        idle: (idle > 0).then(|| Duration::from_secs(idle)),
        clock: Arc::new(clock),
        server_token: token,
        oidc,
        tls,
        discord: if discord == "off" {
            charming_rpg_server::DiscordPosting::Off
        } else {
            charming_rpg_server::DiscordPosting::On
        },
        files,
        limits,
    };
    let served = charming_rpg_server::serve(config, listen, &base, |address| {
        println!(
            "Charming is serving on {scheme}://{address}{base}/ (the API is under {base}/api/v1, see docs/API.md). Stop it with Ctrl-C."
        );
        // Shown at once, e.g. to a script waiting for the address.
        let _ = std::io::Write::flush(&mut std::io::stdout());
    });
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The clock for Timeline entries. `CHARMING_FIXED_TIME` fixes it, so
/// transcripts can be compared exactly.
fn clock() -> Box<dyn Clock> {
    match std::env::var("CHARMING_FIXED_TIME")
        .ok()
        .and_then(|t| t.parse().ok())
    {
        Some(t) => Box::new(FixedClock(t)),
        None => Box::new(SystemClock),
    }
}

/// Creates a world. The random seed is from `--seed`, or `CHARMING_SEED`,
/// or otherwise the clock.
fn new(
    system: &Path,
    scenario: &Path,
    layers: &charming_rpg_dsl::Layers,
    world: &Path,
    seed: Option<u64>,
    options: &tty::Options,
) -> ExitCode {
    let defs = match charming_rpg_dsl::load_game_with(system, scenario, layers) {
        Ok(defs) => defs,
        Err(failure) => {
            eprint!("{}", failure.render());
            return ExitCode::FAILURE;
        }
    };
    let storage = match SqliteStorage::create_file(world) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error: cannot create the world file: {e}");
            return ExitCode::FAILURE;
        }
    };
    let created = match seed {
        Some(seed) => Game::create_seeded(defs, storage, clock(), seed),
        None => Game::create(defs, storage, clock()),
    };
    match created {
        Ok(mut game) => run(&mut game, options),
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn play(world: &Path, options: &tty::Options) -> ExitCode {
    let storage = match SqliteStorage::open_file(world) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error: cannot open the world file: {e}");
            return ExitCode::FAILURE;
        }
    };
    match Game::resume(storage, clock()) {
        Ok(mut game) => run(&mut game, options),
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(game: &mut Game<SqliteStorage>, options: &tty::Options) -> ExitCode {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    match tty::play(game, stdin.lock(), &mut stdout, options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}
