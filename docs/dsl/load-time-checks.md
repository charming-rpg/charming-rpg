# Load-time Checks

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

The engine checks a game system and scenario when they are loaded, and `charming-rpg check` does so without playing.

Every error found is reported, not only the first, each with its file, line and column, the source line with a marker under the part at fault, and a short explanation, with a suggestion where there is one. They are formatted by Charming's own code, so the output is stable for tests:

```
uugh/types.charmrpg:79:13: error: unknown attribute `STRR` on entity type `character`
   |
79 |     value = self.STRR + bonk_of(self.hand, "weapon")
   |             ^^^^^^^^^
  = help: did you mean `STR`?

1 error
```

What is checked includes

* HCL syntax errors
* A warning of two triggers on one map which do the same, on the same cells, at the same moment and for the same who (only the name and label differ, and, for one with effects, its `remind` and `message`, as a trap made again with no note is still the same trap), as both fire
* Unknown blocks, arguments and references (e.g. `entity_type.creture`, `self.STRR`)
* Missing required attributes on entities (e.g. a being with no `LIF`)
* Values of the wrong type (e.g. `STR = "three"`, `DISTANCE = "middling"`)
* A built-in function's arguments of the wrong kind, where it says what it takes, e.g. `join(", ", self.TRAITS)`, whose list comes first
* Effects which change a Derived Attribute or a built-in attribute (e.g. `attribute = self.HIT_BONK`)
* Watchers with effects other than `emit`, and rules with both `on` and `becomes` (or neither)
* Bare names which match no block, or more than one block, of the kinds the argument accepts
* A warning, not an error, of arithmetic, an order (`<`, `>=` and the like) or a condition on a value which can be `null`, without `default()` or a check first: an attribute read through a slot, e.g. `self.STR + self.hand.BONK`, or a function which gives `null` for nothing found, such as `index_of`, or off one map, `distance` and `direction` (see Null in docs/dsl/language-rules.md). For a distance, the help is `in_range(a, b, n)`, never a `default` of 0, which would put what is not on the map in reach. What shows it is not `null` is seen, of a path or a call such as `distance(a, b)`: `x != null`, `is_a(x, ...)`, `contains(x, ...)`, `x == 2` or `x > 0` before `&&`, `x == null` before `||`, either side of `? :`, the `if` of a `for`, a `when` or `require`, and a function whose value shows it, e.g. `armed(self) && self.hand.BONK > 1`. A draft's values not yet given are not warned of, as a draft's sheet shows "—" for what cannot yet be worked out (see One value fails one cell in docs/engine/sheets.md)
* Circular dependencies between Derived Attributes, with the full cycle
* `==` and `!=` between values of different kinds, which are never equal, e.g. a set and text: `m.KIND == "beast"` where `KIND` is a set, for which `contains(m.KIND, "beast")` is meant. A table's rows, as in `[for m in table.monsters : ...]`, have their columns' types
* An expression which nests more than 64 deep, e.g. a sum of more than about 60 terms, or a ladder of as many `? :`. Giving part of it a name, with a `let` or a `function`, makes it shallower. The checker, the engine and the browser each go down an expression a level at a time, so a limit keeps them within the stack. Games nest about 13 deep at most
* A warning of an `emit` with no `target` or `targets` whose event no rule without `applies_to` hears, as a rule with `applies_to` cannot hear it, and nothing else says so
* A warning of a `select` which narrows nothing: one with no `from`, `in`, `within` or `visible_to`, which chooses every entity, and a `where`, `order_by` or `exclude` which reads an attribute of `each` with no `from`, which stops the selection at a map or an item without it (see Selectors in docs/dsl/selectors.md)
* A warning, with what to write in its place, of what is written the long way where the language has a form for it: `[for x in list : x if ...]` for `filter(list, ...)`, and `[for x in list : x]` for the list itself; `length([for x in list : x if ...])`, `length(filter(list, ...))` and `sum([for x in list : ... ? 1 : 0])` for `count(list, ...)`; `any([for x in list : ...])`, and `all`, for `any(list, ...)`; `try(list[0], null)` for `first(list)`; and `try({ ... }[x], other)` for `switch(x, { ... }, other)` (see Expressions in docs/dsl/expressions.md). Where the condition holds an `each` of its own, which would hide the item, nothing is said
* A warning of a rule with `applies_to` whose `when` asks for what is always true of the events it hears: `trigger.roll.roller == self` on a roll event, or `trigger.target == self` on one the game declares (see Rules and watchers in docs/dsl/rules.md)
* A warning of a map in no view: a game with a map and no panel of `kind = "map"` showing it is valid, and plays with no map to see
* A warning of an entity whose `barrier` lies along a wall of its map, e.g. "`entity.front_door`'s barrier lies on a wall of `map.the_toll_house` from (9, 12) to (10, 12)": a wall blocks whatever it stops even when the barrier is open, so the wall must leave a gap where the barrier stands. It is general: any entity with a barrier, along any part of any wall of its map, on a square, measured or hex map
* With a scenario, warnings of what is wrong in the game as a whole: an event sent which nothing hears and which has no `message`; one heard which nothing sends, but the engine's own, actions' and the time and turn events; a procedure or function nothing uses; and an attribute an effect changes which nothing reads. A name counts wherever it is written, so one of these may be missed, but any warning given is correct. A game system checked alone is not warned of them, as its scenarios may hear, send, use or read what it declares. `charming-rpg graph --findings` gives the same (see What the graph answers in MVP44.md)

Each section of this document says what else `charming-rpg check` holds its blocks to.

## Dependency analysis

Cycle detection works on entity types, using the references found in each `derived` expression without evaluating it: `being.HIT_BONK` depends on `being.STR`, `being.hand` and `item.WEAPON_BONK`; `item.WEAPON_BONK` depends on `item.TAGS` and `item.BONK`. A cycle in this type level graph is a load error.

At runtime, which entity a reference reaches can change (e.g. a different item in the hand), so the engine also records the actual attributes each Derived Attribute read the last time it was calculated, and recalculates it when any of those change, or when the contents of a slot or container it read change.
