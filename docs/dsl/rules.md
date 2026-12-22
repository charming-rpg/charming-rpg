# Rules and watchers

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

```hcl
rule "<name>" {
  applies_to = <entity type>        # optional; the rule belongs to every entity of this type
  on         = <event or action>    # what triggers the rule: an event (an action, not built); or, instead of on:
  becomes    = <bool expression>    # the rule runs once each time this changes from false to true
  let {                             # optional; values read as let.<name> by its when, message and effects
    <name> = <expression>
  }
  when       = <bool expression>    # optional; the rule is skipped if this is false
  rolls      = [<roll tag>, ...]    # optional, on a roll event; only for rolls with any of these tags
  priority   = "first"             # optional; "first" or "last", and between them if it does not say
  message    = "<template>"         # optional; written to the Event Log after the rule's calls, before its effects
  effect "<kind>" { ... }
}

watcher "<name>" {
  applies_to = <entity type>
  becomes    = <bool expression>    # edge triggered: fires when it changes from false to true
  effect "emit" { ... }             # watchers may only emit events
}
```

* A rule with `becomes` reacts to a change in the world rather than to an event, e.g. "when LIF drops to 0 or below, become Bonked". It runs once when its condition becomes true, not on every tick while it stays true. It is shorthand for a watcher which emits a hidden event, and a rule triggered by that event. The condition is checked at the end of each Pass, like a watcher's. The rule's effects run in the next Pass, like any rule's, so priorities and other rules still apply. Other rules cannot see the hidden event; to let them react, emit a named event as one of the rule's effects
* A `watcher` is the explicit form, for when only an event is wanted
* A rule's `let` names a value it reads more than once, e.g. `obstacle = obstacle_on(contents(self.map), trigger.region, self.PASSED)`, read as `let.obstacle`. Each may read `self`, `trigger` and those written before it, and is set once (Language limits 2). A value which the `when` reads, directly or through another, is worked out before the `when`. The rest are worked out only once the `when` holds, so a value may read what the `when` checks first, e.g. `in_reach(self, self.main_hand)` after `when = self.main_hand != null`. Each is on the Timeline, under the rule, with what it read. `becomes` cannot read them, as it is checked apart from the rule (see MVP36.md)
* A rule's `message` works like an action's: it can use `self`, `trigger` and the results of the rule's calls, and is written after the calls are made and before the effects run, so the Event Log tells what happened before what it caused, e.g. "Vorpal Bunny bite Uugh: rolled 20, needed 30 or less. Ow!" before "Vorpal Bunny's bite went from 30 to 30.1."
* Not built: a rule on an action, `on = action.hit`. The action emits an event to the one it acts on, and a rule on that event runs on them. For example, a rabbit which runs away when hit:

```hcl
action "hit" {
  # ...
  effect "emit" {
    event  = was_hit
    target = input.target
  }
}

rule "rabbit_runs_away" {
  applies_to = creature
  on         = was_hit
  when       = !self.BONKED

  effect "set" {
    attribute = self.DISTANCE
    value     = "far"
  }
}
```

* A rule with `applies_to` runs when an event targets an entity of that type, with `self` set to that entity, so it need not ask whether `trigger.target == self`. (An event sent to everyone has no target, and the rule runs on each of them.) On a roll event the target is the roller, so nor need it ask whether `trigger.roll.roller == self`. A reaction is offered whoever the event targets, so it says which it means with `actor_is` (see Reactions in docs/dsl/rolls.md)
* A rule without `applies_to` (e.g. in a scenario) sees every event
* Rules triggered by the same event run in order of `priority`: `"first"`, then those which do not say, then `"last"`. A number is refused (see Language limits 7). Rules with equal priority run in order of the path of the file they are defined in, then their position in that file, so the order is always the same however the files are loaded
* `rolls` is only for a rule on `engine.roll_made`, `engine.roll_resolved` or `engine.roll_settled`, and a reaction's `rolls` likewise. On any other event it is refused
* Watchers may only use `emit` effects, as described in docs/features/evaluation.md: turning a change in state into consequences is done by rules responding to the emitted event

## Origins

A rule can read the act its event came from, as `trigger.origin`, so content need not pass who did something from procedure to procedure (see Procedures and Functions in docs/dsl/procedures.md). The rules by which the engine carries it are in Origins in docs/engine/timeline.md. An origin is a record of a fixed shape:

| Field | What it is |
| --- | --- |
| `kind` | What sort of act: `"action"`, `"reaction"`, `"command"`, `"ask"`, `"turn"` or `"trigger"`, a map's trigger |
| `actor` | Who acted: the entity taking the action or reaction, the one an ask was answered for, or the entity whose turn the rules took. `null` for a GM's command, an ask's `together` and a map's trigger |
| `action` | The action, as a reference, e.g. `action.throw`; `null` for any other kind |
| `source` | The ability it was taken with (see Abilities in docs/dsl/abilities.md), or `null` |
| `id` | A number, the same for everything one act set off, and different for each act |

```hcl
# Provoking a beast makes it angry at whoever did it
rule "bite_back" {
  applies_to = beast
  on         = provoked
  when       = self.LIF > 0 && trigger.origin != null && trigger.origin.actor != null

  effect "set" {
    values {
      ANGER  = 3
      QUARRY = trigger.origin.actor
    }
  }
}
```

* **An act starts one**: an action, a held action as it fires (an action of its holder's), a reaction taken, a GM's command (one origin for everything it runs on), an ask's answer and its `together`, a turn the rules take, by `turns`' `event`, and a map's trigger as it fires. Whatever the act does carries it: an event it emits, directly or through a procedure, has it as its origin, and so does every rule on that event, and every event those rules emit in turn. So "Uugh!"'s `provoked`, sent by `bonk`, called by Hit, has Hit as its origin
* **A reaction** reads what it answers as `trigger.origin`, e.g. the attacker's action on a roll, and what it does is its own act, so an opportunity attack's damage is the one who struck, not the one who moved
* **`null` where nobody acted**: Game Time passing, a turn starting or ending, and the world or a chapter starting have no origin, and neither has what a rule on them sets off, even where an action asked for the time.
* **`becomes` and watchers**: a rule with `becomes`, and the event a watcher emits, act for whoever made what they noticed: the act behind the latest change, in the tick, to the entity whose condition became true. A rule with `becomes` reads it as `trigger.origin`, its only field
* **A map's trigger is an act of its own**, with no actor, so a dart trap's damage is nobody's. It reads what set it off, e.g. the walker's move, as `trigger.origin`, as a zone's trigger does
* **What lasts keeps it.** A scheduled event is emitted for the act which scheduled it, however many rounds later. A status's instance keeps the origin of the effect which started it, as `instance.origin`, and so does what `create` makes; a status the GM starts by an edit has none
* **What lasts acts for whoever uses it.** A status's rules and `on_end`, and a zone's triggers and the status it gives, are woken by something. If that is an act by the status's target, the zone's bearer, or whatever holds it in a slot or container, at any depth, what they do carries that act: its holder's own acts stay theirs. Otherwise (an act by anyone else, or none at all), it carries what made the instance, or what made the zone's bearer. `trigger.origin` is still the event's own either way

| Case | Woken by | What it does carries |
| --- | --- | --- |
| A poison stings as its target's turn starts | No act | Its poisoner's act |
| A status on a blade bites as its wielder strikes | The wielder's attack | The wielder's attack |
| An aura on an ally answers the ally's own attack | The ally's attack | The ally's attack |
| Fire Shield burns whoever hits the wizard | The attacker's attack | The wizard's casting |
| Spirit Guardians reach whoever walks in | The walker's move | The cleric's casting |
* **Read, never stored**: an attribute holds no group of values, so `charming-rpg check` refuses an attribute set to an origin. A `let` or a list may hold one for the rest of a rule, as nothing outlives the tick. Its `id`, a number, can be stored, and is what "once per casting" keeps, e.g. a fifth edition game's Elemental Affinity, which adds to the first damage roll of each casting
* **A parameter says what is not the act.** Kinetic Campus's `caught` keeps its `by`: the bully who caught a runner did not act, because patrols move as Game Time passes, with no origin. A rule which reads an origin says what `null` means for it
* **What has gone since**: an origin says what its act was. An actor removed since reads `null`, and so does an ability forgotten since; `kind`, `action` and `id` read as they were
* **A roll** has the origin of the act it is made in, as `this.origin`, `roll.<name>.origin` and `trigger.roll.origin`, whoever rolls it. A roll modifier reads it as `origin`, so a status can change the rolls of the act which started it, and no others, however many there are and whenever they come:

```hcl
# Heightened Spell: the saves of this casting are made with disadvantage
status "heightened" {
  applies_to = creature
  label      = "Heightened"

  roll_modifier {
    rolls = [saving_throw]
    when  = origin != null && origin.id == instance.origin.id
    flag  = disadvantage
  }
}
```

* `trigger.origin` is read in a rule, a reaction, a `ready` block's `when`, an event's message and a map's or zone's trigger; `instance.origin` wherever `instance` is, and of any instance `statuses(e)` gives; a roll's `origin` wherever its record is; and `origin` alone in a roll modifier's `when` and `add`. `charming-rpg check` knows its fields, and refuses any other, and `kind` compared with text which is not one of its kinds, e.g. `trigger.origin.kind == "attack"`
* The Timeline records each value a rule reads of it, as for any value. An origin read whole is recorded in words, e.g. `trigger.origin = Hero's strike (#21)`. Each event, rule run and roll records its own, and names it where its causes do not lead to it (see Entries in docs/engine/timeline.md)
