# Selectors

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A selector chooses a set of entities by rules, e.g. "all NPCs within 30 feet of a point, with less than 10 HP, who are asleep". Selectors are the DSL form of the Reference concept in docs/features/core-concepts.md, and are used for action inputs, for which entities rules and Watchers apply to, and for the targets of events.

A plain `for` expression (`[for e in contents(self.location) : e if ...]`) can filter a list, but selectors are a separate structured block because
* The engine can see each clause, and use indexes (by entity type, by location, and later by map position) rather than evaluating a condition against every entity in the world
* Explain can say which clause excluded an entity (e.g. "Goblin: not selected, HP 12 is not less than 10")
* A Watcher or Derived Attribute which uses a selector only needs re-checking when something relevant changes (see Dependencies below)
* Selectors can be named, given parameters, and reused

## Syntax

```hcl
select {
  from       = <entity type>         # optional; a type or list of types (including types which extend them). Default: all entities
  in         = <entity expression>   # optional; only entities located in this entity, or in a container's list, e.g. `self.hand`
  depth      = <number> | "all"      # optional, default 1; how many levels of nested locations "in" searches (not built)
  within     = <area expression>     # optional; only entities inside an area on a map, e.g. circle(point, 30)
  blocked_by = "move" | <sense>      # optional; with `within`, leaves out what is cut off from the area's origin
  visible_to = <entity expression>   # optional; only entities this entity can perceive (see Visibility in docs/features/visibility.md)
  where      = <bool expression>     # optional; each candidate entity is "each"
  exclude    = <list expression>     # optional; entities never selected, e.g. [self]
  order_by   = <expression>          # optional; e.g. distance(each, input.point)
  descending = <bool>                # optional, default false
  limit      = <number>              # optional; at most this many entities, after ordering
}
```

Clauses apply in the order `from`, `in`, `within`, `visible_to`, `where`, `exclude`, `order_by`, `limit`. The result is a list of entities, in `order_by` order and otherwise in creation order (see Ordering in docs/dsl/language-rules.md).

* An entity is inside `within` if any cell it covers is, or, on a measured map, if where it stands is. The area is on the map of `self`, `subject` or `each`, as a bare point is (see Maps in docs/engine/maps.md). Anything not on that map, or with no position, is left out
* `order_by` gives a number or text, and ties stay in creation order. What gives `null` comes last, whichever way it is ordered. Numbers come before text, and text is ordered by code point
* `limit` is a whole number, 0 or more
* A `select` with no `from` chooses every entity the viewer can see, maps and places, the off-map holder and the party's treasure included, so it is rarely what is meant. `charming-rpg check` warns of one with no `from`, `in`, `within` or `visible_to`, and of `where`, `order_by` or `exclude` reading an attribute of `each` with no `from`, naming the attribute and the entity types which have it, e.g. "`each.HP` is read with no `from`, so a map or an item, which has no `HP`, stops the selection"; add `from = creature`. They are warnings, so content which means every entity still loads

## Named selectors

Not built (see What is built). A selector used in several places can be named, with parameters

```hcl
selector "<name>" {
  param "<name>" {
    default = <value>                # optional; parameters without a default must be given
  }

  from  = ...
  where = ...                        # parameters are available as param.<name>
}
```

and used anywhere an expression is allowed, with `select(selector.<name>, { <param> = <value>, ... })`, which returns the list of entities.

## Where selectors are used

* In an action `input`, to choose the entities the action can be taken on
* In a panel's `list`, in place of `items`, to choose the entities listed
* Not built: anywhere in an expression, through `select()`, e.g. a Watcher which ends an Encounter when `length(select(selector.hostiles, {})) == 0`
* Not built: in a rule or Watcher, in place of `applies_to`, so that it applies to each entity the selector chooses, with `self` set to that entity
* Not built: in an `emit` effect, as `targets`, to emit the event to each entity chosen

## Example

The example from the requirements, with a named selector and `select()`, which are not built (see What is built)

```hcl
selector "weak_sleepers_near" {
  param "point" {}
  param "radius" {
    default = 30
  }

  from   = npc
  within = circle(param.point, param.radius)
  where  = each.HP < 10 && has_status(each, status.asleep)
}

# Used in an Ability's effects, where input.point is a point chosen on the map
effect "emit" {
  event   = rude_awakening
  targets = select(selector.weak_sleepers_near, { point = input.point })
}
```

* Distances are in the units the game system's maps use (feet in this example)
* "Asleep" is a status, and `has_status(each, status.asleep)` checks whether the entity has an instance of it. An instance is on its target, in no place `contents` reaches (see Statuses in docs/dsl/statuses.md)

Other examples

```hcl
# The three enemies nearest to the actor
select {
  from     = creature
  within   = circle(self.position, 60)
  where    = each.HOSTILE
  order_by = distance(each, self)
  limit    = 3
}

# Everything Uugh is carrying, including inside a backpack (`depth` is not built)
select {
  from  = item
  in    = self
  depth = "all"
}
```

## Functions used with selectors

| Function | Result |
|---|---|
| `select(selector.x, { ... })` | The entities chosen by a named selector. Not built |
| `has(e, entity_type.x)` | Whether any entity of type `x` is located directly in `e` (e.g. a key). A status is in no place, so ask `has_status`. Not built |
| `any(list)`, `all(list)` | Whether any or all of a list of booleans are true, e.g. `any(contents(each), each.HOSTILE)` reads a condition for each item as `each` (see Functions in docs/dsl/procedures.md) |
| `distance(a, b)` | The distance between two entities or points on a map, or `null` off one map; `in_range(a, b, n)` asks whether it is at most `n` |
| `inside(what, area)`, `inside(what, area, blocked_by)` | Whether an entity or a point is in an area, as `within` asks in a selector, e.g. `inside(each, cone(self, self.GOAL, 8, 1))`. With a third, `"move"`, a sense or a list of them, it is not in it where it is cut off from where the area starts, as an action's area says with `blocked_by` (see Inputs from a client in docs/dsl/actions.md), e.g. `inside(each, input.blast, ["move", "sight"])`. An entity of several cells is in it if one of them is, and is not cut off. An empty list, or `null`, cuts nothing off |
| `route(from, to)` | The way entity `from` would go to a point or an entity on its map, as a list of points to give a `walk`, for rules such as a chase. It goes by what is so, not what anyone knows, and is empty if there is no way (see `route(from, to)`) |
| `away_from(e, from, steps)`, `towards(e, to, steps)` | A path of `steps` cells along a straight line, beyond `e` away from `from`, or from `e` towards `to`, for a push or a pull (see `away_from(e, from, steps)`) |
| `route_away(e, from, steps)` | The route to the cell furthest from `from` which `e` can reach in `steps` steps, for fleeing (see `route_away(e, from, steps)`) |
| `circle(point, radius)`, and other shapes | Areas for `within`, matching the area of effect templates in docs/features/maps.md (circle or sphere, cone, line, square or cube) |

## Dependencies

Not built, as selectors in Watchers and expressions are not. When a Watcher or Derived Attribute uses a selector, the engine records what the selector depended on, and re-evaluates it only when one of these changes
* An entity of a `from` type is created or removed
* An entity moves into or out of the `in` location (at any searched depth), or into or out of the `within` area
* An attribute read by `where` or `order_by` changes on a candidate entity

## What is built

`select` blocks in action inputs, panel lists and a sheet's `repeat`, with every clause but `depth`, so `in` searches one level. Not built: named selectors and `select()`, `depth`, `has`, and selectors in rules, Watchers and `emit`, in place of `applies_to` or `targets`. The syntax above is defined so that content stays valid as they are added.
