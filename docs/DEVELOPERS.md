# Developing Charming

How to make changes to Charming's code which its rules (see AGENTS.md) ask for but do not explain step by step. AGENTS.md says what must hold; this says how to keep it so.

A change to how the engine or the page behaves goes in the sub-page of `docs/engine/`, `docs/page/`, `docs/server/` or `docs/features/` which says it (`ENGINE.md`, `PAGE.md`, `SERVER.md` and `FEATURES.md` are indexes to them), and in the index's list if it adds a heading. A reference to a section names its file: "see Module budget in docs/page/module.md".

## Changing the language: the loader, DSL.md's sub-pages and the shapes

The language is said in three places, which must agree:

* **DSL.md**, an index to its sections in `docs/dsl/`, specifies it: every block, its attributes and what they mean. It is the source of truth (see AGENTS.md)
* **The loader**, `crates/charming-rpg-dsl/src/load/`, reads it: each block by a `Reader`, which asks for its keys one at a time (`r.attribute("on")`, `r.blocks("effect")`), then reports any it was not asked for
* **The shapes**, `crates/charming-rpg-dsl/src/shapes/`, declare it: for each kind of block, what it may hold, what each attribute's value is, what is needed, and how it reads as a sentence. The workshop's blocks are drawn from them (see docs/STUDY_BLOCK_EDITOR.md), so a block offers exactly what the loader takes, and they are served to clients by `GET /api/v1/designs/{design}/blocks` (see Blocks in docs/API.md)

So **a change to what a block may hold is a change to all three, in the same commit**: the reader, its shape, and the sub-page of `docs/dsl/` which says it. The tests hold the loader and the shapes together; nothing but review holds the document to them.

### How the shapes are held to the loader

A reader is given its block's shape with `Reader::shaped`:

```rust
let mut r = Reader::new(file, &block.body, what.clone())
    .shaped(&shapes::RULE, status.map(|_| "status"));
```

The second argument is the type of the block it is in, where that changes what it may hold (a rule inside a `status` may have `of`), or `None`.

In a debug build, which every test and `scripts/check-content.sh` is:

* **Every key a reader asks for must be in its shape**, or a `debug_assert` stops it: "the loader reads `x` of rule `r`, which its shape does not declare"
* **What it asks for is recorded**, and `tests/shapes.rs` (`every_shape_is_met_and_offers_what_the_loader_takes_where_it_is`) loads every game system and scenario in `content/` and `web-tests/content/`, and every file in `tests/shape_fixtures/`, then checks each shape:
  * **it was met**, at least once, or it says "no content has these, so nothing holds them to the loader"
  * **it offers only what the loader takes where it is**: each field and child it allows in that place was asked for there, or it says "`rule` offers `colour`, which the loader does not take there"
  * **its id is its own**, and each child's shape is one there is

A release build checks nothing and records nothing, so none of this costs the server anything.

### Adding an attribute to a block

1. Read it in the reader, as now: `let colour = r.attribute("colour");`
2. Add it to the block's shape, in the shapes file for that part of the language, in the order it is best written:

   ```rust
   field("colour", Value::Text, Optional, "Its colour, e.g. `\"red\"`"),
   ```

   With `need: Required` only where the reader reports it missing; with `Field { place: Place::Only("status"), ..field(...) }` where it is read only inside a block of that type, or `Place::Not` where never
3. If the block reads as a sentence which should say it, put `{colour}` in its `say`, in `[...]` if it is not always written (see Sentences)
4. Specify it in the sub-page of `docs/dsl/` which says it
5. Run `cargo test -p charming-rpg-dsl --test shapes`. If no content has the attribute, nothing changes; if the shape offers it and the reader does not ask for it, it fails

Taking one out is the same, the other way: out of the reader, the shape and the sub-page of `docs/dsl/` together.

### Adding a kind of block

1. Write its reader, and give it its shape with `.shaped(&shapes::X, parent)`
2. Declare its shape in the shapes file for its part (`behaviour.rs`, `effects.rs`, `system.rs`, `rolls.rs`, `statuses.rs`, `maps.rs`, `scenario.rs`, `sheets.rs`, `themes.rs`), and add it to that file's `SHAPES`. A new part is a new file, with `mod` and `PARTS` in `shapes/mod.rs`
3. Give it an `id` of its own:
   * a kind at the top of a file is its type, `"procedure"`, with `top: true` (and it is a kind of block in `block_kinds!` in `model/system.rs` if its name can be referred to, or in `OTHER_BLOCKS` in `load/mod.rs` if not)
   * an effect is `"effect.<kind>"`, with `kind: Some("<kind>")`; `read_effects` finds it by its kind, with no `.shaped` of its own
   * a block inside another is `"<parent id>.<type>"`, e.g. `"entity_type.attribute"`
   * a block read by one reader wherever it is, e.g. a `param`, is its bare type, `"param"`
4. In the shape of each block which may hold it, list it as a `Child`, with `shape: Some("<its id>")`; `Some("effect")` for effects (the `EFFECTS` const) and `Some("let")` for lets (`LETS`); `None` for a block of values by name with no shape of its own, such as an `args`
5. If no content in the repository has it, write one in `tests/shape_fixtures/<part>.charmrpg`, with a comment above it naming its shape. A fixture is loaded alone, errors and all: it need only reach the reader
6. Specify it in the sub-page of `docs/dsl/` which says it

A block which holds attributes of any name, such as an entity, has `free: true`, beside its fixed fields.

### What a value is

A field's `value` says what its expression gives, so the workshop's blocks draw its socket in its shape (a condition pointed, a number round), offer what can go there, and say at once when what is written cannot fit. Use the closest of the `Value` variants in `shapes/mod.rs`; `Value::Any` where none fits. A field which is one of a fixed set of names lists them in `options`, and its `value` says how the loader reads them, so the blocks write what it takes: `Value::Name` for a bare name, e.g. an attribute's `type = number`, read as an expression; `Value::Text` for one in quotes, e.g. a map's `grid = "square"`, read with `self.string` or `self.choice`. `tests/shapes.rs` (`every_option_a_field_offers_is_written_as_the_loader_reads_it`) writes each option, and each name of a `Value::Name` field, as the blocks would, into the first fixture in `tests/shape_fixtures/` which has the field, and fails if the loader refuses its form; a field with options, or a name, needs a fixture.

A new variant is a change to the page as well: its socket's description, shape and quick check in `crates/charming-rpg-server/web/blocks.js` (`SOCKET`, `misfit`, `listOf`), its look in `web/style/17-blocks.css` (`.sock.s-<value>`), and a new minor version of the API, as the shapes are served (see Versions in docs/API.md).

### Choices

`choices` are several fields or children of which at least one is needed, and with `at_most_one`, only one, e.g. a rule's `on` or `becomes`. Use one only where the reader itself reports none, or more than one.

### Sentences

`say` is how a block reads in the workshop's blocks: words, each field as `{key}` where its socket goes, in `[...]` what is said only if a field in it is written, and a line to each `\n`:

```rust
say: "give {status}[ to {target}][ for {lasts}]",
```

Every needed field must be in it, and only the shape's own; a field it does not name is drawn as a line of its own. `tests/shapes.rs` checks both, and that each `[` is closed.

### Colours

A shape's `group` is what sort of thing it is, and gives its colour in the blocks: one of the groups in `COLOUR` in `blocks.js`, each a kind of the graph's node (`trigger` is a rule's colour), or one of the blocks' own (`map`, `sheet`, `system`, `creature`). A new group is a line in `COLOUR`, and, if it needs a colour of its own, a strong colour in `web/style/00-colours-and-controls.css` (`--kind-<name>-strong` and `-edge`), with white words on it at least 4.5 to 1.

### What a shape cannot say

The loader is the judge: a shape describes, and changes nothing the loader takes. Where a reader's rule is more than a shape can say, e.g. a field needed only for one value of another, say so in the field's `help`, and make the shape the closest honest description, never stricter than the loader. What shapes cannot yet say is listed in Every kind of block in docs/STUDY_BLOCK_EDITOR.md; a new kind of rule which many readers need is a new part of `Shape`, checked by `tests/shapes.rs`.

## Changing what a world file stores

The layout version of a world file, `SCHEMA_VERSION` in `crates/charming-rpg-storage/src/lib.rs`, must rise whenever what is stored changes: a field added to, removed from or renamed in a type in the definitions, the world or a Timeline entry. Otherwise a world made before the change fails to open with a serde error, such as "missing field", instead of being refused as made by a different version of Charming (see Old worlds in docs/engine/worlds.md).

`crates/charming-rpg-storage/tests/layout.rs` guards it. It lists the shape of what a world stores, by playing every game system and scenario in `content/` and `web-tests/content/`, and a small game of its own, `crates/charming-rpg-storage/tests/layout/content/`, which reaches what a world stores that no other game does (kept out of `content/`, so the page does not list it), and compares it with `crates/charming-rpg-storage/tests/layout/v<version>.txt`. When it fails, it says which paths were added or removed:

* Raise `SCHEMA_VERSION`, and write the list again: `CHARMING_WRITE_LAYOUT=1 cargo test -p charming-rpg-storage --test layout`. Delete the old `v<n>.txt`, and commit the new one with the change
* Add a step from the version before to `upgrade` in `crates/charming-rpg-storage/src/upgrade.rs`, which writes into a world of that version what the new one added, e.g. the value a new field has had all along, in the world and in each world kept for undo, or nothing where the new field is an `Option` or is left out when empty, saying why. `crates/charming-rpg-storage/tests/old_worlds.rs` opens a world of every layout from the oldest upgraded, and fails for a version with no step; a step which writes something wants a test of its own there, of a file made as the version before made it (see Old worlds in docs/engine/worlds.md)
* If the difference is only a path content now uses and the layout already had (a block a new scenario is the first to use), write the file again and leave the version

Do not give a new field a `#[serde(default)]` to avoid raising the version.

## Adding a route to the API server

A handler in `crates/charming-rpg-server/src/api/` asks for what it needs as arguments, in `api/extract.rs`, in the order docs/API.md says a request is checked: its path, who sent it, its query, its body. A route to a world has `WorldRole<Player>`, `WorldRole<Gm>` or `WorldRole<Keeper>` (with its path's parts as the second parameter, the world first), which gives the path and the sender's role; the others are `Session` (a signed-in user), `Designer`, `Operator` and `ServerAccess`, then `PathOf`, `Queried` and `Sent` for what names no world, the query and the body. Each refuses in the API's words, so a handler which authorises, reads and answers needs no `?` for them. `handlers_ask_for_who_sends_by_extractors` fails for a handler which reads its path, query or body by hand, or authorises by hand, unless the list of those in `extract.rs` says why.

## Tests from generated input

Four test files check the rules in AGENTS.md against input nobody thought of. Each is in its crate's group, takes seconds, and runs from a fixed seed, so it is the same every time:

* `crates/charming-rpg-dsl/tests/fuzz_load.rs`: arbitrary text and mutations of the content in `content/` to the loader, `charming-rpg check` and `charming-rpg fmt`. Nothing panics, every error has a file and line, formatting twice gives what once does, and what is formatted loads to the same definitions
* `crates/charming-rpg-engine/tests/fuzz_play.rs`: a random walk through each test game in `content/` (actions listed and not, answers, edits, undo, time), twice. No panic and no unasked `Halted`, the same walk gives the same world and Timeline, undo puts the world back, no Timeline entry changes, and a world read back from storage is the world
* `crates/charming-rpg-server/tests/fuzz_api.rs`: requests to every route under a world, with no token, a wrong one, the wrong role and bodies of the wrong shape. Never a server error, each refusal says why in `error`, and a refusal changes nothing in the world's file

`CHARMING_FUZZ_CASES` makes a longer run by hand and `CHARMING_FUZZ_SEED` another one, e.g. `CHARMING_FUZZ_SEED=7 CHARMING_FUZZ_CASES=2000 cargo test -p charming-rpg-dsl --test fuzz_load`. They share a generator (SplitMix64, written out, so a seed gives the same cases everywhere) in `crates/charming-rpg-dsl/tests/support/mod.rs`, which the other two include by path. A failure is shrunk to a small input, which the test prints; keep it as a test of its own beside the fix, as AGENTS.md asks. A gap found and not yet fixed has a test marked `#[ignore = "..."]` which says what is wrong, and the generated test passes it over, in a place which names that test: remove both when it is fixed.

## Before every commit

A change to documents alone (Markdown files, with no code, content, tests or scripts) needs none of these, for now. Otherwise, all of these must pass:

```
scripts/test.sh smoke, and each group the change touches (see Tests by group)
cargo clippy --all-targets
cargo +1.96 check --workspace --all-targets
cargo fmt --check
cargo deny check
scripts/third-party-licences.sh --check
scripts/check-marks.sh
cargo run -q -p charming-rpg-cli -- fmt --check content/systems/uugh content/scenarios/morning_bonk content/scenarios/bunny_trouble content/scenarios/two_bonk content/scenarios/gm_bonk content/scenarios/next_morning content/scenarios/bonk_field content/scenarios/woolly_morning content/systems/dicey content/scenarios/dicey_start content/systems/lanterns content/scenarios/lanterns_quay "content/systems/Kinetic Campus" content/scenarios/campus_dash content/scenarios/campus_rivals content/scenarios/campus_enrol content/scenarios/campus_crowd content/scenarios/swap_bonk content/systems/vigil content/scenarios/vigil_night content/systems/whiskers content/scenarios/cheese_run content/themes/parchment content/layers/house_rules content/layers/fierce_rabbit content/layers/generous_dicey content/tilesets/*/
```

`scripts/check-marks.sh` refuses a game's or publisher's name or mark anywhere in the repository (see No trademarks in AGENTS.md; the one exception is the attribution Pipsqueak's licence asks for, word for word), and the name of a game system published apart other than as a link to its repository, which it reads by `scripts/check-fifth.py`. Unlike the others it runs on every commit, documents alone too. A warhammer is a weapon, so only the names of the miniatures game are on its list.

A change to the page (`crates/charming-rpg-server/web/`) or to what it relies on must also pass `scripts/test-web.sh`, as `cargo test` does not run it (see Tests of the page, and `crates/charming-rpg-server/web/AGENTS.md`).

The second cargo line builds with the Rust the Dockerfile's image uses (`rustup toolchain install 1.96` once), older than the nightly the rest use, so a change only it refuses is found before the image is built; the two are kept in step when the Dockerfile's Rust changes. prek runs it before a push, not each commit: a second compiler's build of everything was the slowest check a commit had, and what it finds is rare.

[prek](https://github.com/j178/prek) runs these checks for you, from `.pre-commit-config.yaml`. Run `prek install` once, and they run on every `git commit`, each only when the files it covers have changed, with the smoke tests, and every test group on a `git push` to `trunk` (`scripts/test-push.sh`). `cargo deny check` (the one installed, by `cargo install cargo-deny`) reads `deny.toml`: advisories, the licences dependencies may have, and where they come from. An advisory ignored there says why it cannot reach Charming. They also run `charming-rpg check` over all the content, in `content/` and `web-tests/content/`, each scenario with its game system (`scripts/check-content.sh`), and check that each link a document makes to a line of content, e.g. `fen.charmrpg#L169 'trigger "seen"'`, still points at what its title names (`scripts/check-anchors.py`), that every link between documents leads to a file and a heading there, and that `DSL.md`, `ENGINE.md`, `PAGE.md` and `SERVER.md` list every heading of their sub-pages (`scripts/check-links.py`), linters, each for mistakes and not a style: stylelint over the page's stylesheet, its parts in `crates/charming-rpg-server/web/style/`, for a rule left open or an unknown property (`scripts/check-css.sh`), ESLint over the page's scripts, its tests and the play-testers' helpers, for a name never defined or an import never used (`scripts/check-js.sh`, with its rules in `web-tests/eslint.config.mjs`), both of them web-tests' packages, which need `npm ci` in `web-tests/` once, and shellcheck over the shell scripts and ruff over the Python, which prek installs itself; and some general file checks, such as trailing whitespace. `prek run --all-files` runs them all by hand, and `prek run --hook-stage manual test-all` every test group. The page's tests run only when asked for: `prek run --hook-stage manual test-web`.

## Tests by group

The Rust tests are in groups, as some take minutes, and a commit waits only for the groups it could have broken. `scripts/test.sh` runs one or more, and `scripts/test.sh --list` says which test files are in each, and fails if one is in no group or two:

| Group | What it holds |
|---|---|
| `smoke` | A fast test file of each layer, in seconds |
| `dsl` | `charming-rpg-dsl` |
| `engine` | `charming-rpg-engine`'s own tests, and its test files in no list below |
| `engine-rolls` | The engine's rolls, dice, modifiers, outcomes and Explain |
| `engine-turns` | The engine's turns, time, the GM's commands, asks, undo and seats |
| `engine-maps` | The engine's maps, zones, sight, paths and visibility |
| `engine-statuses` | The engine's statuses, abilities, grants, equipment and status instances |
| `engine-characters` | The engine's making of characters, sheets, advancement and forms |
| `content` | The engine's tests of the game systems in `content/` |
| `storage` | `charming-rpg-storage`, but for the layout test, with the users' store tested in a throwaway PostgreSQL when Docker is running, or in the one `CHARMING_TEST_DATABASE_URL` names |
| `layout` | `charming-rpg-storage`'s layout test, which plays all the content |
| `server` | `charming-rpg-server`, with its sign-in tested in PostgreSQL too |
| `cli` | `charming-rpg-cli` |
| `wasm` | `charming-rpg-wasm` |

A commit runs `smoke`, some 13 seconds. `scripts/test.sh changed FILE...`, by hand while working, picks the groups from the files changed (`scripts/test.sh select FILE...` says which, without running them):

* **A crate's change runs its groups and those of the crates which depend on it**: `charming-rpg-dsl` <- `charming-rpg-engine` <- `charming-rpg-storage` <- `charming-rpg-server` <- `charming-rpg-cli`, and `charming-rpg-wasm` <- `charming-rpg-server` (a test dependency). A change to the engine runs the engine's groups, and `storage`, `layout`, `server`, `cli` and `wasm`; to `charming-rpg-cli`, only `cli`; to the page's files, `server` and `cli`
* **A test file runs its own group**: `crates/charming-rpg-engine/tests/maps.rs` runs `engine-maps`. So does a part of one split into several, which its file names as modules: `crates/charming-rpg-dsl/tests/load/scenarios.rs`, a part of `tests/load.rs`, runs `dsl`, and is still one test program. A test's support code (`tests/support/`) is the crate's own change
* **`content/`** runs `dsl`, the engine's groups, `storage`, `layout`, `server` and `cli`, which play it
* **The shared names are pinned**: `crates/charming-rpg-dsl/tests/shared_names.txt` lists the tile sets, grounds, walls and themes of `content/` which a game system published apart (such as [Fifth](https://github.com/charming-rpg/charming-rpg-system-fifth)) names, and `shared_names.rs`, in `dsl`, fails if one is gone or renamed, as no other test here would say that every installed game broke. It is only added to, with `CHARMING_WRITE_TILESET_NAMES=1 cargo test -p charming-rpg-dsl --test shared_names`; a name is removed by hand, as a breaking change recorded in the API changelog in docs/API.md. Before a push which changes the engine, run the tests of a game system published apart too, from its own repository, as this repository's tests do not play it
* **`Cargo.lock`** runs the groups of the crates whose dependencies it changes, as `scripts/test-lock-crates.py` reads them from the lock; `scripts/test.sh`, the root `Cargo.toml` and a lock which cannot be read run every group

**Before a merge, all of them must pass**: `scripts/test.sh all`, which is what `cargo test` runs. CI runs it on each pull request, so a commit runs only the smoke set and a push to a branch (`scripts/test-push.sh`) none. Each ran the groups the change needed until 2027-01-01, when a change to five test files took 6 minutes 50 seconds to commit and 5 minutes 37 to push, before CI ran every group in 4. Of the 16 pull requests CI had failed by then, 15 failed in the page's tests, which no hook runs. A push to `trunk` runs them all in prek. CI does not test a commit on `trunk` which passed on its pull request, as a merge moves `trunk` forward to that commit (`scripts/ci-passed.sh`); one which did not pass, or which GitHub does not answer for, is tested, and all of it runs every night. A branch pushed with no pull request has had only its own groups run. **A game system published apart** has its own tests of the engine, in its own repository: with it checked out beside this one, its own `scripts/test.sh` builds this tree's crates and plays the game on them, as [a fifth edition game's](https://github.com/charming-rpg/charming-rpg-system-fifth) does. Run it before pushing a change to the engine or the language which such a game may reach. A new test file goes in its crate's first group (`dsl`, `engine`, `storage`, `server`, `cli`) unless a list in the script names it, so none is left out.

**A group's test programs run side by side.** `scripts/test.sh` builds the groups it runs, a `cargo test --no-run` after another, then runs every test program they built at once, `CHARMING_TEST_JOBS` at a time (half the machine's cores by default), the longest first by how long each took last (`test-times` in the target directory). Each program runs in its crate's directory, as `cargo test` runs it, and its output is kept in `test-logs/` beside the build: the script says `ok` or `FAILED` for each as it ends, prints the whole output of each which failed, and a group passes if each of its programs does, and its crates' doc tests. Cargo runs the programs of a build one after another, so most of the machine waited for the slowest of each group. Measured on 2026-12-14, on an idle machine of 32 cores, built first: every group took 411 seconds one after another, and 74 at once, the time of the slowest programs, two of a game system since published apart (about 70 seconds each, as the others share the machine with them). Each program loads a game once and gives each test a clone (Loading a game once, below), which is why it is not cargo-nextest, which runs each test in a process of its own.

**A group which passed is not run again on the same content.** `scripts/test.sh` remembers each group which passes, by a hash of the files its tests can read, and says `skipped GROUP` for one it has seen pass, so a push after a tested merge, or a commit after `all`, does not wait twice, and a push runs only the groups which can read what changed: a change to the CLI, the page or its tests leaves the engine's passes standing. Only a clean tree is stamped or skipped, and `CHARMING_TEST_FORCE=1` runs everything (see Stamps, below).

The rest of this section says why the groups are the size they are, and how to keep them so.

**The time is in a few files, and in building the rest.** Measured on 2026-12-04 (`cargo test --workspace`, built first, so compiling is apart; the machine was loaded by other builds, load average 10 to 100, which moves compile time most and run time less), the 2,788 tests took about 690 seconds to run, 520 of them those of a game system since published apart, in a repository of its own:

| Group | Tests | Run, seconds | Where the time is |
|---|---|---|---|
| `dsl` | 591 | 22 | `shapes` 8.5, `fuzz_load` 8 |
| `engine` | 170 | 16 | `fuzz_play` 8, `replay` 7 |
| `engine-rolls` | 143 | 16 | `chances` 9 |
| `engine-turns`, `-maps`, `-statuses`, `-characters` | 761 | 4 | none over a second |
| `content` | 113 | 11 | `kinetic_campus` 11 |
| `storage` | 84 | 15 | `users` 5, `tls` 5 |
| `layout` | 1 | 25 | its slowest game, as it plays them in parallel (61 before) |
| `server` | 491 | 18 | none over four seconds |
| `cli` | 82 | 6 | `serve` 2 |
| `wasm` | 8 | 1 | |

**Loading a game once.** A test used to load and check its game system, which for a large one is 2 to 3 seconds of CPU in a debug build, for each test. Each test program now loads each game system and scenario once, in `support::load_cached` and `support::load_system_cached` (`crates/charming-rpg-engine/tests/support/mod.rs`, a `Mutex` over a `BTreeMap` keyed by the paths), and gives each test a clone of it. A definition holds no state a world changes, so a clone is the same as a fresh load. A test which loads something it has changed still loads its own. For the largest game, measured on 2026-12-06, that took its groups from about 700 seconds to about 300.

Tests which make and level characters gained little: their time is making them, not loading. A debug build was the cause, so `charming-rpg-engine` and `charming-rpg-dsl` are built with `opt-level = 1` in a debug build (the root `Cargo.toml`): the slowest such program took 30 seconds where it took 115, measured on 2026-12-06, and a rebuild after a one-line change to the engine takes 4 to 6 seconds either way. The cost is a first build of about a minute, and those two crates are harder to step through in a debugger.

**The layout test** plays each game system and scenario on a thread of its own (`std::thread::scope`), each finding its lines in a set of its own, and the sets are merged in order, so the list and the file `CHARMING_WRITE_LAYOUT=1` writes are the same whichever thread finishes first. It took 66 to 83 seconds, and takes 25, the time of its slowest game.

Compiling is the other cost: every test file is a program of its own, linked against its crate, so `cargo test -p charming-rpg-engine` links over a hundred (about a minute for the engine's, in that load). A group names its files with `--test`, so a change to one test file builds and runs only its group's.

**What decided the split.** By crate, as the dependencies run, so a change to `charming-rpg-cli` or to the page no longer runs the storage's tests, nor the layout test's minute. The engine by area, as its files fall, so a change to one test file builds and runs a few. The layout test alone, as it is most of the storage's time and is needed only when what is stored, the content, or an engine or DSL type changes. `charming-rpg-server`'s own tests were not split: they take under 20 seconds in all, and the split would add a program to link for each group.

**What a change still waits for.** A change to the engine's code runs every group of it and the crates which depend on it, about as before: the dependencies say that any of their tests could have broken. The saving is in the changes which stay in the crates later in the chain (the server, the CLI, the page, the storage), and in a test file or a file of content.

**Adding a test file.** It is in its crate's first group (`dsl`, `engine`, `storage`, `server`, `cli`) unless a list at the top of `scripts/test.sh` names it; move it to the list of the area it tests. `scripts/test.sh --list` fails if a file is in no group or in two, and so does `scripts/test.sh all`. A new crate needs its groups, its dependents and its row in `groups_of_crate` and `dependents_of` in the script.

**Cargo.lock.** `scripts/test-lock-crates.py` compares the lock at `HEAD` with the one in the tree, and names the workspace crates which reach a package which changed, through the lock's dependencies (every feature and target, so it may name a crate too many, never one too few). A lock it cannot read runs every group. The root `Cargo.toml` and `scripts/test.sh` run every group.

**Not covered by `changed`.** It does not run a group for a change in `web-tests/content/`, for the Markdown the server includes (the language's, engine's, page's and server's documents and their sub-pages, `docs/SCENARIO_DESIGN.md`, `docs/COOKBOOK.md`, `docs/GLOSSARY.md`) nor for expected transcripts (the global exclude in `.pre-commit-config.yaml`). CI runs all.

**Stamps: a group is not tested twice.** A merge is tested in one tree and pushed from another, and a push after `scripts/test.sh all` would run the same twenty minutes again. So `scripts/test.sh` writes a stamp for each group which passes, and a group with a stamp for the same content prints `skipped GROUP` and is not run. The stamp's name is a hash of:

* the tracked files, as the index has them (`git ls-files -s`, each file's blob hash), but for `.github/`, and the Markdown nothing reads. The build includes only `DSL.md`, `ENGINE.md`, `PAGE.md` and `SERVER.md` with their sub-pages in `docs/dsl/`, `docs/engine/`, `docs/page/` and `docs/server/`, `docs/SCENARIO_DESIGN.md`, `docs/COOKBOOK.md` and `docs/GLOSSARY.md` (`include_str!`, and `SOURCES` in the server's `build.rs`) and the server's guides under `crates/`, and no test reads another document, so a change to `BACKLOG.md` keeps the stamps. Markdown under `crates/`, `content/` and `web-tests/` counts. A new `include_str!` of another document needs it added to `reads_filter` in the script
* but for what the group's tests cannot read (`unread_of` in the script): the crates it does not build, by the dependencies (`dsl` leaves out every crate but `charming-rpg-dsl`; the engine's groups, all but it and the engine; `storage` and `layout` add the storage, `wasm` the module, `server` all but the CLI), and but for the CLI's group, whose tests set up the stack, `deploy/`, `scripts/`, `web-tests/`, the Dockerfile, the compose files, `.dockerignore` and `.pre-commit-config.yaml`. `scripts/test.sh`, `scripts/test-programs.py` and `web-tests/content/`, which the tests play, count for every group, and so does `content/`. `cli` and `smoke` count everything. A test which comes to read a file outside what its group counts needs it added there
* for `server`, `cli` and `smoke`, whose tests build the server, the files ignored in `crates/`, as the page's `.wasm` modules are, which the server takes in if they are there; but for pictures' sources in `.art/`, which nothing reads. The other groups leave them out, so a group of the engine which passed in the main tree, which has built the modules, is skipped in a worktree which has not, such as the one a push is made from
* `rustc -V`, `cargo -V` and the machine
* the group's name and its test files
* for `storage` and `server`, whether the users' store ran in PostgreSQL (Docker was up, or `CHARMING_TEST_DATABASE_URL` was named). A pass without it is stamped as that, and a run with it still runs

Only a clean tree is stamped or skipped: a tracked file changed and not staged, or a new file in `crates/`, `content/`, `scripts/`, `web-tests/`, the Cargo files or `deny.toml`, and nothing is skipped or stamped. A commit's hook tests the files as the index has them; the script hashes the index and requires the working tree to match it, so whether prek stashes unstaged changes before the hook, what is tested is what is hashed, and if it does not stash them, the tree is not clean and the hook runs everything. After a group passes, the content is hashed again, so a file edited during the run is not stamped. The stamps are in `charming-test-stamps/` in the repository's common git directory (`git rev-parse --git-common-dir`), so every worktree shares them, and any older than 14 days are removed. `CHARMING_TEST_FORCE=1` runs everything. `scripts/test-stamps.sh` tests all this in a second, in a throwaway repository with stand-ins for cargo and a test program, and runs in a commit which changes it, `scripts/test.sh` or `scripts/test-programs.py`.

**The group check.** `scripts/test.sh --list`, and `all` before it runs, check that each test file is in one group. They made the list of every file's group again for each file, which took most of a minute on every push; they make it once, in under a second.

## Building

**A target directory belongs to one tree.** Cargo's fingerprints are relative to the workspace, so a target directory used by a tree at another path can run that tree's test programs, which read files by the path they were built at. A worktree builds into its own `target/`, which is where Cargo puts it with no `CARGO_TARGET_DIR` set, and which goes when the worktree does.

**Cargo never removes a build it has passed over.** Each change to a crate's dependencies, features or compiler builds it again beside the last, so a tree's target directory grows without end: on 2026-12-14 three of them held 906 GB, most of it the engine's and the server's test programs, a version for each of hundreds of builds. `scripts/prune-target.sh [DAYS] [TARGET...]` removes, in each profile, the builds of a crate which nothing has written to in DAYS days (3 by default) when a newer build of the same crate was written, so a dependency built once is kept however old it is, the builds as old of a crate this tree no longer has (after the crates were renamed, their old names held 201 GB of one, which nothing would build again), and what tests left in `tmp/` in that time. It took those three to 265 GB. Run it now and then, and on a worktree's directory if it is kept; at worst a build still wanted is built again.

**A debug build says files and lines, and no more.** Each test file is a program of its own with all it uses in it, so what a debugger reads was in hundreds of copies: on 2026-12-27 every test program came to 75 GB with all of it, and 26 GB with only files and lines (`debug = "line-tables-only"` in `Cargo.toml`), 244 and 93 MB each. Every test from nothing, with no compile cache, took 393 seconds and wrote 77 GB to the disk, and 325 seconds and 30 GB. A panic's trace still says the file and line of each call. To see the values of variables in a debugger, build with `CARGO_PROFILE_DEV_DEBUG=full`, which builds everything again, beside the other.

**CI's tests are built with none of it.** The tests job sets `CARGO_PROFILE_DEV_DEBUG=0`: files and lines are read only for a crash's trace, which `RUST_BACKTRACE` turns on and CI does not. Measured on 2026-12-30, every test from nothing, with no compile cache, came to 28.6 GB with files and lines and 10.5 GB without, in 377 and 343 seconds. A test which fails still says the file and line it failed at. To see a trace, run the test on a machine of your own. That is small enough for the runner to keep in memory between runs: `scripts/ci-target.sh` says where a run builds (see Keeping a build in memory in [the runner's README](../deploy/runner/README.md)).

**A compile cache for new worktrees.** A new target directory builds every dependency again. [sccache](https://github.com/mozilla/sccache) keeps compiled crates by their inputs, so a second target directory takes them from its cache: `cargo install sccache --locked --no-default-features`, its cache's place and size in `~/.config/sccache/config` (`[cache.disk]`, `dir` and `size`), and `rustc-wrapper = "sccache"` under `[build]` in `~/.cargo/config.toml`, not the repository's, as the image's build and a machine without it would fail. It cannot cache a crate built incrementally, as Charming's own are by default, so of a new worktree's build only the dependencies come from it, unless the worktrees are set up as below. Measured on 2026-12-14, every test program into an empty target directory took 220 seconds filling the cache, and 151 into a second one from it, on a machine five times as loaded.

**A few worktrees, kept.** A new worktree for each change builds everything again. Two or three which stay, each taking the next change as its last is merged, build only what differs, and can share Charming's own crates too:

* Put them in one folder, e.g. `worktrees/slot-1` and `worktrees/slot-2`, away from the main tree
* In `worktrees/.cargo/config.toml`, which Cargo reads for every tree under it, put `incremental = false` under `[build]`, as sccache cannot keep a crate built incrementally. The main tree is built as before
* In `~/.config/sccache/config`, name them all, above `[cache.disk]`: `basedirs = ["/path/to/worktrees/slot-1", "/path/to/worktrees/slot-2"]`. sccache then takes a file in one for the same file in another. It reads its settings as it starts, so stop it (`sccache --stop-server`) after changing them
* For a change, `git fetch`, then `git switch -c NAME origin/trunk` in one which is free. Once merged, `git switch --detach origin/trunk`, and delete the branch

Measured on 2026-12-27, before debug builds were made smaller, every test from an empty target directory took 409 seconds in a new worktree and 270 in one which shared. Every test program passed with the worktree which had filled the cache moved away, so none read a file of another's. Test programs themselves are never cached: a change to the engine links them all again, and writes 27 GB, so while working, build the tests of the crate changed (`cargo test -p NAME`), and leave every test to the push.

**A target directory in memory** (e.g. in `/dev/shm`) saves a disk's wear and no time. Measured on 2026-12-27, every test took 214 seconds there and 211 on an SSD, and wrote 0.1 GB to the disk, not 30. It holds 30 GB of memory, and 48 after one change to the engine, as Cargo keeps the build before, so give it a limit and delete it after.

**Charming's icon.** The tab's icon is `crates/charming-rpg-server/web/icon/icon.svg`, with `icon-32.png` and `icon-180.png` made from it, and copies in `deploy/dex/theme/` (`icon.svg`, and `favicon.png`, the 32 pixel one) for Dex's pages. After changing the SVG, run `npm ci` in `web-tests/` once, then `node scripts/make-icons.mjs`, which draws it with the Chromium Playwright installs (no `rsvg-convert`, ImageMagick or Inkscape is needed) and writes all four; commit the results. See The tab's icon in docs/page/playing.md.

## Releases

A release is a tag, `v` and the version. Pushing it builds the command and makes a draft of the release, and nothing is public until a maintainer publishes the draft:

1. A pull request of the version alone: `Cargo.toml`, the versions the crates give each other, and `Cargo.lock`. A change to `Cargo.toml` needs every page test, so CI runs them all. Merge it
2. Tag that commit, and push the tag: `git tag v0.4.0 COMMIT`, then `git push origin v0.4.0`. The push runs every group of the tests first, as a push to `trunk` does (see Before every commit)
3. `.github/workflows/release.yml` refuses a tag which is not the version in `Cargo.toml`, or whose commit CI has not passed with every page test (`scripts/ci-passed.sh --in-full`). Where it has not, run `gh workflow run ci.yml --ref trunk`, wait for it, then run the release's failed job again. It then builds the command, and puts the archive and its checksum in a draft
4. Write the draft's notes, and publish it

**The command is built as the server's image is**, by the same stage of the `Dockerfile`, so it needs the C library of Debian 12 or a little older. `scripts/build-command.sh DIR` does it here as the workflow does: it builds the commit checked out, with nothing uncommitted, and then runs the command in a system with the oldest C library [The built command](server/command-line.md#the-built-command) promises. A change to the promise changes that system, `OLDEST` in the script. It builds on GitHub's own machines, which start empty, and not on a maintainer's.

**Every licence goes with it.** A built program has other people's code in it, whose licences mostly ask for their text to go with it, which a release of the source need not answer. `scripts/third-party-licences.sh` gathers them into `THIRD-PARTY-LICENSES`: each crate in the command and in the page's modules, the page's own scripts by others, and Rust's standard library. A crate without a text stops the release, so prek looks for one (`--check`) whenever `Cargo.lock` changes. [licences/README.md](../licences/README.md) says what to do then.

## Tests of the page

`scripts/test-web.sh` needs Docker and Node 24. Under Node 26, Playwright 1.57 hangs unpacking Chromium once it has downloaded it, so a machine without Chromium installed already cannot install it; Node 24 installs it in seconds. It works on a copy of this tree with its own stack, on ports of its own (17878 and 15556), which it removes, so a stack already running here may go on running. Two trees can run it at once, each with its own `CHARMING_WEB_TEST_PORT`, `CHARMING_WEB_TEST_DEX_PORT` and `CHARMING_WEB_TEST_PROJECT`, the ports at least four apart for the whole suite, whose four shards take the four ports from each.

`scripts/test-web.sh` runs the page's tests against a copy of the tree with its own stack. The tests share the worlds and users of the stack they run on, so one stack runs one worker. **The whole suite runs in four shards**, as one stack took 14 minutes on 2026-12-06 and would take about 27 for the 922 tests of 2026-12-14; given files or options for Playwright, as an agent runs its own specs, it runs in one. `CHARMING_WEB_TEST_SHARDS=N` chooses another number: N stacks, each in a copy of the tree of its own, with its own compose project (`PROJECT-0` to `PROJECT-N-1`), ports (the Charming and Dex ports plus 0 to N-1), Dex (its issuer names its port), certificates, secrets, PostgreSQL and volumes. The image is built once, by the first stack, and tagged as the others' image, which start without building. Then `npx playwright test --shard=i/N` runs against each at once, each with its own results folder (`web-tests/test-results/shard-i`) and log (`shard-i.log`); the script says how each did, and a total, and fails if any failed. All the stacks are taken down after, and before: a run first removes any container, network and volume of its own project names, which a run killed outright (SIGKILL, a cancelled job) left behind, as a volume of an earlier run holds secrets of its own, and PostgreSQL refuses the new run's passwords. **Each stack's logs are kept**: before a stack is removed, each service's log (the server's, Dex's and PostgreSQL's), with the time of each line, is written to `web-tests/test-results/stack-logs/PROJECT-SERVICE.log`, so a failed or flaky test can be read against what the server said at that time. The CI job uploads that folder, with the traces, as the artifact `page-test-results`, whether the job passed or not, as a test which failed once and passed on its retry leaves a job which passed. Each shard runs whole files, so the tests which must follow one another stay together. **The whole suite's shards are even by time**: `scripts/web-shards.py` gives each file to a shard by how long its tests took last, the longest first, each to the shard with the least so far, and a sharded run keeps those times in `web-tests/.test-times` (not tracked) for the next; a file never timed counts as the mean. Playwright's own `--shard`, used when files or options are given, follows the files in order: on 2026-12-14 its four shards took 8.1, 10.0, 3.2 and 5.7 minutes, where by time each has about 6. `CHARMING_WEB_TEST_FILES=s3` runs with one shard.

**The stacks keep their worlds and databases in memory** (`web-tests/memory.yml`), as they are thrown away once the tests end. On a disk each save is waited for, and a build beside the tests can make that wait seconds long: on 2026-12-27, with the Rust tests running on the same machine, one small save took 7 seconds to reach the disk, and a test which waits 8 seconds for an edit failed as the edit took 8.2. So the page's tests do not show that Charming saves slowly, which `docs/server/service-levels.md` has the measures for. `CHARMING_WEB_TEST_DATA=disk` keeps them on the disk, as a real server's are. A server in a stack which is stopped and started again finds no worlds, as what is in memory goes with it.

**Which page tests a change runs.** On a pull request, CI asks `scripts/page-tests.sh`, with the files it changes:

| What changed | What runs |
|---|---|
| Only files which can reach neither the server's image, nor what starts the stack, nor a page test, e.g. a form for issues, a Rust test file, `scripts/prune-target.sh` | none, and `scripts/test-envoy.sh` neither |
| Page tests (`web-tests/tests/*.spec.js`), at most 20, and nothing but those and files as above | those, and four quick ones |
| Anything else | all |

The script lists the files which need none: one it does not know, such as a new script, needs them all, so a script nothing of the stack uses is added there. The page's own code is not split by test, as nearly every test loads the same modules. All of them run each night on `trunk`, which finds what a wrong list let through; run `gh workflow run ci.yml --ref trunk` for a commit before it is released, and wait for it to pass. `scripts/test-picks.sh` tests the lists.

**A test which fails is tried once more** (`retries: 1` in `web-tests/playwright.config.js`). One which passes the second time is said as flaky, not failed, in the shard's summary and the list at the end of its log, so a run of 15 minutes is not lost to one test which a loaded machine made late; a test which fails twice fails the run. A flaky test is a bug all the same, in the test or the page: fix it, as the list names it.

**World tokens are off in the page's stack**, as a server with sign-in has them by default (see Tokens on the server in docs/server/api-server.md), so most specs sign in. `CHARMING_WEB_TEST_WORLD_TOKENS=on` starts the stack with `--oidc-world-tokens` (`web-tests/world-tokens.yml`, which `docker-compose.yml` is never given), for `tests/world-tokens.spec.js`, which skips without it and tests what the page offers where tokens are on; run the whole suite once without it and that file once with it.

**Measured** on 2026-12-06, the whole suite (569 tests), with the machine loaded by other work (load average 9 to 18 on 32 cores). One stack took 14.4 minutes. Three shards took 8.6 minutes in all, 6.1 of them testing (the shards' 190, 190 and 189 tests took 6.1, 4.7 and 4.2 minutes) and the rest building the image and starting the stacks. One test failed on a shard, a sign-in which did not finish in its 8 seconds (`creation.spec.js`, "the next step opens in the list"). It passed alone (32 of 32 in 2.0 minutes on one stack), so it was the load, not the sharding. Playwright gives a shard whole files in order, so the shards are not equal, and the slowest one is the time.

**Envoy is tested apart** by `scripts/test-envoy.sh`, as the page's tests ask the server itself and players come through Envoy. With the image `scripts/test-web.sh` leaves, it starts a server and an Envoy for each of the configurations in `deploy/envoy/`, asks through each, and has Envoy say which end closed the connections kept between them: Envoy must, or a request sent just as the server closes one is lost (see Behind Envoy in docs/server/stack.md). It takes some 15 seconds, and CI runs it after the page's tests.

## Videos of a play-test

Play-tests leave logs, pictures and videos, which are kept outside the repository, in a maintainer's own folder: the documents call it `<records>/`, e.g. `<records>/playtest/temple-1220/`. They are not published.

A play-test driven by `scripts/playtest/pw.mjs` can be recorded and made into a narrated video, e.g. a character being made, to show what the page does.

* **Recording**: `pw.mjs <who> record start <dir>` keeps what that person's browser shows, as it changes, in `<dir>` (`scripts/playtest/record.mjs`), with a pointer and a ring where it presses drawn over the page, as a headless browser draws none; `pw.mjs <who> narrate "<line>"` says a line at that moment, before what it says is done; `record stop` ends it. Sign in before recording, so no password is on the screen
* **The video**: `scripts/playtest/video.py <dir>` makes `<dir>/video.mp4`, a time-lapse in which no picture is held more than `--hold` seconds (1.2), so the minutes a play-tester thinks take none, but each screen it rested on is shown for `--dwell` (3) to be read; each line is spoken where it was said and is over before the screen moves on, its picture held until it is; `highlights.jsonl` beside the pictures dims all but a box of some pictures, ringed, with a line said over them (the bar which says what a choice changes, a step it adds); and pictures are shown first and last (`--title`, `--end`)
* **What it needs**, not the project's: Kokoro (the Kokoro-82M voice model, Apache-2.0, run by kokoro-onnx) and the ffmpeg of imageio-ffmpeg, with Pillow for highlights, in a Python environment of their own, with the model's two files beside it. It is set up in `<records>/video` (`venv/`, `models/kokoro-v1.0.onnx` and `models/voices-v1.0.bin`, from kokoro-onnx's model-files-v1.0 release), and run as `<records>/video/venv/bin/python -I scripts/playtest/video.py <dir>`. `--chatterbox` speaks in Chatterbox's voice instead (resemble-ai/chatterbox, MIT), more like a person's, copying the voice of a recording, `--prompt` (`models/prompt-emma.wav`, Kokoro's bf_emma): it runs in an environment of its own with torch, `<records>/video/cb-venv`, by `scripts/playtest/chatterbox_say.py`, some fifteen seconds a line on the processor, and what it says is kept in `<dir>/said/`, so a line is said once however often the video is made. Its audio carries Resemble AI's watermark, which cannot be heard
* **Licences**: a video showing a game's content carries what its licence asks, on the end picture. A game published apart gives what its own notice says, word for word, as [a fifth edition game's](https://github.com/charming-rpg/charming-rpg-system-fifth/blob/trunk/NOTICE.md) does, and names no trademark; Charming's own content is CC BY 4.0. The voice is credited there too: Kokoro-82M (Apache-2.0), or Chatterbox (MIT) and the voice it copies
