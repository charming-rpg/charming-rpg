# Actions

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

```hcl
action "<name>" {
  label = "<template>"                # shown in the Actions Panel, once per option. Can use self and input
  actor = <entity type>               # which entities can take this action
  when  = <bool expression>           # optional; if false the action is not listed at all

  input "<name>" {                    # any number, chosen in order; referred to as input.<name>
    select { ... }                    # a selector choosing the entities (see Selectors in docs/dsl/selectors.md); or, for a plain list:
    options = <list expression>       # entities or values to choose from, e.g. self.location.EXITS or [1, 2, 3]
    path { ... }                      # or a route, a point or an area, which the client gives (see Inputs from a client)
    point { ... }
    area { ... }
    label        = "<template>"       # optional; what the player is asked
    option_label = "<template>"       # optional; how each option is named, `each` being the option
    option_note  = "<template>"       # optional; a few words beside each option, e.g. "Neutral"
    count        = <number expression> # optional; chooses exactly this many, as a list (see Several inputs)
    min          = <number expression> # optional; or between min and max
    max          = <number expression>
    repeat       = true               # optional; one option can be chosen more than once
  }

  require {                           # any number; checked in order before the action runs
    condition = <bool expression>
    reason    = "<template>"          # shown when the condition is false
  }

  let {                               # optional; names for values used in several places
    <name> = <expression>
  }

  roll "<name>" {                     # any number; made once the action is chosen, read as roll.<name>
    label    = "<text>"               # optional; what a player reads it as, "Roll 1d20 for <label>" (see A roll's label)
    dice     = <dice expression>      # e.g. "1d100", or "2d100kl1" (see Dice notation in docs/dsl/dice.md); `this.flags` are the roll's flags
    table    = table.<name>           # in place of `dice`: a random table, whose dice it throws, its row read as roll.<name>.row (see Random tables in docs/dsl/tables.md)
    tags     = <list of roll tags>    # optional, e.g. [skill]; which roll modifiers apply (see Roll Modifiers)
    against  = <entity>               # optional; who the roll is against
    opposed_by   = <entity>           # optional; who rolls against it, an opposed roll, read as `this.opposed`
    opposed_dice = <dice expression>  # optional; what they roll, if not the same dice
    succeeds = <bool expression>      # optional; the outcome, read as roll.<name>.succeeded. `this` is the roll
    margin   = <number expression>    # optional; how far over or under, read as roll.<name>.margin (see Outcomes in docs/dsl/rolls.md)
    outcome  = <outcome>              # optional, in place of `succeeds`; with `grades` and `extras` (see Outcomes in docs/dsl/rolls.md)
  }

  message = "<template>"              # optional; written to the Event Log before the effects run
  takes   = <number expression>       # optional; the time the action takes, in place of the system's (see Time in docs/dsl/time.md)
  ends_turn = true                    # optional; in a game with turns, taking it ends your turn (see Turns in docs/dsl/turns.md)
  free      = true                    # optional; it does not count towards a turn's actions, and cannot be held (see Turns in docs/dsl/turns.md)
  after_end = true                    # optional; still offered once the scenario has ended, as sharing out treasure is (see Endings in docs/dsl/scenarios.md)
  downtime  = true                    # optional; downtime, offered between sessions, when nothing else is, e.g. training or shopping (see Sessions in docs/engine/seats.md)
  housekeeping = true                 # optional; housekeeping, as wielding or sharing out treasure: a client folds it out of a fight's list (see Actions)
  in_sight  = true                    # optional; kept in sight: a client lists it above the fold of what costs no part of the turn, as travel or moving (see Actions)
  unable    = true                    # optional; may be taken by one who cannot act (see Who cannot act in docs/dsl/entity-types.md)
  announces = true                   # optional; sends engine.action_started as it begins, for reactions to answer (see Stopping an act in docs/dsl/rolls.md)
  ability = spell                     # optional; an Ability Kind or one of its definitions: offered for each ready one, as `source` (see Abilities in docs/dsl/abilities.md)

  costs {                             # optional; what the actor pays as it is taken
    MANA = source.RANK
  }

  instead "<name>" {                  # optional, any number; another way to pay, when `costs` cannot be (see Costs in docs/dsl/abilities.md)
    SPARE_ACTIONS = 1
  }

  settings {                          # optional; values an action modifier may change, read as setting.<name>
    range = 120
  }

  effect "<kind>" { ... }             # any number; run in the order written
}
```

**A roll's label** is what a player reads the roll as, in plain text: where a player throws their own dice, the question says it, "Roll 1d20 for your attack", and with no `label` it says the roll's name, "Roll 1d20 for hit". It is for the question alone: the roll's name stays its key, as the Timeline, `roll.<name>` and a stored question read it, so a label may be changed without disturbing a world. `charming-rpg check` refuses a label which is not text in quotes.

An **opposed roll**, as in a card-initiative game, an opposed-roll game and a percentile-roll game, names with `opposed_by` who rolls against it. They roll first, against the roller. Their roll modifiers count, as they would on a roll of their own, and the roll is on the Timeline as theirs, `<name> (opposed)`. It uses the same dice, or `opposed_dice`, with the same tags. The roll reads it as `this.opposed`, a roll as `roll.<name>` is, and so does what follows, `roll.<name>.opposed.total`. With no `succeeds` or `outcome`, the higher total succeeds, and a tie fails: a game whose ties go to the roller writes `succeeds = this.total >= this.opposed.total` (see MVP36.md).

* An action's first `input`, when it chooses one option from a list, lists the action once per option (e.g. "Go to Outside", "Go to Cave"). Every other input is chosen as the action is taken (see Several inputs). Free numbers, free text and values supplied by the GM are not inputs yet (see What Inputs left out in BACKLOG.md)
* **`in_sight = true`** says an action is one a player wants to hand, though it costs no part of a turn: travel, or moving on a map with no turns. The page lists it with what costs a part of the turn, above the Other fold, and never in it (the listing says so, `in_sight`). It is for a game where another action which costs a part of the turn would otherwise fold it away. An action which is also `housekeeping` is in sight out of a fight, and folded in one, as housekeeping is. Pipsqueak marks Travel and Move; a fifth edition game marks Move, which costs the turn's movement in a fight and nothing out of one, where it would fold under Other. A drag the map refuses names the seat's available actions which are `in_sight` as what moves the token (see Dropping a token in docs/page/maps.md)
* **`housekeeping = true`** says an action is housekeeping, not part of a fight: wielding, preparing a spell, sharing out treasure. It is offered as any action is, and the listing says so (`housekeeping`). The page folds it out of a fight's list, into its Other fold, and shows it as any other action out of a fight; the sheet still has it (see Playing in docs/page/playing.md)
* **`announces = true`** makes an action begin by sending `engine.action_started` (see The engine's events in docs/dsl/naming.md), as a spell's casting is answered by a Counterspell, and so can be stopped by what answers (see Stopping an act in docs/dsl/rolls.md). An Ability Kind may say it for every action taken with one of its abilities (see Abilities in docs/dsl/abilities.md). An action which does not announce sends nothing, so a game pays for it only where it uses it
* An action with an `ability` reads `source`, the ability it is offered for, in its `when` as well as in its inputs, so it can be left out for one copy of an ability and offered for another. An action whose first input has no options is not shown either
* If `when` is false, the action is not shown. If it is shown but a `require` condition is false, it is shown as unavailable with the first failing reason
* An action happens as a single moment: `let`, `message`, and the arguments and `when` conditions of every effect are evaluated first, against the world as it was before the action, and then the effects run in the order written (see When effect arguments are evaluated in docs/dsl/language-rules.md). So in every effect, `self.hand` means what was in the hand before the action, and `self.THROW_BONK` is the Throw Bonk before the stone left the hand
* To do something with the world as it is after an action, use a rule triggered by an event the action emits (a rule on the action itself is not built; see Rules and watchers)

## Settings

An action's `settings` are named values which an action modifier may change (see Action modifiers). Everything in the action can read them as `setting.<name>`, starting with its inputs.

```hcl
action "fire_bolt" {
  label   = "Fire Bolt at ${input.target.name}"
  actor   = character
  ability = fire_bolt

  settings {
    kind  = "attack"
    range = 120
  }

  input "target" {
    options = [for e in foes_of(self) : e if distance(self, e) <= setting.range]
  }
  # ...
}
```

* **Worked out first**, from `self` and `source` alone, before the inputs, so every input can read them. `charming-rpg check` refuses a setting which reads anything else, such as an input or a `let`
* **Only an action with settings can be changed**, even if the block is an empty `settings {}`: having one is how an action says it may be changed. A value no modifier will change belongs in a `let`
* **An action reads only its own**: `charming-rpg check` refuses `setting.<name>` for a setting the action does not have. Elsewhere in the game, every setting any action or modifier names exists, and is `null` where an action has none, so a modifier can ask `setting.range != null`
* On the Timeline, they are worked out again from the action as it was taken, and are not recorded separately

## Action modifiers

An action modifier changes an action as it is chosen, for a price: a fifth edition game's Metamagic, a feat which trades accuracy for damage, another game's boost or stunt. It is declared once, and fits every action it says.

```hcl
action_modifier "distant_spell" {
  label   = "Distant Spell (1 Sorcery Point)"
  actor   = character
  ability = definition.distant_spell        # optional; only for one with an ability of this definition
  group   = "Metamagic"                     # optional; at most one of a group on an action
  fits    = setting.range != null           # optional; which actions it can change
  when    = sorcery_left(self) >= 1         # optional; whether it can be used now
  message = " With Distant Spell."          # optional; added after the action's own

  require {                                 # any number, as an action's
    condition = self.CONCENTRATION == null
    reason    = "Not while concentrating."
  }
  costs {                                   # optional; added to the action's, name by name
    ACTIONS       = -1
    BONUS_ACTIONS = 1
  }
  settings {                                # optional; the action's, as this changes them
    range = setting.range == 5 ? 30 : setting.range * 2
  }
  effect "change" {                         # any number; run before the action's own
    attribute = self.SORCERY_SPENT
    by        = 1
  }
}
```

* **Chosen before the action**, so that everything in the action sees the change: a target only the doubled range reaches is offered. A client lists the actions with modifiers chosen. Each action is listed as the modifiers change it, with them in its inputs as `with`, as an ability's action has `source` (see Changing an action as it is chosen in docs/API.md). Only actions with `settings` are changed, and only those which every chosen modifier fits; an action one of them does not fit is not listed
* **`fits`** and **`when`** read `self`, `source` and `setting`, as the action has them. An action is listed with a modifier only where both hold. The list says which modifiers can be chosen now: each whose `actor`, `ability` and `when` hold, and which changes at least one action
* **`group`**: two modifiers of one group cannot be chosen together. One with no group is a group of its own
* **`costs`** are added to the action's, name by name, before anything is paid, and a total below 0 is 0. A name the action does not pay is paid as well. So Quickened Spell's `ACTIONS = -1` and `BONUS_ACTIONS = 1` cast a spell with a Bonus Action in place of the action, and a caster with no action left can still quicken. A cost takes away; something counted up, such as points spent, is an effect
* **`settings`** change the action's, each reading `setting.<name>` as the action had it, in the order the modifiers are declared
* **`label`** is how it is offered, and is added to the label of each action it changes, after a comma: "Chill Touch on Goblin (+7), Distant Spell (1 Sorcery Point)"
* **Effects** run before the action's own, in the same moment (see When effect arguments are evaluated in docs/dsl/language-rules.md). They read `setting`, `source`, and the action's inputs as `input.<name>`. `charming-rpg check` cannot know those inputs, as a modifier may fit any action, so `fits` should ask a setting which says the input is there, e.g. Heightened Spell's `setting.kind == "save"` before `target = input.target`
* **Taking it**: the action is checked again with its modifiers, as every input is, and refused if one is unknown, two share a group, or one no longer fits
* **On the Timeline** the action is recorded with `with`, e.g. `with=distant_spell`
* **Not built**: a held action, a reaction or a command with modifiers; and a game keeps at most 20,000 actions as modifiers change them, made when first asked for, so past that a set of modifiers changes nothing (see Action modifiers: what is left in BACKLOG.md)

## Several inputs

An action can have any number of inputs, chosen in the order written.

```hcl
action "magic_missile" {
  label = "Magic Missile (level ${input.level})"
  actor = character

  input "level" {
    label        = "Which slot?"
    options      = [for l in [1, 2, 3] : l if l <= self.SLOTS]
    option_label = "Level ${each}"
  }

  input "darts" {
    label   = "Where do the darts go?"
    options = foes_of(self)
    count   = 2 + input.level        # reads the input before it
    repeat  = true                   # two darts can go at the same foe
  }

  costs {
    SLOTS = input.level
  }

  effect "emit" {
    event   = struck
    targets = input.darts            # a list, a foe once for each dart
  }
}
```

* **In order**: an input reads only the inputs before it, in its `options`, `select`, `count`, `min`, `max`, `option_label` and `option_note`. A `count`, `min` or `max` which reads an input still to be chosen, e.g. `max = input.power`, is not worked out as the Actions list is made, any more than an input's `options` are: the action is listed, and the number is judged as the input is chosen. `charming-rpg check` refuses an input which reads itself or one after it, naming both inputs and their lines
* **An action's `label` and the inputs after the first**: the Actions list is made before any input but the one which lists the action is chosen, so a `label` reading a later input reads `null` there, and is worked out again with what is chosen as the inputs are asked. A label which cannot cope with `null`, as Pipsqueak's Repair did calling `repair_cost` on it ("Repair Dagger: nothing dots, ERRORp"), shows an error in the list. Say what the later input is in its `option_label` instead, e.g. the cost of each number of dots, or write the label to cope with `null`. Not built: `charming-rpg check` refusing a label which reads a later input, as a fifth edition game's spell labels read `input.level` and cope with its being `null` (`slot_text`)
* **`label`** is what the player is asked, as a command's `param` has it. Without it, the input's name. **`option_label`** names each option, with `each` as the option. Without it, an entity or a definition is named by its `name`, and a value is written as text
* **`option_note`** is a few words beside each option, with `each` as the option, which the page shows beside its name and the terminal after it in brackets: what a player should know before choosing, such as a target which is no foe. An option whose note is `""` or `null` has none. An action listed for each option of its first input carries that option's note, e.g. a fifth edition game's `option_note = side_note(self, each)` marks a neutral villager among the cultists, "Fire Bolt at Hssik" with "Neutral". A note is worked out as `option_label` is, from the inputs before it, and a map's input has none
* **`option_ask`** is a question asked before an option is taken, with `each` as the option, in a box of its own with Cancel, which takes nothing: for a player, and for the GM acting for one. An option whose question is `""` or `null` is taken at once. An action listed for each option of its first input carries that option's question, so a button asks it before it acts, as does the option chosen in a dialog. It is worked out as `option_note` is, and a map's input has none. A fifth edition game's attack targets ask "Hssik is not your enemy. Attack anyway?" for a creature which is no foe (see `side_ask`)
* **Types**: an input's options are all of one type. `charming-rpg check` knows the type of entity options, from `select`, from lists of entities and from `statuses(...)`, so `input.darts[0].HP` is checked. A list of values, e.g. `[1, 2, 3]`, has no type for its items, so `input.level` is not checked as a number
* **The map's inputs**, `path`, `point` and `area`, are inputs like any other, and can come anywhere in the order
* **Values**: `options` may be numbers, text or definitions as well as entities. `select` chooses entities
* **Several**: with `count`, or `min` and `max`, `input.<name>` is a list. `max` alone chooses 1 to `max`. The list is in the order of the options, whatever order they were chosen in, so the same choice is always the same input. Without `repeat`, each option at most once
* `count`, `min` and `max` are whole numbers, 0 or more, worked out as the input is offered. `min` is 1 when only `max` is given. `charming-rpg check` refuses them on an input chosen on the map, `min` or `max` beside `count`, and `repeat` without `count` or `max`. Not built: refusing a `min` over a `max` it can see
* **A list has no attributes of its own**: name an item, `input.darts[0].HP`, or `emit` an event to each with `targets`. An argument read as a reference, e.g. `attribute = input.who.HP` where `who` is a list, is not refused by `charming-rpg check`, as references are checked separately from expressions; in play it halts the tick
* **Left empty**: with `min = 0`, an input not given is an empty list, and one with nothing to choose is not asked for, e.g. `input "allies" { options = allies_of(self)  min = 0  max = 2 }`, which asks only a character with an ally near
* **`source`**, the ability an action is used with (see Abilities in docs/dsl/abilities.md), can be read by every input
* **Listed**: the first input lists the action, when it chooses one option. The rest are wanted, and asked for as the action is taken, one after another, each with its options worked out from the inputs before it. A first input which chooses several, or is a map's, lists the action once. With `ability`, the action is listed for each ability first, then for each option of its first input
* **Waiting**: while an input is not chosen, `input.<name>` is `null`. A `require`, a cost, a `let`, a roll or a call which reads it, directly or through a `let`, waits until it is chosen, so none needs to guard against `null`
* **Too few**: an action is listed unavailable when a wanted input it can work out already has too few options, "Nothing to choose for who", or "Needs 3 for at, has 2". The reason is the engine's, with the input's name. A game wanting its own words writes a `require` which reads no input, which is asked first
* **Taking it**: every input is checked again, in order, against its options, then its count, then every requirement and cost. The first to fail refuses the action, with its reason on the Timeline, e.g. "Choose 3 for darts, not 2." Where another player's character has what was chosen, as when two players reach for one ring, the reason says so, "Nettle has Silver ring now, so it cannot be chosen.", if the player can see both; and so it does where that was the last of it, and the action is offered no more
* `source` is the ability an action is used with (see Abilities in docs/dsl/abilities.md), and `with` and `setting` are the language's own, for action modifiers and settings, so no input can have any of those names
* **What comes next**: a client can ask for the options of the next input, given those chosen so far, which changes nothing (see Choose an action's inputs in docs/API.md)
* An input offers only what the character can see, as every input does
* **On the Timeline**: the action is recorded with every input, a list as a list, and an entity as its id. The Timeline's text shows every input, a list as its names, e.g. `darts=Goblin,Goblin,Orc`
* A held action is held with every input (see Held actions in docs/dsl/rolls.md)

## Inputs from a client

An action can ask for more than an entity. It is then listed once, with no choice made, and says what it wants. `input.<name>` is `null` while it is listed, so a `label` and `require` can tell. A `require` is asked again of what the client gives.

```hcl
input "route" {
  path {
    limit   = self.MOVE_LEFT     # optional; the most it can cost
    cost    = each.distance * 2  # optional; what one step costs, its distance if it does not say
    through = false              # optional; false refuses a route past what is known to block. true by default
    counts  = "time"             # optional; "time" or "distance": what its cost counts, a distance by default
  }
}

input "blast" {
  area {
    shape = circle(each, 20)     # `each` is the point chosen
    from  = self                 # optional; where `range` counts from, the actor by default
    range = 150                  # optional
    needs = "sight"              # optional; "sight" or "move": what must be clear from `from` to the point
    blocked_by = ["move", "sight"]   # optional; "move", a sense or a list: leaves out what is cut off from where the area starts
    ask   = length(caught) > 0 ? "${join([for e in caught : e.name], " and ")} would be caught. Cast anyway?" : ""   # optional
  }
}

input "there" {
  point {
    from  = self                 # optional
    range = 30                   # optional
    where = each == null         # optional; `each` is what stands there, of what the player can see
  }
}
```

* `input.route` is a list of points, `input.there` a point, and `input.blast` an area
* **`blocked_by` on an `area`** leaves out what is cut off from where the area starts, the middle of a round or square one, unless the square says where (`square(centre, side, start)`, see Maps in docs/dsl/maps.md), and the start of a line or cone: `"move"`, or a sense, by the lines which stop it (see `stops` in Maps in docs/dsl/maps.md). A list cuts off only what every one of them is stopped from, so `["move", "sight"]` is a wall or a shut door, and neither bars, which are seen through, nor fog, which is walked through. With none, an area passes through walls. The cells lit, `caught` and what the player is told it covers all leave it out, by the walls they know of, so a secret one gives nothing away. `input.<name>` is still the whole area, so the effects ask the same of it with `inside`'s third: `inside(each, input.blast, ["move", "sight"])`, by every wall there is (see Functions used with selectors in docs/dsl/selectors.md)
* **`ask` on an `area`** is a question asked before the area is taken, as `option_ask` is before an option, in a box of its own with Cancel, which takes nothing: for a player, and for the GM acting for one. `caught` is a list of the entities the area catches at the point chosen, those the viewer knows of, so the question never names what they cannot see. An `ask` which gives `""` or `null`, as it should where `caught` holds no one who matters, asks nothing and the area is taken at once. `each` is not in it. It reads the inputs chosen before the area as `input.<name>`, as `shape` does. The server works it out (`POST /maps/{map}/area` answers it as `ask`), not the browser's module, as it reads the creatures' attributes. A fifth edition game's `area_ask(self, caught, "Cast")` names the creatures caught who are no foe of the caster, "Mira and Brannoc are in the blast. Cast anyway?", on all its areas
* **An area reads the inputs chosen before it.** Its `shape`, `range`, `from` and `ask` may read `input.<name>` of the inputs written before it, as any input does (see Several inputs, In order), so a size can follow a choice: `shape = circle(each, 10 + 5 * (input.level - 4))`, Confusion's Sphere, whose radius "increases by 5 feet for each spell slot level above 4" (SRD 5.2.1). `charming-rpg check` refuses an area which reads itself or an input written after it, naming both, as it does any input. A client sends the inputs chosen so far with `area` and `choices`, and the server works the area out with them; the browser's module does not, so an area reading `input` has no `plan` and is previewed by the server (see Map previews in docs/page/maps.md).
* **So does a point.** Its `from`, `range` and `where` may read `input.<name>` of the inputs written before it, so a wall's end is lit within its length of its start: `from = input.from` and `range = row.LENGTH`, a fifth edition game's walls, which run "up to 60 feet long" (SRD 5.2.1, Wall of Fire). Of an action with two places to choose, the map lights the one asked for next, the first not yet chosen, with the inputs chosen so far, and the action is judged by them as it is taken
* **`each` in `cost`** is one step: `each.from`, `each.to`, `each.distance` and `each.terrain`, the names of the terrain at `each.to`. The value must be 0 or more
* **`counts = "time"`** says the cost is Game Time, in the game's smallest unit, as a journey's hours are, not a distance: a client then says a route's cost as time, "3 hours and 30 minutes", where it would say "2100 feet". It changes nothing the engine does, only how the cost is said (the action list's `wants` gives it; see docs/API.md)
* A `walk` whose `path` is `input.route` costs what its input says, unless it has a `cost` of its own. A procedure given the route as a parameter needs its own `cost`
* **A route**: on a grid each point is the next cell, and on a measured map each is a corner. A client can send its own, or ask the engine for one. It is judged on what the mover's player can know, and the walk then goes by what is so (see Walking in docs/dsl/maps.md). So a route is never refused for what the player cannot know
* With `through = false` a route past what is known to block is refused. Otherwise it is taken as far as the block. A measured route's leg can never be drawn through a wall which is known of
* **The search** finds the lowest cost, then the fewest steps, then the lowest `y`, then the lowest `x` of the first step at which routes differ. A measured map has no search. Neither gives a route of more than 200 steps
* Each input is on the Timeline in full, with the map's version as it was chosen

## Let values before and after rolls

An action's `let` values, rolls and calls are worked out in this order, all before any of its effects (see When effect arguments are evaluated in docs/dsl/language-rules.md):
1. The `let` values which do not use a roll or a call's result, directly or through other `let` values: worked out **before** the rolls
2. The action's own rolls, in the order written
3. The `let` values which use a roll but no call's result: worked out straight **after** the rolls
4. Its calls to procedures (see Procedures and Functions in docs/dsl/procedures.md), in the order written, each making its rolls as it is worked out (see Rolls in procedures). Straight after each call, the `let` values which use its results, and those of no later call, are worked out, so a call written after can read them

* Each group keeps its written order, and a value can read earlier values, so authors need not split `let` blocks. A value's group comes from what it reads, not from where it is written, e.g. `crit = is_crit(roll.hit.natural)` is worked out after the roll `hit`, and a call to `weapon_damage` after it can be given `crit = let.crit`
* Values worked out before the rolls can be used in `label`, `require` and roll blocks. Using one which needs a roll there is a load error, which names the roll it needs
* **Inputs, costs and `takes` read them too**: an input, a `costs` or `instead` block and `takes` may read a `let` value worked out before the rolls, e.g. `max = let.spell.TARGETS`, so what several of them ask is said once. It is put in where it is read, so an input reading one which reads `input.<name>` still reads only the inputs before it. As the action is taken, a `let` value one of them reads, and those it reads itself, is worked out before anything is paid, and kept: an effect which reads it has what the cost was worked out from, not what is left. One which needs a roll, a call or `paid` there is a load error, which names what it needs. Not built: a `when` which reads a `let`
* `label` and `require` can also read a roll's `flags`, worked out from the roll modifiers which would apply, without rolling, as `roll.<name>.flags`, and the results of calls which need no roll (see Results in docs/dsl/procedures.md). A roll's `total` or outcome there is a load error which says so. `when` knows nothing of rolls, as it decides whether the action is listed at all
* A call's `when` and arguments can use the values before the rolls, the action's own rolls, the results of calls written before it, and the `let` values worked out before it. A `let` value which reads the results of that call, or of one after it, is a load error there, which says so
* When actions are listed, the values before the rolls, and the flags of each roll, are worked out for each option, from the same modifiers in the same order as when the roll is made. Listing never rolls dice
