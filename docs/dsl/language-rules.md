# Language Rules

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

These rules hold for every game system, so that later features can be added without changing the meaning of existing ones.

## Language limits

The DSL describes rules; it is not a general programming language such as Lua. Each feature is reasonable on its own, and a language grows into a programming language one reasonable feature at a time, so these limits are kept as the DSL grows. Each MVP document checks its new features against them (see The engine knows no game in AGENTS.md).

1. **Everything finishes.** No recursion, in functions or procedures, directly or indirectly. Loops only go over finite things: entities found by a selector, lists, and tables fixed at load time. Rules triggering each other are the one way to repeat without a list, and the Pass limit and the step budget stop them (see The budget of steps in docs/engine/ticks.md)
2. **Values are set once.** `let` values, parameters and results never change after they are worked out. There is no mutable local state, and an action or procedure never reads what it has itself just written (see When effect arguments are evaluated): all state is in the world, and changes only through effects
3. **The engine owns the effects.** Every change to the world is one of the engine's effect kinds (every kind in the Effects table, and those added later as general building blocks). Procedures only group them
4. **No functions as values.** Functions and procedures are called by name, and cannot be stored, passed or returned. `each`, in selectors, in a `reroll`'s `dice` condition, in the key of `sort_by`, `min_by` and `max_by`, and in the condition of `any`, `all`, `count` and `filter`, is the only expression evaluated for many entities, items or dice, and it is not a value either
5. **The engine owns control flow, time and order.** Content says what happens and when it applies; the engine decides when it runs, in a defined order (see Ordering)
6. **Everything can be analysed without running it.** What each expression reads can be found at load time, so the checker can check it, the dependency graph is complete, and the Timeline can record every value worked out
7. **Concepts keep their shape.** A language which grows by making things more general ends as a bag of properties and relationships: every concept an entity with attributes and links, and what they mean left to each game's conventions. Then the checker, Explain, previews and the page cannot help, because they know nothing of what the attributes mean, and each game invents its own structure. So a new concept gets a declared form the engine understands: named blocks, arguments with a fixed set of choices, and typed references. It is not modelled as an entity carrying attributes by convention, and is not given open-ended numbers where a fixed set of names will do (e.g. stages or priorities). Storing concepts alike inside the engine is fine; it is the language which keeps them apart

The test for limit 7: the engine, the checker and the page can answer the plain questions about a concept without knowing the game: what it is, where it came from, what it changes, how it ends, and whether it can be done now. The other side of it: a keyword is added only when the engine must understand something, to show, explain, preview, end or check it. What only one game needs is attributes and rules, so the language does not become a list of every game's rules. Nothing in the language comes from one game system. A concept common to several game systems may be part of it, as a building block or as shorter syntax for what could already be written, e.g. graded outcomes, or uses which come back each round.

`charming-rpg check` holds each concept to its shape, and refuses what its form does not declare, e.g. a status holding things, or being moved (see Statuses in docs/dsl/statuses.md).

A need which would break a limit is met by a general building block in the engine, as for anything else the DSL cannot express (see The engine knows no game in AGENTS.md). Only if that is not possible would a scripting escape hatch be considered: sandboxed, deterministic, and with its inputs and outputs recorded on the Timeline.

## Expressions are pure

Expressions never change the game world and never roll dice. A Derived Attribute always gives the same value for the same game state, which keeps recalculation pure and the Timeline complete. Rolls are `roll` blocks in actions and procedures, made once the action is chosen and read by later values and effects as `roll.<name>` (see Let values before and after rolls), so every roll is recorded on the Timeline with its seed.

## Actors and sources

In an action, `self` is always the entity taking the action. An action for an ability has the ability as `source` (see Abilities in docs/dsl/abilities.md), so existing actions keep their meaning. `source` is also where an instance came from, in a status's rules, its `ends_on` and `rolls_by` (see Statuses in docs/dsl/statuses.md), which is the same idea: not the actor, but what the thing came from.

## Modified values

Every attribute, stored or derived, has a base value and an effective value (the base value with all modifiers applied)

* Reading an attribute (e.g. `self.STR`) gives its effective value, since that is what almost every rule, requirement, Derived Attribute and view wants
* An attribute's **`max` and `min`** hold it, read on the entity, e.g. `max = self.MAX_COOL`: every `set`, `change`, cost or other write is held to them as it is made, and the Timeline keeps what was asked, and the Event Log says where it was held, "Runner's cool went from 4 to 6 (held at 6).". Its value is held to them as it is read, after every bonus and `final`, so Explain ends with "Held at its maximum". A limit cannot read the attribute it holds. A `track` or a token's `bar` showing it needs no `max` of its own (see MVP36.md)
* An attribute's **`refill`** makes it a budget, which refills on its events: one sent to its entity, or one which reaches every entity, such as the time event. It goes back to its `to`, read on the entity, or else its `max`, or else its default, before the rules on the event run, so they see it full. One already at that value is left alone, and nothing is recorded. So "one reaction each round" is `REACTIONS` with `default = 1` and `refill { on = round_passes }`, and a fifth edition game's "once a turn" flags go back to `false` when a turn starts, with no rule putting them back by hand. With a `max`, a `track` draws it without being told the limit (see Step 16, Budgets, in the Implementation Status of MVP36.md). **`by`**, a number read on the entity, moves a number only that far towards its target, on an event or a recovery, so "one Rage back" is `refill { recovery = [short_rest]  by = 1 }`; a list or a flag goes all the way, and a `by` below nothing moves nothing. **`recovery`**, a list of recoveries, beside `on` or in place of it (one of the two is needed), fills it again as that recovery is applied to its entity, as a `recover` effect does, to the same `to`, `max` or default and before the recovery's own `refill`, so the recovery still sets what it names. Each change is recorded on the Timeline, caused by the recovery, so Explain and the Log say it as they say a refill on an event: `attribute "FOCUS_USED" { type = number  default = 0  refill { recovery = [short_rest, long_rest] } }`. A recovery's `applies_to` must be the attribute's type or one it extends or extends it
* `base(self.STR)` gives the base value, beneath the attribute's `max` and `min` as beneath statuses, for the less common cases which need it, e.g. point buy and advancement, rules which ignore magical bonuses, modifiers calculated from the base value ("raises STR to 19 if it is lower"), and views showing both values ("STR 16 (base 14)")
* Effects write the base value: `set` and `change` act on what is stored, and the effective value follows from it. Where a status `stores` the attribute itself, a write lands on the top status which stores it (see Bonuses and final values)

The modifiers are a status's `values`, `bonus` and `final`, read in four named stages (see Bonuses and final values). The base value is the first stage, what is stored or derived, and a derived attribute read through `base` is worked out from base values too. So `base(self.X)` and `underlying(self).X` give the same number; `base` names one attribute, and `underlying` is for reading several, or a name.

A `live` bonus on an attribute which reads the same attribute's effective value depends on itself, so it is reported as a circular dependency at load time, with a suggestion to use `base()` (e.g. a bonus to `SPEED` reading `base(self.SPEED)` instead of `self.SPEED`).

## References

Arguments read as references (e.g. `attribute`, `to`) are paths: an entity, followed by attribute names, slot or container names, object fields and index lookups. Only `<entity>.<ATTRIBUTE>` and `<entity>.<slot or container>` are built. Paths such as `self.HP.current`, `self.SKILLS["climb"]` and `self.BONDS[input.target]` are valid in principle, for structured attribute types, which are not built.

## References to blocks

`entity_type.x`, `definition.x`, `event.x`, `action.x`, `status.x`, `panel.x`, `view.x`, `roll_tag.x`, `roll_flag.x`, `sustain.x`, `ending.x`, `recovery.x`, `encounter.x`, `region.x` and a grade, `outcome.x.y`, are each a value of its own kind, not the block's name as text. So are what the engine gives of the same kinds: an entity's `type` and `definition`, an instance's `sustain`, a roll's `tags`, and `trigger.action`. A definition's `name` is what the entities made from it are called, e.g. `option_label = "${each.name}"` over definitions gives "Owl", or `param.item.name` in a command's message; it has no other attribute, and `charming-rpg check` refuses one, e.g. `definition.owl.HP`, except of a definition from `definitions(...)` (see Functions in docs/dsl/procedures.md); written as text, any of these gives its key.

* A reference is equal only to a reference to the same block: `self.type == entity_type.being`, `self.calling.definition == definition.medic`
* It is never equal to text, or to a reference of another kind, so `charming-rpg check` refuses `definition.sprint == "sprint"` and `event.hurt == status.hurt`, which could never be true
* In text it is written as its name: `"${status.sheep}"` is "sheep", and `"${outcome.move.partial}"` is "partial". On the Timeline it is written in full, `status.sheep`, so the kind is plain
* Grades are the only references with an order: those of one outcome compare with `<`, `<=`, `>` and `>=`, lowest first (see Outcomes in docs/dsl/rolls.md). Anything else compared so is refused by `charming-rpg check`
* Only a definition can be stored, in an attribute of type `definition`, and `charming-rpg check` refuses a reference of another kind where a number, text or entity goes

## The viewer

`viewer` means the character of whoever is looking at a view, not a single character for the whole game world. A scenario with one seat has that character for everyone; with several, it is the one the viewer plays (see Players and seats in docs/engine/seats.md). A scenario's `player = <entity>` names the one seat's character; it is not a name expressions read.

## The names for context

Each name an expression can read stands for something the others do not, and is available only where it applies (see the table in Expressions, and MVP36.md):

* `self`, the entity whose block it is; `input`, what an action is given; `let`, `call` and `roll`, what a body works out, calls and rolls; `param`, a function's or procedure's arguments; `trigger`, what set a rule off
* `this`, the thing a block defines, as it is defined: a roll in its `succeeds`, an option or a value in a step. `each`, one item of many, where an expression is read for each: a selector's `where` and `order_by`, `sort_by`'s key, the condition of `any`, `all`, `count` and `filter`, an effect's `for_each`, a reroll's dice. They differ in kind, so both stay
* `subject`, what a view or sheet shows; `viewer`, who looks. `roller` and `target`, a roll modifier's two sides, apart from `self`, its holder. `under` and `instance`, the status below and its instance; `source`, where an instance or an ability came from. `row`, a table's row, at load time; `time`, Game Time
* `player` was the same as `viewer` in views, and is gone (see MVP36.md)

## Numbers

`number` is an exact decimal number with up to 3 decimal places (e.g. `2`, `0.1`, `35.125`), stored as whole thousandths, so arithmetic gives the same result on every computer; floating point is never used (see Stable maths in AGENTS.md, and Numbers with decimals in ENGINE.md). A literal with more than 3 decimal places is a load error. Addition, subtraction and comparison are exact, multiplication and division round to 3 decimal places (half away from zero), and arithmetic which overflows is an error. Dividing by 0 is an error. The game system chooses how other results are rounded, with `floor`, `ceil` and `round`, since RPGs differ; these round a division written directly inside them exactly, so `floor(9999 / 10000)` is 0, not 1 (see Division and rounding in docs/engine/numbers.md). `a % b` is the remainder of `a / b`, exact (no rounding, as addition is), with the sign of `b`: `7 % 4` is 3, `-1 % 4` is 3 (so `n % length(xs)` is always a place in the list, to cycle through it), `7 % -4` is -1, and `7.5 % 2` is 1.5. `% 0` is an error, as `/ 0` is. It binds as `*` and `/` do, left to right, so `2 * n % 4` is `(2 * n) % 4`. It is an operator, not a function, as `/` is, and the parser already read it.

## Points

A `point` is a position on a map, written `point(a, b)`: a column and row, axial `q` and `r`, or a measured `x` and `y` (see Kinds of map in docs/engine/maps.md). Like a number it is exact. `p.x` and `p.y` read its two numbers, `==` and `!=` compare it, and an attribute of type `point` may be `null`. Nothing else can be done to one: `self.HOME + 1` is an error. An area is a shape on a map, made by `circle`, `square`, `line` or `cone`, and can only be passed along.

## Null

An empty slot reads as `null` (e.g. `self.hand` when nothing is held)
* Reading an attribute of `null` gives `null`, so `self.hand.WEAPON_BONK` is `null` when the hand is empty, rather than an error
* `null` is not a number, text or boolean, so using it in arithmetic, in a comparison other than `==` and `!=`, or as a condition is still an error (e.g. `self.STR + self.hand.WEAPON_BONK` with an empty hand). This keeps mistakes visible instead of silently treating them as 0 or false. Use `default(value, fallback)` to say what the empty case means: `self.STR + default(self.hand.WEAPON_BONK, 0)`, or check first: `self.hand != null && self.hand.WEAPON_BONK > 1`. `charming-rpg check` warns of one which does neither (see Load-time Checks in docs/dsl/load-time-checks.md)
* Functions which test something give `false` for `null`: `is_a(null, ...)` and `contains(null, ...)`, so `contains(self.hand.TAGS, "weapon")` is `false` for an empty hand
* Reading an attribute which an entity's type does not have (e.g. `self.STRR`) is always an error, reported at load time wherever the type is known
* In text templates (`label`, `message`, `reason`), `null` is written as `nothing` rather than causing an error, and any other error shows as `ERROR` (see Text Templates in docs/dsl/text-templates.md), so a message can never stop a tick
* `try()` is still available for other expressions which can fail (e.g. a table lookup with a missing key), but is rarely needed

## When effect arguments are evaluated

When an action or rule runs, its `let` values and `message`, and the arguments and `when` conditions of all its effects, are evaluated first, against the world as it was before any of its effects. The effects then run in the order written.

This matches how authors describe actions: "Uugh throws the stone at the rabbit, doing his Throw Bonk in damage, and the stone lands outside" is one moment, and the damage is the Throw Bonk he had while holding the stone. Without this rule, moving the stone before changing LIF would quietly lower the damage, and authors would need `let` to avoid it.

* Reference arguments (`attribute`, `to`) are resolved at the same time: `to = self.hand` is Uugh's hand slot, which does not change
* The checks which make an effect fail (e.g. moving into a full slot) are made when each effect runs, against the world as it is then, so `pick_up` can move the held item out of the hand and then the new item into it
* To use the world as it is after some effects, emit an event and do the rest in a rule triggered by it
* **One exception**: during a roll's moment, what rules and reactions on `engine.roll_made`, `engine.roll_resolved` and `engine.roll_settled` do is applied at once, so the rest of the action sees it, e.g. a reaction spent cannot be spent again in the same action (see The roll's moment in docs/engine/rolls.md)
* So two `set`s of one attribute in one moment each work out their value from the world before either, and only the last counts: three hits which each `set` Life to Life less their damage take off only the last hit's. `charming-rpg check` warns of a `set` after another of the same attribute, through the procedures called too. `change` adds to what is there, so three `change`s take off all three

## Entities as values

An entity in an expression is a reference to it: `==` and `!=` compare identity (two different stones are never equal, even with identical attributes), and an entity in a text template is written as its `name`.

## Ordering

Everything has a defined order, so action lists, views, transcript tests and replays are the same on every run
* Entities are ordered by when they were created. Scenario entities are created in the order of their file path, then their position in the file; entities created during play come after them
* `contents()` and selector results list entities in that order, unless a selector has `order_by`
* An ordered container, read by name, lists its entities top first (see Decks in docs/dsl/containers.md)
* List attributes keep the order they were stored in
* Actions are listed in the order of their file path, then their position in the file, and each action's options in the order of its first input's options (see Several inputs in docs/dsl/actions.md)
* An input's options are in the order of its `options` or `select`, and a list input is in that order too
* A `choose` step's options are listed in the order of what it chooses from, but for more than 12, which are sorted by their `group`, the groups in the order first met, then by label, case ignored, ties keeping that order, so a long list of spells is in the order a player looks for one, not the order of the file (see Choice processes in docs/dsl/choice-processes.md)
* Rules follow the priority order described under Rules and watchers
* An outcome's grades are in the order its `grade` blocks are written, lowest first. That order is what they mean: "highest" in choosing a roll's grade, and `<`, `<=`, `>` and `>=` between grades, read it. Its extras are in the order its `extra` blocks are written. A roll's grades and extras are recorded on the Timeline, and given in its text, in the outcome's order, however the roll writes them (see Outcomes in docs/dsl/rolls.md)

## Action availability

* An action whose `when` is false is not listed
* An action whose actor cannot act (its type's `acts` is false, see Who cannot act) is listed as unavailable, "<name> cannot act now", unless it says `unable`
* An action whose first input has no options (e.g. Throw when there is nothing in the place to throw at) is not listed
* Otherwise the action is listed once per option of its first input; if a `require` condition is false, it is listed as unavailable with the first failing reason. A requirement reading an input not yet chosen waits for it, and a wanted input with too few options lists it unavailable (see Several inputs in docs/dsl/actions.md)
* An action whose options cannot be worked out, or an option whose `when`, requirements, values before the rolls or roll flags cannot, is listed as unavailable, labelled with the action's name and with the error as its reason ("Error: ..."), rather than hidden
* Submitting an action which is not listed, or is unavailable, is rejected with the reason, and recorded on the Timeline
* `when`, `let`, `require` and `label` read the world as it is, as every expression does, so an action is listed as it would be taken. A condition which reads a secret tells whether the action is there, so a game which must keep it does not write one (see Conditions read the world as it is in docs/engine/visibility.md). An input offers only what the character can see

## Watchers at world creation

When a world is created, the `becomes` condition of each Watcher and rule is evaluated and recorded as its starting state. A condition which is already true does not fire; they only fire on a change from false to true during play.

## Moves

`move` fails, halting the tick, if
* The destination is a slot which already holds an entity, or one which something fills as well (see Filling several slots in docs/dsl/containers.md), or a container which the entity would take past its `capacity` (see Sizes in docs/dsl/containers.md)
* The entity fills other slots as well as its destination (see Filling several slots in docs/dsl/containers.md), and one of them holds something, or is closed, or does not hold its type
* The entity is not of the type the destination slot or container `holds`
* The destination is the entity itself, or is located inside it (which would make a loop in the location tree)
* `at` is on a map with no positions, is not on the map, or names no map to go on

**Moving onto a map with positions** with no `at` uses an `entry` for the map it came from, then the first `entry`. With none, it is not placed. If an entry's spot is taken, the nearest free cell is used, by distance, then `y`, then `x`. An `at` places it directly, on top of what is there if need be. Standing on a map by the rules sends `engine.moved`, with `trigger.how = "placed"`, if anything listens. A GM's move does neither.
