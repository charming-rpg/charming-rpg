# Charming

[![CI](https://github.com/charming-rpg/charming-rpg/actions/workflows/ci.yml/badge.svg)](https://github.com/charming-rpg/charming-rpg/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/licence-MIT_%2F_CC_BY_4.0_%2F_CC0_1.0-blue.svg)](#licences)
[![Rust](https://img.shields.io/badge/rust-1.96-orange.svg?logo=rust)](https://www.rust-lang.org)
[![prek](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/j178/prek/master/docs/assets/badge-v0.json)](https://github.com/j178/prek)

Charming is a free, open-source engine for playing tabletop role-playing games in a browser. A group meets in a shared world, with character sheets, maps, dice and a GM's screen, and Charming keeps the books: it rolls the dice, works out the numbers and remembers everything that happens.

Charming knows no game of its own. Each game system is written in Charming's game language, as plain text files: its characters, rules, spells, monsters, maps and sheets. So one engine can run a fantasy dungeon crawl, a card game of parkour runs, or a quiet game about mice.

Charming is in development, before its first beta. It works, and groups play it, but things still change.

## What it does

* **Making characters**: players build them in the browser, step by step, with the choices their game offers, and keep them in a library of their own
* **Playing**: each player sees their own sheet, what they can do now, and what their character can see on the map. Rolls are explained: click a number to see every modifier that made it
* **Running the game**: the GM sees every sheet and every value, runs monsters and time, can change or undo anything, and never has to ask a player for a number
* **Maps**: grids or none, walls, doors, light and fog, zones that harm or slow, and tokens that move by the rules
* **Real dice**: a player can roll their own dice and enter the result, in place of Charming's
* **Nothing is lost**: every change is stored as it happens, and every roll and result is kept on the world's timeline, so any of it can be explained or replayed
* **The workshop**: a GM can write a scenario or house rules in the browser, try it in a test world, and share it as an archive that other groups import

## What it looks like

In Pipsqueak, the mouse game that comes with Charming:

| ![Making a mouse: each step's choices above, the sheet filling in below](docs/images/readme/creator.webp) | ![The workshop's blocks: a scenario's map written as blocks, with the map it draws](docs/images/readme/blocks.webp) |
|---|---|
| Making a mouse: each step's choices above, the sheet filling in below | The workshop's blocks: a scenario's map written as blocks, with the map it draws |
| ![The GM's screen in a fight: the map, the turn order, and the actions of whoever's turn it is](docs/images/readme/map-gm.webp) | ![A player's screen: their own map, their turn, and what they can do](docs/images/readme/map-player.webp) |
| The GM's screen in a fight: the map, the turn order, and the actions of whoever's turn it is | A player's screen: their own map, their turn, and what they can do |

## Games that come with it

One game system here is a real game, to play. The others are small games made to test Charming and to teach its game language: each tries out a part of the language or the page, and none is a complete game.

**To play**

* **Pipsqueak**: brave mice in a dangerous world, with inventory slots, roll-under saves and spells cast with power dice. It is an implementation of the Mausritter System Reference Document 2.3.1 (the SRD), its rules written in Charming's game language. Its attribution, as the SRD's licence asks:

  This work is based on [Mausritter](https://mausritter.com), a product of Losing Games and Isaac Williams, and is licensed for use under the [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/) licence.

  Pipsqueak is not an official Mausritter product, and is not endorsed by Losing Games or Games Omnivorous. Its [NOTICE.md](content/systems/pipsqueak/NOTICE.md) and [LICENCE.md](content/systems/pipsqueak/LICENCE.md) say what it takes from the SRD, and where it differs.

**For tests and the tutorial**

* **Uugh!**: cave people with clubs, rocks and a rabbit to bonk before breakfast. The first game written in the language, with an example of most kinds of block; the transcript tests play it
* **Whiskers**: mice on a mission for cheese and crumbs, with a cat who must not wake. The game the [tutorial](docs/TUTORIAL.md) builds, a step at a time
* **Dicey**: adventurers who test their attributes with a d20, or roll pools of d6. A test of character creation, and of dice pools
* **Lanterns**: a crew in a harbour town, with nothing to roll or add up while you make a character. A second test of character creation, and of graded rolls
* **Vigil**: watchers who keep their nerve against what comes out of the dark. A test of statuses kept up by concentration, and of weapon masteries
* **Kinetic Campus**: runners who build decks of cards and pull off parkour runs across a campus. A test of maps and card decks

The page's own tests play other small games, in `web-tests/content/`.

Other game systems are published apart, each in a repository of its own. [Fifth](https://github.com/charming-rpg/charming-rpg-system-fifth) is a fantasy game compatible with fifth edition, built from the SRD 5.2.1. A server's operator installs such a game with `charming-rpg install`.

## Trying it

The quickest way to try Charming is to play a world in your terminal. You need [Rust](https://rustup.rs) 1.96 or later:

```
git clone https://github.com/charming-rpg/charming-rpg.git
cd charming-rpg
cargo run -p charming-rpg-cli -- new content/systems/uugh content/scenarios/morning_bonk bonk.db
```

To run the full server, with the page, sign-in and a database, you need Docker and OpenSSL:

```
scripts/setup.sh
```

Then open <https://localhost:7878/>. [Running the stack](docs/server/stack.md) explains what setup does, how to sign in with Google or Discord, and how to back it up.

## Making your own game or scenario

[The tutorial](docs/TUTORIAL.md) builds a small game, Whiskers, one step at a time. [DSL.md](DSL.md) is the full reference for the game language, and [the scenario design guide](docs/SCENARIO_DESIGN.md) is about making a scenario that plays well. `charming-rpg check` finds every mistake in a game's files, and says where each one is and how to fix it.

What a group makes is theirs to share, as long as it is free of anyone else's copyright. [Publishing content in a repository](docs/dsl/files.md#publishing-content-in-a-repository) explains how to name and lay out a repository for it, and what keeps it free to share.

## Documents

* [FEATURES.md](FEATURES.md): the features, and the principles every feature is held to
* [DSL.md](DSL.md): the game language
* [ENGINE.md](ENGINE.md): how a world runs, whatever the game
* [PAGE.md](PAGE.md): the page in the browser
* [SERVER.md](SERVER.md): running Charming, the command line, signing in and the API server
* [docs/API.md](docs/API.md): for programs that talk to a Charming server
* [docs/GLOSSARY.md](docs/GLOSSARY.md) and [docs/COOKBOOK.md](docs/COOKBOOK.md): the words Charming uses, and recipes for common rules
* [BACKLOG.md](BACKLOG.md): what is known and not yet done

## Working on Charming

Charming is written in Rust, with a page of plain JavaScript and a WebAssembly build of the engine for the browser. [AGENTS.md](AGENTS.md) holds the rules for every change, for people and AI tools alike. The most important: game results are exactly the same on every computer and every replay, and nothing about a particular game goes into the engine. [docs/DEVELOPERS.md](docs/DEVELOPERS.md) explains how to build, test and check a change, and [CONTRIBUTING.md](CONTRIBUTING.md) how to report a bug, make a pull request, and the licence of what you contribute.

## Licences

* The code and the documents are under the [MIT licence](LICENSE-MIT)
* The game content in `content/` and `web-tests/content/`, and the game language's specification in DSL.md, are under [Creative Commons Attribution 4.0](LICENSE-CC-BY)
* The tile sets in `content/tilesets/` are dedicated to the public domain under [CC0 1.0](LICENSE-CC0)
* The screenshots in `docs/images/` show Pipsqueak, and are under [Creative Commons Attribution 4.0](LICENSE-CC-BY) like it
* Code by others in `crates/charming-rpg-server/web/vendor/` keeps its own licence, as its README says

Pipsqueak is adapted from another game's reference document, under CC BY 4.0, and its [LICENCE.md](content/systems/pipsqueak/LICENCE.md) gives the attribution. Charming and the games published for it are independent work: no publisher has endorsed them.
