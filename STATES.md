# Charming Activation States - Draft Specification

How Activation States (see Activation States in docs/features/inventory.md) are declared in the game definition language and run by the engine. Activation States are not part of the MVP; this specification builds on DSL.md, and keeps the rules it reserves (see Activation States and Text in docs/dsl/activation-states.md).

# Summary

* There is no separate state machine engine. Entering and leaving a state is an effect, run by the same tick, Pass, effect and Timeline machinery as everything else
* There are two kinds of state
  - **Derived states** are true or false because of the world, usually where the entity is (e.g. an item is *held* because it is in a hand slot). They have no transitions, and are recalculated like Derived Attributes
  - **Stored states** are entered and left explicitly (e.g. *attuned*, *lit*, *raging*), using the `transition` effect
* A stored state can say what must stay true while it is active (`while`); if that stops being true, the engine leaves the state automatically
* A state can prevent its entity from being moved, or from leaving the state (e.g. a cursed item), unless an effect is forced
* Rules, Watchers, modifiers and actions can declare which states they are active in (`active_when`)
* Every change of state, automatic or not, is an event and is recorded on the Timeline with its cause

# Kinds of State

| | Derived state | Stored state |
|---|---|---|
| Examples | held, worn, carried, stowed, in darkness, bloodied | attuned, lit, prepared, raging, a stance, dying, stable |
| True when | Its `when` condition is true | It has been entered and not yet left |
| Changed by | Changes to the world, e.g. a `move` | The `transition` effect, exclusive groups, and lost `while` conditions |
| Stored in the database | No; recalculated | Yes |
| Declared with | `derived_state` | `state` |

The guiding rule: if a state is just a description of where something is or what its attributes are, make it derived, so it can never disagree with the world. Equipping a sword is moving it into a hand slot; the sword is *held* because of where it is, not because a separate flag was set. Use a stored state only for something which is a choice or an event in the fiction (attuning, lighting, preparing, entering a stance).

# Declaring States

States are declared inside an entity type, and inherited by types which extend it.

## Derived states

```hcl
entity_type "item" {
  derived_state "held" {
    label = "Held"
    when  = self.located_in == "hand"
  }

  derived_state "stowed" {
    label = "Stowed"
    when  = self.located_in == "inventory"
  }
}
```

* `when` is a pure expression, like a Derived Attribute's `value`, and is part of the dependency graph
* `located_in` is a built-in attribute: the name of the slot or container the entity is in (e.g. `"hand"`), or `null` if it is directly in a place

## Stored states

```hcl
entity_type "item" {
  state "attuned" {
    label   = "Attuned"
    initial = false             # optional, default false; whether new entities start in this state

    while {                     # optional, any number; must be true to enter, and to stay in the state
      condition = self.state.worn
      reason    = "${self.name} must be worn to attune"
    }

    enter {                     # optional
      require {                 # any number; checked only when entering
        condition = length(select(selector.attuned_items, { holder = holder(self) })) < 3
        reason    = "${holder(self).name} cannot attune more than 3 items"
      }
      effect "<kind>" { ... }   # run after the state is entered
    }

    leave {                     # optional
      require { ... }           # checked only when leaving by a transition (not automatic leaving)
      effect "<kind>" { ... }   # run after the state is left
    }

    prevent "<kind>" { ... }    # optional; see Prevention
  }
}
```

* `while` conditions apply both ways: the state cannot be entered unless they are true, and it is left automatically when one becomes false (see Automatic Leaving)
* `enter` and `leave` `require` blocks are checked only for a `transition` effect, giving their `reason` if they fail
* Graphs of states (e.g. dying, then stable, then conscious) need no special syntax: a state which may only be entered from another uses a `require` on that state (e.g. `condition = self.state.dying`)
* `holder(e)` returns the nearest being which contains `e`, however deeply nested (e.g. through a backpack), or `null`
* The attunement limit above uses a named selector (see Selectors in docs/dsl/selectors.md):

```hcl
selector "attuned_items" {
  param "holder" {}

  from  = entity_type.item
  in    = param.holder
  depth = "all"
  where = each.state.attuned
}
```

## Exclusive groups

A group of stored states of which at most one can be active at a time, e.g. a fighting stance

```hcl
entity_type "character" {
  state_group "stance" {
    exclusive = true
    initial   = "neutral"        # optional; the state new entities start in

    state "neutral" {
      label = "Neutral"
    }
    state "aggressive" {
      label = "Aggressive"
    }
    state "defensive" {
      label = "Defensive"
    }
  }
}
```

* Entering a state in an exclusive group first leaves the group's active state, as part of the same transition. If leaving it is prevented, or its `leave` requirements fail, the whole transition fails
* Each state in the group is still read individually, e.g. `self.state.aggressive`
* Groups contain only stored states; derived states cannot be made exclusive by declaration, since their conditions decide them

## Starting states for entities

Scenario entities and definitions can list the stored states they start in, in addition to those marked `initial`

```hcl
entity "torch" {
  definition = definition.torch
  location   = entity.cave
  states     = ["lit"]
}
```

Starting states must satisfy their `while` conditions when the world is created; otherwise it is a load error.

# Reading States

As reserved in DSL.md

* `self.state.<name>` is `true` or `false`, for derived and stored states alike
* Readers do not need to know which kind a state is, so a game system can change a state from stored to derived (or back) without changing the rules which read it
* Reading a state is a dependency: anything which reads it is recalculated when it changes
* Views show an entity's active states by `label`, in declaration order (e.g. "Worn, Attuned")

# Transitions

Stored states are entered and left with the `transition` effect, in actions and rules

```hcl
effect "transition" {
  enter = input.target.state.attuned     # reference to the state to enter; or
  leave = self.state.raging              # reference to the state to leave (one of enter or leave)
  force = false                          # optional; see Prevention
}
```

* `enter` and `leave` are read as references (see References in docs/dsl/language-rules.md), naming the entity and the state
* A `transition` on a derived state is a load error, with a message explaining what to do instead (e.g. "`held` is a derived state; move the item into the hand slot instead")
* Entering a state which is already active, or leaving one which is not active, does nothing and is not an error (so rules do not need to check first)

When a `transition` effect runs, the engine
1. Checks the `while` conditions (entering only) and the `enter` or `leave` requirements, and any prevention (see Prevention)
2. For an exclusive group, leaves the group's active state first, applying steps 1 to 4 to it
3. Changes the state
4. Emits a `state_entered` or `state_left` event targeting the entity (see Events), and runs the state's `enter` or `leave` effects

If any check fails, the transition fails with the first failing reason. In an action, this rejects the whole action and rolls it back, with that reason; in a rule, the effect is skipped and the failure is recorded on the Timeline, since rules are not the User's choice.

## Actions which use transitions

Actions give transitions their player facing text

```hcl
action "attune" {
  label = "Attune ${input.target.name}"
  actor = character
  when  = self.state.awake

  input "target" {
    select {
      from  = entity_type.item
      in    = self
      depth = "all"
      where = !each.state.attuned
    }
  }

  message = "${self.name} attune ${input.target.name}."

  effect "transition" {
    enter = input.target.state.attuned
  }
}
```

When actions are listed, the engine checks each `transition` and `move` effect's requirements and prevention against the current state, so an action which would fail is shown as unavailable with the reason (e.g. "Attune Ring (unavailable: Ring must be worn to attune)"). This check is exact for the common case of an action whose state-changing effects do not depend on each other; when they do, the action can still be rejected when it runs, with the same reason.

# Automatic Leaving

At the end of each Pass, alongside Watchers (see Watchers in docs/features/evaluation.md), the engine checks every active stored state's `while` conditions against the settled state of the world

* A stored state whose `while` condition is now false is left automatically in the next Pass, as though by a `transition` effect run by the engine. Its `leave` effects run and a `state_left` event is emitted, with the change which broke the condition as its cause on the Timeline
* Automatic leaving ignores `leave` requirements and prevention: the world has already changed, so the state can no longer hold (e.g. a ring taken off by force is no longer attuned, whatever the ring would prefer). To stop the change in the first place, prevent the move or transition which would cause it
* Automatic leaving can cascade (e.g. losing *worn* ends *attuned*, which ends an effect granted by the attunement); each step happens in a later Pass, and the per-tick Pass limit catches loops
* Because conditions are only checked against the settled state at the end of a Pass, a brief change within a Pass (e.g. swapping one ring for another in the same action) does not end the state

Derived states need no automatic leaving: they are simply recalculated. Their changes still produce events (see Events).

# Prevention

A stored state can prevent things happening to its entity while it is active, e.g. a cursed sword which cannot be put down

```hcl
state "bound" {
  label = "Bound"

  prevent "move" {                       # prevent the entity being moved
    when   = self.state.held             # optional; default always
    reason = "${self.name} will not leave your hand!"
  }

  prevent "leave" {                      # prevent transitions out of this state
    reason = "The curse holds."
  }
}
```

* Kinds of prevention: `move` (moving the entity anywhere), and `leave` (transitions out of this state, including leaving it to enter another state in an exclusive group)
* A prevented effect fails with the prevention's `reason`, in the same way as a failed requirement
* An effect with `force = true` ignores prevention (e.g. a Remove Curse ability, or a GM override). Forced effects are marked as forced on the Timeline
* Derived states cannot prevent anything, as they are decided by the world rather than holding it in place

# Events

Every change of state emits a built-in event targeting the entity

| Event | When | `trigger` fields |
|---|---|---|
| `event.state_entered` | A stored state is entered, or a derived state becomes true | `trigger.target`, `trigger.state` (the state's name), `trigger.automatic` |
| `event.state_left` | A stored state is left, or a derived state becomes false | `trigger.target`, `trigger.state`, `trigger.automatic` |

```hcl
rule "torch_goes_out_in_water" {
  applies_to = entity_type.torch
  on         = event.state_entered
  when       = trigger.state == "submerged" && self.state.lit

  effect "transition" {
    leave = self.state.lit
  }
}
```

* `trigger.automatic` is true for derived state changes and automatic leaving, and false for `transition` effects
* Derived state changes are detected at the end of each Pass, edge triggered like Watchers, so a derived state which becomes true and false again within a Pass emits nothing
* These events need event arguments, which are not in the MVP (see Events in docs/dsl/events.md)

# What States Switch On: active_when

Rules, Watchers, modifiers (including text modifiers) and actions can declare when they are active

```hcl
modifier "ring_of_protection_ac" {
  applies_to  = entity_type.ring_of_protection
  attribute   = holder(self).AC
  add         = 1
  active_when = self.state.worn && self.state.attuned
}
```

* `active_when` is a pure expression, usually over `self.state`, but it may read anything (e.g. `self.state.worn && holder(self).state.raging`)
* An inactive rule is not triggered by events, an inactive Watcher does not fire (and its edge detection restarts when it becomes active), an inactive modifier does not change any value, and an inactive action is not listed
* Defaults per entity type: `default_active_when` on an entity type applies to everything declared for that type which has no `active_when` of its own, e.g.

```hcl
entity_type "item" {
  default_active_when = self.state.held || self.state.worn
}
```

* A change in what is active is a dependency change: modifiers switching on or off cause recalculation, as described in Recalculation in docs/features/evaluation.md

# Transitions Which Take Time

Some transitions take Game Time (e.g. donning armour takes 10 minutes, attuning takes a short rest). These depend on Time and Turns and Extended Actions (see docs/features/time.md and docs/features/abilities.md), and are specified here only in outline

```hcl
state "attuned" {
  enter {
    takes = duration("1 hour")

    interrupt {
      condition = holder(self).state.in_combat
      reason    = "Attunement interrupted"
      progress  = "lost"        # or "kept", to resume later
    }
  }
}
```

* While a timed transition is in progress, the entity is in a built-in derived state readable as `self.entering.<state>` (or `self.leaving.<state>`), which views can show with its progress
* The transition completes when its time has passed, unless an `interrupt` condition becomes true first
* `while` conditions are checked throughout, and failing one interrupts the transition

# Storage and Timeline

* Active stored states are saved with each entity (e.g. a `states` list in the entity's JSON), and change in the same transaction as the tick which changed them
* Derived states are not stored; they are recalculated when a world is resumed
* Each change of state is a Timeline entry: entity, state, entered or left, automatic or not, forced or not, and its cause (the effect, rule, move or broken `while` condition which led to it)
* Failed transitions and prevented effects are recorded with their reason
* Explain can show why a state is or is not active (e.g. "attuned: left automatically at tick 12, because worn became false when Uugh dropped the Ring") and why something is inactive (e.g. "Ring of Protection +1 AC: inactive, the ring is worn but not attuned")

# Load-time Checks

* Unknown states in `self.state.<name>`, `enter`, `leave`, `states` and `initial`
* `transition` effects on derived states
* `while` conditions which depend on their own state (e.g. "attuned while attuned"), directly or through other states
* Derived states in exclusive groups, or more than one `initial` state in an exclusive group
* Starting states whose `while` conditions are false
* `prevent` on derived states, or prevention kinds other than `move` and `leave`
* Two states with the same name on one entity type (including inherited states)

# Converting "Uugh!"

Uugh's hidden `AWAKE` attribute is a stored state in all but name. After this specification is implemented, it becomes

```hcl
entity_type "character" {
  extends = entity_type.being

  state "awake" {
    label = "Awake"
  }
}

action "wake_up" {
  label = "Wake up"
  actor = character
  when  = !self.state.awake

  message = "${self.name} wake up. ${self.location.description}"

  effect "transition" {
    enter = self.state.awake
  }
}
```

and the other actions use `active_when = self.state.awake` (or a `default_active_when` on actions for characters) in place of `when = self.AWAKE`. The Rabbit's `BONKED` attribute could likewise become a stored state entered by the `become_bonked` rule.

# Open Questions

* Should `default_active_when` be on entity types (as proposed), or set per kind of thing (rules, modifiers and actions separately), since an item's actions (e.g. "draw sword") often need to be available when its passive bonuses are not?
* Should exclusive groups be allowed to have no active state (as proposed, unless `initial` is set), or should a group always have exactly one active state?
* Is `located_in` (the name of the slot or container) enough for derived states, or do game systems need richer location tests, e.g. "in any armour slot"? Slots could be given tags (e.g. `slot "ring_1" { tags = ["ring", "worn"] }`) with a function such as `in_slot_tagged(self, "worn")`
* Should a derived state be allowed to have `enter` and `leave` effects (run when it becomes true or false), or should that always be done with rules on `state_entered` and `state_left` (as proposed)?
