# Turns

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A system can have turns, with a `turns` block in `system` (see Turns and Encounters in docs/engine/turns.md). Initiative gives an order of **slots**, and `fills` says who may use each one, because who acts is not always who rolled.

```hcl
system "s" {
  turns {
    mode    = "encounter"       # or "always"
    from    = being             # the entity type which takes part
    roll "initiative" {         # rolled for each, once; the highest goes first
      dice = "1d20"
    }
    fills   = self              # optional; who may fill the slot, by what it gives
    rank    = [this.succeeded, this.total]   # optional; orders the slots in place of the roll's total
    rank_says = "${this.succeeded ? "passed" : "failed"} its save"   # optional; why each is where it is
    acts    = !self.BONKED      # optional; who can take a turn now
    joins   = !self.BYSTANDING  # optional; who is ticked to take part in an Encounter unless the GM says otherwise
    actions = 1                 # optional; actions before a turn ends. 0 means until it is ended
    event   = take_turn         # optional; emitted for a turn the rules take
    rolled  = "once"            # optional; or "each_round", to roll the order again as each round starts
    order   = "rolled"          # optional; or "handed_on": whoever ends their turn chooses who goes next
    group   = self.definition   # optional; those giving the same value, not null, share one roll
    difficulty = danger         # optional; a function of the participants, saying how hard it is
  }
}
```

* An action with `free = true` does not count towards a turn's `actions`
* In `mode = "encounter"`, the `start_encounter` and `end_encounter` effects, or the GM, start and end one; outside one the system plays with no turns
* **Who takes part**: `with`, or the GM's choice. Otherwise those of `from` in the same place, or on the same map, as whoever started it: the entity whose action or rule it was, or for the GM, the seats' characters. In `mode = "always"`, every entity of `from`
* **`joins`** says who is ticked to take part unless the GM says otherwise, of those who could: those of `from` for whom it holds, read with each as `self`, e.g. `joins = self.SIDE != "neutral"` keeps a neutral standing by out of a fight, though the GM may tick it. It is read where the GM is shown Start's "Also taking part" ticked, and where the rules start an Encounter with no `with`. Without it, everyone who could is. **`acts` also keeps one who cannot act now out of the ticks the GM is shown** (a creature which is down, dead or fled from the last fight is not ticked again), though it is listed and the GM may tick it; the rules which start an Encounter with no `with` are not held to it
* **Joining and leaving**: `join_encounter` rolls for the newcomer, and their slot goes in by its total. A newcomer whose slot lands before the current slot acts next round. `leave_encounter` takes someone out: their slot goes, and if it was their turn, the turn ends. With nobody left, the Encounter ends
* **Handed on**: with `order = "handed_on"`, as in popcorn Initiative, whoever ends their turn may hand it to one yet to act this round, and that slot then comes next. The roll gives the order a round starts in, and one who chooses nobody hands the turn to the next slot. (see MVP36.md)
* **The order**: the GM can move a slot, and a player can delay to after a later slot, for good. Whose turn it is does not change when a slot moves. With `rolled = "each_round"`, everyone rolls again as each round starts, as in a card-initiative game (see The GM in docs/engine/gm.md)
* **`rank`** orders the slots by more than the roll's total, e.g. Pipsqueak's save under DEX, whose passers act before those who fail: a list worked out for each participant, with `self` the participant and `this` its Initiative roll (read as a roll is: `this.total`, `this.succeeded`, `this.margin`, `this.natural`, and the rest). Its items are numbers, or `true` and `false`, which count as 1 and 0, and slots are compared by the first item, then the second, and so on, the **highest first**. Equal ranks go by entity order (see Ordering in docs/dsl/language-rules.md). So `rank = [this.succeeded, this.total]` puts those who passed first, each group by total, and `rank = [self.SIDE == "players", this.total]` puts the players first and then the rest, `rank = [-this.total]` the lowest first, and a game with slots by side (`fills = self.SIDE`) puts a side first by a rank which reads the side alone. The roll's `succeeds` says what passing is. **`rank_says`** is text worked out the same way, saying why a participant is where it is, e.g. `"passed its DEX save, acts before foes"`: it is recorded on the Timeline, added to the Event Log's "Initiative:" line, and shown by the GM's tracker and the player's, and a form reads it as `place.ranked`. Without `rank`, the order is by the roll's total, as it was. A participant who joins goes in by its rank, in a group the group's rank is the first's, and the order of a round is kept in later rounds as it is without `rank`, or rolled again with `rolled = "each_round"`
* **A roll for some only**: the Initiative roll's `when`, a condition read with each participant as `self`, says who rolls, e.g. `when = !is_a(self, entity_type.creature)` for a game where only the heroes save and the foes do not. One whom it does not hold for takes part without rolling: nothing is thrown, no roll goes on the Timeline or in the Log, and `this` in its `rank` and `rank_says` is a roll not made, as `roll.<name>` reads in a procedure: `this.total` is 0, `this.made` is `false`, and `this.succeeded`, `this.margin` and the rest are `null`. Its slot has no Initiative to show, and it is placed by its `rank` alone, so `rank` is required with a `when` here (`charming-rpg check` says so), and should not read the roll for those who did not make it, e.g. `rank = [this.made ? (this.succeeded ? 2 : 0) : 1, -this.total]`. Those who tie go by entity order, as ever (see Ordering in docs/dsl/language-rules.md). A joiner is treated the same, and `rolled = "each_round"` asks the condition again each round. Without a `when`, everyone rolls, as before. It is a declared form, readable without running anything: it adds no state and no loop (Language limits 1, 6)
* **The Initiative roll** is a roll as any other: its dice read `this.flags`, gathered from the roll modifiers which count for its tag, so a modifier can give advantage on Initiative, e.g. `dice = d20(this.flags)`. `charming-rpg check` checks it as any roll
* **Groups**: participants whose `group` gives the same value, not `null`, share one Initiative roll, and their slots are together (see Group Initiative in docs/engine/turns.md)
* **Difficulty**: `difficulty` names a function of one parameter, the list of participants, whose value the GM is shown as text (see How hard a fight is in docs/engine/turns.md)
* **The encounter builder**: two optional blocks in `turns`, beside `difficulty`, serve the workshop's encounter builder and change nothing in play. `party` says what a party stands in as, a `definition` and the attributes it may `vary`; `worth` says what each who takes part is worth, its `value`, `rating`, the party's `budget` and its `tiers` (see The builder and What a creature is worth in MVP44.md)
* **Held actions**: on their turn, a character can hold an action for a `ready` block (see Held actions in docs/dsl/rolls.md)
* `engine.turn_started` and `engine.turn_ended` are sent to the character in a slot (see The engine's events in docs/dsl/naming.md), and a status's `ends_on` reads them as `turn_start` and `turn_end`
* **Ending a turn from the page**, or by a client's command, does not take an action with `ends_turn`, so a `require` on such an action does not hold there. What must happen at the end of a turn belongs on `engine.turn_ended`

How a round goes, acting out of turn, who takes a turn nobody plays, and the GM's tools are in ENGINE.md (see Turns and Encounters, and The GM).
