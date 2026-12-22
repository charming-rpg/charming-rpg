# Charming Cookbook

Short recipes for "Uugh!" you can copy and change. New to the language? Start with TUTORIAL.md, which builds a game from nothing. Each one has been checked with `charming-rpg check` and played. After adding one, run `charming-rpg check content/systems/uugh content/scenarios/morning_bonk` (or `bunny_trouble`, for recipes with the Vorpal Bunny), then start a new world to try it: existing worlds keep the rules they were created with.

## Add a new item

Uugh's items are rows of `items.csv`, each made a definition by `definition "item"` in `items.charmrpg` (see Keep a list in a spreadsheet: a table). Add a row:

```
mammoth_bone,Mammoth bone,Big bone. Very good for bonk. Bonk ${self.BONK}.,weapon,3,
```

or write the definition out in HCL, in any file of the game system:

```hcl
definition "mammoth_bone" {
  type        = item
  name        = "Mammoth bone"
  description = "Big bone. Very good for bonk. Bonk ${self.BONK}."
  TAGS        = ["weapon"]
  BONK        = 3
}
```

and put one somewhere in the scenario, in `scenario.charmrpg`

```hcl
entity "bone" {
  definition = mammoth_bone
  location   = cave
}
```

"Pick up Mammoth bone" appears in the Cave, and Uugh's Hit Bonk becomes 6 while he holds it, because `HIT_BONK` adds the Bonk of any weapon in hand.

## Add a new action

An action with a choice of target, a requirement with a reason, and an effect. In `actions.charmrpg`

```hcl
action "shout" {
  label = "Shout at ${input.target.name}"
  actor = character
  when  = self.AWAKE

  input "target" {
    select {
      from  = creature
      in    = self.location
      where = !each.BONKED
    }
  }

  require {
    condition = self.INT >= 2
    reason    = "${self.name} not clever enough to shout words"
  }

  message = "${self.name} shout \"GO AWAY\" at ${input.target.name}!"

  effect "change" {
    attribute = input.target.STARTLED
    by        = 2
  }
}
```

* `when` hides the action until Uugh is awake
* `select` lists the action once for each creature in the same place which is not bonked
* With Uugh's INT of 1, it shows as "Shout at Rabbit (unavailable: Uugh not clever enough to shout words)". Give Uugh `INT = 2` in the scenario and he can shout, which startles the Rabbit twice over (Startled 2 on its sheet), then the `run_away` rule makes it "run away!", and the scenario ends with "Uugh hungry tonight."

## Change an action as it is chosen

An action modifier, such as a spell's Metamagic or a feat's power attack, is declared once. Give each action it may change `settings`, and the modifier reads and changes them. It is chosen before the action, so its target can reach further.

```hcl
action "throw" {
  label = "Throw at ${input.target.name}"
  actor = character
  settings {
    range = 30
  }
  input "target" {
    options = filter(contents(self.location), each != self && in_range(self, each, setting.range))
  }
  # ...
}

action_modifier "hurl" {
  label = "Hurl (1 Grit)"
  actor = character
  group = "Stunts"                  # one stunt on an action
  fits  = setting.range != null     # only actions with a range
  when  = self.GRIT >= 1
  costs {
    GRIT = 1                        # added to the action's costs
  }
  settings {
    range = setting.range * 2
  }
  message = " A mighty hurl!"
}
```

* The player turns Hurl on above the actions, and sees each throw as it changes it, at foes 60 feet away
* `costs` add to the action's, and a negative takes off, e.g. `ACTIONS = -1` and `BONUS_ACTIONS = 1` for an action taken as a bonus one
* Effects in the modifier run before the action's

## Choose more than one thing for an action

An action with several inputs, chosen in order: here a slot level, then where three or more darts go. In `actions.charmrpg`

```hcl
action "magic_missile" {
  label = "Magic Missile (level ${input.level})"
  actor = character

  input "level" {
    label        = "Which slot?"
    options      = filter([1, 2, 3], each <= self.SLOTS)
    option_label = "Level ${each}"
  }

  input "darts" {
    label   = "Where do the darts go?"
    options = filter(contents(self.location), each.SIDE != self.SIDE)
    count   = 2 + input.level
    repeat  = true
  }

  costs {
    SLOTS = input.level
  }

  effect "emit" {
    event   = struck
    targets = input.darts
  }
}
```

* The first input lists the action, "Magic Missile (level 1)", "Magic Missile (level 2)", and the darts are asked for as it is taken
* `count` reads the level chosen before it, so a higher slot gives more darts
* `repeat` lets two darts go at the same foe: `input.darts` is then e.g. `[goblin, goblin, orc]`, and `emit` sends `struck` to the goblin twice
* `max = 2` in place of `count` would choose one or two, e.g. "Bless up to two allies"
* The cost reads the level, so it is judged once the level is chosen. A `require` reading an input waits for it in the same way

## Add a skill

A skill is a percentage which is rolled against, and which improves with use (see The Skill Rule in content/systems/uugh/GAME.md). Characters in "Uugh!" have two, Throw and Sneak (and beasts a third, Bite); this is how Sneak is made, to copy for a new one.

The skill is an attribute of characters, in `types.charmrpg`

```hcl
attribute "SNEAK" {
  type    = number
  label   = "Sneak"
  default = 1
  logged  = true
}
```

and an action uses the `skill_check` procedure (in `procedures.charmrpg`), which rolls against the skill, startles the target on a miss, and improves the skill on a good success. In `actions.charmrpg`

```hcl
action "sneak_up" {
  label = "Sneak up on ${input.target.name}${odds(call.sneak, input.target)}"
  actor = character
  when  = self.AWAKE

  input "target" {
    select {
      from  = creature
      in    = self.location
      where = each.DISTANCE == "far" && !each.BONKED
    }
  }

  effect "skill_check" "sneak" {
    skill  = self.SNEAK
    target = input.target
    tags   = [roll_tag.sneak]
  }

  message = "${self.name} sneak up on ${input.target.name}: rolled ${call.sneak.dice_text}, needed ${call.sneak.chance} or less. %{ if call.sneak.success }Close now!%{ else }${input.target.name} hear ${self.name}!%{ endif }"

  effect "set" {
    when      = call.sneak.success
    attribute = input.target.DISTANCE
    value     = "near"
  }
}
```

The scenario gives Uugh some training, `SNEAK = 30`; without it, he would sneak at 1%.

* `skill = self.SNEAK` passes the attribute itself, as `skill_check`'s parameter is `type = attribute(number)`, so the procedure can improve it
* Naming the call `"sneak"` lets the label, message and effects read its results, e.g. `call.sneak.success`. The label can use `chance` and `flags`, because they are known before the roll; `success` is only known once the action is chosen. `odds(call.sneak, input.target)` (in `functions.charmrpg`) writes them as " (30%, advantage)", with a warning if a miss would make the target run
* `tags = [roll_tag.sneak]` is added to `skill`, so roll modifiers for skill rolls, and for sneaking, apply. Each tag is declared, e.g. `roll_tag "sneak" {}`, so a misspelt one is found
* To make it easier or harder, add `modifier`, e.g. `modifier = self.location.QUIET ? 10 : 0`; the Timeline records it with what it was worked out from
* `%{ if }` in the message, rather than `${ ... ? ... : ... }`, keeps the names in it as references, so they are filled in when the log is shown (see Log messages in docs/dsl/text-templates.md)
* With `charming-rpg new ... --seed 2`, waking up, going Outside and sneaking up rolls 11, a success: "Uugh's sneak went from 30 to 30.1." appears in the log, and the Rabbit is now near enough to hit with a weapon in hand. With `--seed 1` it rolls 66: "Rabbit hear Uugh!", and the Rabbit is startled
* Uugh keeps the message in a file of its own, `message = text.sneak_result`, with the text in `text/sneak_result.txt` (see Text Templates in docs/dsl/text-templates.md); it is the same text written in place
* To add another skill, copy the attribute and the action, rename `SNEAK`, `sneak_up` and `sneak`, and change what success does. The roll, the chance, startling and improvement come from the procedures

## Write a calculation once: a function

A function is a calculation with a name, used like the built-in functions (see Procedures and Functions in docs/dsl/procedures.md). "Uugh!" has seven, in `functions.charmrpg`. `bonk_of` works out an item's Bonk if it has a tag, for Hit Bonk, Throw Bonk and the Hit action

```hcl
function "bonk_of" {
  param "item" {}
  param "tag" {
    type = string
  }

  value = contains(param.item.TAGS, param.tag) ? param.item.BONK : 0
}
```

used as `self.STR + bonk_of(self.hand, "weapon")`.

* Arguments are given in order. A parameter with a `default` can be left out, so those come last, e.g. `edge_dice(this.flags)` rolls d100s, and `edge_dice(this.flags, 20)` would roll d20s
* A function can only use its parameters (and other functions), never `self` or `let`, so it means the same wherever it is used. Pass in what it needs
* A function cannot use itself, directly or through others, so every calculation finishes
* The Timeline records what the function read and its result, e.g. "weapon = 2 (from hand of Uugh = Tree branch, TAGS of Tree branch = ["weapon"], BONK of Tree branch = 2, bonk_of(Tree branch, "weapon") = 2)"

## Write effects once: a procedure

A procedure is a group of requirements, values, rolls and effects with a name, used like a built-in effect (see Procedures and Functions in docs/dsl/procedures.md). "Uugh!" has five, in `procedures.charmrpg`: `check` rolls against a chance, `skill_check` uses `check` and improves a skill, `startle`, `bonk` and `knock_out`. A Kick action can be built from them, in `actions.charmrpg`

```hcl
action "kick" {
  label = "Kick ${input.target.name} (${call.kick.chance}%${edge_text(call.kick.flags)})"
  actor = character
  when  = self.AWAKE

  input "target" {
    select {
      from = creature
      in   = self.location
    }
  }

  require {
    condition = input.target.DISTANCE == "near"
    reason    = "${input.target.name} too far to kick"
  }

  effect "check" "kick" {
    chance = self.STR * 10
    target = input.target
    tags   = [roll_tag.kick]
  }

  message = "${self.name} kick ${input.target.name}: rolled ${call.kick.dice_text}, needed ${call.kick.chance} or less. %{ if call.kick.success }Bonk!%{ else }Miss!%{ endif }"

  effect "bonk" {
    when   = call.kick.success
    target = input.target
    amount = self.STR
  }
}
```

* Kick needs no "already bonked" requirement of its own: `bonk` has one, and a procedure's requirements are the action's too
* `check` gives the roll advantage or disadvantage from roll modifiers, and startles the target on a miss, so Kick does both without saying so
* Everything a procedure does is recorded, by `procedure <name>`, and caused by the call, e.g. "call check kick (chance = 30 from STR of Uugh = 3, target = Rabbit, tags = ["kick"])"
* With `charming-rpg new ... --seed 2`, waking up, going Outside, sneaking up (11, a success) and kicking rolls 27 against 30: "Uugh kick Rabbit: rolled 27, needed 30 or less. Bonk!"
* A procedure cannot use itself, directly or through others. Rules can use procedures as well as actions; watchers cannot, as they can only emit

## Add a roll modifier

A roll modifier is a lasting thing in the world which changes rolls, without the actions which make the rolls knowing about it (see Before the roll: roll modifiers in docs/dsl/rolls.md). "Uugh!" has three, in `modifiers.charmrpg`: a lucky shell (advantage), a watchful Rabbit (disadvantage) and an unaware Rabbit (-1d20). Being off balance after ducking (disadvantage) is a status with its own roll modifier, beside them (see Statuses). This one makes weapons rattle, so carrying one gives disadvantage on Sneak

```hcl
roll_modifier "noisy" {
  applies_to  = item
  rolls       = [sneak]
  when = contains(self.TAGS, "weapon")
  flag        = disadvantage
}
```

* `applies_to` is the kind of entity which has the modifier, and `when` says when it counts, with `self` as that entity
* By default it changes the rolls of whoever carries it (`holder = "rolling"`); `holder = "rolled_against"` changes rolls made against the entity, as the Rabbit's modifiers do
* `rolls` matches the `tags` of roll blocks; Sneak's roll has the tags `skill` and `sneak`. Tags and flags are declared, with `roll_tag "sneak" {}` and `roll_flag "disadvantage" {}`
* `flag` sets a flag which the roll block reads as `this.flags.disadvantage`; "Uugh!"'s roll blocks turn it into `2d100kh1`, keeping the higher (worse) of two dice. `add = "-1d20"` or `add = -5` adds to the roll instead
* With `charming-rpg new ... --seed 2`, picking up the Tree branch, going Outside and sneaking up rolls 11 and 27 and keeps 27, which still succeeds against 30: the Timeline shows "disadvantage from roll modifier noisy on Tree branch; kept 27"
* The Sneak label already shows the flag, as "Sneak up on Rabbit (30%, disadvantage)", because labels can read `call.sneak.flags`, the flags of the roll which `skill_check` makes through `check`. The modifiers are found when actions are listed, without rolling

## Grade a roll: a partial success

Many games say more than pass or fail. Lanterns rolls 2d6 and a stat, with a miss at 6 or less, a success at a cost at 7 to 9, and a success at 10 or more (see `content/systems/lanterns/rolls.charmrpg`). Declare the grades once, lowest first:

```hcl
outcome "move" {
  grade "miss" {}
  grade "partial" {
    label = "Success at a cost"
  }
  grade "full" {}

  default       = miss
  succeeds_from = partial
}
```

Then a roll gives a condition for each grade but the default. Its grade is the highest whose condition holds:

```hcl
roll "move" {
  dice    = "2d6"
  outcome = move
  grades {
    partial = this.total + param.stat >= 7
    full    = this.total + param.stat >= 10
  }
}
```

* Effects read the grade: `when = call.hold.grade < outcome.move.full` for "a partial or a miss hurts". `roll.move.succeeded` is still there, from `succeeds_from` up
* **A grade below the default**: `dicey`'s pool has a botch, below a failure, when there are no hits and half the dice show 1. It has its own condition, and `default = failure`
* **A grade from the skill**: "Uugh!"'s check is special at a fifth of the skill, `special = this.total <= let.chance && this.natural <= floor(param.skill / 5)`
* **Something beside the grade**: an `extra`, such as `dicey`'s glitch, which can come with a hit or a miss, or "Uugh!"'s improvement, on any success. `extra "hits" { type = number }` counts something, e.g. `hits = count(this.faces, each >= 4)`
* **A margin**: `margin = this.total + param.bonus - param.difficulty` on any roll. Grades and extras read it as `this.margin`, so a fate-dice game's success with style is `style = this.margin >= 3`, and an improvement of 0.1 to 0.5 by how well a roll went is a number extra, `improves = this.margin >= 0 ? min(0.5, 0.1 + 0.1 * floor(this.margin / 20)) : 0`, read by a `change`. The Timeline then says how much
* The Timeline gives the grade, the extras and the margin, with what each condition read: "move 2d6 = 6 partial (from this.total = 6, param.stat = 1)"

## Roll the game's own dice

Dice notation is more than `NdM` (see Dice notation in docs/dsl/dice.md). Terms are joined by `+`, and each may keep the highest or lowest, and explode.

**Exploding pools, counting hits** (a pool game' 10-again): each 8 or more is a hit, and each 10 is another die.

```hcl
roll "pool" {
  dice  = "${param.dice}d10!"
  # the hits, explosions included
  margin = count(this.faces, each >= 8)
}
```

**A trait die and a wild die** (a card-initiative game): both compound, `!!`, so an 8 on a d8 is thrown again and added, and the higher counts. A `term` block names each, so each can be read apart:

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

`dicey`'s `chance` does this (`content/systems/dicey/actions.charmrpg`).

**a fate-dice game's dice, and the ladder**: declare the die, and the margin is the shifts.

```hcl
die "fate" {
  faces = [-1, -1, 0, 0, 1, 1]
}

roll "overcome" {
  dice     = "4d[fate]"
  margin   = this.total + param.skill - param.opposition
  succeeds = this.margin >= 0
}
```

**Bonus and penalty dice** (a percentile-roll game): a tens die and a units die, keeping the lower or higher tens die. 00 and 0 is 100.

```hcl
die "tens" {
  faces = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90]
}
die "units" {
  faces = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
}

roll "skill" {
  term "tens" {
    dice = this.flags.bonus > 0 ? "2d[tens]kl1" : "1d[tens]"
  }
  term "units" {
    dice = "1d[units]"
  }
  margin   = param.skill - (this.total == 0 ? 100 : this.total)
  succeeds = this.margin >= 0
}
```

**A pool of symbols** (a symbol-dice game): each face shows symbols, one written twice when it shows two. The game says what cancels what, in its outcome:

```hcl
symbol "success" {}
symbol "failure" {}
symbol "advantage" {}
symbol "threat" {}

die "ability" {
  faces = [[], [success], [success], [success, success], [advantage], [advantage], [success, advantage], [advantage, advantage]]
}
die "difficulty" {
  faces = [[], [failure], [failure, failure], [threat], [threat], [threat], [threat, threat], [failure, threat]]
}

roll "check" {
  dice    = "${self.AGILITY}d[ability] + ${param.difficulty}d[difficulty]"
  outcome = check
  grades {
    success = this.symbols.success > this.symbols.failure
  }
  extras {
    advantage = this.symbols.advantage - this.symbols.threat
  }
}
```

* `this.symbols.threat` counts each threat on each kept die, so `[threat, threat]` counts 2
* A die with a number and a symbol is `{ value = 1, symbols = [skull] }`, as `dicey`'s omen die (`content/systems/dicey/dice.charmrpg`)
* A roll modifier can add dice: `add = "1d[boost]"` adds its symbols. `-` before dice subtracts their numbers, never their symbols, so declare a die which shows the opposite symbol
* A function can build the pool from flags, e.g. upgrading an ability die to a proficiency die, as `test_dice` builds advantage in `dicey`
* The Timeline shows every die: "check 2d[ability] + 1d[difficulty] = 0 (2d[ability] + 1d[difficulty]: success advantage, blank, threat threat; symbols success 1, advantage 1, threat 2)". A die which compounded is `8+8+2=18`, and an explosion `!4`

## Let players ask why

Nothing needs writing: every value on a sheet can be asked about (see Explain in docs/engine/explain.md). What makes the answer read well is what is already there: labels, `short`, and a formula in plain steps. `dicey`'s Guard:

```hcl
derived "GUARD" {
  label = "Guard"
  value = 8 + self.FINESSE + default(self.armour.GUARD, 0) + default(self.trinket.GUARD, 0)
  short = "How hard you are to hit."
}
```

explains as

```
Guard 15: How hard you are to hit.
  13 from 8 + self.FINESSE + default(self.armour.GUARD, 0) + default(self.trinket.GUARD, 0)
    Red's Finesse 4
    Red's armour Padded coat
    Padded coat's Guard 1
    Red's trinket nothing
  + 2 Braced (cover)
  + 1 Ducking (cover), not counted: only the highest bonus and the worst penalty count
```

* `why guard` in the TTY, or the value on the page's sheet, asks it
* A part the player may not see is "something you cannot see", and then the formula is not shown (see SCENARIO_DESIGN.md, Keep a secret as an attribute with `visible`)
* A stored value says how it came to be: "Life 4: changed from 7 to 4, by Bonk, by Uugh", and on the page "Earlier" goes back through every change
* The GM is told where what was read differs from what the formula names, e.g. an empty slot which `default` stood in for

## Give the GM commands

The GM can change anything with an edit, but an edit sets nothing off. To hurt everyone in a blast through your game's own rules, offer a command (see Commands in docs/dsl/commands.md). Vigil has one (`content/systems/vigil/commands.charmrpg`):

```hcl
command "deal_damage" {
  label = "Deal damage"
  for   = fighter

  param "amount" {
    type  = number
    label = "How much"
  }

  message = "${self.name} takes ${param.amount}."

  effect "damage" {
    target = self
    amount = param.amount
  }
}
```

* `damage` is the procedure Vigil's attacks use too, so a GM's damage emits `hurt`, and a fighter concentrating makes the save it would on a hit
* On the GM's screen, the GM selects the fighters, chooses Deal damage, and gives How much once. It runs for each of them, as one tick, which the GM can undo
* A roll the player should make, such as a save, is an ask, not a command (see Ask for a roll)

## Ask for a roll

"Everyone, a save against 12." An `ask` is a command the player answers (see Asks in docs/dsl/asks.md). The GM gives its params as they ask; the player chooses its inputs, and rolls, in their own time. Vigil's save (`content/systems/vigil/commands.charmrpg`):

```hcl
ask "save" {
  label    = "Save"
  for      = fighter
  question = "A save against ${param.against}"

  param "against" {
    type    = number
    label   = "Against"
    default = 10
  }

  message = "${self.name} ${call.save.held ? "holds" : "fails"} (${call.save.total} against ${param.against})."

  effect "save" "save" {
    against = param.against
  }
}
```

* The GM ticks the fighters and chooses Ask..., then Save. Each player sees "A save against 12" at the top of their screen, and chooses Roll for me or I'll roll, with their own dice
* A fighter nobody plays, such as the ghoul, is answered by the rules at once, so one ask covers the whole room
* `question` is what the player is told: what the roll is for, and what it must beat unless the GM keeps that back. A fifth edition game's check asks "Stealth check, DC 13", or "Stealth check, the GM keeps the DC to themselves" when the GM unticks "Tell the player the DC", and "with Advantage" where the GM gave it. A `param` of `options` is how the GM chooses an edge, and a `bool` param how the GM chooses to tell, which the question reads (a game system published apart, `asked_terms`)
* Tick Secret, or give the ask `secret = true`, and nobody is asked: the GM chooses each one's inputs, it is answered at once, and only the GM sees the rolls, as a referee rolls for what the investigators notice
* `input` is the player's choice. Lanterns' `weather_it` (`content/systems/lanterns/asks.charmrpg`) lets the player meet the storm with Salt or Heart
* `result` and `together` say what follows once all have answered. A fifth edition game's `group_check` succeeds if at least half the group do:

```hcl
  result {
    success = call.try.success
  }

  together {
    let {
      passed = count(answers, each.success)
    }

    message = "The group ${let.passed * 2 >= length(answers) ? "succeeds" : "fails"} at ${param.skill} (${let.passed} of ${length(answers)})."
  }
```

* `ask "save" {}` in a sheet's `actions` gives the GM a button for it on the character's line or card (see Sheets in docs/dsl/sheets.md)

## Let a character ready an action

"I strike the ghoul if it hurts anyone." A `ready` block says what a held action can wait for (see Held actions in docs/dsl/rolls.md). Vigil has one (`content/systems/vigil/ready.charmrpg`):

```hcl
ready "ally_hurt" {
  label = "When one of the watch is hurt"
  actor = fighter
  on    = hurt
  when  = trigger.target != self && trigger.target.SIDE == self.SIDE
}
```

* On their turn, a player chooses Ready, then Strike Ghoul and this block. It uses the turn's action
* `hurt` is emitted by Vigil's `damage` procedure, so a ghoul's hit or the GM's Deal damage sets it off. The player is asked "Strike Ghoul now?", and on yes the strike is taken, after the hurt
* Wait for an event your rules already send. A `ready` on `engine.moved` asks at each step of a walk, as "when a foe comes within reach" does
* Give it `costs`, e.g. `REACTIONS = 1`, if taking it uses a reaction in your game

## Share Initiative, and say how hard a fight is

```hcl
turns {
  ...
  group      = self.definition
  difficulty = danger
}

function "danger" {
  param "with" {}

  value = sum([for e in param.with : e.LIF if e.SIDE != "watch"]) > sum([for e in param.with : e.LIF if e.SIDE == "watch"]) ? "Hard" : "Fair"
}
```

* With `group = self.definition`, every ghoul made from one definition rolls once, and they act one after another. Characters made from no definition give `null`, and roll their own
* `difficulty` is shown to the GM as they tick who takes part. Make it as rough or as careful as your game's own advice: a sum of threat against a party's level is enough for many games

## Make a creature fight back

In the "Bunny Trouble" scenario (`content/scenarios/bunny_trouble`), the Vorpal Bunny bites back when Uugh startles or bonks it. Three parts make this work, all in the game system, so any creature can do it.

The `startle` and `bonk` procedures emit an event, `provoked`. It needs no argument for who provoked the creature: the engine carries the act it came from, its origin, through every procedure and rule on the way (see Origins in docs/dsl/rules.md)

```hcl
event "provoked" {}

effect "emit" {
  event  = provoked
  target = param.target
}
```

A rule on that event makes the creature angry with whoever provoked it, for three rounds: `trigger.origin.actor`, who took the action. The GM's Bonk is a command, which nobody took, so its `actor` is `null`, and the creature stays calm. `QUARRY` is an attribute of type `being`, which starts as `null`

```hcl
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

Each round, an angry beast bites (see Make a creature act each round). It uses its own Bite skill, with the `skill_check` procedure like Throw and Sneak, so the bite is a percentile roll which improves along the same S-shaped curve (see The Skill Rule in content/systems/uugh/GAME.md). As the rule applies to the creature, `self` is the creature, so it is the roller, and roll modifiers treat it as one

```hcl
rule "angry_bite" {
  applies_to = beast
  on         = round_passes
  when       = self.ANGRY && self.QUARRY.location == self.location && !self.QUARRY.BONKED

  effect "skill_check" "bite" {
    skill  = self.BITE
    target = self.QUARRY
    tags   = [roll_tag.bite]
  }
  effect "bonk" {
    when   = call.bite.success
    target = self.QUARRY
    amount = call.bite.grade == outcome.skill.special ? self.STR * 2 : self.STR
  }
}
```

Fierce creatures are their own entity type, `beast`, which extends `creature` with the `BITE` skill and `ANGER`, so the ordinary Rabbit has no Bite. The Vorpal Bunny's definition is `type = beast` with `BITE = 30`, and `MORALE = 10`: it takes ten scares before it runs away, where the Rabbit, with the default Morale of 2, takes two.

* `outcome.skill.special` is the grade of a special success, a roll of at most a fifth of the skill (`floor(param.skill / 5)`, so 6 at Bite 30), worked out once in `check`, so Throw and Sneak have it too, and `skill_check` passes it on as `call.bite.grade`. For the Bunny, it is a vorpal bite, which bonks twice as hard
* Each good bite improves the Bunny, e.g. "Vorpal Bunny's bite went from 30 to 30.1."
* The real rule also has a `message`, which tells the player what happened: "Vorpal Bunny bite Uugh: rolled 5, needed 30 or less. VORPAL BITE!". A rule's message comes after its calls, so it can use their results, and before its effects, so the bite is logged before the Bite skill's improvement
* Two more rules on `round_passes` make an angry beast follow its quarry through an exit (`chase`), and its anger go down by one each round (`anger_fades`). Rules on the same event run in the order written, so it bites, then chases, then calms a little
* The bite never startles Uugh: `check` only startles creatures (`when = ... && is_a(param.target, entity_type.creature)`), so it can be used for rolls against anyone
* With `charming-rpg new content/systems/uugh content/scenarios/bunny_trouble ... --seed 4`, waking up, picking up the Tree branch, going Outside and hitting the Bunny misses, and in that round the Bunny bites with a 5, which Uugh does not Duck (answer `no`), a special success: Uugh's Life goes 5 -> -1, and "Uugh bonked by bunny. Uugh sleep now, hungry." With `--seed 8`, two hits knock the Bunny out (it has Life 7), with one bite between them. With `--seed 1`, running to the Cave after a miss does not help: "Vorpal Bunny chase Uugh!"

## Make something wear off later

A scare wears off three rounds after it. The `startle` procedure schedules an event for later, as well as adding to Startled

```hcl
event "calm_down" {}

effect "schedule" {
  event  = calm_down
  target = param.target
  after  = 3
}

rule "calm_down" {
  applies_to = creature
  on         = calm_down
  when       = self.STARTLED > 0 && !self.BONKED

  effect "change" {
    attribute = self.STARTLED
    by        = -1
  }
}
```

* `after` is in the game system's unit of time, rounds in "Uugh!" (see Time in docs/dsl/time.md). The action's own round is the first, so a scare from a throw wears off after the throw and two Waits
* Each scare schedules its own `calm_down`, so Startled counts the scares of the last three rounds, and nothing has to remember when each one happened
* Taking actions does not bring it sooner: only time passing does, and the GM decides when time passes

## Turn a character into something else

Uugh touches a totem, and is a sheep for a while (see `content/scenarios/woolly_morning`, `forms.charmrpg` in `content/systems/dicey`, and Statuses in ENGINE.md).

```hcl
group "form" {}

status "sheep" {
  applies_to = character
  label      = "Sheep"
  group      = form
  closes     = [hand]
  removes    = [hit, throw]
  adds       = [baa]

  values {
    name = "${under.name} Sheep"
    STR  = 1
  }

  stores {
    LIF = 3
  }

  on_end {
    effect "change" {
      when      = instance.LIF < 0
      attribute = self.LIF
      by        = instance.LIF
    }
  }
}

action "touch_totem" {
  label = "Touch Bone Totem"
  actor = character
  when  = !has_status(self, status.sheep)

  effect "status" {
    status = sheep
    target  = self
    lasts   = 6
  }
}
```

* Say only what changes. Anything else stays the character's own, so a form can keep the mind and replace the body. Derived attributes follow what they are worked out from
* `values` replaces a value, and it cannot then be changed. To take damage, a form needs `stores`
* What is in a closed slot stays there, and comes back. To drop it instead, `move` it in `on_start`, naming `underlying(self).hand`, as `self.hand` reads as empty by then
* An action in `adds` is only there with the status, so write it for the form alone
* **A rule which watches a value sees the form's.** "Uugh!" bonks a being at `underlying(self).LIF <= 0`, so that a sheep running out of Life ends the sheep and does not bonk Uugh. Decide this for each such rule
* `lasts` needs Game Time, and the action's own round counts. Without it, a form lasts until `end_status`
* The GM can start and end one too, which sets nothing off, so nothing carries over


## Add a bonus which does not stack

Two blessings should not both count, but a shield should add to either. Name a `stacking`, and put the bonuses which compete under it:

```hcl
stacking "morale" {
  combine = "highest"
}

status "blessed" {
  applies_to  = being
  label       = "Blessed"
  description = "+1 Defence"

  bonus {
    stacking = morale
    DEFENCE  = 1
  }
}

status "shield" {
  applies_to = being
  label      = "Shield"

  bonus {
    DEFENCE = 2
  }
}
```

* A bonus with no `stacking` always adds
* A bonus is worked out as the instance starts, and kept. Add `live = true` for one worked out each time it is read
* The Timeline says which bonuses counted in each value read, so a check can be explained
* For a number nothing can raise, e.g. a grappled creature's speed, use `final`

## Give a bonus while an item is worn

A ring which gives +2 Defence while it is attuned is a status the ring gives, by a `grant`, so Explain names the ring:

```hcl
status "warded" {
  applies_to = being
  label      = "Warded"

  bonus {
    DEFENCE = 2
  }
}

definition "warding_ring" {
  type = ring
  name = "Warding ring"

  grant "ward" {
    status = warded
    label  = "While attuned: +2 Defence"
    when   = self.ATTUNED
  }
}
```

* It goes to whoever holds the ring in a slot, or in a container with `grants = true`, while `when` holds, and ends when it is taken off or `when` turns false
* `ability = ...` in place of `status` gives an ability the same way, and `hidden = true` keeps the grant from the player until it is given, e.g. from a level
* Neither the GM's End nor `end_status` ends what a grant gives: take the ring off instead
* A function with a `label`, whose first parameter is `item`, is a condition the workshop offers, e.g. `while_attuned(self)` (see What a definition gives in docs/dsl/abilities.md)

## Halve a roll

Half the healing a creature gives, rounded down, is a roll modifier which scales the total:

```hcl
status "drained" {
  applies_to = being
  label      = "Drained"

  roll_modifier {
    rolls = [healing]
    scale = 0.5
    round = "down"
  }
}
```

* `round` is needed: `"down"`, `"up"` or `"nearest"`
* `at_least = 0` keeps a total from going below 0, e.g. after `add = -2`
* Only what is in the roll is halved, so put a bonus in the roll as a `term`, not added to its total afterwards

## Make something last until the end of your next turn

```hcl
status "vexed" {
  applies_to = creature
  label      = "Vexed"
  charges    = 1

  ends_on {
    turn_end = source
    next     = true
  }

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [attack]
    rolls_by = source
    flag     = advantage
  }
}
```

* `next = true` lets the end of the turn it started in pass, so it lasts through the next
* `charges = 1` ends it after the first roll it counts in. A roll which it does not count in spends nothing
* Vigil (`content/systems/vigil`) has Vex, Sap and Cut written this way

## Stack a status: bleeding 3

```hcl
status "bleeding" {
  applies_to  = fighter
  label       = "Bleeding"
  description = "Loses ${instance.stacks} Life as its turn starts."
  repeat      = "stack"
  max         = 3

  rule "bleed" {
    on = engine.turn_started

    effect "change" {
      values {
        LIF = -instance.stacks
      }
    }
  }
}
```

* Starting it again adds a stack, up to `max`. `end_status` with `stacks = 1` takes one off
* The rule runs once for each instance, with `self` its target. It can change only its target and the instance
* Where bleeding is damage, so resistance or a save to hold concentration applies, the rule calls the game's own `damage` procedure in place of `change`, with `target = self` and `amount = instance.stacks`, as Vigil's does. A procedure it calls may change only the target too

## Concentrate on something

```hcl
sustain "concentration" {
  applies_to = fighter
  label      = "Concentrating"
  limit      = 1
  when_full  = "end_oldest"
  while      = self.LIF > 0
}

action "bless" {
  label = "Bless the watch"
  actor = fighter

  effect "status" {
    status  = blessed
    targets = filter(contents(self.location), is_a(each, entity_type.fighter) && each.SIDE == self.SIDE)
    sustain = concentration
  }
}
```

* One effect on several targets is one use: it ends on all of them together
* An action which would end a use says so in its label, e.g. "Bless the watch (ends Shielded)"
* The engine offers the source "Stop Concentrating: Blessed" among its actions, with no cost
* A save when hurt is a rule, calling a procedure which rolls, with `end_sustain` when it fails (see `content/systems/vigil/statuses.charmrpg`)
* `"choose"` asks the player which to end, and `"refuse"` makes the action unavailable when full

## Exchanging bodies

Two `play` effects in one action apply together, so neither finds the other taken. Nothing moves with a seat: a mind which brings its skills is a status or a `set` beside the `play`.

```hcl
action "mind_swap" {
  label = "Swap minds"
  actor = wizard

  input "target" {
    select {
      from  = character
      where = each != self
    }
  }

  effect "play" {
    seat  = self
    as    = input.target
    lasts = 3
  }
  effect "play" {
    seat  = input.target
    as    = self
    lasts = 3
  }
}
```

* To take a player's character, give their seat nothing in the same action: `as = null`. They watch until it ends, and the GM or the rules act for it
* A seat going back to a body someone else is still in plays nothing until that ends. Give both the same `lasts`
* `entity.uugh` stays that character, whoever is in it. `seat_playing(entity.uugh)` is who is

## Give a character a deck of cards

A deck is a container with `ordered = true`, and each card is an entity. Say who may see a card with `visible`. A hand and a deck are both on the character, so name the container:

```hcl
entity_type "card" {
  visible = contains(viewer.hand, self)  # the holder and the GM
}

entity_type "character" {
  container "deck" {
    holds   = card
    ordered = true
  }
  container "discard" {
    holds   = card
    ordered = true
  }
  container "hand" {
    holds    = card
    capacity = 5
  }
}
```

A scenario deals the cards with `holder`:

```hcl
entity "leap_1" {
  definition = leap
  location   = uugh
  holder     = "deck"
}
```

Shuffle everything back in and deal a new hand. `until` is counted as the effect runs, so it sees what the effects before it did, and `refill` shuffles the discards in if the deck runs out:

```hcl
rule "new_hand" {
  applies_to = character
  on         = event.run_started

  effect "shuffle" {
    container = self.deck
    gather    = [self.hand, self.discard]
  }
  effect "draw" {
    from   = self.deck
    to     = self.hand
    until  = 5
    refill = self.discard
  }
}
```

A `draw` never fails for running out. It stops, and the Timeline says why. A plain `move` into a full hand does fail, and halts the tick, so use `draw` where a hand may be full.

## Buy a card: make an entity in play

`create` makes a new entity from a definition and puts it somewhere, as a `move` would. A new card goes to the bottom of a deck.

```hcl
action "buy_leap" {
  label = "Buy Leap (5 Moxie)"
  actor = character

  require {
    condition = self.MOXIE >= 5
    reason    = "${self.name} needs 5 Moxie."
  }

  effect "change" {
    attribute = self.MOXIE
    by        = -5
  }
  effect "create" {
    definition = definition.leap
    to         = self.deck
  }
}
```

The action cannot name what it has made, as its arguments are worked out before anything happens. To go on working with it, `then` sends an event to the new card, and a rule picks it up as `self`:

```hcl
effect "create" {
  definition = definition.leap
  to         = self.deck
  then       = card_bought

  values {
    WORN = true          # in place of what the definition says
  }
  args {
    buyer = self         # the event's parameters
  }
}
```

A full container, or one which does not hold that type, halts the tick, and no card is made.

## Chase someone

`route` gives the way there, which a `walk` can follow. What is being chased does not count as in its own way, so the route ends on it, and the walk stops beside it if it blocks.

```hcl
rule "chase" {
  applies_to = bully
  on         = event.patrol_moves
  when       = self.CHASING != null

  effect "walk" {
    entity = self
    path   = slice(route(self, self.CHASING), 0, self.SPEED)
    then   = chase_ended
  }
}
```

`route` goes by what is really on the map, including what no player knows of, as it is for rules to use. Do not show it to a player in a panel, or it gives away what is hidden.

## Make a creature act each round

The game system's `time` block names an event which the engine emits each time a round passes (see Time in docs/dsl/time.md)

```hcl
system "uugh" {
  # name and version

  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }
}

event "round_passes" {}
```

A rule on it with `applies_to` runs once for every entity of that type, so every beast gets its turn, in the order the entities were made

```hcl
rule "anger_fades" {
  applies_to = beast
  on         = round_passes
  when       = self.ANGER > 0

  effect "change" {
    attribute = self.ANGER
    by        = -1
  }
}
```

* `action = 1` makes every action take a round. An action which should be free says `takes = 0`, as Hold and Drop do
* A new action, Wait, does nothing but take a round
* Each round is its own tick, after the action which asked for it, so the log shows the action, then what happened in the round
* `time.now` is the round, e.g. `"Round ${time.now}"` on the status panel

## Make something happen when a value crosses a line

A rule with `becomes` runs once when its condition becomes true. Add an event with a message to `events.charmrpg`

```hcl
event "hurt" {
  message = "${trigger.target.name} is hurt!"
}
```

and a rule to `rules.charmrpg`

```hcl
rule "feel_hurt" {
  applies_to = being
  becomes    = self.LIF < 2

  effect "emit" {
    event  = hurt
    target = self
  }
}
```

Throwing the stone now also writes "Rabbit is hurt!" to the Event Log.

* The rule only fires when the condition changes from false to true. The Rabbit starts with LIF 2, so `self.LIF <= 2` would already be true at the start, and would never fire; `self.LIF < 2` fires when the stone hits
* It fires once, not again every turn while LIF stays low

## React to an event

A rule with `on` runs when an event is emitted. The scenario ends this way, in `scenario.charmrpg`

```hcl
rule "rabbit_bonked" {
  on   = bonked
  when = trigger.target == entity.rabbit

  effect "end_scenario" {
    message = "Uugh eat tonight!"
  }
}
```

`trigger.target` is the entity the event was emitted for. Inside expressions such as `when`, other entities are named in full, as `entity.rabbit`.

## Let the player react: a Prompt

Uugh can Duck a bite. A `reaction` is offered to the player when its event happens and its `when` is true, and the game waits for a yes or no (see Reactions in docs/dsl/rolls.md)

```hcl
reaction "duck" {
  actor    = character
  actor_is = "rolled_against"
  on       = engine.roll_made
  rolls    = [bite]
  when     = !self.BONKED

  costs {
    REACTIONS = 1
  }

  label   = "Duck? ${trigger.target.name} rolled ${trigger.roll.total} to bite."
  message = "${self.name} duck!"

  effect "add_to_roll" {
    roll   = trigger.roll
    add    = 20
    source = self
  }
}
```

* `engine.roll_made` comes after the dice, before the outcome. `trigger.roll` is the roll being made, with `against`, the entity it is against, and `trigger.target` is the roller
* `costs` is paid on a yes. A reaction which cannot be paid is not offered, so one reaction a round needs only a rule which sets `REACTIONS` back to 1 on `round_passes`
* The real Duck also leaves Uugh off balance until the next round, with a status, so ducking is a choice
* In the TTY: "Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite. Type yes or no." In Bunny Trouble with `--seed 1`, after waking up, picking up the Tree branch, going Outside and hitting the Bunny
* The GM can answer for a player who has stepped away, and the Event Log says so

## Change a roll automatically

A rule on a roll event changes the roll without asking. Carrying something lucky re-rolls a die of 96 or more, once

```hcl
rule "lucky_reroll" {
  applies_to = character
  on         = engine.roll_made
  rolls      = [skill]
  when       = count(trigger.roll.rolled, each >= 96) > 0

  message = "Lucky! ${self.name} roll again."

  effect "reroll" {
    roll = trigger.roll
    dice = each.face >= 96 && length(each.rerolls) == 0
    keep = "new"
  }
}
```

* `dice` is worked out for each of the roll's own dice, as `each`, with its `face` and earlier faces, `rerolls`. "Only once" is `length(each.rerolls) == 0`
* `keep` can be `"new"`, `"higher"` or `"lower"`. `add_to_roll` adds dice or a number, and `replace_roll` sets the dice to a number
* On `engine.roll_resolved`, after the outcome, a change makes the engine work out the outcome again
* The real rule also checks that a lucky item is carried. With `--seed 13`, carrying the Shiny shell and throwing the Stone at the Rabbit re-rolls a die

## Add character creation

A game system says how a character is made with one `choice_process` block. Dicey's is in `content/systems/dicey/creation.charmrpg`, and Lanterns' shows a game with no budgets at all. DSL.md has every argument (see Choice processes).

```hcl
choice_process "creation" {
  label   = "Make a character"
  creates = hero
  sheet   = character_sheet

  budget "skill_points" {
    label = "Skill points"
    short = "For skills. Wits adds more."
    total = 2 + self.WITS
  }

  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }

  step "skills" {
    kind  = "assign"
    label = "Skills"
    min   = 0
    max   = 3
    cost  = { skill_points = skill_cost(this.value) }

    option "LORE" {
      require {
        condition = self.WITS >= 2
        reason    = "Needs Wits 2"
      }
    }
  }
}
```

* Every option needs `short` help, one line which is always shown: on the attribute for `assign`, and as the definition's `description` for `choose`. `help` is more, shown on request. Give the sheet's derived attributes both, so a player can find out what they mean
* Say what things cost now, not how to pay: `cost` is worked out from what is chosen, so going back and changing a choice just works
* Write conditions as `self.ATTRIBUTE >= value`, and join them with `&&` and `||`. Then the page can show which value is in the way. A condition worked out some other way still works, and shows only its `reason`
* To offer a list of things, make them definitions of one entity type, and use `kind = "choose"`, with `from`, and `to` a slot or container. A long list wants `filter_by`
* `charming-rpg check` tells you what is missing. `charming-rpg new` does not run a choice process, which is only on the page, so try it there, with the stack (see Signing in in docs/server/signing-in.md)

## Let players roll or choose

An SRD says "roll or choose" for a birthsign, a trinket, a coat. Roll into an attribute, then offer the choice with the rolled option already chosen (a test of it is `crates/charming-rpg-engine/tests/rolled_choice.rs`):

```hcl
step "sign_roll" {
  kind      = "roll"
  label     = "Roll for a birthsign"
  dice      = "1d6"
  attribute = self.SIGN_ROLL
}
step "sign" {
  kind    = "choose"
  label   = "Birthsign"
  from    = birthsign
  to      = self.birthsign
  min     = 1
  default = this.option.ROLL == self.SIGN_ROLL
}
```

* Rolling again moves the choice, until the player chooses. Choosing another option replaces it for good
* Give each option definition a `ROLL` attribute with the number which picks it. For a d66, roll `"1d[d66]"`

## Show the map

A map is not shown unless a view asks for it, and `charming-rpg check` warns if the game has no panel of `kind = "map"`:

```hcl
panel "scene" {
  kind = "map"
  map  = subject.map
}

view "play" {
  subject = viewer
  panels  = [scene, actions, event_log]
}
```

## Let a character walk on a map

An action with a `path` input is listed once, and the player gives the route. It goes in a game system with `when`, so scenarios with no positions never list it.

```hcl
action "walk" {
  label = "Walk"
  actor = character
  free  = true
  takes = 0
  when  = self.position != null

  input "route" {
    path {
      limit = self.MOVE_LEFT
      cost  = contains(each.terrain, "mud") ? each.distance * 2 : each.distance
    }
  }

  effect "walk" {
    entity = self
    path   = input.route
    spends = self.MOVE_LEFT
    then   = arrived
  }
}

rule "fill_up" {
  applies_to = character
  on         = engine.turn_started

  effect "set" {
    attribute = self.MOVE_LEFT
    value     = self.SPEED
  }
}
```

* `then` is the place for what comes after the walk, as effects written after it run first. It can read `trigger.steps` and `trigger.stopped`
* A rule on `engine.moved` runs for each step, and a `stop_walk` in it ends the walk there, as for an opportunity attack
* To push something, `walk` it with `forced = true`. It pays nothing, and walls and what blocks stop it

## Push something

`walk` with `forced = true` is a push or a pull: it pays nothing, and a wall or something which blocks stops it, as for any walk. `away_from` gives the cells straight back from whoever pushes, and `towards` the cells towards someone, for a pull.

```hcl
action "shove" {
  label = "Shove ${input.target.name}"
  actor = being
  input "target" {
    select {
      from    = being
      within  = circle(self.position, 5)
      exclude = [self]
    }
  }
  effect "walk" {
    entity = input.target
    path   = away_from(input.target, self, 2)   # 2 cells straight back
    forced = true
  }
}
```

`trigger.how` is `"forced"` at each step, so an opportunity attack written with `when = trigger.how == "walk"` is not taken on a push.

## Flee

`route_away` gives the way to the furthest cell something can reach in so many steps, by the same search as `route`. It is empty if nowhere is further, e.g. in a corner.

```hcl
rule "flee" {
  applies_to = monster
  on         = take_turn
  when       = has_status(self, status.frightened)

  effect "walk" {
    entity = self
    path   = route_away(self, self.FEARS, floor(self.SPEED / 5))
  }
}
```

## Give a move as part of something else

A feature which lets a character move, as part of another action or after it, is a status which offers a free action with a `path` input, ended once the move is over. The walk's `then` ends it, so it is still there at each step, for a rule on `engine.moved` to read.

```hcl
status "withdrawing" {
  applies_to = creature
  label      = "Withdrawing"
  ends_on {
    turn_end = target            # offered until the end of the turn
  }
}

action "withdraw" {
  label = "Withdraw (${floor(self.SPEED / 2)} feet)"
  actor = creature
  free  = true
  takes = 0
  when  = has_status(self, status.withdrawing)

  input "route" {
    path {
      limit = floor(self.SPEED / 2)
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
    then   = withdrawn
  }
}

event "withdrawn" {}

rule "withdrawn" {
  applies_to = creature
  on         = withdrawn
  effect "end_status" {
    status = withdrawing
    target = self
  }
}
```

An opportunity attack can then leave it alone with `!has_status(trigger.target, status.withdrawing)`.

## Add a door

A door is an entity with a `barrier`, so opening it is an ordinary action. A locked door is an attribute and a `require`, and a secret door has `visible`.

```hcl
entity_type "door" {
  attribute "OPEN" {
    type    = bool
    default = false
  }
  barrier {
    stops = self.OPEN ? [] : ["move", "senses"]
  }
}

action "open" {
  label = "Open ${input.target.name}"
  actor = being
  input "target" {
    select {
      from  = door
      where = !each.OPEN && in_range(each, self, 5)
    }
  }
  effect "set" {
    attribute = input.target.OPEN
    value     = true
  }
}
```

Then in the scenario, `at` says where it runs, from corner to corner of cells:

```hcl
entity "cell_door" {
  type     = door
  name     = "Cell door"
  location = cave
  at       = [point(6, 3), point(7, 3)]
}
```

### Lock it, and let it be picked or forced

A lock is an attribute, with the DC to pick it and the DC to force it beside it. Open leaves a locked door out, and picking and forcing are actions of their own, each a check through your game's procedure, which change the door when it succeeds:

```hcl
entity_type "door" {
  attribute "OPEN" {
    type    = bool
    default = false
  }
  attribute "LOCKED" {
    type    = bool
    default = false
  }
  attribute "LOCK_DC" {
    type    = number
    default = 15
  }
  barrier {
    stops = self.OPEN ? [] : ["move", "senses"]
  }
}

action "pick_lock" {
  label = "Pick the lock of ${input.door.name} (DC ${input.door.LOCK_DC})"
  actor = being
  when  = any(self.pack, is_a(each, definition.lockpicks))

  input "door" {
    select {
      from  = door
      where = each.LOCKED && in_range(each, self, 5)
    }
  }

  message = "${self.name} works at the lock: ${call.pick.success ? "it clicks open." : "it holds."}"

  effect "check" "pick" {           # your game's procedure, with a `success` result
    tool = "Lockpicks"
    dc   = input.door.LOCK_DC
  }
  effect "set" {
    when      = call.pick.success
    attribute = input.door.LOCKED
    value     = false
  }
}
```

Add `locked = self.LOCKED` to the `barrier` and the page draws a padlock on it (see Maps in docs/dsl/maps.md). Forcing is the same with a Strength check, setting `OPEN` too. Give the GM a key as a command on the door, `for = door`, which sets `LOCKED`: the GM selects the door on the map and runs it. A fifth edition game's door is all of this (a game system published apart), with One Check, which adds a proficiency for one trained with the tool and gives Advantage with the skill too (`procedures.charmrpg`, `tool_checks.charmrpg`).

### Bars you can see through

A cage, a grille or a portcullis stops moving and not seeing. Say so with an attribute, so one type serves for both:

```hcl
  attribute "SEE_THROUGH" {
    type    = bool
    default = false
  }
  barrier {
    stops = self.OPEN ? [] : (self.SEE_THROUGH ? ["move"] : ["move", "senses"])
  }
```

### A doorway to another map

A door which leads somewhere else, such as a temple's door from the fen outside, is a `trigger`, written in the map's block, on the cells beyond it, which moves whoever stops there to the other map, at its `entry` from this one:

```hcl
trigger "into_the_temple" {
  where  = region.temple_door
  on     = "stop"                                # where a walk ends, not each cell crossed
  who    = is_a(each, entity_type.creature)     # anyone, not only the characters in seats
  repeat = "each"

  effect "move" {
    entity = trigger.entity
    to     = entity.temple
  }
}
```

Put each map's way out on cells beyond its door, and its `entry` a step inside, or arriving on the `entry` sends them straight back. Where the `entry` is taken, the one arriving is put on the nearest cell which sets off none of the map's triggers, but the `entry`'s own cell is as you wrote it. A barrier door and a doorway can be one: put the barrier on the doorway's edge, and the trigger beyond it, so only an open door lets anyone reach the trigger.

## Spring a trap with a trigger

The rules do it all, whoever walks in. Each step inside the region is answered in that step.

```hcl
event "dart_hit" {}

rule "darts_hurt" {
  on         = dart_hit
  applies_to = being
  message    = "Darts fly out of the wall at ${self.name}!"
  effect "change" {
    attribute = self.LIF
    by        = -1
  }
}

map "hall" {
  # ...
  region "dart_hall" {
    cells = [point(4, 2), point(5, 2)]
  }
  trigger "dart_trap" {
    where  = region.dart_hall
    on     = "enter"
    repeat = "each"
    when   = !entity.lever.PULLED
    effect "emit" {
      event  = dart_hit
      target = trigger.entity
    }
  }
}
```

## Leave yourself a reminder

A note to the GM changes nothing, so it can be added to a finished scenario without changing a single roll. Players never see it, or any sign of it. It is a `trigger`, written in the map's block, on one of its regions:

```hcl
trigger "ghost_at_the_well" {
  where  = region.well
  on     = "enter"
  remind = "${trigger.entity.name} reached the well. The ghost asks for Boris by name."
}
```

A scenario with `gm = "auto"` has no GM to read it, so `charming-rpg check` warns that the note waits, and suggests `gm = "manual"`. To hold them there too, add `stop = true`. In play, right-click the map, type the note and press **Save**, which does the same with no typing of expressions.

## Choose the nearest few

A `select` can take what is in an area, leave out what a wall cuts off, and order and limit what is left.

```hcl
input "target" {
  select {
    from       = creature
    within     = circle(self.position, 30)
    blocked_by = "sight"
    exclude    = [self]
    order_by   = distance(each, self)
    limit      = 3
  }
}
```

## Give characters spells they prepare

A kind of ability, its definitions, an action written once for all of them, and a rest which gives uses back (see Abilities in docs/dsl/abilities.md). Vigil's rites are a fuller example (`content/systems/vigil/rites.charmrpg`).

```hcl
entity_type "spell" {
  ability {
    holder   = caster
    label    = "Spells"
    uses     = self.USES
    recovers = [long_rest]

    ready {
      label = "Prepared"
      limit = holder.WITS
    }
  }

  attribute "USES" {
    type    = number
    default = 1
  }
  attribute "BURN" {
    type    = number
    default = 1
  }
}

definition "fire_bolt" {
  type = spell
  name = "Fire Bolt"
  USES = 3
  BURN = 2
}

action "cast" {
  label   = "Cast ${source.name} at ${input.target.name}"
  actor   = caster
  ability = spell

  input "target" {
    options = contents(self.location)
  }

  effect "change" {
    attribute = input.target.LIF
    by        = -source.BURN
  }
}

action "prepare" {
  label = "Prepare ${input.spell.name}"
  actor = caster

  input "spell" {
    options = filter(abilities(self, entity_type.spell), !contains(ready_abilities(self), each))
  }

  require {
    condition = length(ready_abilities(self, entity_type.spell)) < self.WITS
    reason    = "No room to prepare another"
  }

  effect "prepare" {
    ability = input.spell
  }
}

recovery "long_rest" {
  label      = "Long rest"
  applies_to = caster
}
```

A caster starts with `abilities = [fire_bolt]`. A GM's command, or a rest action, runs `effect "recover" { recovery = long_rest }`.

## Keep a list in a spreadsheet: a table

Lanterns has 28 moves, alike but for their names. They are rows of `moves.csv`, which a spreadsheet can edit:

```
id,name,description,GROUP,ONLY
read_the_swell,Read the swell,"When you read the swell, roll with Salt.",Sea,
bring_them_up,Bring them up,"When you bring them up, roll with Salt.",Sea,diver
```

and one block makes a definition of each (see Tables in docs/dsl/tables.md)

```hcl
table "moves" {
  source = "moves.csv"
  key    = "id"
  type   = move
}

definition "move" {
  for_each   = table.moves
  type       = move
  attributes = row
}
```

* Each definition is named by its `id`, so it is still `definition.read_the_swell`
* `type = move` says the columns are a move's attributes, so each is checked as the attribute is, with no `column` block: `GROUP` is text, and `ONLY` a definition of a calling
* `attributes = row` sets `name`, `description`, `GROUP` and `ONLY` from their columns. An empty `ONLY` leaves it to the move's default, `null`
* A column which is no attribute, e.g. a note, needs a `column` block saying its type
* A mistake in the file is reported with its line and column, e.g. ``moves.csv:3:75: error: `ONLY`: unknown definition `divr` (did you mean `diver`?)``

A small table can be written in HCL instead, and read by key. Kinetic Campus's prices are

```hcl
table "rarities" {
  key = "RARITY"
  rows = [
    { RARITY = "common", PRICE = 5, CREDIT = 0 },
    { RARITY = "uncommon", PRICE = 8, CREDIT = 2 },
    { RARITY = "rare", PRICE = 12, CREDIT = 5 },
  ]

  column "RARITY" {
    type = string
  }
  column "PRICE" {
    type = number
  }
  column "CREDIT" {
    type = number
  }
}
```

used as `table.rarities[input.offer.RARITY].PRICE`. A table keyed by ranges, `KNOWN = "2+"`, is read with `lookup(table.skill_credit, length(self.SKILLS)).CREDIT`.

## Give one row rules of its own: a kind of its own

A table is for things which are alike. When one row needs a rule the others do not, do not add a column which only that row fills, or a value such as `"special"` which shared code has to look for. Take the row out of the table, and write it in HCL as a kind of its own, which extends the table's type.

A fifth edition game has every monster of SRD 5.2.1 as a row of `monsters.csv`, read by `table "monsters"` with `type = monster`. Two did not fit:
* **The half-dragon**: the GM chooses its Draconic Origin (acid, cold, fire, lightning or poison), and its Claw, its breath and its Resistance are all of that type
* **The mimic**: its Bite has Advantage against a creature it grapples, and checks to escape its grapple have Disadvantage

Each is now an `entity_type` and a `definition` in `monsters.charmrpg`, and is no longer in the table. The mimic:

```hcl
entity_type "mimic" {
  extends = monster
}

definition "mimic" {
  type      = mimic
  name      = "Mimic"
  KIND      = ["monstrosity"]
  HP        = 58
  HP_MAX    = 58
  # ... the rest of its stat block, as its row had it
  abilities = [mimic_bite, mimic_pseudopod, mimic_shape_shift]
}

# Bite: with Advantage if the target is Grappled by the mimic
roll_modifier "mimic_bite_holds" {
  applies_to = mimic
  rolls      = [attack]
  when       = target != null && origin != null && origin.action == action.mimic_bite && has_status(target, status.grappled, self)
  flag       = advantage
}
```

* `extends = monster` gives it everything a monster has, so whatever works with a monster works with a mimic: its attacks, the GM's lists and the encounter builder
* The rule belongs to the kind. `applies_to = mimic` means no other monster's attacks ever ask about it
* The new kind can declare its own attributes. The half-dragon's is the GM's choice, which a row could only hold as text that nothing checks:

```hcl
entity_type "half_dragon" {
  extends = monster

  attribute "DRACONIC_ORIGIN" {
    type    = enum
    section = "Kind and challenge"
    values  = ["acid", "cold", "fire", "lightning", "poison"]
    default = "fire"
    label   = "Draconic origin (the GM's choice)"
  }
}
```

* Where shared code must read the new attribute, a function reads it, and `is_a` asks first, so every other monster gives the plain answer. `param.who.DRACONIC_ORIGIN` is known after `?`, because `is_a` comes before it (see Procedures in docs/dsl/procedures.md):

```hcl
function "draconic_origin" {
  param "who" {}

  value = is_a(param.who, entity_type.half_dragon) ? param.who.DRACONIC_ORIGIN : ""
}
```

  The Claw's row in `monster_attacks.csv` gives its extra damage type (`EXTRA_TYPE`, the 2d6 on top of its Slashing) as `"origin"`, and `damage_type_of` turns that into the GM's choice. A creature's Resistances add `draconic_origin(self)`, which is empty for every other creature

* What a hit gives can still be a column, if it names something written in HCL. The Pseudopod's row names the status `mimic_adhered` in `RIDER_STATUS`, a column many monsters use. The status itself, with its roll modifier, is in `monster_powers.charmrpg`

When to use which:
* **A column**, when several rows share the need and differ only in their values. For example, `RIDER_PUSH` and `RIDER_PULL` give the distance in feet for six monsters' pushes and pulls, and one procedure plays them all
* **A kind of its own**, when one row alone needs a rule, an attribute or a choice. A fifth edition game's test of every monster has to take the new kinds as well as the table's rows, as a test of its own repository does. Otherwise they are never tested

## Lay out a character sheet

Vigil's fighter has a sheet in groups (see Sheets in docs/dsl/sheets.md), in `content/systems/vigil/sheet.charmrpg`, shortened here, with the view which shows it from `actions.charmrpg`:

```hcl
sheet "fighter" {
  subject_type = fighter
  theme        = "parchment"          # the shared theme in content/themes

  page "fighter" {
    label = "Fighter"

    column {
      width = "narrow"

      group "standing" {
        label  = "In a fight"
        layout = "badges"

        stat "guard" {
          value = subject.GUARD
          shape = "shield"              # a picture of the theme behind it
          help  = "What an attack must reach to hit."
        }
      }

      group "life" {
        label = "Life and resolve"

        track "resolve" {
          value = subject.RESOLVE
          max   = 3
          style = "pips"
          back  = "at dawn"
        }
      }
    }
  }
}

view "character_sheet" {
  subject = viewer
  sheet   = fighter                     # in place of panels
}
```

* With no `label` or `help`, a component showing one attribute takes the attribute's, so `stat { value = subject.GUARD }` is labelled Guard
* Every value can be pressed to say how it was worked out, as an attribute's can
* A value which cannot be worked out shows `—` in its own place, and the rest of the sheet is there
* `repeat` goes over a table, e.g. each ability with its skills under it, `for_each = table.abilities`, with `each` as the row
* A `list` of entities gives each its action: `action = lead_stunt` puts a button by each card in Kinetic Campus's hand, with why not when it cannot be played
* Notes are an attribute with `written_by = "player"` and `visible = viewer == self`, shown with `text { value = subject.NOTES }`
* Name the same sheet in the `choice_process`, and making a character shows it under the step, with what a choice changes between them, with `when = drafting` for a group only a draft shows

## Add a house rule: Karma

A house rule is a Content Layer: a patch over a game system, kept apart from it, which a world plays under (see Content Layers in docs/dsl/content-layers.md, and Content Layers in docs/dsl/content-layers.md). This one gives each of a fifth edition game's characters Karma, a few points to spend to roll again, back after a long rest. It adds a value every character has, says how much it may be at most, refills it, and spends it in a reaction:

```hcl
# Karma: a house rule for a fifth edition game, a few points a day to roll again
layer "karma" {
  name               = "Karma"
  version            = "0.1.0"
  description        = "A character has Karma, spent to roll again, and back after a long rest."
  system             = mygame
  min_system_version = "0.1.0"
}

# How much Karma a character has at most: 1 at levels 1 to 4, 2 at 5 to 8,
# and 3 from 9 on
function "karma_max" {
  param "who" {}

  value = min(3, 1 + floor((param.who.LEVEL - 1) / 4))
}

# Every character has Karma: 1 when made, full from its first long rest
patch "karma_on_characters" {
  target = entity_type.character

  add_block "attribute" "KARMA" {
    type    = number
    label   = "Karma"
    default = 1
    min     = 0
    max     = karma_max(self)
  }
}

# Full again after a long rest, not a short one
rule "karma_back" {
  on   = engine.recovered
  when = trigger.recovery == recovery.long_rest

  effect "set" {
    attribute = trigger.target.KARMA
    value     = karma_max(trigger.target)
  }
}

# Spend one Karma to roll again, after seeing how the roll went, and use
# the new roll: any roll of the character's own but a death save
reaction "karma_reroll" {
  actor    = character
  actor_is = "rolling"
  # It spends no action, so one who cannot act may use it
  unable = true
  on     = engine.roll_resolved
  when   = self.KARMA > 0 && !contains(trigger.roll.tags, roll_tag.death_save)

  costs {
    KARMA = 1
  }

  label   = "Spend Karma to roll ${trigger.roll.total} again?"
  message = "${self.name} spends Karma."

  effect "reroll" {
    roll = trigger.roll
    dice = each.kept
    keep = "new"
  }
}
```

* `patch` with `add_block` gives an entity type an attribute it did not have, here `KARMA` on `character`, so every character, made before the layer or after, has it
* `max = karma_max(self)` is worked out as it is read, so a character who reaches level 5 may hold 2 at once. `default` must be a fixed number, so a new character starts with 1, and is filled up by its first long rest
* `engine.recovered` is sent after each rest, with which in `trigger.recovery`; `when` keeps it to a long one
* A reaction on `engine.roll_resolved` asks the player after the roll is made and before it counts, so they spend Karma only on a roll that went badly. `costs` takes the point; `reroll` with `keep = "new"` rolls every kept die again and uses the new roll
* `roll_tag.death_save` is how a fifth edition game marks its death saves, so the rule can leave them out
* Check it with the game it patches: `charming-rpg check a game system published apart a game system published apart --under <the layer's folder>`

Back at the start of each session instead of after a long rest, and growing with the sessions a character has played rather than its level (see Sessions in docs/engine/seats.md):

```hcl
function "karma_max" {
  param "who" {}

  value = min(3, 1 + floor(sessions_played(param.who) / 4))
}

rule "karma_back" {
  on = engine.session_started

  effect "set" {
    attribute = trigger.target.KARMA
    value     = karma_max(trigger.target)
  }
}
```

## Give a game system its own look

A theme is a folder with a `theme.charmrpg`, a stylesheet and SVG pictures. Kinetic Campus's is in its `theme` folder:

```hcl
theme "campus" {
  css = "campus.css"
  mark "rare" {
    label = "Rare"
  }
}
```

and its stylesheet styles the page's own class names, e.g. `.sheet-group`, `.sheet-stat`, `.mark-rare`. It is served inside the sheet's selector, so it cannot change the rest of the page. Colours set outside any rule are the sheet's own:

```css
--panel: #fffef6;
--accent: #d2452f;

@media (prefers-color-scheme: dark) {
  --panel: #23283a;
}

.sheet-group {
  transform: rotate(-0.4deg);
}
```

* `extends = "parchment"` starts from a shared theme
* SVG must be a picture: `charming-rpg check` refuses a script, a link, or anything reaching outside the file

## Coming after the MVP

* **React to an action**: a rule with `on = action.hit`, e.g. a rabbit which runs away when hit (see Rules and watchers in docs/dsl/rules.md)
