# Events

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

```hcl
event "<name>" {
  label = "<text>"          # optional; offers it to the GM, for a map's trigger to send (see Events a GM may send)

  param "<name>" {          # any number; values given when the event is emitted
    type    = <type>        # optional, as for a procedure's parameters (see Procedures and Functions in docs/dsl/procedures.md)
    default = <value>       # optional; parameters without a default must be given
    label   = "<text>"      # optional; what the GM is asked, as a command's
    options = <list>        # optional; what the GM chooses from, as a command's
    option_label = "<template>"  # optional; each option in words, `each` being the option
  }

  message = "<template>"    # optional; written to the Event Log when the event is emitted. Can use trigger
  on      = [<event>, ...]  # optional; events it is also sent with (see An event heard as several)
}
```

**Event arguments**: an `emit` gives the event's parameters in an `args` block, and rules on the event read them as `trigger.<name>`, beside `trigger.target`. The event's message can read them in the same way

```hcl
# Kinetic Campus: a patrol catches a runner. The patroller did not act, so
# who caught the runner is an argument, not the origin (see Origins in docs/dsl/rules.md)
event "caught" {
  param "by" {}
}

effect "emit" {
  event  = caught
  target = reached_by(self, contents(self.map))
  args {
    by = self
  }
}

rule "start_battle" {
  applies_to = runner
  on         = caught
  when       = is_a(trigger.by, entity_type.bully)
  # ...
}
```

* Unknown and missing arguments, and arguments of the wrong type, are load errors. `target` and `origin` are part of every event, so neither can be a parameter
* The Timeline records the event with its arguments, e.g. `event caught (by = Bully)`
* Not built: arguments changed by the rules handling the event, before a later rule applies them, which Resolution Pipelines need

## An event heard as several

An event's `on` lists the events it is sent with, ours or the engine's:

```hcl
# Each turn as it starts, as a fight ends, and each round outside turns
event "each_turn" {
  on = [engine.turn_started, engine.encounter_ended, round_passes]
}

attribute "REACTIONS" {
  type    = number
  default = 1
  refill {
    on = [each_turn]
  }
}
```

* Wherever one of them is sent, to an entity or to every one, the event is sent too, to the same, with the same `trigger` (its `target`, its arguments and its origin), so anything which hears events hears it: a rule's `on`, a `refill`'s, a recharge's, a status's `ends_on`, a reaction's and a ready action's. It is also read as sent by no one where one it is sent with is, as `engine.turn_started` is. The event it is heard with is not changed
* **Order**: an event's own rules run as they always did, and the event heard as it follows in the same Pass, once for each sending, each event once however many of its `on` were sent in that sending; two sendings, even in one action, are heard twice. Events heard as several, such as an event named in the `on` of another, come in the order the events are declared, nearest first. A heard event is not recorded on the Timeline of its own, for the one it is heard with is; what it sets off is, caused by that
* A refill on it which a turn starts is counted a budget of that turn, as one `on = engine.turn_started` is
* `charming-rpg check` refuses an event in its own `on`, or through others, and an `on` naming what is no event

## Events a GM may send

An event with a `label` is offered to the GM, by that label, among what a trigger the GM adds on a map can do (see Triggers in docs/engine/maps.md). The trigger sends it to whoever set it off, `trigger.entity`, as `effect "emit"` with `target = trigger.entity` would, with the values the GM gives. Its parameters are asked for as a command's are (see Commands in docs/dsl/commands.md): each by its `label`, or its name if it has none, from its `options` if it has them, worked out in the world as the GM is asked, and with its `default` filled in. An event with no `label` is the game's own business, such as a step of a rule, and is never offered.

```hcl
# A fifth edition game: a trap, sprung on whoever set it off, who makes the save (a trap sent so only goes
# off: a fifth edition game's recipe makes a `trap` entity, which can be found and disarmed)
event "trap_sprung" {
  label = "A trap"

  param "name" {
    type  = string
    label = "What it is"
  }
  param "ability" {
    type    = string
    label   = "Save"
    options = ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
    default = "DEX"
  }
  param "dc" {
    type    = number
    label   = "DC"
    default = 15
  }
  # ...
}
```

* Each parameter of an event with a `label` needs a `type`, which is a `number`, a `string` or a `bool`: shown as a number, a line of text, or a tick box, unless it has `options`. A `default` is of its type
* `charming-rpg check` reports `options` on a parameter of an event with no `label`, as nothing asks for it; an option written out which is not of the parameter's type, as for a command; and a parameter of another type, which a GM cannot give
* The GM gives a value for each parameter with no `default`, and a value not of its type, or not among its `options`, is refused, saying which
