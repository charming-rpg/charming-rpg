# Working on Charming

Baseline rules for anyone, human or AI agent, changing this repository.

These are the rules for every change. Work in some folders has rules of its own besides, in an `AGENTS.md` there, read before working in it (an agent reads it by the `CLAUDE.md` beside it, which Claude Code loads the first time it reads a file in the folder):

* `crates/charming-rpg-dsl/AGENTS.md` - changing the language: DSL.md's sub-pages, the loader and the shapes in step
* `crates/charming-rpg-server/web/AGENTS.md` and `web-tests/AGENTS.md` - the page, and its tests against the whole stack

## Where things are

* `FEATURES.md` - the full feature set and design. It is an index: each section is a file in `docs/features/`
* `DSL.md` - the game definition language: its blocks, expressions, effects and language rules, and what `charming-rpg check` holds content to. It is an index: each section is a file in `docs/dsl/`
* `ENGINE.md` - how a world runs, whatever the game system: ticks, the Timeline, rolls, time, seats, visibility, turns, the GM, statuses, abilities, maps, Explain, characters and sheets. It is an index: each section is a file in `docs/engine/`
* `PAGE.md` - the page in the browser: playing, the GM's screen, making a character, sheets, maps, and the engine in the browser (the module). It is an index: each section is a file in `docs/page/`
* `SERVER.md` - running Charming: the command line, the terminal, the API server, signing in, users and libraries, who is who in a world, and the stack. It is an index: each section is a file in `docs/server/`
* `MVP36.md` - the language's shape: shorter forms, declared limits and clocks (parked)
* `MVP38.md` - Discord: posting to a group's channels, and its voice channel (parked)
* `MVP44.md` - design tools: making a scenario in the page, with forms, a graph of the content, a dice pool builder and an encounter builder (in progress)
* `MVP58.md` - stamps: one thing drawn on a map, for the eye alone (draft, parked)
* `MVP62.md` - safety: a first sign-in page on safety and privacy, least ages, and a table's agreements, each text a draft for a legal review (in progress)
* `CONTRIBUTING.md` - how to take part: reporting a bug, suggesting a change, setting up, a pull request, and the licence of what is contributed
* `BACKLOG.md` - things found and not yet scheduled: what blocks shipping the MVP first, then what it should ship with, then the rest, riskiest first
* `STATES.md` - the draft Activation States specification
* `LICENSE-MIT`, `LICENSE-CC-BY` and `LICENSE-CC0` - game content (`content/`, `web-tests/content/`), `DSL.md` and the screenshots of it in `docs/images/` are under Creative Commons Attribution 4.0, but for the tile sets in `content/tilesets/`, which are CC0 1.0 (see their README); the code and the other documents are under MIT, but for others' code in `crates/charming-rpg-server/web/vendor/`, each under its own licence (see its README)
* `licences/` - the licence texts of crates which are published without one, for the built command of a release (see Releases in docs/DEVELOPERS.md)
* `docs/` - author documentation (`TUTORIAL.md`, which builds Whiskers a step at a time, `GLOSSARY.md`, `COOKBOOK.md`, and `SCENARIO_DESIGN.md`, which the page serves as a guide), `API.md` for clients of the API server, `DEVELOPERS.md`, how to make the changes these rules ask for, reviews (`REVIEW_*.md`) and studies (`STUDY_*.md`) of the page and the language, and `design/`, designs for the page
* `content/` - game systems and scenarios written in the DSL, with themes in `content/themes/`, Content Layers in `content/layers/` and tile sets (CC0) in `content/tilesets/`
* Game systems published apart, each in a repository of its own, named as Publishing content in a repository in `docs/dsl/files.md` says, e.g. [Fifth](https://github.com/charming-rpg/charming-rpg-system-fifth). This repository names them only by a link: their content, tests and documents are theirs
* `deploy/`, `scripts/`, `Dockerfile`, `docker-compose.yml` - the local stack, with Dex (see Signing in in docs/server/signing-in.md), and `docker-compose.grafana.yml`, with `deploy/grafana/`, the Grafana stack beside it (see The Grafana stack in docs/server/stack.md), and `deploy/runner/`, the machine which runs the page's tests for GitHub (see its README)
* `web-tests/` - tests of the page against the whole stack, and `duel`, the game they play
* `crates/` - the Rust code: `charming-rpg-dsl` (loading and checking the DSL, and the formatter), `charming-rpg-engine` (the game engine and its API), `charming-rpg-storage` (SQLite for worlds, PostgreSQL for users), `charming-rpg-server` (the HTTP API server, and the web page in `web/`), `charming-rpg-cli` (the `charming-rpg` command, TTY, `charming-rpg serve` and `charming-rpg remote play`), `charming-rpg-wasm` (the engine for the browser, built by `scripts/build-module.sh`, the only crate with unsafe code)

The documents are the source of truth. A change in behaviour updates the document which specifies it, in the same change; where the code deliberately differs from a document, the difference is recorded (as a "Not built:" line in the reference, or in the Implementation Status of the MVP being built). When an MVP is complete, its specification moves into the reference documents (DSL.md, ENGINE.md, PAGE.md, SERVER.md and docs/API.md), its open gaps into BACKLOG.md, and its document is removed. `DSL.md`, `ENGINE.md`, `PAGE.md`, `SERVER.md` and `FEATURES.md` are indexes, with their sections in `docs/dsl/`, `docs/engine/`, `docs/page/`, `docs/server/` and `docs/features/`: a change updates the sub-page which says it, and a section's new heading goes in the index's list.

## Before every commit

A change to documents alone (Markdown files, with no code, content, tests or scripts) needs none of these, for now.

Otherwise, run `prek install` once, and [prek](https://github.com/j178/prek) runs the checks on every `git commit`, each when the files it covers have changed, from `.pre-commit-config.yaml`: the smoke tests, clippy, `cargo fmt --check`, `cargo deny check`, `charming-rpg fmt --check` and `charming-rpg check` over all the content, the links documents make, to each other and to lines of content, and that the indexes list every heading, that no game's trademark is named and no game system published apart but by a link (`scripts/check-marks.sh`, which runs on every commit, documents too), and linters for the page's stylesheet and scripts, the shell scripts and the Python; and on a `git push` to `trunk`, every test group. CI runs them all on a pull request, with a check with the Dockerfile's Rust (`cargo +1.96`). `prek run --all-files` runs them by hand. Every check, and what each needs installed, is in Before every commit in docs/DEVELOPERS.md.

A change to the page (`crates/charming-rpg-server/web/`) or to what it relies on must also pass `scripts/test-web.sh`, which needs Docker and Node (see `crates/charming-rpg-server/web/AGENTS.md`). CI runs it on a pull request: all of it, unless `scripts/page-tests.sh` says that nothing changed can reach the page, or that only page tests did. It runs in full each night, and must have passed in full on a commit before it is released.

### Tests by group

The Rust tests are in groups, as some take minutes. A commit runs `scripts/test.sh smoke`, in seconds, and a push to a branch runs none, as CI runs every group on its pull request. While working, run the tests of what you change: `scripts/test.sh changed FILE...` picks the groups the files could have broken (`scripts/test.sh select FILE...` says which, without running them). **Before a merge, all of them must pass**: `scripts/test.sh all`, which is what `cargo test` runs, which CI runs on every pull request, and which prek runs on a push to `trunk`. A group which passed is not run again on the same content. The groups, how `changed` picks them, and the stamps, are in Tests by group in docs/DEVELOPERS.md.

## Rules

### Stable maths

Game results must be exactly the same on every computer, every run, and every replay.

* **No floating point in persistent values or game calculations.** Never use `f32` or `f64` for anything stored in a world file, recorded on the Timeline, or used to work out a game result. Numbers in the game are exact: whole numbers, or fixed-point decimals stored as whole thousandths (see Random numbers in docs/engine/randomness.md, Numbers with decimals)
* Rounding, where it happens, is specified and the same everywhere (e.g. half away from zero), never left to a library default
* Floating point is only acceptable for presentation which affects nothing else, and even then prefer formatting the exact value
* Workspace lints deny floating point arithmetic and comparison (`clippy::float_arithmetic`, `clippy::float_cmp`, `clippy::cast_precision_loss`)

### Determinism

* No iteration over unordered collections where the order can affect results or output. `HashMap` and `HashSet` are denied by lint; use `BTreeMap`, `BTreeSet`, or an insertion-ordered collection
* Randomness only from the world's seeded generator, with a fixed, documented algorithm, never from the operating system or a library whose algorithm may change
* Real time only through the engine's `Clock`, and never as an input to game results
* Order everything by a defined rule (see Ordering in docs/dsl/language-rules.md), so action lists, views, transcripts and replays never change between runs

### The table

* Every feature is held to the Principles at the Table in docs/features/principles.md: the GM never asks a player for a value, sees what matters at a glance and the rest quickly, has every option to hand and can override anything, never leaves Charming to look something up; players can enter their own rolls; and every change is stored as it is made. Each MVP checks its features against them

### Nothing from closed sites and tools

Nothing is read from, imported from, exported to or linked to a publisher's closed site or tool for its game, such as a character builder: no reading its pages or its data, no tool, link or test which depends on it. Such a site seldom has a public API, its terms usually restrict reading it by program, and its publisher is the one most likely to object. A request, review or plan which touches one is raised as a major risk before any work, not built. Content which compares a rule cites the game's published licence or reference document instead. A game system published apart keeps its own such rule, naming what it must (see its `AGENTS.md`).

### No trademarks

No publisher's or product's name or mark is in this repository: not in content, documents, code, tests or commit messages. The one exception is the attribution a game system's licence asks for, word for word, beside that game system, as Pipsqueak's `LICENCE.md` gives its SRD's, and in README.md, where Pipsqueak's attribution is given word for word, with what Pipsqueak implements. A game published apart keeps its attribution in its own repository. A game is named by its own name, e.g. "a fifth edition game", or by a link to where it is published.

### The engine knows no game

* Nothing specific to "Uugh!", or to any game system, goes in the engine, storage or CLI. Game rules, names and text belong in DSL content
* If a game needs something the DSL cannot express, add a general building block to the DSL (and specify it in the sub-page of `docs/dsl/` which says it) rather than a special case in the engine
* General is not shapeless: a new concept gets a declared form the engine understands, not an entity carrying attributes by convention, and `charming-rpg check` holds it to that form (see Language limits 7 in docs/dsl/language-rules.md). Each MVP document checks its features against the Language limits
* The language is said three times, which agree: the sub-page of `docs/dsl/` which says it, the loader and the shapes. A change to what a block may hold changes all three in the same commit (see `crates/charming-rpg-dsl/AGENTS.md`)

### The Timeline is complete

* Every change to the world, every roll, every rejected action and every halted tick is recorded on the Timeline, with a link to its cause
* Every random check can be explained from the Timeline alone: the roll, every modifier and value it was compared against, and the outcome. The engine records every value an action or rule works out, so this holds for any game system, without the engine knowing what a modifier is
* The Timeline is append-only: corrections, undo and restarts add entries, and never remove or edit them

### Errors

* No `unwrap` outside tests (denied by lint). Errors are returned and reported
* Errors are explained to authors and players in game terms where possible: what went wrong, where (file and line), and what to do about it, e.g. "Uugh's hand is empty, so ... use `default(...)`"
* `charming-rpg check` reports every error, not only the first

### Limits on time, and defaults

* A new or changed limit on time, or on how many, of a connection, a request or a queue is checked against the limits at its other end, and written with them in Limits which depend on each other in docs/server/api-server.md. Where one must stay under another, a test holds it
* A library's or a proxy's default which decides how long, how many or how soon is looked up, and chosen or left on purpose, not found later

### Tests

* Every fix comes with a test which fails without it
* Every change is checked for what it may break beyond what it fixes: what else reads the code or content it changes, other paths than the one it was made for (in a game system, other classes, species and backgrounds than the character it was found on), numbers which say the same thing in two places still agreeing, and what earlier reviews list as fixed staying fixed
* No change quietly undoes an earlier one. Many changes have reworked the same code and screens, and a fix can set back what an earlier change did on purpose: at once (A, B, back to A), over two or three changes (A, B, C, back to A), or by letting a fixed bug back in another way. Before changing a line, a value, a default or a test's assertion, read its whole history (`git log -L`, and `git log -S` or `-G` for the value or assertion itself), and what BACKLOG.md and `docs/REVIEW_*.md` say was fixed there. A change which sets back an earlier decision says so in its commit message ("Reverses:", with each commit it undoes) and is agreed first, not made in passing. A test which pins earlier behaviour is never weakened or removed to let a change pass, unless the commit says why
* A test which fails now and then is a fault until its cause is known, in the test or in what it tests. A cause is ruled out only by enough tries to have seen it, aimed at when it would happen: say how many, and how often it would be expected. A test or script which hides a failure by trying again says each time it does
* Content changes keep the transcript tests passing. When output is meant to change, regenerate the expected transcript and review the difference before accepting it
* The "Uugh!" content stays formatted with `charming-rpg fmt`
* Tests assume the GM approves every request to move time forward, unless the test is about time not moving (e.g. the GM holding it). The GM controls when time advances (see Time and Turns in docs/features/time.md), so a test stands in for the GM's answer

### Style

* Code reads like the code around it: the same naming, comment density and structure
* Documents and messages use plain British English, short sentences, and examples
* Commits are small and focused, with a message saying what changed and why
