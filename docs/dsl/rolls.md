# Roll Modifiers, Reactions and Held Actions

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

Many game systems let characters change rolls, react out of turn, and hold actions until something happens. A fifth edition game has many of these: advantage and disadvantage, Bless, Lucky, Bardic Inspiration and Cutting Words, Silvery Barbs, Shield, opportunity attacks, and the Ready action. They look like special cases, but each one is an answer to three questions
* **When** does it act: before the roll, after the roll but before the outcome is known, after the outcome is known, or when something else happens in the world?
* **Who** decides whether to use it: nobody (it is automatic), the roller, an ally, or an enemy?
* **What** does it change: which dice are rolled, the dice rolled, what is added to the result, or what the character does next?

The engine provides general answers to these questions. What each rule means (e.g. that advantage and disadvantage cancel out) is written by the game system in the DSL, so the engine still knows nothing about any particular game.

## Rolls as records

A roll is a record, not just a number, so every change to it can be made, checked and explained
* Its `tags`, which say what kind of roll it is, e.g. `[d20_test, attack, ranged]`, each declared (see Roll tags and flags). They include its terms' tags (see A roll's parts)
* Each die: its sides, its face, whether it is kept, and its earlier faces if it was re-rolled, with who re-rolled it and why
* The steps which made the result, in order, each with its source: `rolled`, `kept` (e.g. the higher of two dice), `rerolled`, `added` (dice or a number, which may be negative), `scaled` and `floored` (see A roll scaled), `maximised` (see A roll's dice maximised), `replaced`. These are recorded on the Timeline, and are not read by expressions (see Saying why a roll was changed in BACKLOG.md)
* `natural` (the kept dice, before anything was added) and `total`
* `rolled`: the faces of the roll's own dice, kept or not, in the order rolled (added dice are not included), e.g. `[54, 62]` for `2d100kl1`. Explosions are included; a face with no number gives 0
* `faces`: the faces of the roll's own dice which were kept, e.g. `[54]` for the same roll. A die which compounds gives its sum
* `rolled_dice`: the same dice as `rolled`, in the same order, each as a record with its `place` in that list, from 0, its `sides`, `face`, whether it is `kept`, its earlier faces (`rerolls`), the declared `die` it is (`null` for `NdM`), its `symbols` and, if it compounded, its `parts`. So `roll.<name>.rolled_dice[i].face` is `roll.<name>.rolled[i]`, and a choice can offer them, e.g. "3 on a d6" (see Changing a roll)
* `dice`: the dice notation rolled, as text, e.g. `"2d100kl1"`
* `symbols`: how many of each declared symbol the kept dice show, those added by modifiers too, e.g. `this.symbols.threat` (see Dice in a roll)
* `terms`: for a roll with `term` blocks, each term as a record of its own, with its `natural`, `total`, `rolled`, `faces`, `symbols`, `dice` and `tags`, e.g. `this.terms.wild.total` (see Dice in a roll)
* `parts`: each piece of its total, in order: its terms (one part, named `dice`, for a roll with `dice`), then what roll modifiers added, then what their scales and floor made of it (see A roll scaled), then what was added after the roll. Each has its `name`, `total`, `dice`, `tags` and `source`, and they sum to `total` (see A roll's parts)
* `flags`: the flags gathered for it (see Before the roll)
* `succeeded`: its outcome, `true` or `false`, if the roll block says how to work one out with `succeeds` or an `outcome` (see The roll's moment); otherwise `null`
* `margin`: how far it went over or under what it needed, if the roll block gives a `margin`; otherwise `null` (see Outcomes)
* `grade`: its grade, e.g. `outcome.move.partial`, if the roll block names an `outcome`; otherwise `null`
* `extra`: each of its outcome's extras, by name, e.g. `roll.check.extra.improves`, as `true` or `false`, or a number
* `made`: `false` for a roll whose `when` was false, which threw nothing, otherwise `true` (see A roll's `when` in Dice in a roll)
* `row`: for a roll on a random table, the row chosen (see Random tables in docs/dsl/tables.md)
* `then`: for a roll on a random table whose row rolls another table, the roll it made there, with its `table`, `key`, `row`, `said`, `total` and its own `then`; otherwise `null` (see Random tables in docs/dsl/tables.md)
* `opposed`: for an opposed roll, the roll made against it, a record as this is (see Actions in docs/dsl/actions.md)
* `origin`: the origin of the act it is made in, whoever rolls it, e.g. the caster's for a target's save in a rule of theirs (see Origins in docs/dsl/rules.md)

Expressions can read these as `roll.<name>.<field>`, e.g. `roll.attack.natural == 20` for a critical hit, or `length(roll.attack.rolled)` for how many dice were rolled. In a rule or reaction on a roll event, `trigger.roll` also has the roll's `name`, its `roller`, and the entity it is `against` (see Rolls in docs/engine/rolls.md). A die's own record is one of `rolled_dice`, and `each` in a `reroll`'s `dice` condition (see Changing a roll). A term's record has no `rolled_dice`.

## Before the roll: roll modifiers

Lasting effects which change rolls before they are made are `roll_modifier` blocks. They belong to an entity type, such as an item or an Ability, and are active only while their `when` is true (see STATES.md). An item's modifiers count for whoever carries it, directly or in a slot, and an Ability's for its holder while it is ready (see Abilities in docs/dsl/abilities.md). A status has its own, which count while it lasts (see A status's own roll modifiers and charges)

```hcl
roll_modifier "<name>" {
  applies_to  = <entity type>           # the entity type this modifier belongs to, e.g. a magic sword
  holder      = "rolling" | "rolled_against"  # whose rolls: of whoever has or carries it (the default), or rolls against it
  rolls       = [attack, saving_throw]  # applies to rolls with any of these tags
  when        = <bool expression>       # optional
  stacking    = <stacking>              # optional; how it combines with others of the same stacking (see Stacking in docs/dsl/statuses.md)

  flag = advantage                      # either a flag, which the roll interprets (see below), or
  add  = "1d4"                          # dice or a number added to the result (negative to subtract)
  tags = [force]                        # optional, with `add`; the tags of the part it adds (see A roll's parts)

  scale    = 0.5                        # optional; the total multiplied by this, after every add (see A roll scaled)
  round    = "down"                     # with `scale`: "down", "up" or "nearest"
  at_least = 0                          # optional; the least the total may be, after every scale

  maximise = true                       # optional; every die of the roll counts at its highest face (see A roll's dice maximised)
}
```

Examples
* **Bless**: a `blessed` status's own `roll_modifier` with `rolls = [attack, saving_throw]` and `add = "1d4"`
* **Advantage** from being unseen: an `unseen` status's own `roll_modifier` with `rolls = [attack]` and `flag = advantage`
* **Disadvantage** from being poisoned: `rolls = [attack, ability_check]` and `flag = disadvantage`

Flags are not interpreted by the engine. A roll block reads the flags gathered for it as `this.flags.<flag>` (how many active modifiers set it), and the game system decides what they mean. In a fifth edition game, any advantage and any disadvantage cancel out, and several advantages count as one

```hcl
roll "attack" {
  tags = [d20_test, attack]
  dice = this.flags.advantage > 0 && this.flags.disadvantage == 0 ? "2d20kh1" : (
    this.flags.disadvantage > 0 && this.flags.advantage == 0 ? "2d20kl1" : "1d20")
}
```

With procedures, this is written once in a `d20_test` procedure, which every attack, check and saving throw uses. Dice notation has `kh` and `kl` (keep highest and lowest) for this (see Dice notation in docs/dsl/dice.md).

The modifiers found for a roll, and every flag and addition they made, are recorded on the Timeline, each with its source.

**Whose modifiers count**
* With `holder = "rolling"` (the default): the roller, everything it carries directly, in its slots and containers, and the abilities it has ready (see Abilities in docs/dsl/abilities.md). With `holder = "rolled_against"`: the roll's `against`, and likewise what it carries and has ready. A roll with no `against` has no modifiers of this kind
* What is in a slot or container a status `closes` counts for nothing until it opens. Modifiers on entities anywhere else do not count, e.g. on someone standing nearby
* A status's own roll modifiers count for its target (see A status's own roll modifiers and charges)
* `when` and `add` read `self`, the entity with the modifier, and `roller`, `target` and `origin`, the roll's. `origin` is the origin of the act the roll is made in, and `null` while actions are listed, before any act (see Origins in docs/dsl/rules.md)
* **Order**: modifiers are taken in the order of their blocks (file path, then position in the file), and for each block, the entities with it in creation order. So under a `stacking` with `combine = "first"`, the first of them which is active is the one which counts

## A roll scaled

A roll modifier can scale a roll's total, and keep it at or above a floor, beside or in place of a `flag` or an `add`:

```hcl
# Paladin's Battle Vestments: 2 less from every hit taken, and half the
# healing the wearer gives, rounded down
status "battle_vestments" {
  applies_to = creature
  label      = "Battle vestments"

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [damage]
    add      = -2
    at_least = 0
  }
  roll_modifier {
    rolls = [healing]
    scale = 0.5
    round = "down"
  }
}
```

* **`scale`** is an exact number which the total is multiplied by, after every `add`, e.g. `0.5` or `2`. It may read what `add` may. **`round`** is needed with it, as nothing is rounded by default (see Stable maths in AGENTS.md): `"down"`, towards minus infinity, `"up"`, or `"nearest"`, with halves away from zero
* **`at_least`** is a floor for the total, after every scale, so taking 2 from a hit of 1 deals 0, not -1
* Several scales multiply, in the order the modifiers are taken (see Whose modifiers count), each rounding as it says; the highest floor counts, and the others do nothing
* Each is a part of the roll, the difference it made, named `scale` or `at_least`. Its `dice` says what it does in words, e.g. "at least 0", its `source` is its modifier's holder, and it has the first part's tags, so the parts still sum to the total (see A roll's parts). Each is also a step of the roll's record, `scaled` or `floored`, with its source. The Timeline shows the step, e.g. "8 x 0.5, rounded down: 4", and so does the Event Log, after what was added, for a roll it shows
* **A roll changed after it is made** is scaled again: a reroll, a replaced roll, or an `add_to_roll` changes the total before its scales and floor, which are worked out once more on it, so a halved roll rerolled is still half
* A modifier with `scale` or `at_least` has no `flag`, as each changes the total; one with neither `flag` nor `add` does only that. `charming-rpg check` refuses `scale` without `round`, `round` without `scale`, and either which is not a number
* A status's own roll modifiers take them too, so a status a grant gives can halve healing (see What a definition gives in docs/dsl/abilities.md)

## A roll's dice maximised

A roll modifier can count every die of a roll at its highest face, as a spell which gives "the maximum number of Hit Points possible from any healing" does:

```hcl
# Beacon of Hope: whoever has it regains the most from any healing. A fifth edition game's
# healing rolls name who they heal as their `against`
status "beacon_of_hope" {
  applies_to = creature
  label      = "Beacon of Hope"

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [healing]
    maximise = true
  }
}
```

* **`maximise`** is only ever `true`. Each die of the roll, kept and not dropped, those a modifier added too, counts as its highest face: its sides for `NdM`, the highest number on a declared die. A die whose face has no number, and one which compounds, are left as they were; a die subtracted by a `-` before it still counts at its highest, and takes the most away. The roll's `natural`, its parts and its `total` are worked out from the faces counted, before any `scale` or `at_least`, so the parts still sum to the total
* It is done once however many modifiers say it, and by the same holders as any modifier: `holder = "rolled_against"` reads the roll's `against`, so a game which wants it for healing names who is healed as the healing roll's `against`. A roll with no `against` has none of this kind
* It changes the dice, not the total, so a modifier with `maximise` has no `flag`, `add`, `scale` or `at_least`: `charming-rpg check` refuses them together, and refuses `maximise` that is not `true`
* The record keeps what was thrown: each die so counted has `maximised_from`, the face it was thrown as, beside its `face`, which is the face counted, so `roll.<name>.rolled` and `faces` read the faces counted. The roll has a step, `maximised`, with its modifiers as its source, saying "rolled 3 and 5, counted as 8 and 8" (or that every die was already at its highest), which the Timeline and Explain show, and the Event Log says of a roll it shows, "9 and 8, counted at the most (rolled 3 and 5)". A reroll after it throws the die again, and the new face counts as thrown
* Not built: the chance a preview works out for a roll does not show it, and the module for the browser reads it as it does `scale` (no effect)

**Additions** are rolled, for dice, and added to the total after the roll's own dice. They never count towards `natural`. The engine does not know whether high or low is good, so a roll-under game helps a roll with a negative addition, e.g. `add = "-1d20"`. An `add` is written in dice notation with an optional `-`, e.g. `"1d4"` or `"-1d10"`, or as a number, e.g. `-5` (see Dice notation in docs/dsl/dice.md). A number in quotes is text, and is not dice notation, so `add = "1"` is an error, saying to write `add = 1`.

**When they are found**: when a roll is made, and also when actions are listed, so a label can show the flags a roll would have, e.g. "Throw Stone at Rabbit (40%, advantage)". Finding them never rolls dice. Every declared flag starts at 0, so a roll block can read any of them.

## Roll tags and flags

A game declares the tags its rolls may have, and the flags its roll modifiers may give, so a misspelt one is an error from `charming-rpg check`, not a modifier which silently never applies:

```hcl
roll_tag "attack" {
  label = "Attack"     # optional; what the page and the Timeline call it
}
roll_flag "advantage" {}
```

* `tags` on a roll, and `rolls` and `flag` on a roll modifier, take bare names: `tags = [d20_test, attack]`
* Elsewhere they are written in full, as any block is: `contains(trigger.roll.tags, roll_tag.attack)`, or `tags = [roll_tag.sneak]` to give a procedure the tags for its roll
* A tag written as text, e.g. `["attack"]`, is refused. One worked out in play, e.g. from a procedure's parameter, must be declared, or the action is refused with what is wrong
* `this.flags.<name>` reads a declared flag, as 0 when no modifier gives it
* Tags and flags are still text on the Timeline and in the API
* A procedure's parameter which carries tags has the type `list(roll_tag)`

## The roll's moment

A roll block can say what success means, so the engine can work out the outcome, and work it out again if the roll changes

```hcl
roll "attack" {
  tags     = [d20_test, attack]
  dice     = "1d20"
  succeeds = this.total + self.ATTACK_BONUS >= input.target.AC # `this` is the roll record
}
```

A roll block has `dice`, or `term` blocks (see Dice in a roll), and optionally `tags`, `against` (the entity it is against, for roll modifiers with `holder = "rolled_against"`), `succeeds`, and `when` (see Dice in a roll). Additions to the roll itself come from roll modifiers (`add`) and from changing the roll (`add_to_roll`), which adds dice or a whole number.

Making a roll then has these steps, all within the action's single moment
1. **Gather**: find the active roll modifiers for the roll's tags and roller; work out the dice and additions
2. **Roll** the dice
3. **After the roll**: the `engine.roll_made` event, targeting the roller, with the roll as `trigger.roll`. Rules and reactions may change the roll (see Changing a roll). The outcome is not yet known to anyone who cannot see what the roll is compared against
4. **Outcome**: the `margin` is worked out, then `succeeds`, or the grades and extras, and all are recorded
5. **After the outcome**: the `engine.roll_resolved` event, with `trigger.roll` and its outcome. Rules and reactions may change the roll again (e.g. forcing a re-roll of a success), in which case the outcome is worked out again. They may change what `succeeds` reads instead, e.g. Shield raising the AC an attack is against, and the outcome is worked out again then too
6. **Settled**: the `engine.roll_settled` event, with the final roll and outcome, and in `parts` each change and its `source`. Rules and reactions act on what the roll came to, and cannot change it: a change there is a load error, which says to make it at `engine.roll_resolved`. So a cost paid for a change can be given back when it did not turn the outcome, e.g. with `recover`'s `ability`
7. The action continues, with `roll.<name>` holding the final roll and outcome

```hcl
# Push a failed check for 10 off, with a use of Push, given back if it still fails
rule "push" {
  applies_to = being
  on         = engine.roll_resolved
  rolls      = [skill]
  when       = trigger.roll.succeeded == false && uses_left(first(abilities(self))) > 0
  effect "use" {
    ability = first(abilities(self))
  }
  effect "add_to_roll" {
    roll   = trigger.roll
    add    = -10
    source = first(abilities(self))
  }
}
rule "push_kept" {
  applies_to = being
  on         = engine.roll_settled
  rolls      = [skill]
  when       = trigger.roll.succeeded == false && any([for p in trigger.roll.parts : p.source == first(abilities(self))])
  effect "recover" {
    ability = first(abilities(self))
  }
}
```

The events at steps 3, 5 and 6 are processed straight away, before the action continues, rather than in the next Pass (see The roll's moment in docs/engine/rolls.md). With a Prompt, the action waits until a player answers; the engine keeps such a tick by running it again with the answers (see How a stopped tick is kept: replay in docs/engine/rolls.md).

## Outcomes

Most games say more of a roll than whether it succeeded: a graded-move game's miss, partial and full success, a percentile-roll game's fumble and extreme success, a pool's hits and glitches. An `outcome` names how a kind of roll can come out:

```hcl
outcome "move" {
  label = "Move"                      # optional, as is `description`

  grade "miss" {                      # two or more, lowest first
    label = "Miss"                    # optional, as is `description`
  }
  grade "partial" {
    label = "Success at a cost"
  }
  grade "full" {}

  extra "<name>" {                    # any number: something else a roll can show, beside its grade
    type = bool | number              # optional; bool unless it says
  }

  default       = miss                # required; the grade when no other grade's condition holds
  succeeds_from = partial             # required; this grade and those above it count as success
}
```

A roll names its outcome, and gives a condition for each grade except the default, and a value for each extra:

```hcl
roll "steady" {
  dice    = "2d6"
  outcome = move
  grades {
    partial = this.total + self.SALT >= 7
    full    = this.total + self.SALT >= 10
  }
}
```

* **A grade and an extra may not share a name** in one outcome, as both are read by name
* **Grades are in the order written** in the outcome, lowest first. The order is what the grades mean, so it is what choosing a grade and comparing grades read (see Ordering in docs/dsl/language-rules.md)
* **The grade is the highest whose condition holds**, or the default if none does. The default need not be the lowest: a fumble below a failure has a condition, as any other grade does. "Highest" does not look at the default: a fumble is the grade only when nothing above it holds, and a fumble and a success both holding gives the success, so a fumble's condition says what it needs in full
* A roll may leave out a grade, which it then never has. An extra left out is `false`, or `0` for a number
* `succeeded` is `true` from `succeeds_from` upward, so rules and reactions which read it work for graded rolls too
* **Pass or fail**: `succeeds` stays the short form for a roll which only passes or fails, most rolls of most games. Its `grade` is `null`, and it has no extras. It may have a `margin`, which `succeeds` can read. A roll has `outcome` or `succeeds`, not both
* **`margin`**, on any roll, is worked out first, so `succeeds`, grades and extras can read it as `this.margin`, e.g. `success_with_style = this.margin >= 3`
* Every condition is worked out, and the Timeline records what the margin, each grade and each extra read, in that order, with grades and extras in the outcome's order, so any outcome can be explained. A roll changed after its outcome has all of them worked out again
* Until the outcome, in `engine.roll_made`, `grade` and `margin` are `null` and every extra `false` or `0`
* An outcome is declared once and used by any number of rolls, e.g. one for every move of a game, or every skill. A procedure's roll can read its parameters in its conditions, so one procedure covers them all
* `succeeds_from` may be any grade, including the default
* An extra's value is what its type says: `true` or `false`, or a number, which is exact, as every number is (see Numbers in docs/dsl/language-rules.md). A `false` extra, or a number extra of `0`, is not shown
* **What `charming-rpg check` refuses**: `outcome` and `succeeds` on one roll; `grades` or `extras` without an `outcome`; a condition for the default grade, which would mean nothing; a grade or extra its outcome does not declare; an extra's value of the wrong type; `roll.x.extra.<name>` on a roll whose outcome has no such extra, and `extra` on a roll with no outcome; and `<`, `<=`, `>` and `>=` between grades of different outcomes, or a grade and anything else (see References to blocks in docs/dsl/language-rules.md)

An extra is for something which can happen at more than one grade, e.g. a skill improving on any success, or a glitch on a hit or a miss. If it only happens at one end of the scale, it is a grade.

**Reading an outcome**:

| Read | Gives |
| --- | --- |
| `roll.x.grade` | The grade, e.g. `outcome.move.partial`, or `null` for a roll with no outcome |
| `roll.x.succeeded` | `true` from `succeeds_from` upward, otherwise `false` |
| `roll.x.extra.<name>` | `true` or `false`, or a number, as the extra's type says |
| `roll.x.margin` | The margin, or `null` for a roll which gives none |
| `outcome.<name>.<grade>` | A grade, to compare with, e.g. `roll.check.grade >= outcome.skill.success` |
| `trigger.roll.grade`, `trigger.roll.extra.<name>`, `trigger.roll.margin` | The same, in a rule or reaction on a roll event |

* In text a grade is written as its name: `"${roll.steady.grade}"` is "partial". A message picks its own words with `%{ if }`, e.g. `%{ if roll.steady.grade == outcome.move.full }Holding.%{ else }...%{ endif }`
* A procedure gives a grade back as any value: `result { grade = roll.check.grade }`, read as `call.x.grade`
* Rules and reactions on `engine.roll_made`, `engine.roll_resolved` and `engine.roll_settled` read the grade, extras and margin of `trigger.roll`. Reactions which change a roll can aim at a grade, e.g. "after a partial, spend a Hold to make it a full success", as `add_to_roll` on `engine.roll_resolved` with `when = trigger.roll.grade == outcome.move.partial`

Not built: the chance of each grade, worked out by the engine (content works out chances for labels, e.g. `call.throw.chance`); grades on anything but rolls, e.g. a contest of several rolls or a skill challenge; grades on a draw of cards; extras which are anything but true or false, or a number, e.g. a list of symbols; spending extras after the roll (see Prompts with options in BACKLOG.md).

## Dice in a roll

A roll's `dice` is notation, which Dice notation specifies with the game's declared dice and symbols. What a roll does with its dice:

* How many of which dice a roll throws is worked out by content, in expressions and functions which write the notation, e.g. upgrading an ability die to a proficiency die from a flag. The engine throws what it is given
* **A roll's `when`**: a roll whose `when` is false is not made. Nothing is thrown, the Timeline records the condition as it does an effect's, and `roll.<name>` reads a total of 0, with `made` false (true for any roll made), so one procedure can deal a blowgun's 1 and a dagger's 1d4: `amount = roll.damage.total + param.weapon.FLAT`
* `this.symbols.<name>` counts each symbol on each kept die. The engine cancels nothing: what cancels what is in the game's outcome, e.g. `this.symbols.success > this.symbols.failure`
* `this.symbols` reads only declared symbols, and `charming-rpg check` refuses an undeclared one, as it does a flag. It counts dice added by roll modifiers and by `add_to_roll` too. `roll.x.symbols`, and `trigger.roll.symbols` in a rule or reaction on a roll event, read the same
* `term` blocks, in place of `dice`, name each term so it can be read apart, e.g. a trait die and a wild die, keeping the higher:

```hcl
roll "trait" {
  term "trait" {
    dice = "1d${self.FIGHTING}!!"
  }
  term "wild" {
    dice = "1d6!!"
  }
  succeeds = max(this.terms.trait.total, this.terms.wild.total) >= 4
}
```

* A term's `dice` is notation, or a number, which may be negative, and throws no dice. A roll whose terms are all numbers throws none, and is still a roll, with its moment, modifiers and reactions, so damage of a set amount is dealt as dice are (see A roll's parts)
* A term may have `tags`, declared roll tags, as a roll's are, e.g. `tags = [fire]`: the tags of the part it is (see A roll's parts)
* `this.terms.<name>` reads one term as a record of its own. A term's `total` is its own dice, and does not include what roll modifiers add. Roll modifiers and changes to a roll apply to the roll, not a term; `reroll` re-throws dice, and the term a die belongs to changes with them
* `charming-rpg check` refuses a term named twice, a term with no `dice`, and the old `terms { <name> = <notation> }` block, saying to write `term` blocks instead

`charming-rpg check` checks a roll's notation (see Dice notation in docs/dsl/dice.md), and `this.symbols` and `this.terms`.

Not built: faces worked out in play, e.g. from an attribute; exploding on a symbol (a die with a number and a symbol can explode on its number); penetrating dice, and re-rolling in notation, e.g. `r1` (rules re-roll, see Changing a roll); a `pool` block, and players' own sets of dice (see Custom Dice and Pool Results in docs/features/dice.md); spending symbols after the roll (see Prompts with options in BACKLOG.md); pictures of dice and symbols; the chance of a roll with exploding or declared dice in its label, though `charming-rpg dice` counts it (see Chances with advantage in BACKLOG.md, and The command line in docs/server/command-line.md); cards as dice, which decks do (see Decks in docs/dsl/containers.md).

### A roll's parts

Each term of a roll, and each thing added to it, is a part of its total, with its own tags and where it came from, so one roll carries a whole hit, e.g. a sword's piercing, Rage's 2 of the same, and Hunter's Mark's force:

```hcl
roll "damage" {
  tags    = [damage]
  against = param.target

  term "weapon" {
    dice = "1d8"
    tags = [roll_tag_named(param.weapon.DAMAGE_TYPE)]
  }
  term "ability" {
    dice = self.STR_MOD
    tags = [roll_tag_named(param.weapon.DAMAGE_TYPE)]
  }
}
```

* A roll modifier's `add`, and `add_to_roll`, add a part. Each takes `tags`, the part's own. A part with no `tags` has the tags of the roll's first term, e.g. extra damage of the weapon's type. A roll modifier with `flag` adds no part, so takes no `tags`
* A part's `source` is the modifier's holder (the instance, for a status's own), or `add_to_roll`'s `source`; a term has none. Its `name` is the term's, the modifier's, or the rule's or reaction's which added it
* `reroll` changes the dice of the part they belong to. `replace_roll` gives its number to the first term with dice, and the other terms' dice then read 0
* A roll's `tags` include its terms', so a roll modifier, rule or reaction with `rolls = [fire]` finds a roll with a fire term. Tags which added parts bring are not matched: modifiers are found before anything is added
* `natural` is the roll's own dice alone: a term which is a number counts in `total`, not `natural`
* The Timeline shows a part's tags after its dice, e.g. `weapon 1d8 [piercing]: 3`, and a term which is a number as an added step, e.g. `ability -1 [piercing]`

The engine knows nothing of damage. What each part does, e.g. resistance to one type, is the game's: it reads `parts` and sums those with each tag.

## Changing a roll

Four effects change a roll, for use by rules and reactions responding to `engine.roll_made` and `engine.roll_resolved`. `roll` must be `trigger.roll`, the roll being made. `keep = "choice"` is not built

| Effect | Arguments | Example |
|---|---|---|
| `reroll` | `roll`, `dice` (a condition per die, `each`), `keep` (`"new"`, `"higher"` or `"lower"`) | Halfling Lucky: re-roll any 1, and use the new roll. Not built: Lucky, re-roll and choose which to use, `keep = "choice"` |
| `add_to_roll` | `roll`, `add` (dice or a number, negative to subtract), `source`, `tags` (the part's own, see A roll's parts) | Bardic Inspiration: add 1d6. Cutting Words: subtract 1d6 from someone else's roll. Divine Smite: add 2d8 radiant |
| `replace_roll` | `roll`, `value`, `source` | Portent: replace a d20 with a number rolled at dawn |
| `set_outcome` | `roll`, `succeeded` (a condition), `source` | Legendary Resistance: a failed save succeeds instead. A fate point: a check succeeds whatever was rolled |

* `reroll` throws a die again with its explosions. A die which compounds is thrown again whole. Dice which a re-thrown die had added are no longer part of the roll, and stay in its record, as an earlier face does (see Dice notation in docs/dsl/dice.md)
* **Dice someone chooses**: a die's `place` says which it is, so a `reroll` can throw again those chosen, each in its own part. A reaction offers them from `trigger.roll.rolled_dice`, and its effect asks whether each die is among the places chosen:

  ```hcl
  reaction "throw_again" {
    actor = creature
    on    = engine.roll_made
    when  = trigger.roll.roller == self

    input "dice" {
      label        = "Which dice?"
      options      = [for d in trigger.roll.rolled_dice : d.place if length(d.rerolls) == 0]
      option_label = "${trigger.roll.rolled_dice[each].face} on a d${trigger.roll.rolled_dice[each].sides}"
      max          = 3
    }

    label = "Throw dice again?"

    effect "reroll" {
      roll = trigger.roll
      dice = contains(input.dice, each.place)
    }
  }
  ```

* **A die's place** is its place in `rolled`, from 0, as the roll is when it is read. A die dropped by `kh` or `kl` has one, as have a die an explosion added, a die which compounded (one die), a die counted at its most and a die already thrown again. Dice added by a roll modifier or `add_to_roll`, negative ones too, are not the roll's own: they have no place, and `reroll` leaves them alone, as it does a die no longer part of the roll. A die thrown again keeps its place, unless it takes off dice an explosion added before it in `rolled`: those after them move up. Dice it adds by exploding go on the end
* Like all of a rule's or reaction's effects, two `reroll`s of one list both read the dice as they were before either
* `add_to_roll` takes any notation, with declared dice and explosions; the symbols of dice it adds are counted, and a `-` subtracts their numbers, not their symbols
* How often a die may be re-rolled is a game system rule, written as a condition on the die's history (e.g. `length(each.rerolls) == 0` for "only once"). A choice can leave out the same dice, as the example above does. A die an explosion added by the new throw has not itself been thrown again
* Automatic changes are rules, e.g. Halfling Lucky is a rule on `engine.roll_made` with `when = trigger.roll.natural == 1`
* Changes someone chooses to make are reactions (see Reactions)
* `set_outcome` decides a roll's outcome whatever its dice: the record keeps it as `decided`, a `decided` step says so, and working the outcome out again, after any later change, keeps it rather than asking `succeeds`. A roll with no `succeeds` has no outcome to decide, and a graded roll's grade cannot be chosen yet (see Outcomes)
* Each change is a step in the roll record, and a Timeline entry, with its source

## Reactions

A reaction is an action taken in response to something, possibly outside its actor's turn. Its controller is offered it through a Prompt (see Suspension in docs/features/evaluation.md)

A reaction is on a roll event, `engine.moved`, a turn's start or end, `engine.action_started`, or an event the game declares. It is offered to each seat whose character can take it, in seat order, then to what each commands, and the GM can answer for the player. A stopped tick is kept by running it again with its answers (see How a stopped tick is kept: replay in docs/engine/rolls.md). Not built: `timing`, timeouts and standing answers

```hcl
reaction "<name>" {
  actor   = <entity type>                # who can take it
  actor_is = "rolling"                   # optional; whose event it answers: "rolling" or "rolled_against" on a roll event, "target" on any other
  on      = <event>                      # engine.roll_made, engine.roll_resolved, engine.roll_settled, engine.moved, engine.turn_started, engine.turn_ended, engine.action_started, or an event the game declares
  rolls   = [<roll tag>, ...]            # optional, on a roll event; only for rolls with any of these tags
  when    = <bool expression>            # e.g. within range, can see the roller, the roll is an attack

  require { ... }                        # e.g. a reaction is still available this round
  costs   { ... }                        # what using it spends, e.g. the reaction for this round, a use of Bardic Inspiration

  label   = "<template>"                 # the question in the Prompt
  input "<name>" { ... }                 # any number; chosen with a yes, as an action's are (see A choice in a reaction in docs/engine/rolls.md)
  message = "<template>"                 # optional; written to the Event Log on a yes, before the effects
  required = <bool>                      # optional; its Prompt cannot be answered no (see Required reactions)
  unseen  = <bool>                       # optional; on engine.moved, also offered for a walker the actor cannot find under fog
  unplayed = <bool expression>           # optional; when the rules take it for an actor no seat plays (see Reactions for creatures nobody plays in docs/engine/turns.md)
  unable  = <bool>                       # optional; offered to an actor who cannot act too (see Who cannot act in docs/dsl/entity-types.md)
  announces = <bool>                     # optional; sends engine.action_started as it is taken, so it can be answered and stopped (see Stopping an act)
  source  = <entity expression>          # optional; the ability it is taken with, read once its inputs are chosen
  effect "<kind>" { ... }
  # later: timing = "before" | "after", to interrupt the trigger (e.g. leaving reach) or follow it (the default)
}
```

Example: **Cutting Words**. A bard may use their reaction, when a creature they can see within 60 feet makes an attack roll, ability check or damage roll, to spend a use of Bardic Inspiration and subtract the die from that roll, after the roll but before the outcome is known

* **`actor_is`**: who the actor is in what the reaction answers, as a reaction is offered whoever the event is sent to. `"rolling"` is the actor's own roll, as Stroke of Luck answers; `"rolled_against"` is a roll against the actor, as Shield answers; and `"target"` is for an event which is no roll, sent to the actor, e.g. Hellish Rebuke's on being hurt. It is asked before `when`, which need not say it. With no `actor_is`, the reaction answers anyone's, as Cutting Words does. `charming-rpg check` refuses `"target"` on a roll event, and the other two on any other. A rule with `applies_to` has none, as it runs on the one the event is sent to (see Rules and watchers)
* **Inputs**: a reaction can ask for a choice as it is answered yes, e.g. a damage type or a slot level, written as an action's inputs are (see Several inputs in docs/dsl/actions.md), and read as `input.<name>` by its effects and `message` (see A choice in a reaction in docs/engine/rolls.md). Each is worked out as the Prompt is raised, with `self` and `trigger`, so none reads another, and a map's inputs are not allowed. One with too few options makes the reaction unavailable, as a cost which cannot be paid does. The rules' answer, for an actor nobody plays, chooses the first options
* **Required reactions**: `required = true` says the reaction must be made, so its Prompt cannot be answered no: it takes a yes, with what it chooses, and a no (from the player, or the GM cancelling the Prompt) is refused, "This cannot be answered no: it has to be made", and it goes on waiting. What is the player's is how, not whether: a save is rolled by the generator or by the player's own dice, an input is chosen. The GM can answer yes for the player, as for any Prompt. For a creature nobody plays, `unplayed` takes it by the rules as before, and for what the GM runs secretly, where asking would say it happened, a required reaction is taken by the rules, `unplayed` or not (an optional one is left unasked). A required reaction is always put to its actor, so `charming-rpg check` refuses a `require` block and `costs` on one, which would leave it quietly unasked: the `when` says whether it applies. Pipsqueak makes the save after damage to a score so (SRD l.441: "the creature must make a STR save"). Not for a choice which may be declined
* **`unplayed`**: a creature no seat plays, a monster or a character the rules run, is offered nothing without it. With it, after the seats are asked, each such actor in entity order takes the reaction at once, with no Prompt, when its `when`, `require`, costs and `unplayed` hold, recorded as answered by the rules (see Reactions for creatures nobody plays in docs/engine/turns.md). So the rules play both sides' opportunity attacks and legendary actions
* **On an action's start**: `on = engine.action_started` is offered as an action which announces begins, with `trigger.target` its actor and `trigger.origin` the act, and the reaction's effects may stop that act (see Stopping an act). It is offered to the seats, then to those nobody plays which have `unplayed`, as any reaction is
* **On a turn's start or end**: `on = engine.turn_started` or `engine.turn_ended` is offered as the turn's event is sent, with `trigger.target` whose turn it is, e.g. a legendary action after another creature's turn
* **On an event the game declares**: `on = hurt` is offered once the rules on the event have run, in the Pass it is sent in, with `trigger.target` its target, its parameters, and `trigger.origin` the act which sent it, as a held action waiting for it is (see Held actions), e.g. a fifth edition game's Hellish Rebuke, "in response to taking damage", answers its `hurt` once the damage is taken, against `trigger.origin.actor`, who dealt it. It is no roll's moment, so it changes no roll
* **`source`**: the ability the reaction is taken with, an entity, e.g. the copy of a spell it casts, worked out once its inputs are chosen, so it may read them, e.g. `source = input.level == 0 ? first(free_copies(self)) : first(copies(self))`. It is its act's `source`, as an action's ability is (see Origins in docs/dsl/rules.md), so what answers it reads `trigger.origin.source`, and it is `source` in the reaction's `message` and effects. Without it, its act has none
* **`announces = true`**: the reaction, once it is answered yes and its costs are paid, sends `engine.action_started` before its message and effects, as an action which announces does, so it can be answered and stopped as one can (see Stopping an act), e.g. a spell cast as a reaction, which a Counterspell answers

```hcl
reaction "cutting_words" {
  actor = bard
  on    = engine.roll_made
  rolls = [attack, ability_check, damage]   # only for rolls with any of these tags
  when  = (trigger.target != self
    && can_see(self, trigger.target)
    && distance(self, trigger.target) <= 60)

  require {
    condition = self.REACTIONS_LEFT > 0 && self.INSPIRATION_USES > 0
    reason    = "No reaction or Bardic Inspiration left"
  }

  costs {
    REACTIONS_LEFT   = 1
    INSPIRATION_USES = 1
  }

  label = "Use Cutting Words on ${trigger.target.name}'s roll of ${trigger.roll.total}?"

  effect "add_to_roll" {
    roll   = trigger.roll
    add    = "-1d${self.INSPIRATION_DIE}"
    source = self
  }
}
```

The same block covers the other cases: **Shield** (`on = engine.roll_resolved`, when an attack hits its actor, add to AC and work out the outcome again), **Silvery Barbs** (`on = engine.roll_resolved`, when an enemy succeeds, `reroll` with `keep = "lower"`), and, not built, **Lucky** (on its actor's own roll, `reroll` with `keep = "choice"`) and **opportunity attacks** (`on` a movement step leaving reach, `timing = "before"`, to interrupt the move).

How reactions are offered
* **Several possible reactions to one trigger** are offered one at a time: each reaction in the order of its block, to each seat in seat order, then those nobody plays which have `unplayed`. So later players see what earlier ones chose
* **Reactions to reactions** (e.g. Counterspell on a Counterspell) are allowed. Each reaction's costs limit them naturally, and the engine also stops rolls made within the moments of other rolls more than 10 deep, halting the tick as for the Pass limit
* **What the decider sees** is limited by Visibility: e.g. a player deciding whether to spend Bardic Inspiration sees their roll, but not a DC which is hidden from them
* Not built: a timeout on a Prompt, with a default of "no", and standing answers, which let players answer common reactions without being asked, e.g. "always use Halfling Lucky", "never use Cutting Words on a roll of 5 or less" (see Suspension in docs/features/evaluation.md)

## Stopping an act

A reaction on `engine.action_started` answers an act as it begins, and its effect `stop_act` can stop the act, as a fifth edition game's Counterspell stops a spell being cast. The engine knows no spell: it knows an act which announces its start, an event, and an effect which stops it.

```hcl
reaction "counterspell" {
  actor = character
  on    = engine.action_started
  when  = (trigger.origin.kind == "action" && trigger.origin.source != null
    && is_a(trigger.origin.source, entity_type.spell) && trigger.target != self
    && in_range(self, trigger.target, 60) && can_see(self, trigger.target))
  costs {
    REACTIONS = 1
  }
  label = "Counter ${trigger.target.name}'s ${trigger.origin.source.name}?"

  effect "emit" {
    event  = counter_save
    target = trigger.target
    args {
      act = trigger.origin
      dc  = 13
    }
  }
}

rule "counter_save" {
  applies_to = character
  on         = counter_save
  # ...rolls a save, and on a failure:
  effect "stop_act" {
    when   = !call.save.held
    act    = trigger.act
    refund = [SLOTS, SLOT_SPELL_LEFT]
  }
}
```

* **`stop_act`** takes `act`, the act to stop: `trigger.origin` of a rule or reaction on `engine.action_started`, or one carried on from it as an event's argument, as above. It is refused in play for any other act, with a message saying so: only an act which is still beginning can be stopped, and any rule or reaction it sets off, in the same tick, may stop it. `charming-rpg check` refuses an `act` left out, and a `refund` which is not a list of attribute names, as `reset` does
* **What a stopped act does**: nothing more. Its rolls, `message` and effects do not run, nor its `let` values, but for those its inputs and costs read, which were worked out to pay for it, so a spell stopped has no effect, starts no concentration and sends no event. What it had already paid stays paid: its costs, and the use of its ability, so the action it took is wasted. The time it takes is still asked for, and it is still the action taken, for a turn's `actions`, but a map's trigger on the action does not fire, as it did not happen
* **`refund`** (optional) is a list of attributes of the actor, e.g. `[SLOTS]`, put back to the value they had before the act paid for them, and the Timeline says so. Each is a change recorded as any is, caused by the stopping, so a slot not spent is a slot given back. An attribute the act did not pay is left as it is. So the content decides what is kept and what is lost, e.g. Counterspell keeps the slot, as SRD 5.2.1 says, and not the action
* **It is recorded**: the Timeline has an `act stopped` entry, caused by the effect, which names the act and what was given back, and Explain says the act was stopped, and by what. What the reaction's `message` and the rules' say is the Log's
* **Stopping twice** does nothing the second time. A reaction to a reaction (Counterspell on a Counterspell) answers the one which answers, and it can stop that one only if that one announces too, as a reaction may (see Reactions)
* **What the act chose** is `trigger.input`, so the content can tell how it was paid for and keep what it should, e.g. a fifth edition game spends the use of a spell cast without a slot (`trigger.input.level == 0`) when it is countered, as only a slot is kept
* **Not built**: an act which has started cannot be undone or stopped part way
* Held to the Language limits: the event is a declared one, sent when the action says so, not by a convention of attributes (7); the stop is an effect of the engine's own (3); and what an act paid is found by the attribute, so content says what is given back and the engine decides nothing of what a slot is (5)

## Held actions

A held (readied) action is prepared on a character's turn, and taken later when a trigger happens, e.g. "I strike the ghoul if it hurts anyone" (see Turns and Encounters in docs/engine/turns.md)

```hcl
ready "ally_hurt" {
  label = "When one of the watch is hurt"
  actor = fighter                       # who can hold an action for it
  on    = hurt                          # any event, the engine's too, but not a roll's
  when  = trigger.target != self && trigger.target.SIDE == self.SIDE

  costs {                               # optional, paid when it fires
    REACTIONS = 1
  }
}
```

* A `ready` block is what a game system lets a held action wait for: a reaction's `on`, `when` and `costs`, with an action held in place of effects. It needs `turns`
* **Holding**: on their turn, a player chooses one of the actions they can take now, with every input, and a `ready` block. It counts as one of the turn's actions. Nothing of the action is paid or rolled yet. A `free` action, and one which wants a place chosen as it is taken, cannot be held. One hold for each character; holding again replaces it
* **The trigger**: after the rules on an event have run in a Pass, each hold waiting for it whose `when` is true is offered, in the order they were held. `self` is the holder, and `trigger` the event's, as for a rule
* **Asking**: the holder's player is asked through a Prompt, "Strike Ghoul now? (When one of the watch is hurt)", or the GM for a character nobody plays. If the action could not be taken now, or the costs cannot be paid, nobody is asked, and it waits on
* **Yes** pays the costs and takes the action, as its holder, with the inputs it was held with, after the trigger. It uses up nobody's turn. **No** leaves it waiting for the next time
* **The hold ends unused** when the holder's next turn starts, when they leave the Encounter, or when it ends. The GM can have it taken at any time, with no Prompt and no costs
* The Timeline records holding it (`Readied`), the answer, its firing (`Fired`, which causes the action), and a hold ending unused (`HoldEnded`)
* Not built: triggers in the player's own words, inputs chosen as it fires, and interrupting, before the trigger
