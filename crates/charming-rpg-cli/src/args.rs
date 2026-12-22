//! The `charming-rpg` command's words: its commands, and their options.

use std::path::PathBuf;
use std::sync::Arc;

use clap::{Args, Parser, Subcommand};

use super::{DEFAULT_SERVER, IDLE_SECONDS, LISTEN};

/// The `charming-rpg` command and its options. Each command's `--help` shows
/// these comments.
#[derive(Parser)]
#[command(
    name = "charming-rpg",
    about = "Create, play, check and serve Charming game worlds.",
    disable_version_flag = true,
    subcommand_required = false
)]
pub(super) struct Cli {
    #[command(subcommand)]
    pub(super) command: Option<Command>,
    /// Show the version of charming, its git commit and its API.
    #[arg(short = 'V', long)]
    pub(super) version: bool,
}

#[derive(Subcommand)]
pub(super) enum Command {
    /// Check the game files, create a world file, and start playing it.
    New {
        /// The game system's directory, e.g. content/systems/uugh
        #[arg(value_name = "SYSTEM DIR")]
        system: PathBuf,
        /// The scenario's directory, e.g. content/scenarios/morning_bonk
        #[arg(value_name = "SCENARIO DIR")]
        scenario: PathBuf,
        /// The world file to create, e.g. bonk.db
        #[arg(value_name = "WORLD FILE")]
        world: PathBuf,
        /// The random seed, so the same choices give the same rolls.
        /// Without it, the seed comes from the clock.
        #[arg(long, env = "CHARMING_SEED", value_name = "NUMBER", value_parser = seed)]
        seed: Option<u64>,
        /// A Content Layer under the scenario, changing its game system: a
        /// layer's folder. Several are applied in the order given.
        #[arg(long, value_name = "LAYER DIR")]
        under: Vec<PathBuf>,
        /// A Content Layer over the scenario, changing it and its game
        /// system. Several are applied in the order given, after those under.
        #[arg(long, value_name = "LAYER DIR")]
        over: Vec<PathBuf>,
        /// Show real time on Timeline entries.
        #[arg(long)]
        times: bool,
    },
    /// Carry on playing a world file.
    Play {
        #[arg(value_name = "WORLD FILE")]
        world: PathBuf,
        /// Show real time on Timeline entries.
        #[arg(long)]
        times: bool,
    },
    /// Check game files, and report every error.
    Check {
        /// Also check the scenario as the chapter after this one. Give the
        /// game system and the scenario as DIRs.
        #[arg(long, value_name = "SCENARIO DIR")]
        after: Option<PathBuf>,
        /// Fail on warnings too, as on errors, e.g. in a game's own tests.
        #[arg(long, visible_alias = "werror")]
        warnings_as_errors: bool,
        /// A Content Layer under the scenario, changing its game system: a
        /// layer's folder. Several are applied in the order given.
        #[arg(long, value_name = "LAYER DIR", conflicts_with = "after")]
        under: Vec<PathBuf>,
        /// A Content Layer over the scenario, changing it and its game
        /// system. Several are applied in the order given, after those under.
        #[arg(long, value_name = "LAYER DIR", conflicts_with = "after")]
        over: Vec<PathBuf>,
        #[arg(value_name = "DIR", required = true)]
        dirs: Vec<PathBuf>,
    },
    /// Format game files in the standard layout.
    Fmt {
        /// Only report which files are not formatted.
        #[arg(long)]
        check: bool,
        #[arg(value_name = "DIR", required = true)]
        dirs: Vec<PathBuf>,
    },
    /// Draw a graph of game files: each block, and what it reads, changes,
    /// emits and calls.
    Graph {
        /// Only what is within --steps wires of this: a block's id, e.g.
        /// rule:bonk_hurts, or a name only one has, e.g. LIF
        #[arg(long, value_name = "BLOCK", conflicts_with = "path")]
        focus: Option<String>,
        /// From --focus, only what leads to it: why it happens, what can change it
        #[arg(long, requires = "focus", conflicts_with = "down")]
        up: bool,
        /// From --focus, only what follows from it: what a change to it affects
        #[arg(long, requires = "focus")]
        down: bool,
        /// How many wires out from --focus to go.
        #[arg(long, value_name = "N", default_value_t = 1, requires = "focus")]
        steps: usize,
        /// Every way from one block to another, e.g. --path throw LIF
        #[arg(long, num_args = 2, value_names = ["FROM", "TO"], conflicts_with = "roll")]
        path: Option<Vec<String>>,
        /// What can affect a block's rolls: its roll tags and outcomes, and
        /// the roll modifiers, rules and reactions which change them
        #[arg(long, value_name = "BLOCK", conflicts_with = "focus")]
        roll: Option<String>,
        /// Kinds of card and wire to leave out, e.g. --hide attribute,reads
        #[arg(long, value_name = "KINDS", value_delimiter = ',')]
        hide: Vec<String>,
        /// What is wrong that no picture shows: events sent and never heard,
        /// or heard and never sent, what nothing uses, and attributes changed
        /// and never read
        #[arg(long, conflicts_with_all = ["focus", "path", "roll"])]
        findings: bool,
        /// Flags, choices and statuses as states, and what moves each from
        /// one to another; with --focus, only that one
        #[arg(long, conflicts_with_all = ["path", "roll", "findings", "up", "down"])]
        states: bool,
        /// json (with where each node is drawn), svg, dot (Graphviz) or
        /// mermaid (for documents)
        #[arg(long, value_name = "FORMAT", default_value = "json", value_parser = ["json", "svg", "dot", "mermaid"])]
        format: String,
        /// The game system's directory, and the scenario's if there is one
        #[arg(value_name = "DIR", required = true)]
        dirs: Vec<PathBuf>,
    },
    /// Show what a scenario may add to its game system, and the form the
    /// editor gives each, as worked out from the game's own definitions.
    Design {
        /// One kind's form: a table, e.g. monsters, or an entity type
        #[arg(long, value_name = "KIND")]
        kind: Option<String>,
        /// text or json
        #[arg(long, value_name = "FORMAT", default_value = "text", value_parser = ["text", "json"])]
        format: String,
        /// The game system's directory, and the scenario's if there is one
        #[arg(value_name = "DIR", required = true)]
        dirs: Vec<PathBuf>,
    },
    /// Write a sheet for an entity type with none, made from its form's
    /// sections, as HCL to start one from.
    Sheet {
        /// The entity type, or the table its definitions are made from
        #[arg(long, value_name = "TYPE")]
        draft: String,
        /// The sheet's name, `<type>` if not given
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        /// The game system's directory, and the scenario's if there is one
        #[arg(value_name = "DIR", required = true)]
        dirs: Vec<PathBuf>,
    },
    /// The chances of dice, worked out exactly by counting: the least, the
    /// most and the average, and the chance of each total and symbol.
    Dice {
        /// Dice notation, e.g. 2d20kh1, 4d6kh3, 5d10! or 2d[ability]
        #[arg(value_name = "NOTATION")]
        notation: String,
        /// The game system whose declared dice and symbols it names
        #[arg(long, value_name = "SYSTEM DIR")]
        system: Option<PathBuf>,
        /// Also the chance of a total of at least this
        #[arg(long, value_name = "N", allow_negative_numbers = true)]
        at_least: Option<i64>,
        /// Also the chance of a total of at most this
        #[arg(long, value_name = "N", allow_negative_numbers = true)]
        at_most: Option<i64>,
        /// Also the chance of each count of one symbol less another, e.g.
        /// --less success,failure
        #[arg(long, value_name = "SYMBOLS", value_delimiter = ',')]
        less: Option<Vec<String>>,
        /// text or json
        #[arg(long, value_name = "FORMAT", default_value = "text", value_parser = ["text", "json"])]
        format: String,
    },
    /// Serve worlds over HTTP, for clients of the API (see docs/API.md).
    Serve {
        /// The directory with systems/ and scenarios/, e.g. content
        #[arg(long, value_name = "DIR")]
        content: Option<PathBuf>,
        /// The directory for world files, made if missing, e.g. worlds
        #[arg(long, value_name = "DIR")]
        worlds: Option<PathBuf>,
        /// The address and port. 0.0.0.0 lets other computers in.
        #[arg(long, value_name = "ADDRESS", default_value = LISTEN)]
        listen: String,
        /// The server's own token, which listing content and creating and
        /// listing worlds then need.
        #[arg(
            long,
            env = "CHARMING_SERVER_TOKEN",
            hide_env_values = true,
            value_name = "TOKEN"
        )]
        token: Option<String>,
        /// How long an open world waits for requests before it is closed.
        /// 0 keeps worlds open.
        #[arg(long, value_name = "SECONDS", default_value_t = IDLE_SECONDS)]
        idle: u64,
        /// The path to serve the page and the API under, e.g. /charming,
        /// behind a proxy which serves other things beside it. The root
        /// then sends the browser there.
        #[arg(
            long,
            env = "CHARMING_BASE_PATH",
            value_name = "PATH",
            default_value = ""
        )]
        base_path: String,
        /// Whether worlds post to the Discord channels their GMs link: on,
        /// or off, e.g. for a server with no way out to the internet. Links
        /// are kept either way.
        #[arg(
            long,
            env = "CHARMING_DISCORD",
            value_name = "ON_OR_OFF",
            default_value = "on",
            value_parser = ["on", "off"]
        )]
        discord: String,
        /// Where files of pictures and sounds are kept: a folder, or an
        /// S3-compatible object store as s3://<bucket>/<prefix>, with
        /// CHARMING_S3_ENDPOINT, CHARMING_S3_REGION, CHARMING_S3_ACCESS_KEY_ID
        /// and CHARMING_S3_SECRET_ACCESS_KEY. By default, the folder
        /// `files` beside the world files.
        #[arg(long, env = "CHARMING_FILES", value_name = "DIR_OR_S3")]
        files: Option<String>,
        /// An origin of their own to serve files from, e.g.
        /// https://files.example.org, routed to this server. Without it,
        /// they are served from the page's own, sandboxed.
        #[arg(long, env = "CHARMING_FILES_ORIGIN", value_name = "URL")]
        files_origin: Option<String>,
        /// Fetch links to pictures and sounds only from these sites, and
        /// their subdomains, e.g. example.org,cdn.example.com
        #[arg(
            long,
            env = "CHARMING_LINK_HOSTS",
            value_name = "HOSTS",
            value_delimiter = ','
        )]
        link_hosts: Vec<String>,
        /// Fetch no links: pictures and sounds are only uploaded.
        #[arg(long, env = "CHARMING_NO_LINKS")]
        no_links: bool,
        #[command(flatten)]
        limits: LimitArgs,
        #[command(flatten)]
        secure: Box<SecureArgs>,
    },
    /// Use a world on a charming server: play it with the commands of the
    /// TTY, create or remove it, or list what the server has.
    Remote {
        /// The server's address.
        #[arg(long, global = true, env = "CHARMING_URL", value_name = "URL", default_value = DEFAULT_SERVER)]
        server: String,
        #[command(subcommand)]
        command: RemoteCommand,
    },
    /// Back up every world in a folder, with what is kept beside them and
    /// the file store, into a new folder. Safe while the server runs (see
    /// Backing up in docs/server/stack.md).
    Backup {
        /// The directory of world files, as `charming-rpg serve` was given
        #[arg(long, value_name = "DIR")]
        worlds: PathBuf,
        /// Where files are kept, as `charming-rpg serve` was given
        #[arg(long, env = "CHARMING_FILES", value_name = "DIR_OR_S3")]
        files: Option<String>,
        /// The folder to back up into, which must be new or empty
        #[arg(value_name = "BACKUP DIR")]
        to: PathBuf,
    },
    /// Make an archive of a scenario's or house rules' folder, which
    /// Import takes in, or of a game system's, with scenarios, which `install` takes in (see Archives in docs/server/api-server.md). Its lineage is kept in
    /// the folder, in `.charming-lineage`, so the next archive of it is
    /// known as its next version.
    Pack {
        /// The scenario's or layer's folder, e.g. content/scenarios/the_old_mill
        #[arg(value_name = "DIR")]
        folder: PathBuf,
        /// The archive to write, e.g. the_old_mill.charm
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
        /// Who made it
        #[arg(long)]
        author: Vec<String>,
        /// Its licence, as an SPDX identifier, e.g. CC-BY-4.0
        #[arg(long)]
        licence: Option<String>,
        /// What its licence asks to be said of where it came from
        #[arg(long)]
        attribution: Option<String>,
        /// The game system's folder, to name its version in the manifest
        #[arg(long, value_name = "SYSTEM DIR")]
        system: Option<PathBuf>,
        /// For a game system, a scenario's folder to carry in the archive,
        /// which plays with it. Several may be given.
        #[arg(long, value_name = "SCENARIO DIR")]
        with: Vec<PathBuf>,
    },
    /// Install a game system's archive into the content directory, with the
    /// scenarios it carries, once it and they check. For the operator, not a
    /// GM: a running server reads the new content when the files change (see
    /// Installing a game system in docs/server/command-line.md).
    Install {
        /// The archive, e.g. mysystem.charm
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
        /// The content directory, as `charming-rpg serve` was given
        #[arg(long, value_name = "DIR")]
        content: PathBuf,
        /// Replace a folder which was not installed from an archive of the
        /// same lineage, e.g. one made by hand
        #[arg(long)]
        replace: bool,
    },
    /// Check an archive, and write its files out into a new folder.
    Unpack {
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
        /// The folder to write into, which must be new or empty
        #[arg(value_name = "DIR")]
        folder: PathBuf,
    },
    /// Check an archive, a scenario, house rules, a character or a world,
    /// against its manifest, and say what it is (see Archives in docs/server/api-server.md).
    Verify {
        /// The archive, e.g. the_old_mill.charm
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
    },
    /// Look after the file store of pictures and sounds (see The file
    /// store in docs/server/api-server.md).
    Files {
        #[command(subcommand)]
        command: FilesCommand,
    },
    /// Show the version of charming, its git commit and its API.
    Version,
}

#[derive(Subcommand)]
pub(super) enum FilesCommand {
    /// Remove every file no world and no library holds. Run it while the
    /// server is stopped, as a file just uploaded is held by nothing until
    /// it is recorded.
    Sweep {
        /// The directory of world files, as `charming-rpg serve` was given
        #[arg(long, value_name = "DIR")]
        worlds: PathBuf,
        /// Where files are kept, as `charming-rpg serve` was given
        #[arg(long, env = "CHARMING_FILES", value_name = "DIR_OR_S3")]
        files: Option<String>,
        /// The users' database, whose libraries hold files too
        #[arg(
            long,
            env = "CHARMING_DATABASE_URL",
            hide_env_values = true,
            value_name = "URL"
        )]
        database_url: Option<String>,
        /// Only say what would be removed
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub(super) enum RemoteCommand {
    /// Play a world with the commands of the TTY, and the GM's.
    Play {
        /// The world's id on the server, e.g. bonk
        world: String,
        #[command(flatten)]
        token: WorldToken,
    },
    /// Create a world, and show its player and GM tokens.
    New {
        /// The world's id on the server, e.g. bonk
        world: String,
        /// The game system's name on the server, e.g. uugh
        system: String,
        /// The scenario's name on the server, e.g. morning_bonk
        scenario: String,
        /// The random seed, so the same choices give the same rolls.
        /// Without it, the seed comes from the server's clock.
        #[arg(long, env = "CHARMING_SEED", value_name = "NUMBER", value_parser = seed)]
        seed: Option<u64>,
        /// A Content Layer on the server under the scenario, by its id, e.g.
        /// house_rules. Several are applied in the order given.
        #[arg(long, value_name = "LAYER")]
        under: Vec<String>,
        /// A Content Layer on the server over the scenario, by its id.
        #[arg(long, value_name = "LAYER")]
        over: Vec<String>,
        #[command(flatten)]
        token: ServerToken,
    },
    /// Remove a world for good, with its whole Timeline. It needs the
    /// world's GM token, or the server's token.
    Remove {
        /// The world's id on the server, e.g. bonk
        world: String,
        #[command(flatten)]
        token: WorldToken,
        #[command(flatten)]
        server_token: ServerToken,
        /// Remove it. Without this, nothing is removed.
        #[arg(long)]
        yes: bool,
    },
    /// List the worlds on the server.
    Worlds {
        #[command(flatten)]
        token: ServerToken,
    },
    /// List the game systems and scenarios on the server.
    Content {
        #[command(flatten)]
        token: ServerToken,
    },
    /// Show the versions of this client and of the server.
    Version,
}

/// What one user, and the connections, may take of the server (see Limits
/// for those signed in in docs/server/api-server.md). 0 is no limit.
#[derive(Args)]
pub(super) struct LimitArgs {
    /// The most worlds one user may make. The operators have no limit.
    #[arg(
        long,
        env = "CHARMING_MAX_WORLDS",
        value_name = "NUMBER",
        default_value_t = charming_rpg_server::WORLDS_EACH
    )]
    pub(super) max_worlds: usize,
    /// The most characters one user may keep in their library. The
    /// operators have no limit.
    #[arg(
        long,
        env = "CHARMING_MAX_CHARACTERS",
        value_name = "NUMBER",
        default_value_t = charming_rpg_server::CHARACTERS_EACH
    )]
    pub(super) max_characters: usize,
    /// The most event streams one user may have open at once. The operators
    /// have no limit.
    #[arg(
        long,
        env = "CHARMING_MAX_STREAMS",
        value_name = "NUMBER",
        default_value_t = charming_rpg_server::STREAMS_EACH
    )]
    pub(super) max_streams: usize,
    /// The most connections the server takes at once, event streams
    /// included. Another is closed as it arrives.
    #[arg(
        long,
        env = "CHARMING_MAX_CONNECTIONS",
        value_name = "NUMBER",
        default_value_t = charming_rpg_server::CONNECTIONS
    )]
    pub(super) max_connections: usize,
    /// The most worlds, archives taken in and library characters one user
    /// may make in a minute. The operators have no limit.
    #[arg(
        long,
        env = "CHARMING_MAX_MAKES_A_MINUTE",
        value_name = "NUMBER",
        default_value_t = charming_rpg_server::MAKES_A_MINUTE
    )]
    pub(super) max_makes_a_minute: usize,
    /// The most characters, library characters and drafts together, one
    /// user may keep until they are a member of a world, and they may keep
    /// no pictures or sounds. Operators and GMs have no such limit; 0
    /// turns it off.
    #[arg(
        long,
        env = "CHARMING_MAX_CHARACTERS_BEFORE_A_WORLD",
        value_name = "NUMBER",
        default_value_t = charming_rpg_server::CHARACTERS_BEFORE_A_WORLD
    )]
    pub(super) max_characters_before_a_world: usize,
}

impl LimitArgs {
    pub(super) fn limits(&self) -> charming_rpg_server::Limits {
        charming_rpg_server::Limits {
            worlds_each: self.max_worlds,
            characters_each: self.max_characters,
            streams_each: self.max_streams,
            connections: self.max_connections,
            makes_a_minute: self.max_makes_a_minute,
            characters_before_a_world: self.max_characters_before_a_world,
        }
    }
}

#[derive(Args)]
pub(super) struct WorldToken {
    /// One of the world's tokens: the player's, or the GM's.
    #[arg(
        long,
        env = "CHARMING_TOKEN",
        hide_env_values = true,
        value_name = "TOKEN"
    )]
    pub(super) token: Option<String>,
}

/// Signing in with an identity provider, and HTTPS (see Signing in in docs/server/signing-in.md).
#[derive(Args)]
pub(super) struct SecureArgs {
    /// The OpenID Connect issuer users sign in with, e.g.
    /// https://dex.localhost:5556/dex. Listing content and creating and
    /// listing worlds then need a signed-in user or the server's token.
    #[arg(long, env = "CHARMING_OIDC_ISSUER", value_name = "URL")]
    pub(super) oidc_issuer: Option<String>,
    /// This server's client id at the issuer.
    #[arg(
        long,
        env = "CHARMING_OIDC_CLIENT_ID",
        value_name = "ID",
        default_value = "charming"
    )]
    pub(super) oidc_client_id: String,
    /// This server's client secret at the issuer.
    #[arg(
        long,
        env = "CHARMING_OIDC_CLIENT_SECRET",
        hide_env_values = true,
        value_name = "SECRET"
    )]
    pub(super) oidc_client_secret: Option<String>,
    /// A PEM file with the certificate authority the issuer's certificate
    /// comes from, if it is a private one.
    #[arg(long, env = "CHARMING_OIDC_CA", value_name = "FILE")]
    pub(super) oidc_ca: Option<PathBuf>,
    /// The verified email addresses of the server's operators, separated by
    /// commas.
    #[arg(
        long,
        env = "CHARMING_OIDC_ADMINS",
        value_name = "EMAILS",
        value_delimiter = ','
    )]
    pub(super) oidc_admins: Vec<String>,
    /// The verified email addresses of the server's GMs, who may make
    /// worlds, separated by commas. Without it, everyone signed in may.
    #[arg(
        long,
        env = "CHARMING_OIDC_GMS",
        value_name = "EMAILS",
        value_delimiter = ','
    )]
    pub(super) oidc_gms: Vec<String>,
    /// Who may sign in, separated by commas: verified email addresses, and
    /// @domain for everyone at a domain. Without it, everyone the issuer lets
    /// through may.
    #[arg(
        long,
        env = "CHARMING_OIDC_ALLOWED",
        value_name = "EMAILS",
        value_delimiter = ','
    )]
    pub(super) oidc_allowed: Vec<String>,
    /// The ways to sign in to offer on the page, in order, separated by
    /// commas: the issuer's connector and a label, e.g.
    /// google=Google,local=Email. Without it, the page has one Sign in button
    /// and the issuer offers the choice.
    #[arg(
        long,
        env = "CHARMING_OIDC_SIGN_IN_WITH",
        value_name = "WAYS",
        value_delimiter = ','
    )]
    pub(super) oidc_sign_in_with: Vec<String>,
    /// Let a world's tokens open it, as they do on a server with no sign-in.
    /// Off, they are refused, as they are one more secret a GM hands out,
    /// which outlives a member taken out; invitations do the same for those
    /// who sign in.
    #[arg(long, env = "CHARMING_OIDC_WORLD_TOKENS")]
    pub(super) oidc_world_tokens: bool,
    /// The secret this server signs sessions with: 32 characters or more.
    #[arg(
        long,
        env = "CHARMING_SESSION_SECRET",
        hide_env_values = true,
        value_name = "SECRET"
    )]
    pub(super) session_secret: Option<String>,
    /// The PostgreSQL database for users and their character libraries, e.g.
    /// postgres://charming:secret@localhost/charming. Sign-in needs it.
    #[arg(
        long,
        env = "CHARMING_DATABASE_URL",
        hide_env_values = true,
        value_name = "URL"
    )]
    pub(super) database_url: Option<String>,
    /// Serve HTTPS with this certificate, as PEM. Needs --tls-key.
    #[arg(long, env = "CHARMING_TLS_CERT", value_name = "FILE")]
    pub(super) tls_cert: Option<PathBuf>,
    /// The certificate's private key, as PEM.
    #[arg(long, env = "CHARMING_TLS_KEY", value_name = "FILE")]
    pub(super) tls_key: Option<PathBuf>,
}

impl SecureArgs {
    /// Which flag sign-in is missing, if any.
    pub(super) fn missing(&self) -> Option<&'static str> {
        self.oidc_issuer.as_ref()?;
        if self.oidc_client_secret.is_none() {
            Some(
                "--oidc-issuer needs --oidc-client-secret, or CHARMING_OIDC_CLIENT_SECRET: this server's secret at the issuer",
            )
        } else if self.session_secret.is_none() {
            Some(
                "--oidc-issuer needs --session-secret, or CHARMING_SESSION_SECRET: e.g. the output of `openssl rand -hex 32`",
            )
        } else if self.database_url.is_none() {
            Some(
                "--oidc-issuer needs --database-url, or CHARMING_DATABASE_URL: the PostgreSQL database for users",
            )
        } else {
            None
        }
    }

    /// What to give the server, once `missing` has found nothing. Opens the
    /// users' database.
    pub(super) fn oidc(self) -> Result<Option<charming_rpg_server::OidcConfig>, String> {
        let (Some(issuer), Some(client_secret), Some(session_secret), Some(url)) = (
            self.oidc_issuer,
            self.oidc_client_secret,
            self.session_secret,
            self.database_url,
        ) else {
            return Ok(None);
        };
        let users = charming_rpg_storage::PostgresUsers::open(&url).map_err(|e| e.0)?;
        clear_old(&users);
        Ok(Some(charming_rpg_server::OidcConfig {
            issuer,
            client_id: self.oidc_client_id,
            client_secret,
            ca: self.oidc_ca,
            session_secret,
            admins: self.oidc_admins.into_iter().collect(),
            gms: self.oidc_gms.into_iter().collect(),
            allowed: self.oidc_allowed.into_iter().collect(),
            ways: self.oidc_sign_in_with,
            world_tokens: self.oidc_world_tokens,
            users: Arc::new(users),
        }))
    }
}

/// Clears what the users' store keeps which nobody can use, as the server
/// starts (see Clearing in docs/server/users.md). A failure is only said: the server
/// runs as well without.
pub(super) fn clear_old(users: &charming_rpg_storage::PostgresUsers) {
    use charming_rpg_storage::UserStore;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0);
    match users.clear_old(now) {
        Ok(cleared) if cleared == charming_rpg_storage::Cleared::default() => {}
        Ok(cleared) => eprintln!(
            "Cleared {} invitations which ran out and {} drafts left alone for a year",
            cleared.invites, cleared.drafts
        ),
        Err(e) => eprintln!(
            "Warning: could not clear old invitations and drafts: {}",
            e.0
        ),
    }
}

#[derive(Args)]
pub(super) struct ServerToken {
    /// The server's token, if it was started with one.
    #[arg(
        long,
        env = "CHARMING_SERVER_TOKEN",
        hide_env_values = true,
        value_name = "TOKEN"
    )]
    pub(super) server_token: Option<String>,
}

/// Reads a seed, with the reason if it is not one.
pub(super) fn seed(text: &str) -> Result<u64, String> {
    text.parse()
        .map_err(|_| "the seed must be a whole number from 0 to 18446744073709551615".into())
}
