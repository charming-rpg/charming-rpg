# Statuses

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A `status` block is something lasting on an entity, e.g. a character cursed into a sheep. With `values` or `stores` it sits over the entity. It changes what the entity's values read as for a while, and leaves the entity underneath untouched. How statuses start, last, stack and end in play is in ENGINE.md (see Statuses).

```hcl
status "sheep" {
  applies_to = character        # required
  label      = "Sheep"          # required; what the page calls it
  group      = form             # optional; a declared group: a new status in it ends the last
  visible    = true             # optional; who is told it is there
  condition  = true             # optional; one the GM starts by hand often, which the GM's list puts first
  counts_as  = [enchanted]      # optional; statuses it includes, which `has_status` then finds it as
  closes     = [hand]           # slots and containers which read as empty
  pins       = "${self.name} will not move."   # optional; holds its target where it is, with this as why (see Held in place)
  carried_by = definition.card  # optional; the item which carries it (see Carried as an item)
  carried_in = conditions       # with `carried_by`: the slot or container of its target the item goes in
  removes    = [throw_stone]    # actions it takes away
  adds       = [baa]            # actions it gives

  values {                      # replaced, and worked out when read
    name = "${under.name}, a sheep"
    STR  = min(under.STR, 1)
  }

  stores {                      # held by the status, which starts with these
    LIF = 3
  }

  on_start {                    # optional, with `message` and effects
    message = "Baa."
  }

  on_end {
    effect "change" {
      attribute = self.LIF
      by        = min(instance.LIF, 0)
    }
  }
}
```

* An attribute not in `values` or `stores` is kept: it reads and changes what is underneath
* **`counts_as`** names the statuses it includes, as SRD 5.2.1's Paralyzed includes Incapacitated: `has_status`, `has_any_status` and `statuses(e, status.x)` asking for one find it, directly or through another it counts as. Nothing else changes: it is not an instance of them, and `end_status` ends only its own. `charming-rpg check` refuses a status which counts as itself (see MVP36.md)
* `set`, `change`, `spends` and a reaction's cost land on the top status which stores the attribute. A status above that which replaces it stops them, and the tick halts, as what it reads as is worked out
* `values` can name a stored or derived attribute, `name` or `description`. `stores` can name a stored attribute. One attribute cannot be in both
* `location`, `type`, `position`, `map` and `facing` cannot be replaced, and a slot or container is closed, not replaced
* **`under`** is the next status down, in `values` and `stores`. `self` is not available there, because it would ask the same statuses again
* **`instance`** is the instance's values, in `on_start`, `on_end`, `until`, `description`, bonuses and the status's rules. In `on_start` and `on_end` it can be read and not changed. `instance.status` is which status it is
* `on_start` runs once the status is on. `on_end` runs once it is off, so what it changes through `self` lands on what is underneath. Both run at once, within the effect, so `charming-rpg check` refuses statuses which set each other off (see Statuses which set each other off)
* What `closes` names reads as empty, keeps what is in it, gives no roll modifiers, and takes nothing in. In `on_start`, `underlying(self).hand` still finds what is there
* The top status which mentions an action decides. An action in any status's `adds` is only there with one of those statuses, whatever `actor` says. An action cannot be in both lists
* **`has_status(self, status.sheep)`** says whether an entity has that status
* An instance is in no place and holds nothing, so `charming-rpg check` refuses one named where a thing goes: what a `move`, `remove`, `walk`, `stop_walk`, `face` or `play` acts on, a `to`, a `shuffle` or `draw`, or the target of a `status`. It recognises an instance as `instance`, or from `statuses(e)`, e.g. `statuses(self)[0]`; one it cannot see, e.g. through `default(...)`, halts the tick when it is used. The entity an instance is on is `instance.target`
* A rule which watches a value sees the form's. A rule meaning the entity itself, e.g. being knocked out, reads `underlying(self).LIF`
* **`underlying(self).LIF`** reads beneath every status. It must be read from directly: written alone, it gives the entity, which reads as usual

## A status's own params

A status can declare `param` blocks: values the effect which starts it gives, kept by the instance for as long as it lasts and read as `instance.<name>`. A fifth edition game's spell statuses declare the level of the slot the spell was cast with, which Dispel Magic reads:

```hcl
status "blessed" {
  applies_to = creature
  label      = "Blessed"

  param "level" {
    type = number                # what it holds, as a procedure's param does
  }
}

action "bless" {
  # ...
  input "level" { ... }

  effect "status" {
    status  = blessed
    targets = input.who
    params {
      level = input.level        # worked out as the effect runs
    }
  }
}

# Elsewhere: a rule, a roll modifier's `when`, a bonus or an effect
effect "end_status" {
  for_each = [for i in statuses(self) : i if i.level != null && i.level <= 3]
  status   = each.status
  target   = self
}
```

* A `param` is written as a procedure's is: a `type` and a `default`. One with a `default` need not be given, and is that when it is not. A param which is in none of a status's `stores`, and has no attribute of its own, is not an attribute of its target: it is only the instance's, so it never replaces anything
* **`charming-rpg check`** holds each effect which starts a status it can see by name to what it declares: a param the status does not declare is an error where it is given, naming those it does, a param with no `default` which is not given is an error where the effect starts the status, and a value of the wrong type is an error. For a status worked out in play (`status = param.condition`) it can say only that some status declares what is given; the rest is held as the status starts, and halts the tick, saying which param, if a name is not declared or a param without a `default` is not given. A param cannot be named as what an instance already has (`stacks`, `charges`, `source`, and the rest of An instance has, or one of its `stores`)
* `instance.<name>` reads what was given, in every block of the status, as `instance.stacks` does, and of an instance from `statuses(e)`, e.g. `statuses(self)[0].level`: `charming-rpg check` knows it where some status declares it, and refuses a name no status declares. Of a status which does not declare it, `statuses(e)` gives an instance whose `<name>` reads `null`, so a condition compares against `null` first, as `i.level != null`
* The instance keeps them as it starts, and they are on the Timeline with it, in the `stored` of its `StatusStarted` entry, so Explain and an undo see them. A status which lands again on a target which has it, as its `repeat` says (`keep`, `longest`, `stack`), keeps the params of the instance already there, as it keeps its source; one which restarts has the new ones
* A status no effect started, as the GM starts one from the list of statuses, a grant gives, or a zone gives, has each param's `default`, or `null` where it has none
* Not built: a bonus is worked out as the instance starts and kept, so one which reads a param is worked out once, as one which reads `instance.stacks` is worked out again when the stacks change

## What a status can say

| Block or argument | What it does |
| --- | --- |
| `applies_to`, `label`, `description`, `visible` | What it can be on, and how it is shown |
| `stops_acting` | Its target cannot act while it lasts, and the reason says which (see Who cannot act in docs/dsl/entity-types.md) |
| `condition`, `counts_as` | One the GM starts by hand often, and the statuses it includes (see Statuses) |
| `group`, `repeat`, `max`, `per_source` | How it sits with others (see Several at once) |
| `bonus` | Adds to numbers of its target (see Bonuses and final values) |
| `final` | Sets numbers of its target after every bonus, e.g. a speed of 0 which nothing raises (see Bonuses and final values) |
| `values`, `stores` | Replaces its target's values: a form. `stores` is what the instance holds for itself, beside `stacks` and `charges` |
| `param` blocks | Values the effect which starts it gives, read as `instance.<name>` (see A status's own params) |
| `rule` blocks | What it does as play goes on, e.g. a poison stinging each turn (see Rules of a status) |
| `roll_modifier` | Blocks, any number; each changes rolls while it lasts (see A status's own roll modifiers and charges) |
| `closes`, `removes`, `adds` | Slots which read as empty, and actions taken away or given |
| `pins` | Holds its target where it is, e.g. a curse on an item (see Held in place) |
| `carried_by`, `carried_in` | An item which carries it, made as it starts and taken away as it ends (see Carried as an item) |
| `charges`, `until`, `ends_on` | How it ends by itself (see How one ends) |
| `on_start`, `on_end` | Effects when it starts and ends |
| `zone` | An area around its target while it lasts (see Zones in docs/dsl/maps.md) |
| `refuses`, `require` | Statuses its target cannot have, and actions it forbids (see Immunity) |

* A status has no `attribute` blocks: what an instance holds for itself is its `stores`, with `stacks` and `charges`
* A status has no `order`. Within each stage of reading a value, instances apply in the order they started, so the latest form is on top
* Inside every block of a status, its rules included, `self` is its target. `instance` is the instance, and `source` is short for `instance.source`
* An instance has `target`, `source`, `origin`, `use`, `stacks`, `charges`, `left`, `status`, `condition`, `stops_acting`, `name` and `description`, and what its status stores and the params it declares. `charming-rpg check` refuses any other: of an instance whose status it knows, e.g. `instance`, what that status does not store, and of one from `statuses(e)`, what no status stores

## How one ends

* By `end_status`, an edit by the GM, `lasts`, or a `group` or `repeat`
* **`lasts`** is held by the instance, so an instance which has gone cannot be ended by mistake
* **`until`** is a condition, with `self` its target, checked where a `becomes` is, at the end of a Pass, and after a GM's edit, so a GM's edit which makes it true (a score raised, a status taken off, one given whose `until` already holds) ends the status at once, with the edit as its cause, not at the next Pass. It works with no Game Time, for games which have none
* **`ends_on`** ends it at an event, for durations which are about turns:

```hcl
ends_on {
  turn_end = source              # or turn_start; source or target
  next     = true                # optional; not the end of a turn already going
}

ends_on {
  event = woken                  # any event
  of    = target                 # optional; target (the default) or source
}
```

* `turn_start` and `turn_end` are short for `engine.turn_started` and `engine.turn_ended`, sent to the source or the target. They need a game system with `turns`. `next` is only for `turn_end`: a status started during its source's turn, with `turn_end = source` and `next = true`, lasts to the end of the source's next turn, the way "until the end of your next turn" does in most games with turns. One started as that turn ends waits for none
* The GM starting a status may give it an `ends_on` of its own, as `turn_start`, `turn_end` or `turn_end` with `next`, of its target (see The GM starting a status in ENGINE.md)
* An event sent to no one, e.g. the time event, reaches every instance
* An instance ends when its event is heard, before the rules on it run. A status can have several `ends_on` blocks, and the first to happen ends it
* **`charges`** ends it after it has been used that many times
* **Its target removed** removes it, with no `on_end`
* **Its sustain ending** ends its whole use, on every target (see Sustaining)
* `on_end` runs at once, as part of what ended it

A status's `description` is what players read when they point at it.

A status with `condition = true` is one of the game's conditions, which a GM starts and ends by hand at the table: a fifth edition game's 15, a card-initiative game's Shaken and Distracted. The GM's list of statuses to start puts them first, and `instance.condition` reads it, so a form can show them first or alone (see The GM's table on the page in docs/page/gm-screen.md). It changes nothing about how the status works.

A status with `stops_acting = true` stops its target acting while it lasts, whatever its type's `acts` says (see Who cannot act in docs/dsl/entity-types.md): Pipsqueak's Insensible, a fifth edition game's Incapacitated. An action of the target is listed unavailable with the status's label, and its `description` if it is one line, as the reason, and `instance.stops_acting` reads it, so a sheet can show such statuses where it shows conditions. One which lasts while a score is nonzero says so in `until`, as Pipsqueak's Insensible does (`until = self.WIL > 0`), and its `description` says how it ends. `until` is read at the end of a Pass, so a GM's edit of the score, which sets nothing off, ends it at the next Pass.

## Immunity

A creature can be immune to a status, and a status can keep another off while it lasts. Most immunity is one of the two declared forms; anything else is a `require`. Each is asked before every start, whether by an effect, a rule, a zone or the GM's edit. A status refused starts nothing.

```hcl
entity_type "creature" {
  attribute "IMMUNE_CONDITIONS" {
    type    = set(status)               # statuses, checked by name, e.g. [status.poisoned]
    default = []
  }
  immune_to = self.IMMUNE_CONDITIONS    # optional; an expression over `self` giving statuses
}

status "petrified" {
  applies_to = creature
  label      = "Petrified"
  refuses    = [poisoned]               # optional; statuses kept off while it lasts
}

status "frightened" {
  applies_to = creature
  label      = "Frightened"
  require {                             # any number; asked in order
    condition = source == null || source.SIDE != self.SIDE
    reason    = "${self.name} is not frightened of an ally."
  }
}
```

* **`immune_to`** on an entity type gives the statuses its entities cannot have. It is worked out when asked, so a stat block, a feature or a form can change it. A type which extends another has both. It must give statuses
* **`refuses`** on a status names statuses which cannot start on its target while it lasts. A status cannot refuse itself
* **`counts_as` is followed**: immunity to, or refusing, Incapacitated refuses Paralyzed, which counts as it
* **`require`** on a status says what else must hold, as an action's does: `self` is the target and `source` who would start it. There is no `instance` yet. The first which fails refuses it, with its `reason`
* **`status.x.label`** is its label, as the page calls it, e.g. "Poisoned", for a list such as a sheet's immunities: `[for c in self.IMMUNE_CONDITIONS : c.label]`. In text a status is still its key
* **`immune_to(e, s)`** says whether `e` is immune to status `s`, by its type's `immune_to` and its statuses' `refuses`. It asks as the engine does, so a label can say "Sting (immune)". It is false of `null`
* **A refused status** starts nothing: no stack is added and nothing lasts longer. It is `StatusRefused` on the Timeline, with its reason, "Goblin is immune to Poisoned." or "Goblin is Petrified, which keeps off Poisoned." The Event Log shows it where the target can be seen. The effect and the action go on
* **The GM's edit** is refused with the reason, unless it says to start it anyway (see GM edits in docs/engine/gm.md)
* Becoming immune does not end a status already on: content ends it, with `until` or a rule, where its game says so

## Held in place

A status with `pins` holds its target where it is, as a curse holds an item in the paw which took it. SRD text such as "binds to the mouse who first holds it, and cannot be removed from the mouse's inventory" is one.

```hcl
status "cursed" {
  applies_to = item
  label      = "Cursed"
  pins       = "${self.name} is cursed, and will not leave ${self.location.name}'s paw."
}
```

* **`pins`** is text, worked out on the target as `self` (and `instance`), and is the reason said when something would move it. It is the status's only part in this: that the target stays, and why
* **No move takes it away**: a `move` effect of an action or a rule, a player's drag, or a GM's `move` or drag, the target's walk, or a `draw` of it. The tick halts with the reason (the action is rejected, and the Timeline says why), and nothing moves. A move which leaves it where it is, and what holds it moving, are not stopped. `remove` is not a move: ending an entity is the game's own choice, with a rule of its own
* **The curse is the status**: while it lasts the target stays, and when it ends, by `end_status`, `lasts`, `until` or the GM's End, the target is free. A game starts it as it starts any status, and writes what lifts it, e.g. a rule or an action with a `require`
* **The GM can force it**: the GM's Move on the page says the reason, "Rusty nail sword is cursed, and will not leave Pip's paw. Move it anyway to override.", and asks. Forced, in the API `{"kind": "move", ..., "anyway": true}` (`Edit::MoveAnyway`), the item moves, and the Timeline's move says "forced by the GM past: Rusty nail sword is cursed, and will not leave Pip's paw." The GM can instead end the status. Other GM edits which place something (`place`, `unplace`, taking it off the map) are refused as a move is, with no way to force them: move it with Move, or end the status
* `charming-rpg check` holds `pins` to text, worked out on the target
* Not built: a status which holds its target against being removed or changed in other ways than where it is, e.g. against `set`

## Carried as an item

Some games keep what ails a creature as a card in its pack, e.g. a mouse game's Conditions: a card in the inventory which gives its status while it is carried (see What a definition gives in docs/dsl/abilities.md). A status can name its card, so starting it by hand, or by an effect, makes the card:

```hcl
status "frightened" {
  applies_to = creature
  label      = "Frightened"
  carried_by = definition.frightened_card    # the item which carries it
  carried_in = conditions                    # a slot or container of the target, which grants
}

definition "frightened_card" {
  type = condition_card
  name = "Frightened"
  grant "frightened" {
    status = frightened
  }
}
```

* **Starting it** (by `status`, or the GM's Start in the status list) makes an item of `carried_by` in the target's `carried_in`, and the item gives the status as its grant does, at once. A started status's own `lasts`, `until`, `source` and params are not carried over: what the item gives is the grant's, which lasts while the item is held
* **Ending it** (by `end_status`, `lasts`, `until`, a group, or the GM's End) takes the item away, as an effect `remove` does, and it is on the Timeline. The GM's End of a status an item gives is not refused, as it is for any other grant: it ends the status and the item. What ends it as its item goes (put down, moved out, given away) leaves the item where it went
* **A target with no such slot or container** takes the bare status, as before. So does a start by the item's own grant. A target which carries the item already makes no second: starting it again does nothing
* **An item which cannot go there**, e.g. a full container, halts the tick with the container's own reason, as any move would
* `charming-rpg check` holds the keys together: `carried_in` needs `carried_by`, and the other way; `carried_in` must be a slot or container of the type the status applies to, or one of its types, which holds the definition's type, and which grants (a slot always does, a container with `grants = true`); and the definition must have a `grant` which gives this status

## Statuses which set each other off

`on_start` and `on_end` run within their effect, not in a later Pass, so the limit on Passes never sees them. A status whose `on_end` starts itself again would be recursion, which Language limits 1 forbids. So `charming-rpg check` builds a graph of which statuses each status can start or end. It refuses a cycle in that graph and names it, as it does for functions and procedures. A status points at another when its `on_start` or `on_end` can, directly or through procedures:
* start it, or end it, with `status`, `end_status` or `end_sustain`
* start one in the same `group`, which ends it, or the same status, which follows `repeat`

`end_sustain` points at every status any effect starts under that sustain, or, where it names one use by id, under any sustain. `end_status` with `use` is not followed, because which statuses a use holds is known only in play; ending only removes instances, so it cannot loop by itself. A status given as a value, rather than named, is not seen by this check (see Statuses as values).

So a chain of statuses within one effect is at most as long as the statuses a game has. A status which comes back does so through a rule or time, in a later Pass, as any other repetition does. As a guard, starts and ends nest at most 100 deep within one effect. It does not count every start, because a status on many targets starts many.

## A status's own roll modifiers and charges

A status can change rolls while it lasts, with `roll_modifier` blocks of its own, as many as it needs, and be used up:

```hcl
status "vexed" {
  applies_to = creature
  label      = "Vexed"
  charges    = 1                 # optional; it ends once used this many times

  roll_modifier {
    holder   = "rolled_against"  # rolls against whoever has it; "rolling" by default
    rolls    = [attack]
    rolls_by = source            # optional; only rolls its source makes
    when     = perceives(self, instance.source)  # optional; read at each roll
    flag     = advantage         # or `add`, which may read the instance, e.g. -2 * instance.stacks
  }
}
```

* **A status may have several**, each counting on its own, with its own `holder`, `rolls`, `rolls_by`, `when` and `flag` or `add`. One inside a status has no name, where a top-level `roll_modifier` has one. A fifth edition game's Blinded has two, as SRD 5.2.1 gives both halves, "Attack rolls against you have Advantage, and your attack rolls have Disadvantage":

  ```hcl
  status "blinded" {
    applies_to = creature
    label      = "Blinded"

    roll_modifier {              # its own attacks
      rolls = [attack]
      flag  = disadvantage
    }
    roll_modifier {              # attacks against it
      holder = "rolled_against"
      rolls  = [attack]
      flag   = advantage
    }
  }
  ```

* Each counts for the status's target, with no `applies_to` of its own: it is active while the instance lasts, and its `when`, if it has one, is true. `when` and `add` read `self`, the instance's target, `instance`, the instance, and `roller`, `target` and `origin`, as a top-level one does. One which reads `instance.stacks` grows as the status stacks, and one which compares `origin.id` with `instance.origin.id` counts only in the rolls of the act which started it. One whose `when` is false counts for nothing, spends no charge, and is not recorded: Explain and the Timeline say only which modifiers counted
* **Each time it counts in a roll, one of its `charges` goes**, when the roll is made, and the Timeline says so. A status spends at most one in a roll, however many of its modifiers count. One which did not count, because of its `stacking`, spends no charge. Working out a chance for a label spends nothing. `instance.charges` reads the charges left, or `null` on a status with no `charges`
* A top-level `roll_modifier` stays, for items and anything else which is not a status

A status which stacks makes its modifier grow with it:

```hcl
status "exhaustion" {
  repeat = "stack"
  roll_modifier {
    rolls = [d20_test]
    add   = -2 * instance.stacks          # reads the instance
  }
}
```

## Several at once

`group` says which statuses can be on a target together: a new one first ends the last in its group, with its `on_end`. The same status again on the same target follows `repeat`:

| `repeat` | What happens | For example |
| --- | --- | --- |
| `"restart"` (default) | The first ends and it starts afresh | Off balance |
| `"keep"` | Nothing happens, and the first goes on | Immune once applied |
| `"longest"` | One instance, with the later end. No end counts as longest | Most timed effects |
| `"stack"` | One instance, with one more of `stacks`, up to `max` | Exhaustion levels, bleeding 3 |
| `"separate"` | A new instance each time, up to `max`, which it must have. Going over ends the oldest. `per_source = 1` lets each source have one, restarting its own | Several poisons, each running out |

* `"longest"` keeps the first instance, with the later end. Anything else about it stays as the first
* Going over `max` with `"stack"` keeps `stacks` at `max`. With `"separate"` it ends the oldest, with its `on_end`. `charming-rpg check` refuses `"separate"` with no `max`, because each instance is an entity, and nothing else stops a tick making them without end
* `end_status` with `stacks = 1` takes off that many stacks, so "loses a level after a rest" needs no more than a rule. An instance ends at none
* `group` names a declared `group` block, so a misspelt one is a load error, not two forms stacking. Its `label` is what the page shows, e.g. "Sheep ends Bear (Form)":

```hcl
group "form" {
  label = "Form"                 # optional
}
```

There are three ways of stacking. A game picks the one which fits what it means:
* **Different effects which add**: no `stacking`, or a `"sum"`
* **The same effect, stronger**: `repeat = "stack"`, one line on the sheet with a number
* **The same effect, several times over**: `repeat = "separate"`, one line each, ending separately

`instance.stacks` can be read in a `bonus`, e.g. `SPEED = -2 * instance.stacks`, and the bonus is worked out again when the stacks change. A status which does not stack has one.

## Bonuses and final values

A status can add to numbers of its target, and set numbers which nothing raises:

```hcl
status "blessed" {
  applies_to = being
  label      = "Blessed"

  bonus {
    stacking = morale       # optional; without one, it always adds
    DEFENCE  = 1            # each attribute, and what it adds
  }
}

status "grappled" {
  applies_to = creature
  label      = "Grappled"

  final {
    SPEED = 0
  }
}
```

* **A value is read in four named stages**: what is stored or derived, then the forms (`values`), then the bonuses, then `final`. There are no other stages
* **A bonus is worked out once, when its instance starts**, with `self` its target, and kept. So it is exact and needs no source later. With `live = true` it is worked out when read. `charming-rpg check` refuses a `live` bonus which could read itself, through live bonuses and derived attributes, by attribute name, whoever it is read on
* A change to a stored attribute lands underneath, and the bonus stays on top
* **`final`** is written as `values` is, for numbers only. In it, `under.X` is the value with its bonuses, and the `final` of instances beneath, for the `X` it sets only, e.g. `SPEED = min(under.SPEED, 0)`
* `under.X` in `values` has the bonuses of the instances beneath, and `underlying(x).X` has none
* A status may have several `bonus` blocks, e.g. one under a `stacking` and one which always adds
* A bonus is written as `values` and `final` are, an attribute and what it adds. Lower case names are the bonus's own (`stacking`, `live`), and capitals are attributes
* Within each stage, instances apply in the order they started. There are no numbered stages, and no way to add one after `final`
* A bonus is worked out again when the instance's own attributes change, e.g. its `stacks`, because they are part of it, and the Timeline records the new value. Nothing outside the instance changes it, so a bless from a caster who dies gives the same +1. A `live` bonus reads `source` as nothing once the source has gone
* `charming-rpg check` refuses a `bonus` on anything but a number. Its check of `live` bonuses works across every status: if a live bonus on `X` reads `Y`, and any bonus or derived attribute on `Y` reads `X`, it is a load error naming the cycle, even where no world could put both on the same entities. A read on `self`, `source` or `target`, or further along, e.g. `self.hand.X`, counts as a read of its last name. So no cycle of bonuses is ever found only in play
* `final` cannot be stored into: a change lands underneath, as for a bonus. `under` in `final` holds only the `X` it sets, and `charming-rpg check` refuses any other

## Stacking

**Numbers add unless a game says otherwise.** A `stacking` names the cases which do not:

```hcl
stacking "morale" { combine = "highest" }     # the highest bonus and the worst penalty, each once
stacking "dodge"  { combine = "sum" }         # all add, and can be named
stacking "cover" {                            # all add, up to a limit
  combine = "sum"
  cap     = self.LEVEL                        # read on the entity whose number it is
}
stacking "luck"   { combine = "first" }       # the first, in the order its instances started
```

* A `cap` holds the total within it both ways: bonuses to `cap`, and penalties to `-cap`. It is 0 or more, as a negative one would turn a penalty into a bonus: one which works out below 0 halts the tick ("a `cap` is 0 or more"). `charming-rpg check` does not refuse it
* Different `stacking` names always add to each other
* The set of `combine` choices is closed. A new one is added when a game needs it
* A `roll_modifier` can name a `stacking` too: `"first"` counts the first which applies, `"highest"` one flag and the highest and lowest numbers added, and `"sum"` all of them
* Only a plain number can be compared before the roll, so under a `"highest"` stacking `charming-rpg check` refuses a roll modifier's `add` which is anything else, dice or an expression
* `"first"` takes the first active, in a defined order: a status's bonuses and modifiers by when its instance started; other roll modifiers by block, then entity
* A `stacking` is declared, so `charming-rpg check` finds a misspelt one, which would otherwise silently add up
* A `cap` is not applied to roll modifiers' additions, only to bonuses

For example, with `DEFENCE` 12:

| Effect | Bonus | `stacking` | Counts |
| --- | ---: | --- | ---: |
| Blessed | +1 | morale, highest | No |
| Heroism | +2 | morale, highest | +2 |
| Cursed | -1 | morale, highest | -1 |
| Shield | +2 | none | +2 |
| Dodging | +1 | dodge, sum | +1 |
| Parrying | +1 | dodge, sum | +1 |

`DEFENCE` reads 17.

## Sustaining

A `sustain` block is a kind of effort a source keeps up, e.g. concentration, a stance, or companions bound. It is a category on the source, as `group` is on the target. A status effect names it:

```hcl
sustain "concentration" {
  applies_to = being
  label      = "Concentrating"
  limit      = 1                   # optional; how many uses at once, read on the source
  when_full  = "end_oldest"        # or "choose" or "refuse"
  while      = !self.UNCONSCIOUS   # optional; read on the source, or it all ends
}

action "bless" {
  # ...
  effect "status" {
    status  = blessed
    targets = input.targets
    sustain = concentration
  }
}
```

* **A use is what is counted, not an instance**: a Bless on three targets is one use. When it ends, all three end, wherever they are, each with its `on_end`, and the Timeline says why
* **One act, one use**: what one act starts, with the same sustain from the same source, is one use, however many effects start it, e.g. a fifth edition game's Confusion, whose targets each save in a rule of their own (`spell_save`) and are confused while the caster concentrates. Another act is another use
* **One kept up or not**: `sustain = row.HELD ? concentration : null` is kept up only where its condition holds, read with the effect's other arguments, so one effect serves both the spells of a table which are concentrated on and those which are not. It is one sustain by its name, or nothing: which sustain it is stays known as the game loads, as `end_sustain`'s loops are found by it, so `charming-rpg check` refuses a condition which chooses between two
* **Going over the limit**: `"end_oldest"` (the default) ends the oldest uses until there is room. `"choose"` asks the source through a Prompt about each use in turn, oldest first, whether to end it, and refuses the new one if every answer is no. `"refuse"` refuses the action, and the action list shows it unavailable. Only a new use counts: a status which only keeps, stacks on or lengthens the one there, or which has no targets, needs no room
* **Warning before it happens**: with `"end_oldest"`, an action which would end a use says so in its label, e.g. "Bless (ends Haste)". It never names a use the player cannot see
* **`while`** is read on the source at the end of each Pass: when false, all its uses of that sustain end. A `limit` which reads less than the uses kept up, e.g. after a level is lost, ends the oldest then too
* **Keeping track**: `sustaining(e)` and `sustaining(e, sustain.concentration)` list the uses `e` keeps up, oldest first, each with `id`, `sustain`, `source`, `started`, `due`, `instances` and `made`
* **Breaking it** is done by a rule with `end_sustain`, so each game has its own, e.g. a save when hurt
* **The source removed** ends what it sustains
* **Stopping**: the source can always stop one. The engine offers it `end_sustain` among its actions, one for each use it keeps up, with no cost and out of turn, e.g. "Stop Concentrating: Blessed (2 targets)". A game's own action cannot have that name
* `limit` is an expression, read on the source. With none, there is no limit

Other games use the same blocks:

| Game's idea | How it is written |
| --- | --- |
| One stance at a time | `limit = 1`, `when_full = "end_oldest"`, sustaining a status which is not timed |
| Maintained powers with a penalty each | No `limit`, and a `bonus` reading `length(sustaining(self))` |
| Sustain each turn, or it ends | `ends_on { turn_end = source }`, and an action which ends and starts it again |
| Up to three companions bound | `limit = 3`, `when_full = "choose"` |

## Keeping up what was made

A `create` with `sustain` makes something a use keeps up, e.g. a spectral weapon held by concentration, and with `lasts`, something which goes after a while (see Zones in docs/dsl/maps.md):

```hcl
effect "create" {
  definition = definition.spiritual_weapon
  to         = self.location
  at         = input.there
  sustain    = concentration     # optional; kept up by the one acting, or `source`; or `cond ? concentration : null`
  lasts      = 10                # optional; units of Game Time
}
```

* **A use of its own**: what one `create` makes is one use, as the instances one `status` effect makes are. It makes room under the sustain's `limit` as a status does, and an action which would end another use says so in its label. `sustaining(e)` lists it, with what it made as `made`, and the engine offers to stop it
* **Going**: when the use ends, or its time is up, what it made goes. It leaves the order of turns, what it holds is put where it stood, an attribute anywhere which names it no longer does (`null`, or gone from a list), and an event scheduled for it is dropped, each on the Timeline. So it never halts the tick, whereas a `remove` of something still named would
* **Removed some other way**, by `remove` or the GM, it is taken out of its use, which ends with the last thing it made
* **The source removed** removes what it kept up, as it ends what it sustains
* A sustain's `limit`, `while` and `when_full` count what was made as they count instances. The sheet's uses and the engine's action to stop a use list it too. A use ends when it has no instances left and nothing made left, recorded as `UseEnded` with no status. The GM's `end_sustain` edit ends what a use made, as well as its instances
* Spiritual Weapon is one `create` with `sustain`, with no status and no rule: it goes the moment concentration ends

## Rules of a status

A status which does something as play goes on, e.g. a poison which stings each turn, has `rule` blocks inside it:

```hcl
status "poisoned" {
  applies_to = being
  label      = "Poisoned"
  repeat     = "stack"
  max        = 5

  rule "sting" {
    on = engine.turn_started     # an event sent to its target
    of = target                  # optional; target (the default) or source

    effect "change" {
      values {
        LIF = -instance.stacks
      }
    }
  }
}
```

* It is written as any rule is, but with no `applies_to` (the status says what it is on) and no `becomes`. It hears events sent to its target, or with `of = source` to its source, and events sent to everyone, e.g. the time event
* It runs once for each instance, with `self` its target, `instance` the instance and `source` where it came from. One whose instance ended earlier in the Pass does not run
* **It is about the instance's own life.** Its effects change only its target and the instance: `set`, `change` and `reset` on `self` or `instance`, `status` and `end_status` on `self` (not `end_status` with `use`, which reaches other targets), `emit` and `schedule` to `self`, and changes to the roll being made. It may call a procedure, whose effects are held to the same with its arguments put in: `effect "damage" { target = self }` may change `param.target`, and not `param.attacker` given `source`. `charming-rpg check` refuses anything else, so a status does not become an object which runs the game. A game which wants that writes a rule on an entity type
* The Timeline names it with its status, e.g. `poisoned.sting`

## Statuses as values

A status reference is a value of its own kind (see References to blocks in docs/dsl/language-rules.md), so it can be a parameter, an input's option, a field or an event's argument. So one procedure serves every condition a save can give:

```hcl
procedure "save_or_status" {
  param "target" {}
  param "condition" {}                  # a status, e.g. status.poisoned

  effect "save" "resist" { ... }
  effect "status" {
    when   = !call.resist.held
    status = param.condition            # any expression which gives a status
    target = param.target
  }
}

effect "save_or_status" {
  target    = input.target
  condition = status.poisoned
}
```

* `status`, `end_status` and `has_status` take a bare name, or any expression which gives a status: a parameter, a field, `trigger.status`, a conditional, a lookup in an object of statuses. `charming-rpg check` holds to a status whatever it can see to be one (`status.x`, a parameter it can follow). One it cannot see is checked in play, where anything else halts the tick and says what it was
* The cycle check of `on_start` and `on_end` (see Statuses which set each other off) sees only statuses named. One given as a value is bounded in play by the tick's budget of steps (see The budget of steps in docs/engine/ticks.md)
