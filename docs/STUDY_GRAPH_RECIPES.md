# A study: the graph and recipes together

Date: 2026-12-20. Tree read: trunk. Nothing was built. The costs are estimates from reading the code, in days of one person's work, and are said to be so. Where a command was run, it says which.

The question, asked by the user on 2026-12-11 (priority 11 of Shipping the MVP in BACKLOG.md): where could the graph (the Graph tab, `charming-rpg graph`, step 12 of MVP44.md; see D. The graph there, and The graph and the Editor in docs/page/gm-screen.md) and recipes (docs/dsl/recipes.md, and Recipes in the workshop in docs/page/gm-screen.md) work together, so that a designer understands how a game system works? Each explains half alone. A recipe says what a GM may make, in the game's own words, and writes the blocks, but not what those blocks then do. The graph shows what each block reads, changes and sets off, but starts from blocks, whose names a GM new to the language does not know.

## Summary

* **The two meet at one place that already exists**: what a recipe makes names things the graph has nodes for. A fifth edition game's `trap` recipe makes an `entity` of type `trap`, whose attributes are nodes (`attribute:trap.DC` and 23 more nodes with "trap" in them), and Duel's makes a `trigger` which emits the event `trap_sprung`, a node with a rule which hears it. Nothing needs to be added to the language to find them: the blocks a recipe makes are already loaded, with stand-ins, by `charming-rpg check`
* **The graph has no node for what a recipe writes into a scenario.** It is built from the game system and a scenario's encounters alone (`build_encounters`, `crates/charming-rpg-dsl/src/graph/build.rs`). A map's `trigger` and an entity of the scenario are not nodes, and a trigger's `emit` draws no wire. Run on Duel's Flagstone scenario, `charming-rpg graph ... --focus event:trap_sprung` shows the rule which hears the event and nothing which sends it, though the scenario's `tripwire` trigger does. So "the recipe's blocks in the graph" (question 1) and "folded as the recipe's" (question 2) both need that gap closed first, and it is worth closing for the graph's own sake
* **A block does not say which recipe wrote it.** A recipe's blocks are "ordinary blocks, which read as if typed" (docs/dsl/recipes.md), and `MadeBlock` carries a kind, a key, the map it is in, and text. So question 2 needs either a mark written into the blocks (a language and shapes change, in step with the loader) or a guess from what the blocks look like
* **Neither the graph nor recipes are in the browser's module.** `crates/charming-rpg-wasm/src/` has no graph or recipe code: both are the server's (`GET .../graph` and `GET .../recipes`). So no question here costs the module, or its size budget, anything
* **Cheapest and most useful: question 3 in its small form.** On a recipe, **What it does in this game**: the graph drawn round the nodes the recipe's blocks touch, one wire each way, from the game system alone, with no design. It needs no language change, one server answer and one button, and it is the answer to "what does a trap do here?" which a GM new to the language can ask before any scenario is written. At one wire each way a fifth edition game's trap is 37 nodes, which reads; at two it is 271, which does not
* **Recommendation**: bring question 3 (small) into priority 11 if the user agrees; make "triggers and a scenario's entities in the graph" its own item after shipping, a graph gap whether or not recipes come into it; and leave 1, 2, 4 and 5 until after shipping, in that order of value. See Options and Recommendation

## What a recipe is, and what the graph is, as they are

### A recipe

* **Declared by a game system** in `recipe` blocks (a game system published apart: trap, locked door, door and key, door and carried key, door, someone, way on; `web-tests/content/systems/duel/recipes.charmrpg`: trap, way on, someone, gate; Pipsqueak's settlement, site room, faction and npc)
* **Loaded** by `crates/charming-rpg-dsl/src/load/recipes.rs` into `RecipeDef`s with their asks and `make` blocks, and checked with stand-ins by `charming-rpg check` (see Recipes in docs/dsl/recipes.md). That check already loads "what the recipe makes with the rest of the game", so the language has a way to see a recipe's blocks as part of a game, before any GM answers
* **Offered** by `recipe_offers` (`crates/charming-rpg-engine/src/game/recipes.rs`) and `GET /api/v1/designs/{id}/recipes`, and made by `POST .../recipes/{recipe}/made`, which answers with `MadeBlock`s (`crates/charming-rpg-dsl/src/recipe.rs`): text, never written. The page, `recipes.js` (796 lines), asks the questions, shows the blocks and writes them, in one change, into the design's file
* **Written as ordinary blocks.** Nothing in them says a recipe made them, so a recipe is a way of typing, and what a GM has afterwards is a scenario like any other

### The graph

* **Built in Rust** by `Graph::of(game)` (`crates/charming-rpg-dsl/src/graph/`, some 3,500 lines of Rust, and the page's `graph.js`, 1,496) from the loaded game: 17 kinds of node, the wires reads, changes, emits, hears, calls, grants, holds, offers, makes, starts, ends and more, each with `made_by`, the lines of content which wrote it
* **Asked questions** (`Question`, `Graph::answer`): around a node, up or down, a path, a roll's story, `own` (the design's own blocks and what is within some wires of them, via `Graph::within`), findings and states. It is never drawn whole
* **Run on a fifth edition game**, whole: 2,098 nodes and 6,212 wires (`charming-rpg graph a game system published apart --format json`, 2.6 seconds, debug build, for loading and drawing). Of those, 37 have "trap" or "door" in their id
* **An entity type is not a node.** Its attributes are (`attribute:trap.DC`), so `--focus trap` fails with "nothing in the game is called `trap`". A designer who wants "a trap" has to know to ask for `event:trap_sprung` or `rule:trap_found`, which is the problem the user named

### What the two show of a trap, in a fifth edition game

Run with `charming-rpg graph a game system published apart`:

| Ask | Answer |
|---|---|
| `--focus event:trap_sprung --steps 2` | 5 nodes: the event, `rule trap_sprung`, the procedures `deal` and `save` it calls, and the status `prone` it starts. This is what a trap does when it goes off, in the game's own words. It reads well |
| `--focus rule:trap_found --steps 1` | 6 nodes: the attributes `trap.FIND_DC`, `FIND_SKILL`, `FOUND`, the event `searched_for_traps`, the function `actor_of`, and the rule, which changes `FOUND`. How a trap is found |
| `--focus action:disarm_trap --steps 2` | about 35 nodes, with `check`, `d20_with` and every roll modifier which can touch a check. Too wide: this is the generic d20 machinery, which every action reaches |
| All 24 nodes with "trap" in the id, plus one wire | 37 nodes |
| The same, plus two wires | 271 nodes: the shared checks swamp the picture |

So the graph answers "what does a trap do?" well at one wire, and badly at two, for any recipe whose blocks reach the game's shared rolls. A recipe's way in must be held to one wire from what it names, or to the kinds of node a designer wants (events, rules, statuses, attributes), as `--hide` already allows.

### What a recipe's blocks name, in the two kinds of recipe

* **Makes an entity of a game type** (a fifth edition game's `trap`, `locked_door`, `door`, `someone`; Pipsqueak's `settlement`). The game system's rules for it hang on the type's attributes, as the table above shows, so the way into the graph is the type's attributes, and what hears or reads them. The recipe's `make "entity" { type = trap }` says the type
* **Makes a trigger or a region** (Duel's `trap`, `way_on`, `gate`). The effects are in the trigger, and the game's rules are reached through what it emits, `event = trap_sprung`, or the action or status it names. The recipe's `effect "emit"` says the event. The graph does not draw triggers, as above, so the way in has to be the event

Both are found by reading the recipe's own `make` blocks, which the loader has already read. Neither needs a new word in the language.

## The questions

### 1. A recipe's blocks in the graph before they are written

**What it asks:** "A trap" shown as the nodes it would add and the wires to the game's own rules, before the GM has made it.

**Cost:**
* **The language:** none for the question. A graph of a recipe's blocks is a graph of the game with those blocks in it, and `charming-rpg check` already loads exactly that (the stand-in answers; see Recipes in docs/dsl/recipes.md). The graph's builder needs a change (below), the language does not
* **The server:** the larger part, and two parts. First, **the graph must draw triggers, and a scenario's entities, as nodes**: today a map's `trigger` is not one (`TriggerDef` in `crates/charming-rpg-dsl/src/model/maps.rs` is not read by `crates/charming-rpg-dsl/src/graph/build.rs`), so a trigger's `emit` has no wire and Duel's `tripwire` is invisible, even as written. That is a new kind of node, its wires (emits, reads, starts) and its place on the layout, about 3 to 5 days with tests. Second, **an answer for a recipe**: load the design with the made blocks in memory (as the guide's and encounter builder's worlds are made in memory, and as `check` loads stand-ins), build the graph, and mark the added nodes `new`. About 2 to 3 days. The answers change as the GM answers, so the page asks again after the 350 ms the dialog already waits
* **The page:** the dialog already shows "The blocks, as they will be written", folded. A graph beside it is the Graph's own component (`GraphView`, `graph.js`) drawn small, with `new` nodes marked. About 2 days, and a layout for a dialog at 1366 by 768, which the recipe dialog already holds to (`web-tests/tests/recipes.spec.js` measures each of Duel's)
* **The module:** none
* **Total:** about 7 to 10 days, of which the triggers are half

**What a GM new to the language gains:** the most of the five, once the dialog is open: "a trap" with its save, its damage and the rules which hear it, drawn as it is made, so the GM sees what answering "DC 15" will do. But the dialog already carries a dozen questions and a map to pick on, at 1366 by 768. A graph beside them competes for the screen. And most of what it would show, at one wire, is the same each time (the rule and its procedures), and changes with the answers only in the numbers. A fixed picture in the Editor's help would say it as well.

**The feature freeze:** it is a new feature and a new kind of node, a graph change as well as a recipe one. It does not fit before shipping. The triggers part is a gap in the graph, and is the one piece with a case alone (see Options).

### 2. The graph knowing where a block came from

**What it asks:** blocks a recipe wrote drawn and named as that recipe's, "A trap: the pit in the hall", folded as one thing, opening to its blocks.

**Cost:**
* **The language:** a recipe's blocks carry no mark of origin. So it is either a **mark** (an attribute or a comment line written into each made block, e.g. `from = recipe.trap`, held by the shapes of every kind a recipe can make: trigger, region, entity, map, encounter and ending; in step with DSL.md, the loader and the shapes, as Changing the language in docs/DEVELOPERS.md says), or **no mark** and a guess from the blocks. A guess is the "one false wire and a designer stops trusting it" the graph is built to avoid (MVP44.md, D). A mark is a language change which a scenario written by hand would also have to take or ignore, and it makes a hand-edited block "the recipe's" after the GM changes it, which is false. A comment is lost by the formatter's rules or kept as noise. About 3 to 4 days for a mark, with a decision on what a changed block is
* **The server:** a node grouped by mark, `Graph::folded` already folds blocks made from a table (`made_from`), and a recipe's group is the same shape. About 2 days
* **The page:** a folded node and its opening, which the graph does already for tables; and the recipe's label as its name. About 1 to 2 days
* **The module:** none
* **Total:** about 6 to 8 days, and it needs the triggers of question 1 to be nodes at all

**What a GM new to the language gains:** a scenario read by what the GM did, not by what the language calls it: "the pit in the hall" rather than `trigger:pit`, `region:pit_hall` and `entity:pit`. This is real, but it is a view of one's own scenario, not of how the game system works. A GM who made the trap with the recipe already knows what it is called; the GM who did not make it (a scenario read, a library design) is the one who gains, and the blocks' own names and labels already say what the trigger is (`label = ask.name`).

**The feature freeze:** a language change. Parked MVP 36 (the language's shape) is the nearest home. Pre-beta language changes are welcome (the feature-freeze note says so), but this one is for a view, not a game. After shipping.

### 3. Recipes as ways into the graph

**What it asks:** each recipe a way in, answering "what does a trap do in this game?" from the game system's content, with no design.

**Cost:**
* **The language:** none. The recipe's `make` blocks say what to start from: the `type` of a `make "entity"`; the `event` of an `emit` effect, and the `status`, `action` or `procedure` a made effect names. These are read from the loaded `RecipeDef`, as `check` reads them
* **The server:** a list of node ids for each recipe, worked out from its `make` blocks and put in `GET .../recipes` as, say, `shows` (an API change, with a Versions line in docs/API.md); the graph's `Graph::within(ids, steps)` already draws what is within some wires of a set of nodes (it is what `own=true` uses), so the answer is a question the graph already answers. For a type, the ids are its attributes, `attribute:<type>.*`, which `Graph` can find by type; this wants one small helper, "the nodes of an entity type". The wires are held to one step. About 2 to 3 days with tests
* **The page:** a button in the recipe's dialog, and on its row in the guide's cast and challenges steps and the new block line's **Recipes**, **What it does in this game**, which opens the Graph tab at those nodes, as Why? opens it at a field's (`Show it in the graph`; see The graph and the Editor in docs/page/gm-screen.md). That route exists; the new part is the button and the focus of several nodes. About 1 to 2 days, with a page test in the style of `editor-graph.spec.js`
* **The module:** none
* **Total:** about 3 to 5 days

**What a GM new to the language gains:** an answer to the question a designer has before writing anything, in the game's own words and without knowing a block's name: "a trap" is a save, damage, a status it starts, and a rule to find it and one to disarm it. The names on the cards are the game's (`rule trap_found`, `status prone`), so the GM learns the game's words at the moment they matter. It works from the game system alone, so a new design with no scenario has it. It works from every place which offers a recipe. It is the only question here which needs no design at all.

**What it does not do:** it is the game's picture, not the scenario's. It shows a trap, not "the pit in the hall"; and a recipe which makes only a trigger writes events the graph does draw as heard but, until triggers are nodes, not as sent by the scenario's own blocks. The way in is from the event, which is enough for "what does a trap do".

**The feature freeze:** a small new way in, no new kind of node and no language change, for a priority (11) whose own words are "the graph and the blocks, found and read by a GM". It is the one answer here which a GM feels at the table of design. It is the nearest to the freeze's rule ("a finding comes into Should ship only by naming the numbered priority it belongs to") and it is held in priority 11 only if the user agrees.

### 4. The graph offering recipes

**What it asks:** on a node, the recipes which make another of its kind or something wired to it, e.g. on a door, **A locked door**.

**Cost:**
* **The language:** none
* **The server:** the reverse of question 3: for a node, the recipes whose `shows` list it holds (or the type its attribute belongs to). Once question 3's list is there, it is a lookup. The graph's node carries a kind and an id; for an attribute `door.LOCKED`, the type is `door`, and the recipes which `make` that type are found. About 1 to 2 days, after 3
* **The page:** the node's panel (it has **Open** and **Open in the Editor** now) gets a line, "Made by: A door, A locked door, A door and its key", each opening the recipe dialog, which needs a design open (a recipe writes into one). In the scenario's graph on the first screen, with no design, it is not offered. About 2 days
* **The module:** none
* **Total:** about 3 to 4 days, after question 3

**What a GM new to the language gains:** from reading a rule to making what it is for. A door's `LOCKED` attribute leads to **A locked door**, so a GM who found the lock by reading the graph can make one. It is a way from understanding to doing. The reverse of 3 is the same list, so little new is learned, and the node most likely to be reached (a rule, an action) has no recipe at all: only a type's attributes and some events do. It is a convenience, not a way in.

**The feature freeze:** a new way to start a recipe from a second place. After shipping, and it comes after 3.

### 5. Explaining the game system

**What it asks:** whether recipes and the graph could be the designer's tour of a game system, kind by kind, in place of reading its files.

**Cost:**
* **The language:** none for a tour made of the game's recipes. A tour of what a game system *has* which no recipe covers (its conditions, its spells, its classes) needs the game to say it, which today only the files do. A `recipe` is about a feature a GM *makes*, so a game with seven recipes (a fifth edition game) tours seven things of the several hundred in it
* **The server and the page:** a list of the game's recipes, each with its question 3 button, under a name such as **What this game can make**, in the Editor or the guide. This is the recipes' list (which exists, in `GET .../recipes`) and question 3, with a heading. About 1 to 2 days after 3. A tour of the rest is a different, larger design: the Editor's kinds (`GET .../kinds`) are already a catalogue, kind by kind, of what a design may add, with the graph's **Around it** on each entry (see The graph and the Editor), so a GM can walk the game by kind there now
* **The module:** none

**What a GM new to the language gains:** a short tour of the things a table asks for most, a trap, a door, a person, a way on, each with what it does. Not a tour of the game system: a fifth edition game's recipes do not say what an attack, a rest or a spell slot is, and they should not. The graph's own findings (a rule which nothing hears) and the Editor's Why? already serve a designer who reads the game, as the study of the block editor found for the blocks.

**The feature freeze:** it is question 3 with a heading, and has the same fit as 3. A fuller tour is after shipping, and it is a design, not an item.

## Options

* **A. Nothing now.** Leave the study as the answer. Cost: none. The GM new to the language keeps asking "what does a trap do?" of a graph whose entry is a block's name. Priority 11's graph half is then closed by what is built
* **B. Question 3 only, in priority 11** (about 3 to 5 days). What a GM new to the language gets: **What it does in this game** on each recipe, from the game system alone. The graph's and recipes' two halves meet where they already touch, with no language change and no new node
* **C. B, and the graph drawing triggers** (about 7 to 10 days). The scenario's own triggers become nodes, so a tripwire shows as the sender of `trap_sprung` and the graph's findings stop missing what a map's triggers send. This is the larger part of question 1, and the part which is a gap in the graph itself, whatever recipes do. It is a new kind of node, and so a new feature under the freeze
* **D. Everything (1 to 5)** (about 20 to 30 days). The whole of the user's proposal. It includes a language change (question 2's mark), and it is not small by the brief's own measure

## Recommendation

**Option B for priority 11, if the user agrees, and the triggers as a named item after shipping.**

* **Into priority 11** (the graph found and read by a GM): question 3, small: each recipe offers **What it does in this game**, opening the Graph at the nodes its blocks name, one wire each way, from the game system alone. About 3 to 5 days. It needs a `shows` list in `GET .../recipes` (a Versions line in docs/API.md), the button in the dialog and the guide's steps, and a page test which fails without it. It is the one question whose answer a GM new to the language feels, needs no language change, needs no node the graph lacks, and does not depend on the others
* **Into priority 12** (the workshop for a GM new to it): nothing of its own. Its gains are in 3, and 12's "one visual language" is not helped by a graph in the recipe's dialog, which is question 1 and costs the dialog's screen
* **After shipping**, each under the graph's or recipes' own heading in BACKLOG.md, in this order of value:
  1. **A scenario's triggers and entities in the graph** (the larger half of question 1): a gap which the study found by running Duel's Flagstone, a `tripwire` which emits `trap_sprung` and is not wired to it. It stands without recipes, and the findings ("an event emitted which nothing hears") are wrong about it until it is built. About 3 to 5 days
  2. **A recipe's blocks in the graph before they are written** (question 1, once triggers are nodes): about 4 to 5 days more
  3. **Offering recipes on a node** (question 4) and **the game's recipes as a list** (question 5): each 1 to 2 days after the first
  4. **A recipe's blocks named as the recipe's** (question 2): a language change, to be decided with MVP 36's shape of the language, and not before the others show a GM wants it. The mark has a hard question (what a hand-edited block is), which the user should decide
* **What this study does not recommend:** a guess at a block's recipe from its shape, a tour of a game system by recipes alone, or a picture of a recipe in its dialog before triggers are nodes

**The decision for the user:** whether question 3 comes into priority 11. If it does not, the study closes the item, and the remaining questions go under After shipping as above.

**Language limits** (docs/dsl/language-rules.md): nothing recommended for priority 11 changes the language. Question 2's mark would, and is held for the decision above.

**The table** (Principles at the Table in docs/features/principles.md): B gives a GM what matters at a glance and the game's own words ("never leaves Charming to look something up"); it adds no value a GM is asked for. It touches no player's screen.

## What was read

* **The ask:** BACKLOG.md, The graph and recipes together: a study, and priorities 11 and 12 of Shipping the MVP
* **The graph:** D. The graph in MVP44.md; `crates/charming-rpg-dsl/src/graph/` (`mod.rs`, `build.rs`, `findings.rs`; `NodeKind`, `WireKind`, `Graph::of`, `answer`, `within`, `folded`, `touching`, `written`); `crates/charming-rpg-server/web/graph.js`; A scenario's graph and A design's graph in docs/API.md; The graph and the Editor in docs/page/gm-screen.md
* **Recipes:** docs/dsl/recipes.md; `crates/charming-rpg-dsl/src/recipe.rs` and `load/recipes.rs`; `crates/charming-rpg-engine/src/game/recipes.rs`; `crates/charming-rpg-server/web/recipes.js`; Recipes in the workshop in docs/page/gm-screen.md; The guide and recipes in docs/API.md
* **Content:** a fifth edition game's `recipes.charmrpg` (trap, locked door, door, someone, way on), its `toolbox.charmrpg` (`trap_sprung`, `trap_found`, `disarm_trap`, `make_trap_safe`, the `trap` entity type) and `doors.charmrpg`; Duel's `recipes.charmrpg` and the scenario `duel_flagstone`
* **The module:** `crates/charming-rpg-wasm/src/` (no graph and no recipe code in `creation.rs`, `maps.rs`, `workshop.rs` or `lib.rs`)
* **Run, on trunk's `charming-rpg` binary, which this change did not rebuild:** `charming-rpg graph a game system published apart` (whole: 2,098 nodes, 6,212 wires; and focused on `event:trap_sprung`, `rule:trap_found` and `action:disarm_trap`; a script counted the nodes within one and two wires of the 24 whose ids hold "trap"); `charming-rpg graph web-tests/content/systems/duel` with and without `duel_flagstone` (the tripwire's `emit` is not drawn); `charming-rpg graph a game system published apart --findings` (nothing about traps or doors)
* **The form:** the other studies in `docs/STUDY_*.md` (a summary first, the questions, a recommendation, what was read)
* **Not checked:** a recipe's dialog beside a graph at 1366 by 768 (nothing was built); the cost of a node for triggers on the layout in `graph/layout.rs`; Pipsqueak's recipes against the graph (read, not run); whether a design's graph, with `own=true`, would take `shows` as it is. The days are the author's estimates and have no measure behind them
