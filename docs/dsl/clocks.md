# Clocks

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A **clock** is a GM's progress track for the scene, which belongs to no character: the alarm being raised, a crew's heat, a countdown to the ritual, as a clocks-and-position game and graded-move games have them. A game system or a scenario declares it:

```hcl
clock "alarm" {
  label    = "The alarm"            # required; what the page calls it
  segments = 6                      # required; a whole number above 0
  visible  = viewer != null         # optional; who sees it besides the GM, with `viewer`; nobody else if it does not say
}
```

* It is read as `clock.alarm`, the number of segments filled, from 0. It is changed by `set` and `change` with `attribute = clock.alarm`, held between 0 and its segments
* As it fills, `engine.clock_filled` is sent to every entity, with `trigger.clock`, its name, so a rule can say what follows, e.g. `when = trigger.clock == "alarm"`
* The GM can set one directly, as an edit, which sets nothing off, as any edit does. Each change is on the Timeline, and in the Event Log for those who see it (see MVP36.md)
