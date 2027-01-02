# The command line

Part of [Running Charming](../../SERVER.md), which lists every section.

`charming-rpg` is one command, `crates/charming-rpg-cli`, with a subcommand for each job:

* **`charming-rpg new <system dir> <scenario dir> <world file>`** checks the game files, creates a world file, and starts playing it in the terminal (see The terminal in docs/server/terminal.md), e.g. `charming-rpg new content/systems/uugh content/scenarios/morning_bonk bonk.db`. `--seed <number>`, or `CHARMING_SEED`, chooses the seed, so the same choices give the same rolls; without it, the seed comes from the clock (see Random numbers in docs/engine/randomness.md)
* **`charming-rpg play <world file>`** carries on playing a world file. A world another program has open, such as a server, is refused, saying so (see Role of the Database in docs/engine/worlds.md)
* **`charming-rpg check <dir>...`** checks game files and reports every error, without creating a world. It exits with a non-zero status if there are any errors. Warnings, of what is allowed and likely a mistake, are reported and pass, unless `--warnings-as-errors` (or `--werror`, as GCC's `-Werror`) is given: then a warning fails the check too, e.g. in a game's own tests. `scripts/check-content.sh` gives it, so the content here has no warnings. `--after <scenario dir>` also checks the scenario as the chapter after that one, given the game system and the scenario as the dirs (see Checking first in docs/engine/worlds.md). `--under <layer dir>` and `--over <layer dir>`, here and with `charming-rpg new` (and, by id on the server, `charming-rpg remote new`), load Content Layers under and over the scenario, each as many times as there are layers, in order; a layer is checked alone with its game system and `--under` (see Content Layers in docs/dsl/content-layers.md)
* **`charming-rpg design <dir>...`** lists what a scenario may add to its game system, worked out from the game's own definitions: each table whose rows a `definition` block makes, and each entity type with definitions written as blocks. `--kind <kind>` gives one kind's form: its fields with their labels, types and defaults, in sections from its sheets, its filters, the tables which go with it, the sheet whose card shows it, and where the form and the type's sheets disagree. `--format json` gives the same as JSON (see Forms derived from the game system in MVP44.md)
* **`charming-rpg sheet --draft <type> <dir>...`** writes a sheet for an entity type, made from its form's sections, as HCL: a page with a group for each section, a row for each attribute or chips for a set or a list, and a card of the first section after Basics. `<type>` may be the table its definitions are made from. `--name` names the sheet, the type's name if not given. It is a start, for a type with no sheet of its own, to write into the game system and make better by hand; the editor's preview uses the same for such a type (see The editor in MVP44.md)
* **`charming-rpg dice <notation>`** gives the chances of dice, worked out exactly by counting how many ways each result comes up, never by throwing them: the least, the most and the average, the average to two places, rounded half away from zero; and a table of each total's chance, and of at least and at most it, to two places. `--system <dir>` lets it name the game's declared dice, and gives each symbol they show, with the chance of each count and of at least it. `--at-least <n>` and `--at-most <n>` give one chance; `--less success,failure` gives the chance of each count of one symbol less another. `--format json` gives the same as JSON, each number of ways as a string, as they can be very large. Too many results to count one total at a time are counted in bins, each chance a range which holds the truth, and beyond that it says so and gives no number, rather than a guess (see The dice pool builder in MVP44.md), e.g. `charming-rpg dice 2d20kh1 --at-least 15` gives "At least 15: 51.00%"
* **`charming-rpg fmt <dir>...`** formats game files in the standard layout (indentation, and lining up `=` within a block), so hand-edited files stay tidy and diffs small. `--check` only reports the files which are not formatted, and warns of comments not written as docs/SCENARIO_DESIGN.md says (Write comments as terraform-docs reads them): a file with no comment first, a comment written with `//` or `/* */`, and a `#` comment set apart by a blank line from the block below it. The warnings fail nothing
* **`charming-rpg pack <dir> <archive>`** makes an archive of a scenario's or house rules' folder, which Import takes (see Archives in docs/server/api-server.md), or of a game system's folder, with the scenarios of the folders given with `--with <dir>`, as an archive of kind `system`, which `charming-rpg install` takes (see Installing a game system below), with `--author`, `--licence` and `--attribution`, and `--system <dir>` to name its game system's version (a game system is not given one). A folder with a `system` block packs as a game system: every file of it is carried and hashed, pictures and stylesheets too, as are the files of each scenario, which must play with that system and is checked with it, with the content directory's themes and tile sets where the folders are in one (`<content>/systems/<id>`), so each fails here and not at the server. Its lineage is kept in the folder, in `.charming-lineage`, so the next archive of it is its next version; the newest file's time is the manifest's, so the same folder makes the same archive
* **`charming-rpg install <archive> --content <dir>`** puts a game system's archive, and the scenarios it carries, into the content directory a server is given. It is the operator's, never a GM's: Import refuses a game system. See Installing a game system below
* **`charming-rpg unpack <archive> <dir>`** checks an archive and writes its files, and its manifest, into a new or empty folder
* **`charming-rpg verify <archive>`** checks an archive against its manifest, as Import does up to what it needs, and says what it is. `charming-rpg check` takes an archive in place of a folder, and checks the folder it holds, saying if its game system is not the version it names
* **`charming-rpg serve`** serves worlds over HTTP (see `charming-rpg serve`)
* **`charming-rpg remote`** uses a world on a server (see `charming-rpg remote`)
* **`charming-rpg version`**, or `charming-rpg --version`, shows the version (see Versions in docs/server/versions.md)
* `--times` on `new` and `play` shows real time on Timeline entries

`charming-rpg --help`, and `--help` after any command (e.g. `charming-rpg remote new --help`), list the commands and their options, with the environment variable each option can come from. Options are parsed with `clap`, so an option given to a command which does not take it is refused, with exit status 2. Errors which need more explanation than clap gives, e.g. `serve` without `--content`, are checked after parsing and say what to give.

## The built command

A release after 0.3.0 has the command already built, for Linux on x86-64, so checking or playing a game system does not need Charming compiled. On [the releases' page](https://github.com/charming-rpg/charming-rpg/releases), take `charming-rpg-<version>-linux-x86_64.tar.gz` and its `.sha256`:

```sh
sha256sum -c charming-rpg-<version>-linux-x86_64.tar.gz.sha256
tar -xzf charming-rpg-<version>-linux-x86_64.tar.gz
charming-rpg-<version>-linux-x86_64/charming-rpg check path/to/the/system
```

* **What it runs on**: any Linux on x86-64 with glibc 2.34 or later, such as Debian 12, Ubuntu 22.04 or Red Hat Enterprise Linux 9, and those after them. Older ones, and those with another C library, such as Alpine, need it built from the source: `cargo build --release -p charming-rpg-cli`. So does any other system
* **What is in it**: every subcommand, with the page `charming-rpg serve` gives. It has no game content: give it a game system of your own, or `content/` from the source of the same release
* **Where it came from**: GitHub built it from the release's tag, and signed a record of that. `gh attestation verify charming-rpg-<version>-linux-x86_64.tar.gz --repo charming-rpg/charming-rpg` checks it, and `charming-rpg --version` says the commit
* **Its licences**: `LICENSE-MIT` for Charming, `LICENSE-CC-BY` for the guide to its game language which it carries, and `THIRD-PARTY-LICENSES` for everyone else's code in it

## Installing a game system

A game system is the operator's, put into the server's content with `charming-rpg install <archive> --content <dir>`; a GM cannot import one, as Import refuses it (see Archives in docs/server/api-server.md). The archive is made with `charming-rpg pack <system> <archive> --with <scenario>...` by whoever has the game system, e.g. in a repository of its own, and the same folders make the same archive every time.

* **It is checked before anything is put in place.** The archive is verified as `verify` does, and refused with words if it is of any kind but a game system. Its files are written to staging folders inside `<dir>/systems/` and `<dir>/scenarios/`, named for what is staged and starting with `.`, where the server does not look; then the game system, and each scenario it carries with it, is checked as the server loads them, with the content directory's own `themes/` and `tilesets/`, which scenarios use by name. Every error is reported, as `charming-rpg check` reports them. Before anything is staged, the shared tile sets and themes its manifest names (`needs`) must be in `<dir>/tilesets/` and `<dir>/themes/`, or it is refused, with one message naming each missing, and nothing is written; the full check after staging stays as it is. A scenario which does not play with the game system is an error too.
* **Then it is put in place**, `<dir>/systems/<id>/` and `<dir>/scenarios/<id>/`, each folder named by its id. An older version is renamed aside, the new one renamed in, and the older removed once all are in; if any step fails, the older ones are put back, and nothing is changed
* **A folder is replaced only if it was installed from an archive of the same lineage**: its lineage is kept in it, in `.charming-lineage`, and the next version of the game system is the next archive of the same folder. A folder made by hand, or installed from another lineage, is not replaced, and the command says so; `--replace` replaces it
* **It says what it installed**, the game system's name, version, licence and attribution, which Charming made the archive (and so which it was tested with), and each folder, whether it is new or replaces a version
* **A running server** reads game systems and scenarios again when the files in `systems/` and `scenarios/` change, so it needs no restart. A world already begun keeps the game rules it began with

## `charming-rpg serve`

```sh
charming-rpg serve --content <dir> --worlds <dir> [--listen <address>] [--token <server token>] [--idle <seconds>] [--base-path <path>] [--discord on|off] [--files <dir or s3://bucket/prefix>] [--files-origin <url>] [--link-hosts <hosts>] [--no-links] [--max-worlds <n>] [--max-characters <n>] [--max-streams <n>] [--max-connections <n>] [--max-makes-a-minute <n>]
```

`--base-path /charming` serves the page and the API under `/charming`, for a proxy which serves other things on the same host, such as Envoy in front of the stack. The server strips the path before it routes a request, so everything else is the same; the page is told the path by its `<base>`, and every address it uses is relative to that. The callback the identity provider is told of is then under it too, e.g. `https://example.org/charming/auth/callback`. The code is `crates/charming-rpg-server/src/base.rs`.

What each flag means, with its default, is in Start the server in docs/API.md. Besides those above, the flags for signing in are `--oidc-issuer`, `--oidc-client-id`, `--oidc-client-secret`, `--oidc-ca`, `--oidc-admins`, `--oidc-gms`, `--oidc-allowed`, `--oidc-sign-in-with`, `--oidc-world-tokens`, `--session-secret` and `--database-url` (see Signing in in docs/server/signing-in.md), and for HTTPS `--tls-cert` and `--tls-key` (see Certificates in docs/server/stack.md). Each can come from an environment variable instead, e.g. `CHARMING_OIDC_ISSUER`, as `--help` lists.

* `--listen` defaults to `127.0.0.1:7878`, this computer only. Listening where other computers can reach it without a server token gives a warning, and so does listening there over plain HTTP, as tokens and sessions would cross the network as they are: serve HTTPS (see Certificates in docs/server/stack.md), or listen on `127.0.0.1` behind a proxy which does. `--listen 127.0.0.1:0` picks a free port, which the server reports
* The server's token must be 32 characters or more, as the session secret must, e.g. the output of `openssl rand -hex 32`, or the server does not start
* The server's token can also come from `CHARMING_SERVER_TOKEN`, which keeps it out of the list of running processes. So can every secret: `CHARMING_OIDC_CLIENT_SECRET`, `CHARMING_SESSION_SECRET` and `CHARMING_DATABASE_URL`
* `--idle` defaults to 600 seconds; 0 keeps worlds open
* `--max-worlds`, `--max-characters`, `--max-streams`, `--max-connections`, `--max-makes-a-minute` and `--max-characters-before-a-world`, or `CHARMING_MAX_WORLDS`, `CHARMING_MAX_CHARACTERS`, `CHARMING_MAX_STREAMS`, `CHARMING_MAX_CONNECTIONS`, `CHARMING_MAX_MAKES_A_MINUTE` and `CHARMING_MAX_CHARACTERS_BEFORE_A_WORLD`, set what one user may take of the server (see Limits for those signed in in docs/server/api-server.md); 0 is no limit
* `--discord off` turns posting to Discord off for the whole server, e.g. for one with no way out to the internet; `CHARMING_DISCORD` does the same. Links are kept, and posted to again once it is on (see Discord in docs/server/api-server.md)
* `--files` says where files of pictures and sounds are kept: a folder, by default `files` beside the world files, or an S3-compatible object store, `s3://<bucket>/<prefix>`, with its endpoint, region and keys from `CHARMING_S3_ENDPOINT`, `CHARMING_S3_REGION` (by default `us-east-1`), `CHARMING_S3_ACCESS_KEY_ID` and `CHARMING_S3_SECRET_ACCESS_KEY`, never from a flag. `--files-origin` gives files an origin of their own to be served from. `CHARMING_FILES`, `CHARMING_FILES_ORIGIN` and `CHARMING_FILES_KEY` do the same (see The file store in docs/server/api-server.md). The server says where they are kept and served from as it starts
* `--link-hosts example.org,cdn.example.com` fetches links to pictures and sounds only from those sites and their subdomains, and `--no-links` from none (see Linked); `CHARMING_LINK_HOSTS` and `CHARMING_NO_LINKS` do the same
* `charming-rpg files sweep --worlds <dir> [--files …] [--database-url …] [--dry-run]` removes every file in the file store which no world file and no user's library holds, and says how many. Run it while the server is stopped, as a file just uploaded is held by nothing until it is recorded; a world file which cannot be read stops it removing anything, and without `--database-url` it says that files only libraries hold count as held by nothing
* `charming-rpg backup --worlds <dir> [--files …] <backup dir>` backs up every world in the folder, with what is kept beside them and the file store, into a new folder, safely while the server runs (see Backing up in docs/server/stack.md)
* `OTEL_EXPORTER_OTLP_ENDPOINT` sends traces and metrics to a collector, such as Grafana Alloy, and `CHARMING_LOG_FORMAT=json` writes the log as JSON for Loki (see Traces, logs and metrics in docs/server/api-server.md)
* `charming-rpg new` and `charming-rpg play` drive the engine in-process, not through the server
* **Stopping**: Ctrl-C stops the server, as does SIGTERM, which `docker stop` sends. It stops gracefully, saying each step on standard error:
  1. It stops listening, and refuses any request which still reaches it, on a connection kept open, with `503`, `Retry-After` and `Connection: close`, so a client tries again later or elsewhere
  2. Event streams end, as they would never end by themselves
  3. The requests under way are finished and answered, for up to 20 seconds. Any still going then are cut off, and the server says so
  4. What is waiting for Discord is posted, for up to 5 seconds: each channel's lines to the last one recorded, and a safety signal on its way to the GMs. What Discord does not take then waits until the server starts again
  5. Every open world is closed, after the requests already sent to it are done, so nothing sent to a world is lost part way, and for good: anything which asks a world after, such as a Discord poster, is refused (`WorkerError::ShutDown`, `503`), rather than opening it again, so the world's file is free for whatever opens it next.
  6. The users' database's connections are closed, once each is given back, for up to 2 seconds, and nothing asks it anything after
  7. The last traces and metrics are sent, if they are sent anywhere (see Traces, logs and metrics in docs/server/api-server.md)
  8. It says "Charming stopped cleanly." last, and exits with status 0. It says "Charming stopped." instead if it cut off a request or a post to Discord, or the database was still in use

  Each step waits for the one before, as each may ask something of what is closed after it. `docker stop` waits 10 seconds before it kills a container, unless told otherwise, so `docker-compose.yml` gives the server 75, more than every step's most (see Limits which depend on each other in docs/server/api-server.md).

Each tick is saved as it is committed, so a world served can be played on with `charming-rpg play` too, and one made by `charming-rpg new` can be served (once it has tokens: see Tokens on the server in docs/server/api-server.md).

## `charming-rpg remote`

A client of the API server, in place of the TTY's direct access to a world file (`crates/charming-rpg-cli/src/remote.rs`). How to use it is in Playing from the command line in docs/API.md.

```sh
charming-rpg remote new bonk uugh morning_bonk --seed 0     # prints the world's tokens
charming-rpg remote play bonk --token <player token>
```

* **Its commands**: `play <world>`, with the TTY's commands and the TTY's text, through the API alone; `new <world> <system> <scenario>`, which shows the world's player and GM tokens; `worlds`, each world's id and, after it, its name; `content`; `version`, which shows the versions of the client and the server; and `remove <world>`
* **Its options**: `--server` gives the server's address, or `CHARMING_URL`, by default `http://127.0.0.1:7878`. `--token` (or `CHARMING_TOKEN`) is one of the world's tokens, and `--server-token` (or `CHARMING_SERVER_TOKEN`) the server's
* It reads view models with the engine's own types, so it cannot drift from the server
* With the GM's token it adds the GM's commands: `gm approve`, `gm hold`, `gm advance <n>`, `gm cancel`, and `gm approve sure` and `gm advance <n> sure` for more than 100 units of time, which are refused without `sure` and say how much would pass (and more than 10,000 are refused even with it, see Time passing in docs/engine/time.md), and `gm accept on` and `off`, whether the GM accepts each throw a player enters (see Own dice in docs/engine/randomness.md), and `gm table`, which lists the random tables the GM may roll on, and `gm table <name>`, which rolls one, or with `secret` after it, for the GM alone (see Random tables in docs/dsl/tables.md). They start with `gm` so they never hide a game's own actions, such as "Uugh!"'s "Hold Stone". `restart` and `timeline` need the GM's token, where the TTY lets the player use them. `version` shows both versions in play too
* `remove <world> --yes`, with `--token` (the GM's) or `--server-token`, removes a world for good, with its whole Timeline. Without `--yes` it removes nothing and says what it would remove
* `content` shows each scenario's version and the game system versions it takes, e.g. "Morning Bonk 0.1.0 (uugh 0.1.0 or later)"
* It refuses a server of another major version of the API
* **Pushed updates**: it listens to the world's notices, so a change someone else makes is shown when it happens: what kind of change, then the play view again, e.g. "Meanwhile: an answer to a request for time, time passed."
  - What the player types and the notices are read on two threads, and handled one at a time by the main loop, so output never interleaves
  - It keeps the last Timeline entry it showed the world after. A notice up to it is the player's own change, already shown. Notices of only refused actions or errors change nothing, so are not shown
  - If the stream drops, e.g. while the server restarts, it connects again every 2 seconds, from the last notice it had, so no change is missed
  - If the server refuses the stream, e.g. as the token is no longer good or the world was removed, it stops asking, and says so in the server's words: "The server stopped telling this client what others change: ...". A refusal which may pass, `408` or `429`, is asked again, as a drop is
  - It waits 10 seconds for the server to take a connection, and 90 for any part of an answer, so a server which has gone is not waited for for ever: an answer comes within 60 seconds, and the stream sends a line at least every 15 (see Limits in docs/server/api-server.md)
  - The news is printed after the prompt, even if the player is part way through typing; their typing is not lost
* It plays the first free seat; it cannot choose another, and uses tokens, not sign-in (see `charming-rpg remote` signing in in BACKLOG.md)
