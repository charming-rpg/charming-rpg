# Expressions

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

Expressions use HCL syntax: arithmetic, comparison, `&&`, `||`, `!`, conditionals (`a ? b : c`), string templates (`"${x.name}"`), lists, and `for` expressions (`[for e in xs : e if cond]`).

* `&&` binds tighter than `||`, so `a || b && c` is `a || (b && c)`; the workshop's condition editor writes brackets only where this would read its groups wrongly (see Conditions as sentences in docs/page/gm-screen.md)
* `&&` and `||` stop as soon as the answer is known, so `self.hand != null && self.hand.BONK > 1` is safe with an empty hand
* A `for` expression over `null` gives an empty list; over anything which is not a list it is an error
* `[for i, e in list : ...]` also names each item's place, from 0, e.g. `[for i, e in self.pack : "${i + 1}. ${e.name}"]` (see MVP36.md)

Names available in expressions, depending on where the expression is

| Name | Available in | Meaning |
|---|---|---|
| `self` | everywhere except views, functions and event messages | The entity the attribute, rule or watcher belongs to. In actions, always the actor. A function uses only its parameters; an event message has `trigger` |
| `input` | actions | The action's chosen inputs, by name, e.g. `input.target` |
| `let` | actions, procedures, commands and asks | Named values, evaluated before any of the action's effects run (see Actions in docs/dsl/actions.md) |
| `param` | functions, procedures, commands and asks | The parameters, e.g. `param.target` (see Procedures and Functions in docs/dsl/procedures.md) |
| `call` | actions, procedures, commands, asks, rules, and reactions (their `message` and effects) | The results of named calls to procedures, e.g. `call.skill.success` (see Results in docs/dsl/procedures.md) |
| `roll` | actions, procedures, commands and asks | The rolls, once made, e.g. `roll.attack.total`; before that, only `roll.attack.flags` (see Let values before and after rolls, and Rolls as records) |
| `this` | roll blocks, and a step's options and values | The roll being made: its `flags` in `dice`, and the whole roll in `succeeds` (see The roll's moment in docs/dsl/rolls.md); in a step, the option or value being read, and in an advancement `this.class` and `this.forgot` (see Choice processes in docs/dsl/choice-processes.md) |
| `each` | selectors, and a `reroll`'s `dice` | The entity being considered, or one of the roll's dice, with its `place`, `face`, `sides`, `kept` and `rerolls` (see Changing a roll in docs/dsl/rolls.md) |
| `trigger` | rules, reactions, and event messages | The event which triggered the rule or reaction; `trigger.target` is the entity it targets, `trigger.<param>` its parameters, and `trigger.origin` the act it came from (see Origins in docs/dsl/rules.md). On a roll event, `trigger.roll` is the roll (see Rolls as records in docs/dsl/rolls.md). On `engine.action_started`, `trigger.input.<name>` is what the act chose (see Stopping an act in docs/dsl/rolls.md). (Not `event`, which refers to declared events, e.g. `event.bonked`) |
| `roller`, `target` | a roll modifier's `when` and `add` | Who is rolling, and who the roll is against, e.g. `add = roller.PROF` (see Before the roll: roll modifiers in docs/dsl/rolls.md) |
| `time` | everywhere but functions, in a game system with Game Time | `time.now`, the Game Time (see Time in docs/dsl/time.md) |
| `subject` | panels and views | The entity the view is showing. `charming-rpg check` holds a panel's text to what its views show: the most general of their subjects' types, or each, if they share none |
| `viewer` | panels and views, sheets, and `visible` and `contents_visible` conditions, a map layer's and a clock's `visible` | The character of whoever is looking: the one the viewer plays, or for a scenario with one seat, that character, for everyone (see Players and seats in docs/engine/seats.md and Visibility in ENGINE.md). |
| `under` | a status's `values`, `stores` and `final` | The next status down (see Statuses in docs/dsl/statuses.md) |
| `instance` | a status's `on_start`, `on_end`, `until`, `description`, bonuses and rules | The instance (see Statuses in docs/dsl/statuses.md) |
| `source` | a status's rules, `ends_on` and `rolls_by` | Where the instance came from (see Statuses in docs/dsl/statuses.md) |
| `off_map` | the `to` of a `move` or `create` | Nowhere on a map: what is moved there stands on none (see Maps in docs/engine/maps.md) |
| `setting` | actions and their action modifiers | An action's settings, e.g. `setting.range` (see Settings in docs/dsl/actions.md) |
| `entity`, `definition`, `entity_type`, `event`, `action`, `status`, `panel`, `view`, `roll_tag`, `roll_flag`, `sustain`, `outcome`, `ending`, `recovery`, `encounter`, `region` | everywhere | References to declared blocks (see References to blocks in docs/dsl/language-rules.md) |

Functions provided by the engine (all pure)

| Function | Result |
|---|---|
| `contents(e)` | All entities located directly in `e`, including its slots and containers |
| `used(e, "name")`, `capacity_of(e, "name")`, `over(e, "name")` | What `e`'s container `name` holds by size, its `capacity` (`null` if it has none), and whether it holds more than that (see Sizes in docs/dsl/containers.md). Recalculated as what a Derived Attribute reading its contents is |
| `is_a(e, entity_type.x)` | Whether `e` is of type `x` or a type which extends it; `false` if `e` is `null` |
| `is_a(e, definition.x)` | Whether `e` was made from definition `x`; `false` if `e` is `null` |
| `has_status(e, status.x)` | Whether `e` has that status, or one which counts as it (`counts_as`); `false` if `e` is `null`. `has_status(e, status.x, s)` asks for one from `s`. The status may be any expression which gives one, e.g. a parameter |
| `has_any_status(e, [status.x, ...])` | Whether `e` has any of them, in place of `has_status` joined by `||`; `false` if `e` is `null` |
| `statuses_from(source, status.x)` | The instances of that status `source` keeps up, on any target, in the order they started, so one side of a pair kept by a status can read the other, e.g. `first(statuses_from(self, status.chased)).target` (see MVP36.md) |
| `statuses(e)`, `statuses(e, status.x)` | The instances on `e`, in the order they started, or only those of that status, or of one which counts as it. Each has `status`, e.g. `status.sheep`, `target`, `source`, `origin` (see Origins in docs/dsl/rules.md), `use`, `left` (units of Game Time, `null` for one which lasts until it is ended), `stacks`, `charges` (the number remaining, `null` on a status with no `charges`), `condition` (whether its status is marked one), `stops_acting` (whether its status stops its target acting) and what its status stores |
| `played_by(seat)` | What a seat plays, or `null`; also `null` if it is not a seat |
| `present()` | The characters of the seats in play at the table at the session being played, or the last, as the GM said: their players came, present or late, or the GM or another player played them, in seat order, e.g. a share of experience for those present, `for_each = present()`. Where no one's attendance was said, every seat in play, as `seated()` (see Attendance in docs/engine/seats.md) |
| `seated()` | The characters the seats in play play, in seat order, whoever fills them, e.g. an ending's reward for each, `for_each = seated()` (see Endings in docs/dsl/scenarios.md). A seat the GM has set aside is left out, and one the GM added in play is in (see Seats in docs/engine/seats.md) |
| `previous_ending()` | The key of the ending this chapter follows from, as text, e.g. `"red_wins"`, or `null`: the one the last chapter reached, or the GM's choice (see Endings in docs/dsl/scenarios.md) |
| `last_encounter_label()` | The label of the prepared encounter which began the Encounter which ended last, e.g. `"The ambush"`, or `null` if it was started by hand, or none has ended. Prepared encounters which joined it are joined by " and " (see Commands in docs/dsl/commands.md) |
| `last_encounter_worth()` | What that fight was worth, as the game system's `worth` totals its creatures (see What a creature is worth in MVP44.md), as many of each as came, or `null` as for the label (see Commands in docs/dsl/commands.md). `charming-rpg check` refuses it where the system's `turns` has no `worth` |
| `sessions_played(entity)` | The sessions the GM has counted for it, from 0, carried through chapters, e.g. a house rule's `max = min(3, 1 + floor(sessions_played(self) / 4))`; `0` for `null` (see Sessions in docs/engine/seats.md) |
| `time_text(n)` | `n` of the game's smallest unit of time said in the game's units, the two largest which are not nought, e.g. `"8 hours"` for 4800 rounds, `"3 rounds"`, as the page says a status's time left (see Time in docs/dsl/time.md); `null` for `null` |
| `seat_playing(e)` | The seat playing `e`, or `null` |
| `commanded_by(e)` | Who gives `e` its orders, by its type's `commanded_by`, or `null` (see Commanded entities in docs/dsl/maps.md) |
| `commanding(e)` | The entities `e` gives orders to directly, in entity order |
| `underlying(e).x` | `x` of `e`, beneath every status |
| `abilities(e)`, `abilities(e, entity_type.spell)` | The abilities `e` has, of every kind or one, in the order gained (see Abilities in docs/dsl/abilities.md) |
| `has_ability(e, definition.x)`, `is_ready(e, definition.x)` | Whether `e` has an ability made from that definition, and whether it is ready; `false` if `e` is `null`. The definition may be any expression which gives one, e.g. a parameter |
| `ready_abilities(e)`, `ready_abilities(e, entity_type.spell)` | Those of them which are ready |
| `uses_left(a)`, `holder(a)`, `ability_source(a)` | An ability's uses left, or `null` with no limit; who has it; and what it came from, or `null` |
| `has_turn(e)` | Whether it is `e`'s own turn, that is, whether the slot up in a running Encounter is `e`'s; `false` if there is none, or `e` is `null`. A rule for the creature's own turn only, such as a bonus action, says `!in_encounter(self) \|\| has_turn(self)` |
| `in_encounter(e)` | Whether `e` takes part in the order of turns while an Encounter is running; `false` if `e` is `null` (see Sheets in docs/dsl/sheets.md) |
| `sustaining(e)` | The uses `e` keeps up, oldest first, each a use, as `instance.use` reads one: `id`, `sustain`, `source`, `started`, `due`, `instances`, and `made`, what a `create` made and keeps up. `sustaining(e, sustain.x)` lists those of one sustain (see Sustaining in docs/dsl/statuses.md) |
| `contains(list, value)` | Whether a list or set contains a value; `false` if the list is `null`, so a list which may be `null` needs no `default(list, [])` around it |
| `default(value, fallback)` | `value`, or `fallback` if `value` is `null`, e.g. `default(self.hand.WEAPON_BONK, 0)` |
| `switch(value, { case = result, ... }, other)` | The result of the case equal to `value`, read as text (a number, `true` or `false`, or a block's name such as a grade's), or `other` for any other, e.g. `switch(param.ability, { STR = self.STR_MOD, DEX = self.DEX_MOD }, null)`. **Only that result is worked out**, so Explain says what the value read, not every case. A case is a name, or text in quotes. `other` may be left out only where `value` is an enum attribute with a case for each of its values; `charming-rpg check` names a value with no case, and a case which is not one of them (see MVP36.md) |
| `threshold(value, below, [from, result], ...)` | `below` under the first step, else the result of the last step `value` reaches, e.g. `threshold(self.LEVEL, 1, [5, 2], [11, 3], [17, 4])` for cantrip dice. Only that result is worked out. `charming-rpg check` holds written steps in order, lowest first. The inline form of a range-keyed table, for one too small for a file |
| `compact(list)` | The list with `null` values removed |
| `concat(a, b, ...)` | The lists joined together |
| `slice(list, from, to)` | The items from place `from` up to, not including, place `to`, counting from 0. It stops at the end of the list, so `slice(self.deck, 0, 3)` is the top three, or as many as there are |
| `index_of(list, value)` | The place of the first item equal to `value`, from 0, or `null` if it is not there |
| `definitions(entity_type.x)` | The game's definitions of type `x` and of types extending it, a list in order of key, e.g. the spells a wizard could learn, `[for d in definitions(entity_type.cantrip) : d if on_list(d, "wizard")]`. Each reads as an entity made from it would, for the attributes written for it, or its type's default, with no entity to work them out for: `d.CLASS`, `d.name` and `each.CLASS` in a `filter`, and not a `derived` attribute, a slot, or any other thing which needs an entity, which `charming-rpg check` refuses. A definition written by name, `definition.owl`, still reads its `name` alone. The argument must be an entity type of the game. Held to the Language limits: a finite list of what the game declares (1), read-only and readable without running anything (6) |
| `first(list)` | The first item, or `null` for an empty list, in place of `try(list[0], null)` |
| `sort_by(list, key)`, `min_by(list, key)`, `max_by(list, key)` | The list ordered by what `key` gives for each item, with the item read as `each`, e.g. `min_by(foes_of(self), distance(self, each))` for the nearest foe. The key is a number or text, ordered as a selector's `order_by` is: numbers before text, ties in the list's order. An item whose key is `null` goes last, and is never the least or the most; `min_by` and `max_by` give `null` for a list with no other (see MVP36.md) |
| `range(from, to)` | The whole numbers from `from` up to, not including, `to`, e.g. `range(1, 4)` is `[1, 2, 3]`; at most a thousand |
| `insert(list, index, value)` | The list with `value` put in at place `index`, which may be just past the end. Anything past that is an error |
| `lookup(table.<name>, number)` | The row of a table keyed by ranges whose range holds the number (see Tables in docs/dsl/tables.md) |
| `length(list)` | The number of items |
| `min(...)`, `max(...)` | Smallest and largest of the numbers, and of the numbers in any list given, e.g. `max(0, [for i in self.pack : i.WEIGHT])`, which is 0 for an empty pack. With no number at all it fails, so `max(0, max(list))` fails on an empty list where `max(0, list)` gives 0 |
| `clamp(x, low, high)` | `x`, held between `low` and `high`, in place of `min(high, max(low, x))`; a `low` above `high` is an error |
| `dice(count, sides)` | Dice notation built from numbers, e.g. `dice(2, 6)` is `"2d6"`, in place of `"${count}d${sides}"`. Written out, `charming-rpg check` holds it to what notation allows; worked out, it is held to it as it is rolled |
| `any(list)`, `all(list)` | Whether any or all of a list of true and false are true. `any([])` is false, and `all([])` is true |
| `any(list, cond)`, `all(list, cond)` | Whether `cond`, read for each item as `each`, is true for any or all of them, e.g. `any(self.moves, is_a(each, definition.read_the_swell))` for `any([for m in self.moves : is_a(m, definition.read_the_swell)])`. `cond` must be true or false for every item, as an item of the one-argument form must. `charming-rpg check` refuses the one-argument form of a list of entities, which are neither |
| `count(list, cond)`, `count(list)` | How many items `cond` holds for, read as `each`, e.g. `count(self.pack, each.WEIGHT > 2)` for `length([for i in self.pack : i if i.WEIGHT > 2])`; of one list, how many of a list of true and false are true, for `cond ? 1 : 0` added up. 0 for an empty or `null` list |
| `filter(list, cond)` | The items `cond` holds for, read as `each`, in the list's order, e.g. `filter(self.pack, each.WEIGHT > 2)` for `[for i in self.pack : i if i.WEIGHT > 2]` |
| `union(a, b)`, `without(a, b)` | `a`'s items then `b`'s which are not in `a`, each once, in order; and `a`'s items which are not in `b`. A repeat in `a` is kept by `without` and dropped by `union`, e.g. `union([1, 2], [2, 3])` is `[1, 2, 3]` and `without([1, 2, 3], [2])` is `[1, 3]` |
| `flatten(list)` | A list of lists as one, in order, e.g. `flatten([[1, 2], [], [3]])` is `[1, 2, 3]`. An item which is not a list is an error, in play, and in `charming-rpg check` where the list is written out or its items' type is known; `compact` takes out a `null` first |
| `sum(list)` | The numbers added up, exactly, and 0 for an empty list |
| `lower(text)`, `upper(text)` | The text in lower or upper case, e.g. `lower(param.condition)` gives "frightened" from "Frightened"; `null` stays `null` |
| `for_gm(text)` | Words for the GM alone, written directly in a message as `${for_gm(" The GM applies it.")}`: the GM reads them in the Event Log, and a player reads the message without them, as one made only of them is no line at all for a player. `charming-rpg check` refuses it anywhere else, and in a label, a reason or prose it says nothing (see Log messages in docs/dsl/text-templates.md) |
| `to_number(text)` | The number written in text, e.g. `to_number("12")` is 12, as a GM types one in a command's text, or `null` for text which is not a number, e.g. `"2d6"`, so `default(to_number(param.dice), param.dice)` takes a number or dice |
| `roll_tag_named(text)` | The declared roll tag of that name, e.g. `roll_tag_named(param.weapon.DAMAGE_TYPE)` for a damage type kept as text in a table. A name no `roll_tag` declares is refused, by `charming-rpg check` when it is written in the call, and in play otherwise; `null` stays `null` (see A roll's parts in docs/dsl/rolls.md) |
| `join(list, separator)` | The items written as text, with `separator` between them, e.g. `join(roll.check.rolled, " and ")` gives "54 and 62" |
| `floor(x)`, `ceil(x)`, `round(x)` | `x` rounded to a whole number: down, up, or to the nearest with halves away from zero. Given a division written directly inside them, e.g. `floor((self.STR - 10) / 2)`, they round the exact quotient (see Numbers in docs/dsl/language-rules.md) |
| `point(a, b)` | A point (see Points in docs/dsl/language-rules.md). `null` if either is `null` |
| `circle(centre, radius)` | An area. `centre` is a point, or an entity standing for its position, and the area is `null` if it has none |
| `ring(centre, outer, inner)` | An area: a circle of `outer` with a round hole of `inner` in it, so the cells more than `inner` away and at most `outer`, e.g. `ring(self, 15, 5)` for a ring of fire 10 feet thick. `inner` of 0 is a circle |
| `ring_line(centre, radius)` | A list of points: the corners of a closed wall round the cells of `circle(centre, radius)`, the first repeated at the end, for a barrier's `at` (see Walls in docs/dsl/maps.md). On a measured map, a polygon of 32 corners inside the circle. A hex map's walls follow edges, so it is refused there |
| `square(centre, side)`, `square(centre, side, start)` | An area, likewise. `start` is a point or an entity: where it starts, which is its middle when it is not said, so what walls cut off is judged from there (see Areas in docs/dsl/maps.md). It changes nothing of what the square covers, and the area is `null` if `start` has no position |
| `line(from, to, width)` | An area, likewise |
| `cone(from, towards, length, spread)` | An area, as wide as `spread` times the distance along it, likewise |
| `along(e, distance)` | A list of areas beside a barrier's line, `distance` either side: a `line` for each stretch of it, between the cells at its corners, or on a hex map a `circle` round each cell beside it. Empty for what is not a barrier on a map. A zone's `area` may be such a list (see Zones in docs/dsl/maps.md) |
| `try(expr, fallback)` | The value of `expr`, or `fallback` if evaluating `expr` fails (e.g. a table lookup with a missing key). Rarely needed, since reading an attribute of an empty slot gives `null` rather than failing (see Null in docs/dsl/language-rules.md) |
| `base(attribute)` | The attribute's base value: what is stored or derived, beneath every status (e.g. `base(self.STR)`), as `underlying(self).STR` reads it. The argument is read as a reference |

The functions of maps, `distance`, `route`, `can_see` and the rest, are in Reading a map, Walking and Functions used with selectors, and `immune_to` is in Immunity.

* A list argument which is `null` is read as an empty list, so `length(null)` is 0 and `sum(null)` is 0, and `compact`, `concat`, `slice`, `index_of`, `join`, `any`, `all`, `count`, `filter`, `union`, `without` and `flatten` likewise. A value which is not a list is an error
* `length` also counts the characters of text
* `slice` and `insert` give a new list, so values stay set once, and nothing changes until `set` stores it. `slice` stops at the end of the list, because asking for the top three of a deck of two is fair. `insert` past the end is an error, because that place does not exist. A negative or fractional place is an error in both
* `sum` is an error for anything in its list which is not a number
* `min` and `max` take numbers, or lists of them, and need at least one
