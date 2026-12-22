# Procedures and Functions

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

In a big game system, dozens of spells and class features follow the same few patterns: "save for half damage in an area", "a bonus while a condition holds", "N uses, recovered on a rest". Functions and procedures write each pattern once. Procedures can make rolls and give results to their callers (see Rolls in procedures and Results).

There are two kinds of reuse
* A **function** is a reusable calculation: it takes parameters and gives a value. Like every expression it is pure
* A **procedure** is a reusable group of effects, with its own requirements: it takes parameters and changes the world. It is used like a built-in effect

## Functions

```hcl
function "<name>" {
  label = "While attuned"         # optional; a condition the workshop offers on an item (see Conditions a game offers in docs/dsl/abilities.md)

  param "<name>" {
    type    = <type>              # optional; checked at load time where possible
    default = <value>             # optional; parameters without a default must be given
    label   = "Level"             # optional; what the workshop asks for, for a labelled function
  }

  let {                           # optional; values read as let.<name>, each reading those before it
    <name> = <expression>
  }

  value = <expression>            # parameters are available as param.<name>
}
```

Functions are called like built-in functions, e.g. in "Uugh!", one function can replace the two Derived Attributes `WEAPON_BONK` and `THROWABLE_BONK`

```hcl
function "bonk_of" {
  param "item" {}
  param "tag" {
    type = string
  }

  value = contains(param.item.TAGS, param.tag) ? param.item.BONK : 0
}

derived "HIT_BONK" {
  label = "Hit Bonk"
  value = self.STR + bonk_of(self.hand, "weapon")
}
```

* A function can only use its parameters, other functions and block references (e.g. `entity.rabbit`, `table.items`). It cannot use `self`, `input`, `trigger`, `this` or `roll`, or a caller's `let` values; anything it needs is passed in, so a function means the same thing wherever it is called. Its own `let` is its own
* Parameters without a `default` must be given. Unknown arguments, missing arguments, and arguments of the wrong type (where the type can be seen at load time) are load errors at the call
* The checker works out the shape of a call from the function's `value`, with the arguments' shapes, so `edge_dice(this.flags)` is known to be text
* The checker checks each function and procedure where it is defined, and again where it is used, with the shapes of the arguments, so a mistake such as an unknown attribute of a parameter is found. Each mistake is reported once, however often the function or procedure is used
* Functions can call other functions, but not themselves, directly or indirectly; recursion is a load error, so every calculation is guaranteed to finish
* A function may not have the same name as a built-in function, or one specified here and not built yet (`select` and `has`)
* A function's `let` names a part of its value, e.g. `half = floor((param.score - 10) / 2)`, read as `let.half`. Each is put into what reads it as the function is loaded, so the function is still one expression, and everything below holds of the expression as written out (see MVP36.md)
* For dependency analysis, a call is treated as its `value` expression with the arguments substituted, so `HIT_BONK` above depends on the hand, and on the held item's `TAGS` and `BONK`, exactly as before
* In play, a function is worked out with its parameters, not copied into the expressions which use it, and the Timeline records the call (see Function and procedure calls in docs/engine/timeline.md)

## Procedures

```hcl
procedure "<name>" {
  label = "<text>"                # optional; offers it to the GM as a reward an ending gives (see Procedures offered as rewards)

  param "<name>" {
    type    = <type>
    default = <value>
    label   = "<text>"            # optional; what the GM is asked, as a command's
    options = <list>              # optional; what the GM chooses from, as a command's
    option_label = "<template>"   # optional; each option in words, `each` being the option
  }

  require {                       # any number; see below
    condition = <bool expression>
    reason    = "<template>"
  }

  let {
    <name> = <expression>
  }

  roll "<name>" { ... }           # any number, as in actions

  result {                        # optional; values the caller reads, as call.<call name>.<result>
    <name> = <expression>
  }

  effect "<kind>" { ... }         # any number, including calls to other procedures
}
```

A call can be named, so its caller can read its results: `effect "skill_check" "throw" { ... }` is read as `call.throw.success`. Results which need a roll are known only after the roll, so labels and `require` conditions can use only those which do not (see Results).

A procedure is used as an effect whose kind is the procedure's name, with its parameters as arguments. In "Uugh!", the damage and the "already bonked" check shared by Hit and Throw become one procedure

```hcl
procedure "bonk" {
  param "target" {}
  param "amount" {
    type = number
  }

  require {
    condition = !param.target.BONKED
    reason    = "${param.target.name} already bonked"
  }

  effect "change" {
    attribute = param.target.LIF
    by        = -param.amount
  }
}

action "throw" {
  # label, actor, when, input and the "Nothing to throw in hand" require as before

  effect "bonk" {
    target = input.target
    amount = self.THROW_BONK
  }
  effect "move" {
    entity = self.hand
    to     = self.location
  }
}
```

* **Requirements are shared:** when an action uses a procedure, the procedure's `require` blocks count as the action's requirements, with the action's arguments filled in. So Throw is listed as "unavailable: Rabbit already bonked" without the action repeating the check. When a rule uses a procedure and a requirement fails, the effect fails like a failed transition (see STATES.md): it is skipped and recorded on the Timeline
* **Context:** inside a procedure, `self` is the caller's `self` (the actor, or the entity a rule belongs to); everything else, including inputs, is passed as parameters
* **Timing:** a procedure call is part of its caller's single moment (see When effect arguments are evaluated in docs/dsl/language-rules.md). Its arguments, values, rolls, and the arguments of the effects inside it, are all worked out against the world as it was before any of the caller's effects ran. Its effects then run in place of the call, in order
* **Nesting and recursion:** procedures can use other procedures, but not themselves, directly or indirectly
* **`when` on a call**: a call can have `when`, like any effect. A call whose `when` is false makes no rolls, runs none of its effects, and has no results (see Results)
* Watchers cannot call procedures, as watchers can only emit
* **Names:** a procedure may not have the same name as a built-in effect kind, so `effect "move"` always means the built-in move. A procedure or function with a built-in's name, or defined twice, is a load error, and is left out (the first of two is kept), so the rest of the game is still checked against the built-in
* **Entity types from `when`:** a parameter without a type accepts any entity, so the checker knows only what the argument is. An effect whose `when` includes `is_a(param.<name>, entity_type.<type>)`, joined by `&&`, is checked with that parameter as that type, so it can use the type's attributes, e.g. `when = !roll.check.succeeded && is_a(param.target, entity_type.creature)` before startling a creature. A list's `if` does the same for its entry, so `[for i in self.pack : i if is_a(i, entity_type.weapon)]` is a list of weapons, whose attributes can be read. A rule's or an action's `when` does the same, for the whole rule or action, and so does an action's or procedure's `require`, for what comes after the requirements: its rolls, message, results and effects, but not its calls, as the calls which the requirements read are worked out first. An expression does the same: the right of `&&`, and the value before `:` of `? :`, are checked knowing what `is_a` showed of a path, so a function can read what only one kind has, e.g. a half-dragon's choice, `is_a(param.who, entity_type.half_dragon) ? param.who.DRACONIC_ORIGIN : ""`
* **Entity types of parameters:** an argument for a parameter with a type must be of that type, or of one extending it. An argument of a type which the parameter's type extends is not enough, e.g. a `being` for a parameter of `creature`, a type extending `being`, as the procedure may read what only a creature has. Where the caller knows more, it says so with `is_a` in a `when`, as above
* **Timeline:** the call is recorded as an entry, and is the cause of each effect inside it, so Explain can show "LIF 2 -> -1, from bonk, called by Throw"
* **Game system procedures:** game systems can build their own vocabulary of effects this way, e.g. a fifth edition game style game system could define `saving_throw`, `damage` (with damage types, resistance and temporary hit points) and `save_for_half`, so that a Fireball's effects are a single `save_for_half` with its area, ability, DC and damage dice

## Procedures offered as rewards

A procedure with a `label` is offered to the GM, by that label, among the rewards an ending can give (see Endings in docs/dsl/scenarios.md). The ending gives it with the values the GM gives, as `effect "<name>"` would, to each character in a seat or to one entity. Its parameters are asked for as a command's are (see Commands in docs/dsl/commands.md): each by its `label`, or its name if it has none, from its `options` if it has them, worked out in the world as the GM is asked, and with its `default` filled in. A procedure with no `label` is the game's own business and is never offered.

```hcl
# A fifth edition game: experience, from the GM's award or an ending
procedure "gain_xp" {
  label = "Experience"

  param "who" {
    type  = character
    label = "Who"
  }
  param "amount" {
    type  = number
    label = "XP"
  }

  effect "change" {
    attribute = param.who.XP
    by        = param.amount
  }
}
```

* Each parameter of a procedure with a `label` needs a `type`: a `number`, a `string` or a `bool`, as an offered event's; a definition of a type, `definition(item)`, offered by name as Give an item's is, or only those its `options` work out (see Commands in docs/dsl/commands.md); or one entity type, the one it is given to. At most one parameter is of an entity type
* `charming-rpg check` reports `options` on a parameter of a procedure with no `label`, as nothing asks for it; a parameter with no `type`, or of a type a form cannot give, such as a list; two parameters of an entity type; and an option written out which is not of the parameter's type, as for a command

## Rolls in procedures

* A procedure's roll blocks are made when the caller's values are worked out: first the caller's own rolls, then the rolls of each call in the order written, each call's rolls in its order. A procedure's own calls make their rolls when it does, in the same way. This order is fixed by the content, so replays give the same dice, and adding a procedure does not change the rolls of actions which do not use it
* Inside a procedure, `roll.<name>` means its own rolls only. `against` and `tags` work as in an action, so roll modifiers apply to rolls in procedures exactly as to rolls in actions. The roller is the caller's `self`
* A roll's `tags` may be worked out, e.g. `tags = concat([roll_tag.skill], param.tags)`, so one procedure can make rolls of different kinds for roll modifiers to match. Tags written out are checked at load time; worked out tags must give declared tags when the roll is made (see Roll tags and flags)
* Within a caller, the order is: the `let` values which need no roll, the caller's rolls, the `let` values which need them, then its calls in written order, each followed by the `let` values which need its results (see Let values before and after rolls)

## Results

```hcl
procedure "check" {
  param "chance" {
    type = number
  }

  roll "check" {
    dice     = "1d100"
    succeeds = this.total <= param.chance
  }

  result {
    chance  = param.chance
    success = roll.check.succeeded
  }
}

action "throw" {
  label = "Throw at ${input.target.name} (${call.throw.chance}%)"
  # ...

  effect "check" "throw" {
    chance = self.THROW
  }
  effect "bonk" {
    when   = call.throw.success
    target = input.target
    amount = self.THROW_BONK
  }
}
```

* A call is named with a second label, `effect "check" "throw" { ... }`, and the caller reads its results as `call.<name>.<result>`, e.g. `call.throw.success`, in `let` values after the rolls, the `message` and effects. Only what a `result` block gives can be read, so a change inside a procedure cannot silently break its callers
* Call names are unique within the caller
* After the call, `call.<name>.roll.<roll>` is also the procedure's whole roll
* **Before the roll**: a result which needs no roll can be read in `label` and `require`, e.g. `call.throw.chance` for "(40%)", and so can the flags of the call's rolls, as `call.<name>.roll.<roll>.flags`. A result which needs a roll there is a load error which names the roll. Which results need a roll is worked out from what they read, through other calls, as for `let` values
* **A call for each of a list**: with `for_each`, `call.<name>` is a list of the results of each call made, in the list's order, e.g. `targets = [for w in call.wards : w.target if !w.lost]` of `effect "ward_target" "wards" { for_each = param.targets, target = each }`. Each is read as `call.<name>.<result>` is, its `roll` too. One left out by its `when`, or by a requirement, is not in the list, so a result says whom it was for; with none made, the list is empty. Each call is made in full, its rolls and what answers them, before the next. How many there are is known only once they are made, so a `label`, a `require` or a roll which reads one is a load error. Not built: its requirements asked as actions are listed, so a call one refuses is left out as the action is taken
* Reading the results of a call whose `when` was false, or which was skipped because a requirement failed, gives `null`
* **When actions are listed**, a call's `when` is not used: its requirements always count, and its results which need no roll are worked out as if it were made. A call whose arguments need a roll is not worked out when listing, so a procedure with requirements cannot be given such arguments (a load error)

## Parameters which are attributes

A skill check improves the skill it used, so it needs the attribute itself, not its value:

```hcl
param "skill" {
  type = attribute(number)
}
```

* The argument is written as for an effect's `attribute`, e.g. `skill = self.THROW`. Anything else, e.g. a number, is a load error
* `param.skill` reads the attribute's value; `attribute = param.skill` in an effect changes the attribute itself
* A reference to an attribute exists only as a parameter. It cannot be stored in an attribute, a `let` value or a list, so the world never holds one
* A command's and an ask's parameters are never `attribute(...)` (see Commands in docs/dsl/commands.md and Asks in docs/dsl/asks.md)

## Generating actions and rules from tables

Many spells differ only in their numbers. `for_each` (see Tables in docs/dsl/tables.md) is also allowed on `action` and `rule` blocks, so that one action, written once, can be generated for every row of a table, e.g. every damaging spell which uses `save_for_half`, with its area, ability and damage dice as columns. Spells with unusual effects are still written individually.
