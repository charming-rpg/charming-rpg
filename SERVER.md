# Running Charming

This document says how to run Charming: the `charming-rpg` command, the terminal it plays in, the API server, signing in, users and their libraries of characters, who is who in a world, the local stack in Docker, and versions.

Elsewhere:
* **How a world runs**, whatever the game system: ENGINE.md
* **The language** games are written in: DSL.md
* **The HTTP protocol**, for anyone writing a client: docs/API.md
* **The web page**: PAGE.md
* **The vision**, built or not: FEATURES.md

## The sections

1. [The command line](docs/server/command-line.md): The `charming-rpg` command: `charming-rpg serve`, `charming-rpg remote` and the rest.
2. [The terminal](docs/server/terminal.md): Playing in a plain TTY: rendering, prompts, inputs, maps, sheets and `why`.
3. [The API server](docs/server/api-server.md): The HTTP server: worlds, limits, workers, tokens, pushed updates, Discord, archives, the file store, assets and telemetry.
4. [Signing in](docs/server/signing-in.md): Identity providers, ID tokens, sessions and cookies, who may sign in, operators and GMs.
5. [Users and their libraries](docs/server/users.md): The users' store, clearing, and the characters in a library.
6. [Who is who in a world](docs/server/roles.md): Where a role comes from, members, who is online, seats, the automatic GM and invitations.
7. [Running the stack](docs/server/stack.md): The local stack in Docker: backups, certificates, PostgreSQL, Google and Discord sign-in, Envoy, Grafana and scripts.
8. [Service levels](docs/server/service-levels.md): How well a table is served, measured at Envoy and in the page, and what it should be.
9. [Versions](docs/server/versions.md): What `charming-rpg --version` says, and how the commit is recorded.

## Every section

* [The command line](docs/server/command-line.md)
  * [The built command](docs/server/command-line.md#the-built-command)
  * [Installing a game system](docs/server/command-line.md#installing-a-game-system)
  * [`charming-rpg serve`](docs/server/command-line.md#charming-rpg-serve)
  * [`charming-rpg remote`](docs/server/command-line.md#charming-rpg-remote)
* [The terminal](docs/server/terminal.md)
  * [Rendering](docs/server/terminal.md#rendering)
    * [Control characters](docs/server/terminal.md#control-characters)
  * [Prompts in the terminal](docs/server/terminal.md#prompts-in-the-terminal)
  * [Choosing an action's inputs](docs/server/terminal.md#choosing-an-actions-inputs)
  * [Visibility in the terminal](docs/server/terminal.md#visibility-in-the-terminal)
  * [Statuses in the terminal](docs/server/terminal.md#statuses-in-the-terminal)
  * [Maps in the terminal](docs/server/terminal.md#maps-in-the-terminal)
  * [Commanded entities in the terminal](docs/server/terminal.md#commanded-entities-in-the-terminal)
  * [Sheets in the terminal](docs/server/terminal.md#sheets-in-the-terminal)
  * [`why`](docs/server/terminal.md#why)
  * [Asks in the terminal](docs/server/terminal.md#asks-in-the-terminal)
  * [What the terminal does not do](docs/server/terminal.md#what-the-terminal-does-not-do)
* [The API server](docs/server/api-server.md)
  * [Worlds on the server](docs/server/api-server.md#worlds-on-the-server)
  * [Limits for those signed in](docs/server/api-server.md#limits-for-those-signed-in)
  * [Each world in its own worker](docs/server/api-server.md#each-world-in-its-own-worker)
  * [Tokens on the server](docs/server/api-server.md#tokens-on-the-server)
  * [Stable maths and determinism over the wire](docs/server/api-server.md#stable-maths-and-determinism-over-the-wire)
  * [What the engine gives the server](docs/server/api-server.md#what-the-engine-gives-the-server)
  * [Limits](docs/server/api-server.md#limits)
    * [Limits which depend on each other](docs/server/api-server.md#limits-which-depend-on-each-other)
  * [Pushed updates on the server](docs/server/api-server.md#pushed-updates-on-the-server)
  * [Discord](docs/server/api-server.md#discord)
  * [When the group next meets](docs/server/api-server.md#when-the-group-next-meets)
  * [Safety tools](docs/server/api-server.md#safety-tools)
  * [Files from content](docs/server/api-server.md#files-from-content)
  * [Test worlds](docs/server/api-server.md#test-worlds)
  * [Archives](docs/server/api-server.md#archives)
  * [Published scenarios](docs/server/api-server.md#published-scenarios)
  * [The file store](docs/server/api-server.md#the-file-store)
  * [Text users send](docs/server/api-server.md#text-users-send)
  * [Assets in a world](docs/server/api-server.md#assets-in-a-world)
  * [Pictures on layers](docs/server/api-server.md#pictures-on-layers)
  * [Traces, logs and metrics](docs/server/api-server.md#traces-logs-and-metrics)
  * [What the page sends](docs/server/api-server.md#what-the-page-sends)
* [Signing in](docs/server/signing-in.md)
  * [Where users are](docs/server/signing-in.md#where-users-are)
  * [Checking an ID token](docs/server/signing-in.md#checking-an-id-token)
  * [Sessions](docs/server/signing-in.md#sessions)
  * [Sessions in cookies](docs/server/signing-in.md#sessions-in-cookies)
  * [Who may sign in](docs/server/signing-in.md#who-may-sign-in)
  * [How the page offers signing in](docs/server/signing-in.md#how-the-page-offers-signing-in)
  * [Operators and GMs](docs/server/signing-in.md#operators-and-gms)
  * [The server's users](docs/server/signing-in.md#the-servers-users)
  * [Asking the operator to remove an account](docs/server/signing-in.md#asking-the-operator-to-remove-an-account)
  * [What sign-in guards](docs/server/signing-in.md#what-sign-in-guards)
* [Users and their libraries](docs/server/users.md)
  * [The users' store](docs/server/users.md#the-users-store)
  * [Clearing](docs/server/users.md#clearing)
  * [Characters in a library](docs/server/users.md#characters-in-a-library)
  * [Who can reach a character](docs/server/users.md#who-can-reach-a-character)
* [Who is who in a world](docs/server/roles.md)
  * [Where a role comes from](docs/server/roles.md#where-a-role-comes-from)
  * [Members](docs/server/roles.md#members)
  * [Who is online](docs/server/roles.md#who-is-online)
  * [Who plays which seat](docs/server/roles.md#who-plays-which-seat)
  * [A GM holds no seat](docs/server/roles.md#a-gm-holds-no-seat)
  * [A world with an automatic GM](docs/server/roles.md#a-world-with-an-automatic-gm)
  * [Invitations](docs/server/roles.md#invitations)
* [Running the stack](docs/server/stack.md)
  * [Backing up](docs/server/stack.md#backing-up)
  * [Installing a game system into the stack](docs/server/stack.md#installing-a-game-system-into-the-stack)
  * [Certificates](docs/server/stack.md#certificates)
  * [PostgreSQL in the stack](docs/server/stack.md#postgresql-in-the-stack)
  * [Signing in with Google](docs/server/stack.md#signing-in-with-google)
  * [Signing in with Discord](docs/server/stack.md#signing-in-with-discord)
  * [Behind Envoy](docs/server/stack.md#behind-envoy)
  * [The Grafana stack](docs/server/stack.md#the-grafana-stack)
  * [Envoy's own metrics, log and traces](docs/server/stack.md#envoys-own-metrics-log-and-traces)
  * [Scripts](docs/server/stack.md#scripts)
* [Service levels](docs/server/service-levels.md)
  * [Where they stood](docs/server/service-levels.md#where-they-stood)
  * [Reading them](docs/server/service-levels.md#reading-them)
* [Versions](docs/server/versions.md)
