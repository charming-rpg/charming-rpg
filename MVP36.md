# Charming MVP 36 - The Language's Shape: Shorter Forms, Declared Limits, and What Content Builds by Hand

**Parked until after shipping**, at the feature freeze of 2026-12-10: what is built of it stays, and no more of it is built before the MVP ships but what a numbered priority under Shipping the MVP in BACKLOG.md names.

**Status: in progress.** Built a step at a time, in the order of Suggested order; Implementation Status says which steps are built. The decisions are taken, with the recommended option of each (see Decisions), and can be changed before their step is built.

Five game systems and a slice of a fifth edition game have been written in the language. Each found the same thing: where the language has no word for what a game says, content says it the long way, by convention, and the checker, Explain and the page cannot help with it. BACKLOG.md gathered these under the high risks, as each change to the language breaks content, which is cheapest before alpha:

* **Shorter forms.** A chain of `? :` six deep picks an ability's modifier by its name; steps by level are another chain; a rule cannot name a value it reads three times; twelve `create` effects deal twelve cards; four steps of a fifth edition game's creation repeat six `option` blocks each
* **Declared limits.** Kinetic Campus caps Cool by hand in four places and a rule; a GM's clock for the scene is an attribute of some entity; long messages sit inside the rules
* **Concepts built by hand.** A runner's phase is six booleans put back by one rule of 25 effects; `FOE` and `OPPONENT` are kept in step by hand; entities stand in for rows of data; regions are text
* **Shapes from one kind of game.** Initiative is one roll, fixed for the Encounter; an opposed roll is two rolls and a comparison; the first scenario has no event to set itself up
* **Many names for context.** `self`, `input`, `let`, `param`, `call`, `roll`, `this`, `each`, `trigger` and nine more

This MVP takes each in turn. It moves The shape of concepts, Shapes from one kind of game, Readability of the language, An attribute with a maximum, Clocks which belong to no character, External templates, and Writing the same thing many times (with Expressions in the fifth edition game slice) from BACKLOG.md.

# Goals

* **A. Shorter forms**, each only adding, so content written the long way keeps working: `let` in rules and functions, `switch`, `threshold`, `for i, e in`, lists of statuses and `counts_as`, `sort_by`, `min_by` and `max_by`, `clamp`, `first`, `has_ability`, `is_ready` and `dice`, `for_each` on a step's options and on an effect, a selector `in` a container, a scenario built from another, and `charming-rpg fmt` keeping a chain of `? :` flat
* **B. Declared limits**: an attribute's `max` and `min`; a `clock` which belongs to no character; text kept in files of its own and named, `text.<name>`
* **C. Concepts content builds by hand**: regions as references; Kinetic Campus's pairs kept by statuses with a source, and its rows of data as tables; Budgets, a declared pool with a maximum which refills; Phases, a declared state machine (Activation States, see STATES.md); and the Language limits check the documents of MVP 6.5 to 13 lack
* **D. Beyond d20**: an event as a world begins; opposed rolls; turns which are dealt or handed on rather than rolled once; DSL.md's concepts each shown in two games
* **E. The names for context**: each kept only where it earns its place

# Features

## A. Shorter forms

### `let` in rules and functions

```hcl
rule "patrol_steps" {
  on = engine.moved
  let {
    obstacle = obstacle_on(contents(self.map), trigger.region, self.PASSED)
  }
  when = let.obstacle != null
  ...
}

function "modifier_of" {
  param "score" {}
  let {
    half = floor((param.score - 10) / 2)
  }
  value = max(let.half, -5)
}
```

* A rule's `let` is read by its `when`, `message` and effects, with `self` and `trigger`. Each value may read those written before it. One the `when` reads, directly or through another, is worked out before the `when`; the rest only once it holds, so a value may read what the `when` checks first. Each is recorded on the Timeline under the rule, with what it read
* A function's `let` reads its parameters and the values before it. It is put into what reads it as the function is loaded, so a function is still one expression to the checker, Explain and the dependency graph. Values are set once (Language limits 2)

### `switch` and `threshold`

```hcl
switch(param.ability, { STR = param.who.STR_MOD, DEX = param.who.DEX_MOD }, 0)
threshold(param.level, 1, [5, 2], [11, 3], [17, 4])
```

* `switch(value, { case = result, ... }, fallback)` gives the result of the case equal to `value`, or `fallback`. **Only that branch is worked out**, so Explain says a Stealth bonus read DEX alone. A case is a name or text, compared with `value` as text, or a number written in quotes. Where `value` is an enum, `charming-rpg check` names the values with no case, and the fallback may then be left out
* `threshold(value, below, [from, result], ...)` gives `below` under the first step, and the result of the last step `value` reaches. `charming-rpg check` holds written steps in order

### `for i, e in`

`[for i, e in self.pack : "${i + 1}. ${e.name}"]`: HCL's own form, with `i` the place from 0. It is still a list, so Language limits 1 holds.

### Lists of statuses, and `counts_as`

* `has_any_status(e, [status.paralyzed, status.stunned])`, and `statuses(e, status.x)` giving only that status's instances
* A status's `counts_as = [incapacitated]`: `has_status(e, status.incapacitated)` is true of an entity with a status which counts as it, and Explain says which. SRD 5.2.1's paralyzed, stunned, unconscious and petrified each include Incapacitated, which a fifth edition game then says once

### `sort_by`, `min_by` and `max_by`

`min_by(foes_of(self), distance(self, each))`, with `each` the item, as a selector's `order_by` has it. Ties keep the list's order (see Ordering in docs/dsl/language-rules.md). `each` stays what Language limits 4 says: evaluated for many items, never a value.

### Smaller functions

`clamp(x, low, high)`; `first(list)`, `null` for an empty list; `has_ability(e, definition.x)` and `is_ready(e, definition.x)`; `dice(count, sides)`, notation built from numbers, which `charming-rpg check` holds to the declared dice where it can see them.

### `for_each` on options and on effects

* A step's `option` takes `for_each = ["STR", "DEX", ...]`, with `row.key` the name, as `attribute` does
* An effect takes `for_each = <list>`, run once for each item in order, with `each` the item: Kinetic Campus's `deal_deck` is one `create`, Wild Shape's three `learn`s one. Its arguments are worked out with the rest, in one moment (see When effect arguments are evaluated)

### A selector `in` a container

`in = self.hand` where `hand` is a container: what it holds, in place of `in = self` with `where = contains(self.hand, each)`.

### A scenario built from another

`extends = "campus_rivals"` in a `scenario` block: its blocks are the other scenario's, with its own added, and its own replacing one of the same kind and name. `campus_crowd` becomes its two runners.

### `charming-rpg fmt` and chains of `? :`

A chain of `? :` in the false branch is kept flat, one branch to a line, not a step deeper with each.

### A second sweep: what content still writes the long way

Taken from Shorter forms a sweep of the content found, in BACKLOG.md, on 2026-12-09: the forms there of low risk, each only adding, so content written the long way keeps working. Its others want designs of their own, and stay there.

* **`any`, `all`, `count` and `filter` with `each`**: `any(self.moves, is_a(each, definition.read_the_swell))` for `any([for m in self.moves : is_a(m, definition.read_the_swell)])`, which content writes some 43 times; `count(list, cond)` for `length([for ... if ...])`, and `count(list)` of a list of conditions, the trues, for the `cond ? 1 : 0` added up; `filter(list, cond)` for `[for x in list : x if cond]`. `each` is the item, as in `sort_by` (Language limits 4). `any` and `all` of one list keep their meaning
* **`union`, `without` and `flatten`**: `union(a, b)`, `a`'s items then `b`'s not in `a`, each once; `without(a, b)`, `a`'s items not in `b`; `flatten(list)`, a list of lists as one, in order. A fifth edition game's Resistances and Immunities join lists skipping repeats by hand, `[for r in X : r if !contains(BASE, r)]`, 8 times, and a worn item's condition immunities can be flattened
* **A cost's own words**: an attribute's `unpaid`, a template read on the entity, said in place of "Spell slots: needs 1, has 0" when a cost of it cannot be paid. A fifth edition game's "has spent a spell slot on a spell this turn, and can spend only one.", written 61 times in a `require` beside each cost of `SLOT_SPELL_LEFT`, is said once, where a `require` says no more than the cost
* **A refill on a recovery**: an attribute's `refill { recovery = [long_rest] }`, beside or in place of `on`, fills it again as that recovery applies to its entity, to its `to`, or else its `max`, or else its default; `by` moves it only that far back, for one back on a Short Rest. The 22 counters a fifth edition game's `long_rest` and `short_rest` put back one line each (`features.charmrpg`) say it beside the attribute, so a counter added is not left out
* **An event heard as several**: `event "each_turn" { on = [engine.turn_started, engine.encounter_ended, round_passes] }` is sent wherever any of those is, with their `trigger`, so a rule or a `refill` says `on = [each_turn]`; a fifth edition game's 17 refills "each turn, and each round outside turns" (`creatures.charmrpg`) name it

Not taken: `[a, b if cond]`, an item kept only when something holds, is not HCL, and the language is HCL (see docs/REVIEW_LANGUAGE.md), so editors, the formatter and the workshop's text would each need it taught; `compact([a, cond ? b : null])` says it.

## B. Declared limits

### An attribute's `max` and `min`

```hcl
attribute "COOL" {
  type = number
  max  = self.MAX_COOL
  min  = 0
}
```

* Read on the entity, as a derived value is. Every `set`, `change` and bonus is held to them; the Timeline and Explain say so: "Cool 12, held at its maximum, 10"
* The page draws a bar or a track from them without being told the limit again

### A clock

```hcl
clock "alarm" {
  label    = "The alarm"
  segments = 6
  visible  = true
}
```

* A clock belongs to no character: a GM's progress track for the scene. It is read as `clock.alarm`, the segments filled, and changed by `set` and `change` with `attribute = clock.alarm`, held to its segments. A rule `on = engine.clock_filled` hears one fill
* The page shows the scene's clocks beside the turn order, to the GM, and to the players it is `visible` to

### Text in files

A game system's `text/` folder holds templates, one a file, named by the file: `message = text.throw_result`. A template is worked out where it is used, with that place's names, and `charming-rpg check` checks it there.

## C. Concepts content builds by hand

* **Regions as references**: `regions_at` gives regions, `trigger.region` is one, and an attribute can be `type = region`, so Kinetic Campus's `SPOT` is checked
* **Pairs kept by statuses**: Kinetic Campus's `QUARRY` first, then `FOE` and `OPPONENT`, `CAUGHT_BY` and `FLED_FROM`, as statuses with a source, so ending one ends both sides
* **Rows as tables**: Kinetic Campus's `offer`, `skill_pick`, `spot` and `in_group` entities as tables
* **Budgets**: a declared pool, with a maximum the page shows, a refill (each turn, each round, a rest), and the costs it pays, in place of `REACTIONS` refilled by hand and a fifth edition game's dozen once-a-turn flags
* **Phases**: a declared state machine, from Activation States (see STATES.md), in place of Kinetic Campus's six booleans put back by one rule
* **The Language limits check** in the documents of MVP 6.5, 7, 8, 9, 11, 12 and 13

## D. Beyond d20

* **An event as a world begins**, `engine.world_started`, so the first scenario sets itself up as a chapter does
* **Opposed rolls**: one roll against another's, both on the Timeline, with the outcome from the comparison, as a card-initiative game, an opposed-roll game and a percentile-roll game use
* **Turns dealt or handed on**: `turns` tried against a card-initiative game's cards dealt each round and a turn handed to whoever the last chose, as well as one roll fixed for the Encounter
* **Two games for each concept** in DSL.md's examples

## E. The names for context

Each of the eighteen names is kept only where it says something the others cannot. `this` and `each` are the first to compare.

# Language limits check

1. **Everything finishes**: `for_each` on an effect goes over a list worked out once; `switch`, `threshold`, `sort_by`, `count`, `filter` and the rest are over written cases or a list. Nothing repeats without a list; an event heard as several names events, never itself
2. **Values are set once**: `let` in rules and functions is set once
3. **The engine owns the effects**: `for_each` runs an effect kind the engine has; a clock is changed by `set` and `change`
4. **No functions as values**: `each` in `sort_by`, `min_by`, `max_by`, `any`, `all`, `count`, `filter` and on an effect is the item, as in a selector, never a value
5. **The engine owns order**: an effect's items in list order; ties in `sort_by` in list order
6. **Everything can be analysed**: every case of `switch` and step of `threshold` is written; a template in a file is checked where it is used; a scenario built from another is checked whole
7. **Concepts keep their shape**: a clock, a budget and a phase each get a declared form, not an attribute by convention, which is why they are here; so do a cost's words and a refill on a recovery, on the attribute, and an event heard as several, on the event

# Decisions

1. **`switch`'s cases**: (a) an object of cases, `{ STR = ... }`, compared as text; (b) pairs, `["STR", ...]`. **(a)**: it reads as a table, and HCL writes it
2. **Only the branch taken is worked out** in `switch`, `threshold` and `? :`, so Explain reads only what decided the value. Recommended, as an object indexed by the key already works out every value
3. **`each` in `sort_by`, `min_by`, `max_by` and on an effect**: (a) allow it, as a selector's `order_by` does; (b) named selectors only. **(a)**: it is the same `each`, and Language limits 4 already names it
4. **An attribute's `max` and `min` on a write**: (a) the value is held to them, and the Timeline says so; (b) a write past them is refused. **(a)**: a game which caps by hand caps the same way
5. **A clock**: (a) a declared block of the scenario or game system, read as `clock.<name>`; (b) an attribute with a `max` on an entity for the scene. **(a)**: limit 7, as it belongs to no character and the page shows it for the scene
6. **A scenario built from another**: (a) `extends` with replacing by kind and name; (b) shared files. **(a)**, as a game system's theme extends another
7. **Breaking changes** (regions as references, Kinetic Campus's pairs and rows, Budgets, Phases, names for context) change content and its transcripts in the same step, with no aliases (pre-alpha)
8. **`any` and `all` with `each`**: (a) a second argument, so one name has two forms; (b) new names, `any_of`. **(a)**: `min_by` and `sort_by` already read `each` in their second, and the one name is what a GM looks for
9. **A cost's own words**: (a) on the attribute, `unpaid`; (b) on each cost. **(a)**: the sentence is the attribute's, as a cost is of it, and said once
10. **A refill on a recovery, and the recovery's own `refill`**: an attribute's refill goes first, then the recovery's block, so a recovery still sets what it names, `HP` after `HP_LOST`. A refill with `by` moves a number towards its target by at most `by`, and a list or a flag all the way
11. **An event heard as several**: (a) an `event`'s `on`, a list of events it is sent with; (b) a named list, `events.each_turn`. **(a)**: an event is already declared, read in `on` as any is, and needs no new kind of block. An event in its own `on`, or two in each other's, is refused by `charming-rpg check`

# Excluded

* Reading an attribute by a name worked out in play (breaks Language limits 6)
* Random tables as a function: expressions never roll (see What Tables left out in BACKLOG.md)
* Editing a game by moving nodes (see The graph in MVP44.md)

# Risk

* **Budgets and Phases** are each the size of an MVP of their own, and change how content counts uses and moves between states. They come late in the order, after the smaller forms show what they must hold
* **Regions, pairs and rows** change Kinetic Campus and its transcripts
* **`counts_as`** changes what `has_status` answers, so a rule asking for Incapacitated hears a Paralyzed creature too, as SRD 5.2.1 means

# Suggested order

1. `let` in rules and functions
2. `switch` and `threshold`, working out only the branch taken
3. `for i, e in`, `clamp`, `first`, `has_ability`, `is_ready`, `dice`
4. `has_any_status`, `statuses(e, status.x)`, `counts_as`
5. `sort_by`, `min_by`, `max_by`
6. `for_each` on options and on effects; a selector `in` a container
7. `charming-rpg fmt` keeping chains flat
8. An attribute's `max` and `min`
9. `engine.world_started`
10. Regions as references
11. Kinetic Campus's rows as tables, and its pairs as statuses
12. Text in files
13. A scenario built from another
14. Opposed rolls
15. Clocks
16. Budgets
17. Turns dealt or handed on
18. The names for context
19. Phases
20. The documents: the Language limits checks, and two games for each concept
21. `any`, `all`, `count` and `filter` with `each`; `union`, `without` and `flatten`
22. A cost's own words
23. A refill on a recovery
24. An event heard as several

# Definition of Done

* Each step has its tests, fails without its change, and is in DSL.md
* Content uses each form where it was written the long way: a fifth edition game, Kinetic Campus and the rest
* `charming-rpg check` holds each to its shape

# Implementation Status

* **Step 24, an event heard as several: built.** An `event`'s `on` (`EventDef::on`), read by `GameDefinition::heard_as` and `heard_with`; `TickRun::process` sends the events heard as one straight after it, once for each sending, with its target, arguments and cause, and `reaches_everyone` and `sent_by_no_one` follow the events they are heard with. `charming-rpg check` refuses an event heard with itself, through others too. A fifth edition game's `event "each_turn"` is named by its 17 refills, and the comment above each is gone. Not recorded: a heard event has no entry of its own, as the one it is heard with is on the Timeline already
* **Step 23, a refill on a recovery: built.** A `refill`'s `recovery` and `by` (`RefillDef`), worked by `TickRun::recover` before the recovery's own `refill`, each change recorded caused by the recovery; `by` moves a number only that far, on an event too (`refill_value`). 22 of the counters a fifth edition game's `long_rest` and `short_rest` put back one line each say it on their attribute, in `creatures.charmrpg`. Left in a recovery's block: Rages and Wild Shape's long rest (a short rest gives one back, `by = 1`, but one `by` serves both rests), and the lines of a short rest which read what the character has
* **Step 22, a cost's own words: built.** An attribute's `unpaid` (`AttributeDef::unpaid`), a template read on the entity which pays and said, by `ability_unmet`, in place of "<Label>: needs N, has M" wherever that message goes (listed unavailable, refused, the API's reason); a list's cost uses the list's. It reads `self` only: not the amount needed or had, which would add `cost.needs` and `cost.has` as names for one message, and the words are the attribute's. `charming-rpg check` holds it to text on an attribute (a `derived` has none). A fifth edition game's `SLOT_SPELL_LEFT` says it, and 38 of the 61 `require`s which said it beside a cost of it are gone, 37 whose condition is exactly what the cost refuses and one for a reaction's spell (`row.CASTING == "reaction" ? 0 : 1`); 23 stay, as their condition lets a spell by `initiate_ready`, which the cost does not know. When two things fail at once a refusal may now name the cost's words later than a `require`'s, as requires are read before costs. Layout 30
* **Step 21, list forms: built.** `any`, `all` and `count` take a condition as a second argument, read for each item as `each` (`Eval::each_condition` in the engine, `Checker::each_condition` in the checker, which holds it to true or false and gives `each` the item's shape); `count(list)` counts a list of conditions; `filter(list, cond)` keeps the items it holds for, with the shape `[for i in list : i if is_a(i, entity_type.x)]` had; `union`, `without` and `flatten` are pure and in `list_call`. `flatten` refuses an item which is not a list, in play, and in `charming-rpg check` where the list is written out or an item's shape is known to be a number, text, true or false, point or entity; `null` is not skipped, `compact` first. `union` drops repeats in `a` too, so it was not put where `concat(a, filter(b, !contains(a, each)))` kept them: a fifth edition game's seven are `without(b, a)`, which is identical. No name was taken: no content function or attribute was called `count`, `filter`, `union`, `without` or `flatten`. Content: 229 rewrites in 44 files of `content/`, a game system published apart and `web-tests/content/`, 46 `any`, 8 `all`, 28 `count`, 140 `filter`, 7 `without`; none found of `c ? 1 : 0` added up, and the long form left where its body is not the bare item, or it reads an index or `each`. Tests: `the_list_forms_read_each_item_and_join_lists` (`shorter_forms.rs`) and `crates/charming-rpg-dsl/tests/list_forms.rs`
* **Step 20, the documents: built in part.** The Language limits check was written for MVP 6.5, 7, 8, 9, 11, 12 and 13. Only MVP 8's remained, and it went into Chapters in docs/engine/worlds.md when its document was folded: the others went with their documents when the completed MVPs were folded into DSL.md, ENGINE.md, PAGE.md and SERVER.md, as a check of a finished MVP is its history. Showing each concept in two games in DSL.md's examples is left: a pass over DSL.md's examples, best done with the content a fifth edition game, Kinetic Campus and Vigil now give
* **Step 18, the names for context: built.** Each name was compared with the rest (see The names for context in docs/dsl/language-rules.md). `player` was `viewer` in views, and is gone: the 15 views of content say `subject = viewer`. `this` and `each` differ in kind, the thing a block defines and one item of many, and both stay; so does every other, each saying what no other does The module, measured in Docker after this step, is 435,387 bytes gzipped, within its limit of 440 KB.
* **Step 17, turns handed on: built.** `turns`'s `order = "handed_on"` (`TurnsDef::handed_on`); `Game::hand_on_turn` and `TurnCommand::HandOn`, which moves the slot handed to next and ends the turn; `{"kind": "end", "next": ...}` in the API, 1.75.0, and "Hand on..." on the page, for a player on their turn and the GM. Tryout has turns handed on, with `tryout_turns`, for the page's test. Rolling again each round, as a card-initiative game, was built in MVP 18; dealing Initiative from a real deck, without repeats, is left: a declared die of card faces with `rolled = "each_round"` stands in, repeats and all
* **Step 16, Budgets: built,** as a `refill` on an attribute, with its `max` (step 8) for the most a track shows (`RefillDef`, worked by `TickRun::refill_on` as an event is taken, before its rules). A budget needed no new block: an attribute which fills again on events is one. "Uugh!"'s `REACTIONS` and a fifth edition game's actions, movement, reactions, legendary actions and nine once-a-turn flags fill again by their `refill`; the three rules which put them back by hand are gone. Left: "which pays which" and tiers, as a slot of the level chosen (see Several inputs in docs/dsl/actions.md), which no game has needed beyond what costs pay today
* **Step 15, clocks: built.** A `clock` block (`ClockDef`), read as `clock.<name>` from `World::clocks`, and written by `set` and `change` as `Ref::Clock`, held to its segments (`TickRun::set_clock`), which sends `engine.clock_filled` as it fills; `ClockChanged` on the Timeline and in the Event Log for those who see it; `Edit::Clock` and `{"kind": "clock"}` for the GM; `clocks` in the summary, API 1.74.0. The page shows each in the banner, with a segment less and more for the GM. `duel_night` has a clock of the GM's, which the page's tests move
* **Step 14, opposed rolls: built.** A roll's `opposed_by` and `opposed_dice` (`RollDef`), made first by `TickRun::opposed_roll` as a roll of the opponent's against the roller, and kept on the record as `opposed` (`RollRecord::opposed`), read as `this.opposed`; the higher total succeeds with nothing else said. No content has a contest yet: SRD 5.2.1 settles grapples and hiding by saves and DCs
* **Step 12, text in files: built.** A `text` folder's `.txt` files are gathered with a game's (`hcl_files`), read as templates (`expr::template_from_file`), and put into each expression which names one as it is read (`Loader::put_in_texts`), so the checker and engine see it written in place. "Uugh!"'s Hit, Throw and Sneak messages, 230 to 340 characters each, are files
* **Step 11, Kinetic Campus's rows as tables, and a pair as a status: built.** Its In-Groups and skill picks are definitions made from tables, and `campus_rivals`'s twelve spots and nine offers entities made from tables, in place of 28 blocks alike; a table's column can be `region`. A patrol's `QUARRY` is the `chased` status it keeps on a runner, read back through `statuses_from(self, status.chased)`, and ended with `end_status`'s new `source`, so a chase ends with either side. The other pairs, `FOE` and `OPPONENT`, `CAUGHT_BY` and `FLED_FROM`, would move the same way; they are left to Kinetic Campus (see Kinetic Campus: what is left in BACKLOG.md), as `QUARRY` proves the form
* **Step 13, a scenario built from another: built** (before 11, so Kinetic Campus's tables are written once). `extends` is followed as a game's files are gathered (`based_on` in `load/mod.rs`), and the base's blocks give way to the scenario's own of the same kind and name before anything is read (`Loader::give_way`). `campus_crowd` is `campus_rivals` with two more runners: 221 lines where it was about 1,000
* **Step 10, regions as references: built.** `BlockKind::Region` and `AttrType::Region`; `region` among the roots an expression may name; `regions_at` and `trigger.region` give regions (`maps::regions_at`); `GameDefinition::region_names` for what the checker holds a reference to. Kinetic Campus's `SPOT`, `REGION`, `PICKUP` and `PASSED` are regions, `null` for none where `""` stood, and its scenarios write `region.roof_1`
* **Step 9, `engine.world_started`: built.** `WORLD_STARTED`, sent by the tick a chapter's event runs in (`TickRun::chapter_event`) for the first chapter; `build_world` marks it waiting where a rule hears it, so creating and restarting a world run it for an automatic GM, and the GM's "Run it" otherwise. Kinetic Campus's "Begin the run" stays an action, as the game has a break before each run
* **Step 8, an attribute's `max` and `min`: built.** `AttributeDef::max` and `min`, worked out by `Eval::limits` and `Eval::held`, guarded against a limit reading its own attribute through another. Reads are held after every bonus (`read_attribute`), but `base`, which reads what is stored; writes in `change_attribute`, which records `held_from` on `AttributeChanged`; Explain ends with a "Held to its most" part. A sheet's `track` and a token's `bar` take the attribute's `max` where they give none. The module, which works out sheets for drafts, holds what steps 1 to 8 added: it is 432,851 bytes gzipped in Docker, 2,851 over its limit of 430 KB, so **the limit is now 440 KB**. Kinetic Campus's Cool has `max = self.MAX_COOL`, and its three `min(self.MAX_COOL, ...)` and one in a patrol are gone; `cool_keeps_to_its_max` reads `base(self.COOL)`, as Cool which falls with its most stays fallen. Duel's tracks and bar keep their 5, as its Life goes above it: 5 is the scale they draw, not a limit
* **Step 7, `charming-rpg fmt` keeping chains flat: built.** A `(` which ends a line after `:`, inside another `(`, adds no indentation (`Scanner::open` in `scan.rs`), so a chain's branches line up one to a line under its first. Content in `content/` and a game system published apart is formatted again so
* **Step 6, `for_each` on options and on effects, and a selector `in` a container: built.** `option` joins the blocks which take a load-time `for_each` (`FOR_EACH_INSIDE` in `load/tables.rs`); an effect's is `EffectDef::for_each`, planned for each item in the engine's `effects/plan.rs`, and refused on a call. A selector's `in` takes a list as a container reads (`Eval::select`). A fifth edition game's four ability steps have one `option` each, over two small tables; Kinetic Campus deals its deck with one `create`, and its six selectors say `in = self.hand`; Wild Shape learns and forgets a beast's attacks with one effect each, all of them, not the first three
* **Step 5, `sort_by`, `min_by` and `max_by`: built.** Lazy built-ins in the engine's `eval/functions.rs`, keyed by `Eval::keyed` with the selector's `OrderKey`; `ordered_by` in the checker binds `each` to an item of the list. `min_by` and `max_by` may be `null`, for the warning of arithmetic on it. A fifth edition game's monsters attack, and walk towards, the nearest foe, not the first listed. SRD 5.2.1's Sleep has no ranking left to replace
* **Step 4, `has_any_status`, `statuses(e, status.x)` and `counts_as`: built.** `StatusDef::counts_as` and `GameDefinition::status_counts_as`, read by `has_status`, `has_any_status` and `statuses` in the engine's `eval/functions.rs`; the checker refuses a cycle (`counts_as_cycle` in `check/statuses.rs`). Explain does not yet say which status a `has_status` found it through. A fifth edition game's Paralyzed, Stunned, Unconscious and Petrified count as Incapacitated, and its `incapacitated`, `fails_save`, `is_crit` and four more use `has_any_status`
* **Step 3, `for i, e in`, `clamp`, `first`, `has_ability`, `is_ready` and `dice`: built.** `ExprKind::For`'s `index`; the functions in `builtins.rs`, the engine's `eval/functions.rs` and the checker's `functions.rs`. `first` is among what may be `null` for the warning of arithmetic on it. A fifth edition game uses each where it wrote it the long way: three `clamp`s, a `first`, `has_ability` and two `is_ready`s, and `dice` in six spell patterns. No content counted places with `index_of` in a `for`
* **Step 2, `switch` and `threshold`: built.** `Builtin::Switch` and `Builtin::Threshold`, worked out by `Eval::branch` in the engine's `eval/functions.rs`, which Explain's breakdown of terms and of `max` and `min` follows too (`provenance.rs`); checked by `switch` and `threshold` in the checker's `functions.rs`. `? :` already worked out only its branch. A fifth edition game's six chains by ability name are `switch`es, and SCENARIO_DESIGN.md says to use one to pick an attribute
* **Step 1, `let` in rules and functions: built.** `RuleDef::lets` and `rule_holds` in the engine's `tick.rs`, which works out first the values the `when` reads (`RuleDef::lets_before_when`), and the rest once it holds; a function's are put in as it is loaded (`with_lets_put_in` in `load/behaviour.rs`). Kinetic Campus's `reach_spot` and a fifth edition game's two monster rules use it. Tests: `crates/charming-rpg-engine/tests/shorter_forms.rs`
