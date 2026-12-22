# Abilities

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

An Ability Kind is an entity type with an `ability` block, and its definitions are its abilities. The engine knows nothing of rank or school: they are the kind's own attributes.

```hcl
entity_type "spell" {
  ability {
    holder   = caster                  # who can have them
    label    = "Spells"                # what the page calls the list
    uses     = self.USES               # optional; read on the ability, with `holder`: its uses before a recovery, or null for none
    recovers = [long_rest]             # optional; recoveries which give its uses back
    announces = true                   # optional; an action taken with one of its abilities sends engine.action_started as it begins (see Stopping an act in docs/dsl/rolls.md)

    ready {                            # optional; without it, every one held is ready
      label = "Prepared"
      limit = holder.WITS              # optional; how many can be ready at once
    }
  }

  attribute "USES" {
    type    = number
    default = 1
  }
}

definition "fire_bolt" {
  type = spell
  name = "Fire Bolt"
  USES = 3
}

definition "wand" {
  type   = item
  grants = [fire_bolt]                 # whoever holds it in a slot has these, always ready
}

definition "warden" {                  # a class, held in a slot, with its own LEVEL
  type = calling

  progression {                        # optional; grants by level, beside `grants` (see Advancement in docs/engine/characters.md)
    table  = table.warden              # keyed by level: a number, or a range
    level  = self.LEVEL                # read on the entity made from this definition
    grants = row.KNACKS                # a column of definitions; every row up to the level grants them
  }
}

recovery "long_rest" {
  label      = "Long rest"
  applies_to = caster

  refill {                             # optional; set on each who recovers
    MANA = self.MANA_MAX
  }
}

action "cast" {
  label   = "Cast ${source.name}"
  actor   = caster
  ability = spell                      # offered once for each spell its actor has ready
  costs {
    MANA = 1
  }
  # ...
}
```

* **Having one**: an entity or definition in the scenario lists them, `abilities = [fire_bolt]`, and as many as the `limit` allows are ready, in that order; `abilities_learnt = [fire_bolt]` lists those it knows and has not made ready, as `learn` leaves one, which a kind with a `ready` block only can have. Something made in play from a definition, by `create` or the GM, has the definition's abilities in the same way. In a definition made for each row of a table, `abilities = row.POWERS` reads a column of `list(definition)`, so each monster of a table has its own attacks. `learn` gives one in play, not ready if its kind has `ready`, `forget` takes one away, and `prepare` readies one or not. A character can be made with them, by a step which learns (see Choice processes in docs/dsl/choice-processes.md), and a library keeps them
* **An ability is an entity** on its holder, as a status's instance is: `source.USES`, `name` and `description` read as any entity's, and a selector `from` its kind finds it. It is in no place, so nothing which walks places meets it, and it goes wherever its holder goes
* **Granted**: what is held in a slot gives its definition's `grants`, and the abilities its `grant` blocks give while their `when` holds (see What a definition gives), with it as their source, always ready, checked at the end of each Pass and after a GM's edit. Each goes up through each slot, and each container with `grants = true`, to the first holder of the ability's holder type, and stops at a place, a container which does not grant, or a slot a status closes. So a subclass in its class's slot grants to the character holding the class, and a gem set in a sword to whoever holds the sword (see Advancement in docs/engine/characters.md). Something in a container gives nothing, unless the container says `grants = true`, as one holding a character's classes does. A grant which reaches no holder who can have it is not given
* **By level**: a definition's `progression` grants, beside its `grants`, each row of its table whose key is no more than its `level`, the abilities in the column `grants` names. Granting is checked each Pass, so raising the level, by a GM's edit or a level gained, gives the next rows' grants at once, and lowering it takes them away. `charming-rpg check` holds the table to a numeric or ranged key, the column to definitions of abilities, and the level to a number, and refuses a `progression` on an ability. Numbers by level are lookups, not progressions, e.g. `lookup(table.fighter, self.FIGHTER_LEVEL).SECOND_WIND`. A subclass has a progression too, read the same way, so it grants as its class's level rises
* **Recharging**: a definition's `recharge` blocks say how an ability made from it gets its uses back, in place of its kind's `recovers`. `recharge { recovery = short_rest  gives = 1 }` gives back `gives` of them, dice or a number, on that recovery, or every use with no `gives`; `recharge { on = engine.turn_started  roll = "1d6"  needs = 5 }` rolls whenever that event is sent to its holder, while any use is spent, and gives every use back on `needs` or more. Each roll is on the Timeline, named `recharge`, caused by the recovery or the event. `charming-rpg check` holds a recharge to one of the two forms, to an ability whose kind has `uses`, and `gives` and `roll` to dice or a number. A recharge with `gives` as dice rolls them, and a number gives that many. A recharge `on` a turn's event hears it as a rule does, so the turn's events are sent to it. Not built: `recharge` in a kind's `ability` block, for every ability of the kind: a definition says it, and a `for_each` block gives it to each row of a table
* **Using one**: an action with `ability` is offered once for each ready ability of its actor which matches, then for each choice of its input, and `source` is the ability. Its id is in the action's inputs as `source`, so no input can have that name. An ability with no uses left lists the action unavailable, "Fire Bolt has no uses left". Anything else spends one with the `use` effect
* **Costs**: any action can have `costs`, which its actor pays from its attributes when it is taken. One it cannot pay is listed unavailable, "Mana: needs 2, has 1", or in the attribute's own words if it has `unpaid`, a template read on the entity which pays (`self`), e.g. `unpaid = "${self.name} has spent a spell slot on a spell this turn, and can spend only one."`: the same words wherever the message is used (the action listed unavailable, refused, Explain, the API's reason), so a `require` which says no more than a cost need not be written beside it. The template does not read the amount needed or had, as the words are the attribute's and say the same for each cost of it; a cost on a list uses the list's `unpaid` too. `charming-rpg check` holds it to text, on an attribute (a `derived` has no cost). Uses and costs are spent before the action's rolls, and not given back if it fails. A cost of an attribute which is a list of numbers spends one item of it, `SLOTS = { at = input.level - 1, by = 1 }`, as a spell slot of one level is spent from a pool of all nine; `charming-rpg check` holds such a cost to that form. A cost on a list is refused if that item has too few, as any cost is. A list attribute is refilled and added to as any value is, so a rest refills all nine at once, and a level applied as an edit replaces it (see Advancement in docs/engine/characters.md):

```hcl
attribute "SLOTS" {
  type    = list(number)                # spell slots left, by level from 1st
  default = [0, 0, 0, 0, 0, 0, 0, 0, 0]
}

action "magic_missile" {
  input "level" {
    options = [for l in range(1, 10) : l if self.SLOTS[l - 1] > 0]
  }
  costs {
    SLOTS = { at = input.level - 1, by = 1 }  # spends one of a list's items
  }
}
```

* **Another way to pay**: an action with `costs` may have `instead` blocks, each with a name and costs written as `costs` are, e.g. Haste's extra action, which only some actions may spend (SRD 5.2.1: "That action can be used to take only the Attack (one attack only), Dash, Disengage, Hide, or Utilize action"):

```hcl
action "dash" {
  costs {
    ACTIONS = 1
  }
  instead "hasted" {                 # only if ACTIONS cannot be paid
    HASTED_ACTIONS = 1
  }
  # ...
}
```

The action's own `costs` come first. If the actor cannot pay them, each `instead` is tried in the order written, and the first it can pay is paid, and no other. So a budget only some actions may spend is named by those actions, and no others can spend it. The name says how it was paid, and what the action does reads it as `paid`: `""` for its own `costs`, otherwise the name, e.g. `paid == "hasted"`, as a Hasted Attack action gives no Extra Attack. It is read by an action's effects, `message` and rolls, not by its `label`, `when` or inputs, which are worked out before anything is paid. An action listed says what it would cost as paid the way it would be, so "Hasted action" is shown where that pays; where none can pay, it says what its own `costs` are short of. What a modifier adds to the costs is added to each way. Each cost is on the Timeline as any is, so Explain says which budget went down. `charming-rpg check` refuses an `instead` with no name, a name used twice in one action, one with nothing to spend, one with no `costs` beside it, and a cost it holds as it holds the others (a number attribute of the actor, or one item of a list). Held to the Language limits: a declared block with a name and costs, tried in the order written (1, 7), each readable without running anything (6)
* `charming-rpg check` holds a kind to its shape: no slots, containers, `token`, `barrier` or `is_map` on its chain. It checks `abilities` and `grants` name abilities their holder can have, and that `source` in an action with `ability` is of its kind, and refuses `source` in one without

## What a definition gives

A definition's `grants` gives abilities, always. A `grant` block gives one ability or one status, and may say when, and whether the player is told:

```hcl
definition "ring_of_the_everbright_warder" {
  type        = wearable
  name        = "Ring of the Everbright Warder"
  description = "A ring of pale gold, warm to the touch."
  ATTUNEMENT  = true

  grant "ward" {
    status = everbright_ward              # or `ability`, one of them: what it gives
    label  = "While attuned: Wisdom 20, +2 AC"   # optional; what its sheet says it gives
    when   = while_attuned(self)          # optional; while it gives it
  }

  grant "radiance" {
    ability = everbright_radiance
    label   = "From 12th level, attuned: Radiance"
    when    = while_attuned(self) && from_level(self, bearer, 12)
    hidden  = true                        # optional; kept from the bearer's player until it is given
  }
}

status "everbright_ward" {
  applies_to = creature
  label      = "Everbright ward"

  bonus {
    AC = 2
  }
  final {
    WIS = max(under.WIS, 20)
  }
}
```

* **`status`** or **`ability`**, one of them, is what it gives. It goes to the first holder up the item's chain whose type the status `applies_to`, or which can have the ability, through slots and containers with `grants = true`, stopped by a place or a closed slot, as `grants` does (see Abilities). That one is its **bearer**
* **`when`** is a condition, with `self` the definition's entity and `bearer` the one it would reach. With none, it always gives. It is read at the end of each Pass and after a GM's edit, where grants are worked out
* **`label`** is what the item's sheet says it gives, with `self` and `bearer` as in `when`. With none, the status's or the ability's label is said
* **The instance a grant gives** has the item as its `source`. It starts when the grant holds, as the world or a chapter starts too, in a tick of its own caused by its start, so a cloak worn from the first gives its bonus at once; and ends, with its `on_end`, when it stops: the item is put down, taken off or moved, `when` turns false, or the slot is closed. The Timeline says it ended "no longer given"
* **While it is given, it stays.** `end_status`, and the GM's End, pass over an instance a grant gives, saying why on the Timeline, or to the GM: "Everbright ward is given by Ring of the Everbright Warder, so it lasts while that gives it." The GM ends it by what gives it: taking the ring, or editing its Attuned. An instance which ends otherwise is given again at the next Pass while the grant holds, unless another grant's instance of the same status, or one in its `group`, is on the bearer in its place, so two grants cannot replace each other for ever
* **Several of one**: two rings giving one status sit as two sources of it do, by the status's `repeat`, `group` and `max`: by the default, `"restart"`, the second replaces the first, and the bearer has one, which stays while either ring gives it; with `"separate"`, each ring gives its own, and their bonuses add
* **Explain names the item**: a status's part in a value says what gives it and the grant's `label`, e.g. "+2 from Everbright ward, given by Ring of the Everbright Warder: While attuned: Wisdom 20, +2 AC" (see Explain in docs/engine/explain.md)
* **A definition made for each row of a table** gives by a column, `status = row.GIVES`, and an empty cell gives nothing, so some rows give and others do not, as a fifth edition game's magic items do
* **A grant written apart**, at the top of a file, names the definition it is of with `of`. So a row which makes a definition keeps the simple stuff, and what the definition gives is written beside it, as a spell's row keeps its level and school, while an action which names the spell says what it does. The workshop's What it gives writes these, for a design's own row or block alike (see What it gives and Statuses in the Editor in PAGE.md):

```hcl
grant "ward" {
  of     = definition.fen_charm           # the definition it is of: a row's, or a block's
  status = fen_ward
  label  = "While attuned: +1 to saves"
  when   = while_attuned(self)
}
```

* It joins its definition as the game is loaded, after the definition's own grants, in the order of their files, and is checked as they are. One with no `of`, one whose `of` names no definition, or one of the same name as another of its definition's, is refused
* `grants = [...]` stays, for abilities always given. A definition may have both, and several `grant` blocks, each with a name of its own
* `charming-rpg check` refuses a grant with neither or both of `status` and `ability`, two of one name, one which gives what no type up any holder's chain could have, a `when` which is not a condition, and a `label` which is not text, and warns of a `hidden` grant with no `when`, which is given, and so shown, as soon as it is held. Not built: a grant in a `progression`'s table, as a level's grants stay abilities; and refusing a `when` which reads what has not been given yet, or one which reads, through derived attributes, what its own status changes, so it is given and taken in turn, which the limit on Passes stops

### Conditions a game offers

A GM making an item in the workshop does not write `self.ATTUNED && bearer.LEVEL >= 12`. A function with a `label` is a condition the workshop offers by that label, if its first parameter is named `item` and its second, if it has one, `bearer`. The workshop asks for its other parameters by their `label` and `options`:

```hcl
function "while_attuned" {
  label = "While attuned"
  param "item" {}
  value = !param.item.ATTUNEMENT || param.item.ATTUNED
}

function "from_level" {
  label = "From the bearer's level"
  param "item" {}
  param "bearer" {}
  param "level" {
    type  = number
    label = "Level"
  }
  value = param.bearer.LEVEL >= param.level
}
```

* The form's **When** offers "Always" and each such condition, and may take several, all of which must hold. It writes `when = while_attuned(self) && from_level(self, bearer, 12)`, and reads it back
* A function's `label` changes nothing else: it is called by name, as any function is. A function with a `label` and another first parameter is the game's own business, and is not offered
* A function's parameters take `label` and `options` as a command's do, for the form to ask with

### Hidden until it is given

* **For the bearer's player**, a hidden grant is left out of what the item is said to give until it is given. Once given, it is shown as any other, and stays shown even if it stops. What it gives, a status or an ability, is seen as any other once it is there
* **For the GM**, the item's grants are all listed, a hidden one marked so, with whether it gives now
* **Revealing sooner**: the GM's Reveal shows a hidden grant to the bearer's player from then on, an edit on the Timeline, `GrantRevealed`
* `hidden` hides the grant, not the item: what its `description` says, everyone reads. A secret goes in a grant's `label`
* What has been given once, and what has been revealed, is kept by the world for each item, so it holds across chapters. Not built: it does not go with an item into a library, as a library keeps a character's items by their definitions
