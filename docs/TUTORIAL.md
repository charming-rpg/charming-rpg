# Writing a game: a tutorial

This tutorial builds a small game in the [game definition language](../DSL.md),
a step at a time. Each step adds one idea, and
ends with something you can play. This tutorial is for game system
designers and GMs who want to write scenarios or house rules. You do
not need to read this if you are a player or a GM who is just running
scenarios.

The game is **Whiskers**. Pip, a mouse, wants the cheese on the kitchen table. Biscuit, the cat, is asleep on the kitchen floor. Every squeak brings Biscuit closer to waking.

By the end you will have written:

* **Entity types, attributes and a derived attribute**: an [entity type](dsl/entity-types.md#entity-types-and-attributes) is a kind of thing in the game, such as a mouse or a cat. An attribute is a value each one has, such as how quiet a mouse is. A derived attribute is worked out from others, and keeps itself up to date.
* **Places, and an action to move between them**: a place is somewhere things can be. An [action](dsl/actions.md#actions) is something a player can choose to do.
* **Things to pick up, made from definitions**: a [definition](dsl/definitions.md#definitions) is a kind of thing written once, such as cheese, so a scenario can put one anywhere without repeating its values.
* **A dice roll, and a function**: a [roll](dsl/rolls.md#rolls-as-records) is made as an action is taken, and says whether it succeeded. A [function](dsl/procedures.md#functions) is a calculation with a name, written once and used wherever it is needed.
* **Events and rules, and a way to win and to lose**: an [event](dsl/events.md#events) says that something happened, such as a squeak. A [rule](dsl/rules.md#rules-and-watchers) says what follows, such as the cat stirring, or the game ending.
* **Game Time**: [time](dsl/time.md#time) in the game, such as minutes, which passes as actions are taken, and which rules can answer.

The finished game is in `content/systems/whiskers` and `content/scenarios/cheese_run`. If a step does not work for you, compare your files with those. A test plays the finished game, so it stays as this tutorial shows it.

This tutorial explains what it uses, and no more. [DSL.md](../DSL.md) is the full reference, and the [Cookbook](COOKBOOK.md) has recipes for much more.

## Before you start

Build the `charming-rpg` command from the root of this repository:

```
cargo install --path crates/charming-rpg-cli
```

A game is two folders:

* **A game system**: the rules. What kinds of thing exist, what they can do, and what happens when they do it.
* **A scenario**: one adventure in that game system. Its places, its characters, the things lying about, and how it ends.

Make a folder for each, anywhere you like:

```
mkdir -p games/systems/whiskers games/scenarios/cheese_run
```

`games` is laid out as `content/` is, with game systems in `systems` and scenarios in `scenarios`, so the server can read it too (see [Playing it on the page](#playing-it-on-the-page)).

Every `.charmrpg` file in a folder is loaded together (see [Files](dsl/files.md#files)). Their names and order do not matter, so split the files however you like. The ones below follow the layout of the other games in `content/`.

### Why the terminal?

This tutorial plays the game in the terminal, with the `charming-rpg` command, not on the page in the browser. Both run the same engine on the same files, so what works in one works in the other. While you are writing a game, the terminal is quicker:

* **Nothing to run first.** `charming-rpg new` reads your folders as they are and starts a world. The page needs a server running, and a world created through it.
* **One loop, in one window.** Edit a file, `charming-rpg check`, `charming-rpg new`, play. Each takes a second, beside your editor.
* **It shows what the engine did.** `timeline` lists everything that happened and why, and `why` says how a value was worked out. When the game does something you did not expect, that is where to look.
* **It plays the same way again.** With `--seed`, the same moves give the same rolls. Typed moves can come from a file, `charming-rpg new ... < moves.txt`, which is how a test plays Whiskers.

The page is for playing: with others, with a GM, with [maps](dsl/maps.md#maps), [sheets](dsl/sheets.md#sheets) and themes the terminal can only list as text. Once the game works, try it there too (see [Playing it on the page](#playing-it-on-the-page)).

## Step 1: A mouse who squeaks

First, the game system. `games/systems/whiskers/system.charmrpg` says what it is called:

```hcl
system "whiskers" {
  name        = "Whiskers"
  version     = "0.1.0"
  description = "A small example game: mice on a mission for cheese and crumbs, with a cat who must not wake."
}
```

A game is written in **blocks** (see [Top-level blocks](dsl/top-level-blocks.md#top-level-blocks)). Each has a kind (`system`), a label in quotes (`"whiskers"`), and arguments inside the braces. The label is the block's name. Other blocks use it to refer to this one.

Next, the kinds of thing in the game. In `games/systems/whiskers/types.charmrpg`:

```hcl
entity_type "place" {
  is_map = true
}

entity_type "mouse" {
  attribute "QUIET" {
    type  = number
    label = "Quiet"
  }
}
```

Everything in a world is an **entity**, and every entity has a type. A place is somewhere entities can be: `is_map = true` says so. A mouse has one attribute, `QUIET`, a number (see [Entity types and attributes](dsl/entity-types.md#entity-types-and-attributes)).

Names in capitals are game values: attributes the game system declares, which the rules can read and change. Names in lower case are structure, such as the names of blocks. The `label` is what a player sees, so names in the language never need to be readable by players (see [Naming](dsl/naming.md#naming)).

Every entity also has a `name`, a `description` and a `location`, without declaring them.

Now something to do. In `games/systems/whiskers/actions.charmrpg`:

```hcl
action "squeak" {
  label = "Squeak"
  actor = mouse

  message = "${self.name} squeaks."
}
```

`actor = mouse` means any mouse can take this action. In an action, `self` is whoever takes it. `${...}` puts a value into text (see [Text Templates](dsl/text-templates.md#text-templates)), so the message reads "Pip squeaks."

`actor = mouse` is a **[bare name](dsl/naming.md#bare-names)**: an argument which expects an entity type can take just its name. Elsewhere, in conditions and other expressions, a block is written in full, e.g. `entity_type.mouse`. You will see why in [Step 5](#step-5-a-cat-and-a-way-to-win).

Last, what the player sees. The terminal shows the view called `play`, so the game needs one. In `games/systems/whiskers/views.charmrpg`:

```hcl
panel "actions" {
  kind  = "actions"
  actor = subject
}

panel "log" {
  kind  = "log"
  limit = 5
}

view "play" {
  subject = viewer
  panels  = [actions, log]
}
```

A view is a list of panels, and each panel is one of a fixed set of kinds, which every client knows how to show (see [Panels and views](dsl/views.md#panels-and-views)). [`viewer`](dsl/language-rules.md#the-viewer) is the character of whoever is looking, and `subject` is what the view is about: here, the same mouse.

That is the game system. Now a scenario to play it. In `games/scenarios/cheese_run/scenario.charmrpg`:

```hcl
scenario "cheese_run" {
  name    = "The Cheese Run"
  version = "0.1.0"
  system  = whiskers
  player  = pip
}

entity "mousehole" {
  type        = place
  name        = "Mousehole"
  description = "Warm, dark and safe."
}

entity "pip" {
  type     = mouse
  name     = "Pip"
  location = mousehole
  QUIET    = 2
}
```

The `scenario` block names its game system and the character the player plays. Each `entity` block is something in the world as it starts. `QUIET` has no default, so every mouse must give it a value (see [Scenarios](dsl/scenarios.md#scenarios)).

Check the game, then play it:

```
charming-rpg check games/systems/whiskers games/scenarios/cheese_run
charming-rpg new games/systems/whiskers games/scenarios/cheese_run pip.db
```

`charming-rpg check` loads every file and reports every error it finds (see [Load-time Checks](dsl/load-time-checks.md#load-time-checks)). `charming-rpg new` checks the game too, then creates a world in `pip.db` and starts playing:

```
Actions:
  1. Squeak

Log:

>
```

Type `1`, or `squeak`, and the log says "Pip squeaks." Type `help` for the other commands, and `quit` to stop. The world is saved as you play, so `charming-rpg play pip.db` carries on from where you were.

**A world keeps the rules it was created with.** After you change a file, start a new world with `charming-rpg new`, under a new name or after deleting the old one, to see the change.

## Step 2: Somewhere to go

Pip needs somewhere to go. Places say where they lead with a list attribute. In `types.charmrpg`, give `place` an attribute:

```hcl
# Somewhere to be: the mousehole, the kitchen floor, the table top
entity_type "place" {
  is_map = true

  attribute "EXITS" {
    type    = list(place)
    default = []
    label   = "Exits"
  }
}
```

`list(place)` is a list of places (see [Lists and Containers](dsl/containers.md#lists-and-containers)). With `default = []`, a place with no exits needs to say nothing.

Replace the `squeak` action, which has done its job, with one which moves:

```hcl
action "scurry" {
  label = "Scurry to ${input.target.name}"
  actor = mouse

  input "target" {
    options = self.location.EXITS
  }

  message = "${self.name} scurries to ${input.target.name}."

  effect "move" {
    entity = self
    to     = input.target
  }
}
```

* **An [input](dsl/actions.md#actions)** is a choice the player makes, read as `input.<name>`. `options` lists what can be chosen. The action is listed once for each option, so the player sees "Scurry to Kitchen floor", not "Scurry".
* **An [effect](dsl/effects.md#effects)** changes the world. `move` puts an entity somewhere: in a place, or in a slot or container (see [Step 3](#step-3-something-to-carry)). It is the only way to change `location`.

Show the player where they are, with a panel of the `summary` kind, in `views.charmrpg`:

```hcl
panel "place" {
  kind  = "summary"
  title = subject.location.name
  text  = subject.location.description

  list "Here" {
    select {
      in      = subject.location
      exclude = [subject]
    }
  }
  list "Exits" {
    items = subject.location.EXITS
  }
}
```

A `list` shows entities, either from an expression (`items`) or chosen by a **[selector](dsl/selectors.md#selectors)** (`select`). This one chooses everything in the same place, except Pip. Add the panel to the view, first: `panels = [place, actions, log]`.

Then add two places to the scenario, and give the Mousehole a way out:

```hcl
entity "mousehole" {
  type        = place
  name        = "Mousehole"
  description = "Warm, dark and safe."
  EXITS       = [kitchen]
}

entity "kitchen" {
  type        = place
  name        = "Kitchen floor"
  description = "Cold tiles. A cat snores by the stove."
  EXITS       = [mousehole, table]
}

entity "table" {
  type        = place
  name        = "Table top"
  description = "High up, and smelling wonderful."
  EXITS       = [kitchen]
}
```

Entities can refer to each other in any order, so the Mousehole can name the Kitchen before it is written.

Start a new world and play. Pip can now run between the three places:

```
== Kitchen floor ==
Cold tiles. A cat snores by the stove.
Here: none
Exits: Mousehole, Table top

Actions:
  1. Scurry to Mousehole
  2. Scurry to Table top
```

## Step 3: Something to carry

There is nothing to carry yet. Add a type of entity for food, in `types.charmrpg`:

```hcl
entity_type "food" {
  attribute "BULK" {
    type    = number
    default = 0
    label   = "Bulk"
  }
}
```

and give the mouse a mouth to carry it in, and a Sneak which carrying makes worse:

```hcl
entity_type "mouse" {
  attribute "QUIET" {
    type  = number
    label = "Quiet"
  }

  # A mouse carries one thing, in its mouth
  slot "mouth" {
    holds = food
  }

  # Something big in its mouth makes a mouse clumsy
  derived "SNEAK" {
    label = "Sneak (with what is in its mouth)"
    value = self.QUIET - default(self.mouth.BULK, 0)
  }
}
```

* **A [slot](dsl/containers.md#lists-and-containers)** holds at most one entity. `self.mouth` is what is in it, or `null` when it is empty. A `container` holds any number, e.g. a backpack.
* **A [derived attribute](dsl/entity-types.md#entity-types-and-attributes)** is worked out from others, and is always up to date. No effect can change it. When Pip picks something up, `SNEAK` changes by itself.
* **[`default(value, fallback)`](dsl/expressions.md#expressions)** gives `fallback` when `value` is `null`. Reading an attribute of nothing gives [`null`](dsl/language-rules.md#null), so with an empty mouth `self.mouth.BULK` is `null`, and `default` makes it 0.

Kinds of food go in [definitions](dsl/definitions.md#definitions), so the scenario can place them without repeating their values. In a new file, `food.charmrpg`:

```hcl
definition "crumb" {
  type        = food
  name        = "Crumb"
  description = "Small, dry, better than nothing."
}

definition "cheese" {
  type        = food
  name        = "Cheese"
  description = "A wedge of cheese, nearly as big as a mouse."
  BULK        = 2
}
```

The crumb does not say what its `BULK` is, so it has the attribute's default, `default = 0` in the `food` type. A crumb is no trouble to carry, and a mouse with one in its mouth is as quiet as ever. The cheese says `BULK = 2`, which replaces the default, so it costs two points of Sneak. An attribute with no default, such as a mouse's `QUIET`, must be given a value by every entity of that type.

Now two actions, in `actions.charmrpg`, to pick food up and put it down:

```hcl
action "pick_up" {
  label = "Pick up ${input.target.name}"
  actor = mouse

  input "target" {
    select {
      from = food
      in   = self.location
    }
  }

  require {
    condition = self.mouth == null
    reason    = "${self.name}'s mouth is full"
  }

  message = "${self.name} picks up ${input.target.name}."

  effect "move" {
    entity = input.target
    to     = self.mouth
  }
}

action "drop" {
  label = "Drop ${self.mouth.name}"
  actor = mouse
  when  = self.mouth != null

  message = "${self.name} drops ${self.mouth.name}."

  effect "move" {
    entity = self.mouth
    to     = self.location
  }
}
```

`when` and `require` both stop an action, but differently (see [Actions](dsl/actions.md#actions)):

* **`when`** hides it. With nothing in its mouth, a mouse has nothing to drop, so "Drop" is not listed.
* **`require`** shows it as unavailable, with the reason, so the player knows what is in the way: "Pick up Crumb (unavailable: Pip's mouth is full)".

In `to = self.mouth`, `self.mouth` names the slot itself, not what is in it. `to` and `attribute` are read as [references](dsl/language-rules.md#references) to where something goes.

Put the food in the scenario. An entity made from a definition says which, and where it is:

```hcl
entity "crumb" {
  definition = crumb
  location   = kitchen
}

entity "cheese" {
  definition = cheese
  location   = table
}
```

Last, show Pip's state, and a character sheet, in `views.charmrpg`. The terminal's `sheet` command shows the view called `character_sheet`:

```hcl
panel "mouse" {
  kind  = "summary"
  title = subject.name
  text  = "Sneak ${subject.SNEAK}. In mouth: ${default(subject.mouth.name, "nothing")}."
}

panel "attributes" {
  kind = "attributes"
}

view "character_sheet" {
  subject = viewer
  panels  = [attributes]
}
```

Add `mouse` to the `play` view's panels, after `place`. Play, and pick up the cheese: Sneak drops from 2 to 0. Type `why sneak` to see how it was worked out:

```
> why sneak
Sneak (with what is in its mouth) 0
  0, adding up
    2 Pip's Quiet
    - 2 Cheese's Bulk
```

Any value on the sheet can be asked why (see [Explain](dsl/entity-types.md#explain)). On the page, each number on a sheet is a button which says "Why?".

## Step 4: Rolling dice

Scurrying is safe so far. Now some places are harder to reach quietly than others. Give places an attribute, in `types.charmrpg`:

```hcl
  # The total a mouse needs on 2d6, with its Sneak, to get there without a
  # sound
  attribute "CREAKY" {
    type    = number
    default = 0
    label   = "Creaky"
  }
```

and in the scenario, make the Kitchen floor `CREAKY = 7`, and the Table top `CREAKY = 9`. The Mousehole stays at 0.

What Pip needs to roll is used twice: to show the player the odds, and to judge the roll. Write it once, as a function, in a new file, `functions.charmrpg`:

```hcl
# The least a mouse can roll on 2d6 to reach a place without a sound
function "needs" {
  param "mouse" {}
  param "place" {}

  value = max(2, param.place.CREAKY - param.mouse.SNEAK)
}
```

A [function](dsl/procedures.md#functions) is a calculation with a name. It reads only its parameters, as `param.<name>`, and changes nothing. It is used like the [built-in functions](dsl/expressions.md#expressions), such as `max`.

Now give `scurry` a roll:

```hcl
action "scurry" {
  label = "Scurry to ${input.target.name} (${needs(self, input.target)}+)"
  actor = mouse

  input "target" {
    options = self.location.EXITS
  }

  roll "sneak" {
    dice     = "2d6"
    succeeds = this.total >= needs(self, input.target)
  }

  message = "${self.name} scurries to ${input.target.name}: rolled ${roll.sneak.total}. %{ if roll.sneak.succeeded }Not a sound.%{ else }Squeak!%{ endif }"

  effect "move" {
    entity = self
    to     = input.target
  }
}
```

* **A roll** is made once the action is chosen (see the `roll` block in [Actions](dsl/actions.md#actions)). `dice` is ordinary dice notation. In `succeeds`, `this` is the roll being made. Afterwards the action reads it as `roll.sneak`: its `total`, and whether it `succeeded` (see [Rolls as records](dsl/rolls.md#rolls-as-records)).
* **`%{ if }...%{ else }...%{ endif }`** chooses between passages of text (see [Text Templates](dsl/text-templates.md#text-templates)). For a short choice, `${a ? "this" : "that"}` does the same.
* **The label** is worked out each time the actions are listed, so the odds are always current. Pick up the cheese and "Scurry to Kitchen floor (5+)" becomes "(7+)".

Every roll comes from the world's own random generator, so a world always plays the same way from the same choices. `charming-rpg new --seed 2 ...` starts a world with a seed you choose, so you can play the same rolls again.

## Step 5: A cat, and a way to win

Squeaks need to matter. Add a cat, in `types.charmrpg`:

```hcl
entity_type "cat" {
  # How many more noises it sleeps through
  attribute "SLEEP" {
    type   = number
    label  = "Sleep"
    logged = true
  }
}
```

[`logged = true`](dsl/entity-types.md#entity-types-and-attributes) writes each change to the log, e.g. "Biscuit's sleep went from 3 to 2.".

A squeak is an **[event](dsl/events.md#events)**: something which happens, for rules to answer. Declare two, in a new file, `events.charmrpg`:

```hcl
# A mouse made a sound. The game system does not know who hears it: each
# scenario says (see cheese_run)
event "noise" {}

event "woke" {
  message = "${trigger.target.name} wakes up!"
}
```

`scurry` emits a noise when the roll fails. Add this effect after the `move`:

```hcl
  effect "emit" {
    when   = !roll.sneak.succeeded
    event  = noise
    target = self
  }
```

Any [effect](dsl/effects.md#effects) can have a `when`, and is skipped when it is false.

A cat wakes when it runs out of sleep. That is true of every cat, so it belongs in the game system. In a new file, `rules.charmrpg`:

```hcl
rule "wake" {
  applies_to = cat
  becomes    = self.SLEEP <= 0

  effect "emit" {
    event  = woke
    target = self
  }
}
```

A [rule](dsl/rules.md#rules-and-watchers) with `applies_to` belongs to every entity of that type, as `self`. A rule with **`becomes`** runs once as its condition changes from false to true, not again while it stays true. So Biscuit wakes once.

The rest belongs to this scenario: who hears a noise, how Pip wins and how Pip loses. Add Biscuit to `scenario.charmrpg`:

```hcl
entity "biscuit" {
  type     = cat
  name     = "Biscuit"
  location = kitchen
  SLEEP    = 3
}
```

and three rules after the entities:

```hcl
# Biscuit hears every noise in the house
rule "biscuit_hears" {
  on = noise

  effect "change" {
    attribute = entity.biscuit.SLEEP
    by        = -1
  }
}

rule "home_with_cheese" {
  applies_to = mouse
  becomes    = self.location == entity.mousehole && is_a(self.mouth, definition.cheese)

  effect "end_scenario" {
    message = "${self.name} is home with the cheese!"
  }
}

rule "caught" {
  on = woke

  effect "end_scenario" {
    message = "${entity.pip.location == entity.mousehole ? "Pip is safe, but the cheese will have to wait." : "Biscuit pounces. Pip runs home with nothing."}"
  }
}
```

* **`on`** runs a rule when an event happens. A rule with no `applies_to` hears every event of that kind, whoever it targets. Inside, `trigger` is the event, and `trigger.target` the entity it was sent to.
* **`change`** adds to a number. `set` replaces a value (see [Effects](dsl/effects.md#effects)).
* **Full names**: in an expression, a scenario's entity is `entity.biscuit`, and a definition `definition.cheese`. Only arguments which expect a block, such as `on = noise`, take a bare name. In an expression a bare name could be confused with an attribute or a value, so it is not allowed there (see [Bare names](dsl/naming.md#bare-names)).
* **`end_scenario`** ends the game, with a message.

The game system says that a noise happens. The scenario says that Biscuit hears it. Another scenario could have two cats, or a deaf one, without changing the game system.

Play it with seed 2, and scurry to the Kitchen floor, then the Table top, pick up the cheese, and scurry back to the Kitchen floor and the Mousehole. Pip squeaks twice, and makes it home with one noise to spare:

```
charming-rpg new --seed 2 games/systems/whiskers games/scenarios/cheese_run pip.db
```

```
Log:
  Pip picks up Cheese.
  Pip scurries to Kitchen floor: rolled 6. Squeak!
  Biscuit's sleep went from 2 to 1.
  Pip scurries to Mousehole: rolled 9. Not a sound.
  Pip is home with the cheese!

The scenario has ended. Type restart to play again, or quit.
```

## Step 6: Time passing

A cat which has been disturbed settles again, given time. A game system with **[Game Time](dsl/time.md#time)** says what its unit is, in its `system` block:

```hcl
system "whiskers" {
  name        = "Whiskers"
  version     = "0.1.0"
  description = "A small example game: mice on a mission for cheese and crumbs, with a cat who must not wake."

  # Every action takes a minute, unless it says otherwise
  time {
    unit   = "minute"
    event  = minute_passes
    action = 1
  }
}
```

Each time a minute passes, the engine emits `minute_passes`. The game system declares it, in `events.charmrpg`, as it does its other events:

```hcl
# Emitted by the engine each time a minute passes (see system.charmrpg)
event "minute_passes" {}
```

Every action now takes a minute. Picking up and dropping are quicker, so add `takes = 0` to `pick_up` and `drop`, after `actor`. Then add an action which takes longer:

```hcl
# Letting time pass, e.g. for a cat to settle (see cheese_run)
action "keep_still" {
  label = "Keep still"
  actor = mouse
  takes = 3

  message = "${self.name} keeps very still."
}
```

In the scenario, Biscuit settles for each minute Pip is at home:

```hcl
# Each minute Pip is at home, Biscuit settles, up to three noises' worth
rule "biscuit_settles" {
  on   = minute_passes
  when = entity.biscuit.SLEEP > 0 && entity.biscuit.SLEEP < 3 && entity.pip.location == entity.mousehole

  effect "change" {
    attribute = entity.biscuit.SLEEP
    by        = 1
  }
}
```

A rule's `when` is checked before it runs, and it is skipped if it is false. `SLEEP > 0` matters: Biscuit, once awake, stays awake.

Last, show the time, as `time.now`, in the `mouse` panel:

```hcl
  text  = "Minute ${time.now}. Sneak ${subject.SNEAK}. In mouth: ${default(subject.mouth.name, "nothing")}."
```

Time is the GM's to give. An action only asks for its minute. With no GM at the table, as here, every request is approved at once. With a GM, they choose when time moves on (see [Time and Turns](../FEATURES.md#time-and-turns) in FEATURES.md).

That is the whole game. It is the same as `content/systems/whiskers` and `content/scenarios/cheese_run`, but for the finished `system` block's `kind = "example"`, which lists Whiskers under Examples rather than with the games, and changes nothing in play (see What a game system is for in [Time](dsl/time.md#time) in DSL.md). Play it with `--seed 2` and the same moves as `crates/charming-rpg-cli/tests/transcripts/cheese_run.in`, and you will see what `cheese_run.out` beside it shows.

## Playing it on the page

The same files play in the browser. Serve your `games` folder:

```
charming-rpg serve --content games --worlds worlds
```

and open http://127.0.0.1:7878/. Only Whiskers and The Cheese Run are listed, as the server offers what is in `games` and nothing else. Start a world of it, and the page shows the same views, with each action a button.

Without sign-in options, as here, the server is for you alone, on your own computer. For players and GMs who sign in, run the whole stack (see [Running the stack](server/stack.md)).

## When something goes wrong

`charming-rpg check` reports every error it finds, each with its file and line, and often what you meant. With a mistyped event, a mistyped attribute, and Pip's Quiet left out (the lines are those of the finished files, with the comment at the top of each):

```
games/scenarios/cheese_run/scenario.charmrpg:33:1: error: entity `pip` needs a value for `QUIET`
   |
33 | entity "pip" {
   | ^^^^^^^^^^^^^^
  = help: `QUIET` has no default, e.g. `QUIET = ...`

games/systems/whiskers/actions.charmrpg:24:14: error: unknown event `nosie`
   |
24 |     event  = nosie
   |              ^^^^^
  = help: did you mean `noise`?

games/systems/whiskers/types.charmrpg:33:13: error: unknown attribute `QUEIT` on entity type `mouse`
   |
33 |     value = self.QUEIT - default(self.mouth.BULK, 0)
   |             ^^^^^^^^^^
  = help: did you mean `QUIET`?

3 errors
```

Run it after every change. It is quicker than finding out in play.

`charming-rpg fmt games/systems/whiskers games/scenarios/cheese_run` lays the files out in the standard way, lining up the `=` signs as the examples here do. `charming-rpg fmt --check` says whether they already are. It also warns about a file which starts with no comment saying what it holds, as the files in `content/systems/whiskers` do. The snippets here leave those comments out, so add one at the top of each file, e.g. `# What a mouse can do: scurry, pick things up, drop them and keep still`.

When the game does something you did not expect, type `timeline` at the game prompt. The Timeline records everything that happened, what caused it, and every value a roll was judged by:

```
#13 t3.p1.2 roll sneak 2d6 = 5 (2d6: 4, 1) failed (from this.total = 5, input.target = Table top, CREAKY of Table top = 9, SNEAK of Pip = 2, needs(Pip, Table top) = 7) [Pip] (cause #12) by action scurry
#14 t3.p1.3 message "Pip scurries to Table top: rolled 5. Squeak!" [Pip] (cause #12) by action scurry
...
#17 t3.p1.6 event noise [Pip] (cause #12) by action scurry
...
#19 t3.p2.1 rule biscuit_hears (cause #17) by rule biscuit_hears
#20 t3.p2.2 attribute changed SLEEP 3 -> 2 [Biscuit] (cause #19) by rule biscuit_hears
```

Read it from the bottom up: Biscuit's Sleep fell (#20) because `biscuit_hears` ran (#19), because of the noise (#17), because Pip's roll of 5 failed (#13).

## Where next

Some things to try with Whiskers:

* **A second mouse**: `players = [pip, nibble]` in place of `player`, for two players (see [Players and seats](engine/seats.md) in docs/engine/seats.md)
* **A crumb hoard**: a [container](dsl/containers.md#lists-and-containers) in the Mousehole, and a win for three crumbs in it
* **A better roll**: a partial success, where a near miss is half a noise (see [Grade a roll](COOKBOOK.md#grade-a-roll-a-partial-success) in the Cookbook, and [Outcomes](dsl/rolls.md#outcomes))
* **A map**: the kitchen as a grid, with Pip walking across it (see [Show the map](COOKBOOK.md#show-the-map) in the Cookbook, and [Maps](dsl/maps.md#maps))
* **A sheet of its own**: groups, and a theme (see [Lay out a character sheet](COOKBOOK.md#lay-out-a-character-sheet) in the Cookbook, and [Sheets](dsl/sheets.md#sheets))

The rest of the documents:

* [`docs/COOKBOOK.md`](COOKBOOK.md): short recipes, for "Uugh!", the game in `content/systems/uugh`
* [`docs/SCENARIO_DESIGN.md`](SCENARIO_DESIGN.md): how a GM designs a scenario, and how to write it well, avoiding mistakes the checker cannot always catch
* [`docs/GLOSSARY.md`](GLOSSARY.md): what each word means
* [`DSL.md`](../DSL.md): the whole language
