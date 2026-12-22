# Ticks and passes

Part of [How a World Runs](../../ENGINE.md), which lists every section.

Everything that changes a world happens in a tick: an action, a unit of Game Time passing, a GM's edit or command, an answer. A tick runs in Passes until the world settles, and is then committed whole, or halted and rolled back whole.

## The tick

* One action submitted is one tick. So is each unit of Game Time which passes (see Time in docs/engine/time.md)
* An action's requirements are checked before it is accepted; one which is not listed, or is unavailable, is rejected with the reason, and recorded on the Timeline
* Within a tick, Passes run until no events remain, so the consequences of an action are settled in the tick it started, e.g. the Bonked watcher resolves in the same tick as the Throw
* Rules run in the order of their `priority`, then their file path and position in the file, so the order is always the same (see Rules and watchers in docs/dsl/rules.md)
* Watchers are edge triggered, and checked at the end of each Pass (see Rules and watchers in docs/dsl/rules.md)
* **The Pass limit** is 100 Passes for one tick. Going over halts the tick, and reports the rules involved
* Ordering is defined everywhere, so action numbers, transcripts and replays are the same on every run (see Ordering in docs/dsl/language-rules.md). The engine never iterates over unordered collections where the order can affect results or output
* **A tick runs on a copy of the world**, committed only if it completes, and the world before it is kept for undo. The copy shares every entity with the world it was made from, and an entity is copied only as the tick first changes it, so making the copy costs a pointer for each entity, not the entity: 18 µs for a fifth edition scenario's 161 entities, from 190 µs when each was copied whole (`fight_speed` in charming-rpg-storage). Sharing changes nothing a tick reads or writes, so the world, the Timeline and a replay are the same

## Recalculation

* Derived Attributes, and live names and descriptions, are worked out whenever they are read, so they are always up to date. They are not cached, and nothing is recalculated through a dependency graph in play
* The dependency graph is built when content is loaded, for finding cycles, which are load errors with the whole cycle (see Load-time Checks in docs/dsl/load-time-checks.md)
* A value is not kept, but a page is: what a seat or the GM asks for, a sheet, a form, the actions, a map or the turn order, is kept with what it read, and built again only once something it read has changed (see Pages kept). Within one page, an `Eval` works out each entity's layers once
* Caching values, with the attributes each read, can be added when speed needs it, without changing behaviour

## Pages kept

On a notice every seat asks for its page again, though most of a fight changes little that each can see. `Game` keeps each page it builds, `sheet_for`, `form_of`, `turn_forms`, `actions_for` and `map_for`, by all that was asked, and with it what building it read (`crates/charming-rpg-engine/src/game/pages.rs`). A page is given again, not built, while nothing it read has changed:

* **Not in the browser's modules**, which build a draft's or a preview's pages once each: there `kept_page` builds at once, and nothing is noted, so the keeping is left out of them (see Module budget in PAGE.md)
* **What a page read** is recorded as it is built (`crates/charming-rpg-engine/src/reads.rs`): each entity it looked up, the contents of each it looked in, such as an entity's statuses or abilities, and whole parts of the world, such as the turn order, the Timeline, the random generator or every entity, when it read them all. A question whose answer comes from a part read as a whole, whose turn it is and who is in an encounter, is noted with its answer, and asked again
* **Whether anything changed** is asked every time, by comparing the whole world with the one the pages were built from, which costs little, as an entity no tick has copied since is the same one. The Timeline growing is not enough to tell: a drawing on a map is table talk, changing the world with nothing on the Timeline, and a world kept only by its Timeline and tick once showed every seat's map as it was before a drawing, until something else happened
* **What changed** is worked out by comparing the world with the one the pages were built from, entity by entity, with the places each left and came to, and each status and ability with what it is on. A part not kept apart, such as the maps, the clocks or the seats, counts as changed if anything in it did
* **What is seen** is worked out from the whole world, so a page which read sight, as one on a map with fog does, is built again whenever anything changes. So is every page when the definitions change, as on a Content Layer, or when the GM stops a run
* **Built afresh, the same**: a debug build, which every test is, builds a kept page again each time it is given, and fails if the two differ. `crates/charming-rpg-engine/tests/pages.rs` plays every scenario in `content/` and three of `web-tests/content/` at random, by actions, turns, encounters, the GM's edits, statuses, undo and restart, and compares every page of every seat and the GM with the page built afresh after each step; a test of its own repository does the same through a fight in the crypt and a walk in a fifth edition scenario's fog
* At most 512 pages are kept, and the one asked for longest ago goes first

A server counts them by kind, from `Game::take_page_counts`, which says the pages of each kind built and kept since it was last asked, once each, as each request ends (see Traces, logs and metrics in docs/server/api-server.md).

In `fight_speed`, 150 refreshes of the five seats, with the GM's, build 875 pages and keep 1,390 (see Speed in docs/engine/maps.md).

## Errors while running

An error while the game runs (e.g. arithmetic on `null` without `default()`, or a `move` into a full slot):
* **In an action, rule or watcher**: the tick is halted and rolled back, the error is recorded on the Timeline, and it is shown to the GM, with the detail. A player is told only that the game's rules hit a problem and that the GM can see what it was, as the reason may name what they cannot see or quote the GM's rules
* **In a Derived Attribute**: views show `ERROR` for that attribute, and the error is recorded on the Timeline, once a tick for each different error. The TTY records them as it shows the view. The API server records them when something is next done, as reading a view changes nothing (see Reading changes nothing in docs/API.md): `Game::note_errors` keeps them, never stored, and `Game::record_noted` records those of the tick the world is still at, before the request does what it asks
* **In a part of a message, label or reason**: that part shows `ERROR`, the tick goes on, and the error is recorded on the Timeline after the message (see Text Templates in docs/dsl/text-templates.md)

An error about nothing (`null`) says in game terms why it is nothing (see Null in docs/dsl/language-rules.md).

`ERROR` is for what failed to work out, never for what is gone. An entity removed is named, wherever the Timeline or Explain names it (an entry's inputs, `potion=Potion of Healing`, its target and the Log), by its name as the Timeline kept it when it was removed (`EntityRemoved`), so it reads the same on every replay. One gone with no such record is "something no longer here".

## The budget of steps

Every unit of a tick's work takes from one budget of **steps**: 1,000,000 for every tick, in every world. When it is used up, the tick halts and is rolled back, as at the Pass limit. What makes a list or text costs its size, so the budget bounds memory too: a list cannot double in one step. It counts steps, never time, so a tick uses the same on every computer and in every replay. Content cannot read or change the count.

Without it, rules setting each other off through events could make a value grow without bound within the Pass limit. This rule doubles a list each Pass, and would reach 2¹⁰⁰ items before the Pass limit stopped it:

```hcl
rule "double" {
  on         = grow
  applies_to = heap
  effect "set" {
    attribute = self.ITEMS
    value     = concat(self.ITEMS, self.ITEMS)
  }
  effect "emit" {
    event  = grow
    target = self
  }
}
```

With the budget, it is halted after about 20 Passes, with a list of about 500,000 items, well before memory runs short.

* The count is kept for the thread running the tick, so no evaluator needs it passed in. A tick runs on one thread, and nothing outside a tick is counted. It is in `crates/charming-rpg-engine/src/budget.rs`, and `TickRun::end` in `game/tick.rs` halts a tick which used it up
* **Nothing counts outside a tick**: views, Explain, previews and drafts work out values from the world as it is, with no rules running, so their work is bounded by the content and the world
* There is no largest length for a stored list or text: the charge by size bounds what one tick can make, and a stored value is made by a tick

### What a step is

Each of these takes a step:

* An action, a command or a procedure starting, a rule running (once its `when` allows it), and a map trigger's effects running
* Each effect applied
* Each Pass
* Each expression worked out, at every level: `self.STR + 1` is three

What a value is made of costs as well:

* A function's result, a list written out (`[a, b]`), a `for`, and an operator's result cost their size: one step for each item of a list or field of an object, with what is inside them, and one for every 16 bytes of text
* A template costs one step for every 16 bytes of text it writes, in a message as anywhere else
* Reading an attribute or a name costs one step, whatever its size, as it makes nothing new

So `concat(self.ITEMS, self.ITEMS)` of 1,000 items costs about 2,000 steps.

### Sources

A step is charged to what is running: the innermost action, command, procedure, rule or trigger, or one of the engine's own checks after each Pass (`becomes` conditions, `until` conditions, sustained statuses and grants). Anything else, such as working out turns and settling an Encounter, is charged to the engine. Sources are for the report only; a step costs the same whatever it is charged to.

### When the budget is used up

The tick halts, and is rolled back, as for an error or the Pass limit: the Timeline keeps the first entry and a `Halted` entry, whose reason names the five sources which used most, most first:

```
the tick was halted as it used all of its 1000000 steps; most were used by: rule double (999977), engine (19), action start_growing (4)
```

* A tick which used up its budget is halted whatever else happened, so an error inside a message, which is shown as `ERROR` and does not stop a tick (see Null in docs/dsl/language-rules.md), still halts it
* **Work outside a tick has a budget too**: a view, a sheet, an explanation, a preview, the log and the list of actions work expressions out where no tick runs, so each evaluator starts with 250,000 steps (`SHOWN_BUDGET`), and what runs past them is an error, as any other, shown as `ERROR` where it is read with the reason, so a `visible` or label expression which runs away cannot hold up a request
* A tick stopped at a Prompt starts its count again when it is run again with the answer, as it reruns from the start
* The other limits stay, each saying more plainly what went wrong: 100 Passes, 100 walks, a depth of 10 for reactions, 1,000 entities made, and 100 for statuses nesting

### How much games use

The budget is far above what any game uses. Kinetic Campus's heaviest tick in the tests uses about 28,000 steps, about 24,000 of them `becomes` conditions and about 3,000 the engine's own; the other game systems use fewer. `a_run_stays_well_under_the_step_budget` in `crates/charming-rpg-engine/tests/kinetic_campus.rs` plays nine runs and fails if any tick uses more than a tenth of the budget, so a game coming near it is found in a test.
