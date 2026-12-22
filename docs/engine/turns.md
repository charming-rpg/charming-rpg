# Turns and Encounters

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A game system can have turns, with a `turns` block (see Turns in docs/dsl/turns.md). They are not a fifth edition game's: Initiative decides an order of **slots**, and the game system says who may fill each one, as who acts is not always who rolled. With no `turns` block, a system plays with no turns, and each action asks for its time (see Time in docs/engine/time.md).

* **The game system chooses**: always in turns (`mode = "always"`), only in an Encounter (`mode = "encounter"`), or never
* `self` in each expression of `turns` is the participant. The Initiative roll goes through the same code as any other roll, so roll modifiers apply, and it is on the Timeline
* The engine's side is `TurnsDef` in `crates/charming-rpg-dsl/src/model/system.rs`, and `Turns` in `World`
* Not built: Time Modes beyond an Encounter, and Phases of a turn (see Time and Turns in docs/features/time.md); the GM's turn commands in the TTY of `charming-rpg play` (see BACKLOG.md, 1). With `gm = auto`, a system with `actions` above 0 plays there

## Slots, not characters

Each participant rolls, and gives one slot, in order of total, highest first, or of its `rank` (see What orders the slots, below). Ties go by entity order (see Ordering in docs/dsl/language-rules.md). `fills` says who may use a slot, by comparing what it gives:

| Style | `fills` | Who takes a slot |
|---|---|---|
| Each their own, e.g. a fifth edition game | `self`, the default | Only whoever rolled it |
| Slots by side, e.g. a symbol-dice game | `self.SIDE` | Anyone on that side who has not acted this round. Each slot is filled when someone acts |

Sides going together, e.g. all players then all enemies, is the same as slots by side, with one roll each.

## What orders the slots

* **`rank`** (see Turns in docs/dsl/turns.md) is a list worked out for each participant once its Initiative roll is made, with `self` the participant and `this` the roll, so the roll's outcome (`this.succeeded`, `this.margin`, its grade) is read as well as its total. Items are numbers, or true and false as 1 and 0. Slots are ordered by the list, compared item by item, highest first, and ties go by entity order, or by the first of their group. An item `[a, b]` against `[a, b, c]` is the shorter first, so a rank keeps the same length for everyone. A rank which is not a list of numbers halts the tick, with where it is
* **The slot keeps it**: `Slot` has `rank` and `ranked`, its reason, beside its `total`, which is still what the roll came to and what `place.initiative` and the "Initiative:" line say. A slot with no rank is ordered by its total alone (`Slot::key`). Joining (`join_encounter`, the GM's adding someone) rolls and ranks the newcomer, and puts the slot in by its rank, as it puts one in by its total without; a group's later member, or someone joining straight after another, takes the rank and reason of the slot it shares
* **Some do not roll**: where the turns' roll has a `when` (see Turns in docs/dsl/turns.md), a participant for whom it does not hold has a slot and a rank, but no roll: nothing is thrown or recorded of a roll, `this` in its `rank` is a roll not made (`this.total` 0, `this.made` false), the slot says it was not rolled (`Slot::rolled`), so the Event Log's "Initiative:" line gives its name and reason with no number, and the tracker's `place.initiative` is `null`. The `Ranked` entry is still recorded. A joiner is the same
* **The Timeline says why**: a `TurnEntry::Ranked` entry for each participant, caused as the roll is, with its rank and, where `rank_says` is given, its reason, e.g. `Mouse A ranks 1, 14: passed its DEX save, acts before foes`. The Event Log's "Initiative: Mouse A 14 (passed its DEX save, acts before foes), ..." says it, and so does the tracker for the GM and for players, from `place.ranked` of the slot's form. Explain of the Initiative roll is of the roll as ever: its total and its outcome, which are what `rank` read
* Think of: a save which passes (Pipsqueak), sides first (`[self.SIDE == "players"]`), an outcome's grade (`[this.grade]` is a grade, not a number, so rank a number the grade gives), a symbol-dice game's slots by side (rank by side alone, with `fills`), and the lowest first (`[-this.total]`)

## A round

* A slot's turn ends after `actions` actions, or when its character's player or the GM ends it. `actions = 0` means until it is ended. An action with `free = true` does not count, e.g. something which costs no action
* An action's time is not requested in turns: time passes when a round ends. When the last slot is done, one unit of time is requested from the GM, in the usual way (see Time in docs/engine/time.md), naming those who took a turn in the round as who asked. A GM holding it holds the next round
* If nobody can use a slot, it is skipped, and the Timeline says so
* If `acts` cannot be worked out for someone, nobody can say whose turn it is, so it is not taken to mean "no". A tick which needs it halts, with where the mistake is, and a player acting is told why, not that the round is over
* A turn the rules take is a tick like any other, held by the Pass limit and the step budget
* `engine.turn_started` and `engine.turn_ended` are sent to the slot's character when something listens: a rule, a reaction, a status (see Instances in docs/engine/statuses.md), a held action, a definition's `recharge`, or an attribute's `refill`. `engine.turn_started` goes to everyone who may fill a slot, so movement which fills again as a turn starts is an attribute with `refill { on = engine.turn_started }`

## Encounters

* In `mode = "encounter"`, the effects `start_encounter` and `end_encounter`, or the GM, start and end one (see Who is in an Encounter). Outside one, the system plays with no turns
* In `mode = "always"`, turns start with the first action
* **The Event Log says an Encounter began and ended**, as it starts, with its label if it has one (a prepared encounter's), "The Hall of Bones begins." or "The encounter begins.", before the rolls for Initiative, so it is the first of the news. After the rolls, each in the Log with its dice and "for initiative" where a game's `log_rolls` has the turns' roll's tag (see Rolls in the Event Log in docs/engine/timeline.md), it says the order its slots took, each name with its Initiative, "Initiative: Warden 20, Skeleton 11, Hero 6." It ends with "The encounter ends.". They are messages the engine writes for every game, and name an entity as any message does, so a player who cannot see a creature reads "Something unseen" for it. Not said in `mode = "always"`, where nothing began. A prepared encounter started while one runs says "The far hall: more creatures join the fight."

* **An encounter's treasure** (see An encounter's treasure in docs/dsl/content-layers.md): `Game::give_treasure` gives a prepared encounter's `effect`s in a tick of its own, `TickStart::Treasure`, started by the GM alone (`POST .../encounters/{encounter}/treasure`). It is an `treasure asked` entry; "Treasure: ..." is said in the Log from the encounter's `rewards`, then the effects run as an ending's do, each change caused by the entry, by `encounter <name>`, and one which fails halts the tick, so nothing is half given. It is refused unless the encounter has effects and has started, and for one given already (`World::treasure_given`, which starting the encounter again clears), and once the scenario has ended. `Game::prepared` says of each `rewards`, `gives` (it has effects), `given`, and `last` (it made up the Encounter which ended last), for the page

## Who is in an Encounter

* **The GM starts an Encounter with participants**: the GM's screen lists those who could take part, ticked by default if they are in the same place as a seat's character, and, where the turns say `acts`, can act now (a creature which is down, dead or fled in the last fight is not ticked again, though it is listed and the GM may tick it), and the GM changes the ticks before starting Where the turns say `joins` (see Turns in docs/dsl/turns.md), only those for whom it holds are ticked, and a rule which starts one with no `with` takes only those: a neutral standing by is listed, and the GM may tick it
* **The rules start one with participants**: `start_encounter` takes an optional `with`, a list of entities. Without it, it is those of `from` in the same place as the entity whose rule or action started it, so an ambush in one cave does not pull in the rabbit in the next valley. An encounter with `read_aloud` which a rule starts leaves it as a reminder for the GM, "Read aloud: ...", where the GM's own Start shows it before it starts
* **The same place** is the map they are on, or otherwise the outermost thing holding them: a place with no `is_map` is no map
* `mode = "always"` keeps every entity of `from`, and joining and leaving work as below
* **A prepared encounter** makes and places its creatures, each at its point or the nearest free cell, as it starts (see The `encounter` block in MVP44.md). Beside its creatures, which are listed by themselves, only the seats' characters are ticked, so villagers standing by or a captive are not, and neither is anyone already in a fight which is running (`could_take_part_prepared`). Its difficulty and worth count them all the same, the seats' characters already in the fight, wherever they stand, beside those ticked
* Not built: placing participants who are already there on a map as an Encounter starts. The GM places tokens (see Placing on a map in docs/engine/maps.md)

### Joining and leaving

* **The GM adds a participant** at any time in an Encounter. It rolls its Initiative, as every participant did, and its slot goes into the order by its total. A slot which lands before the current one acts next round. The Timeline says so: `joined: Old Gnarl, slot 3`
* **The rules add one** with `join_encounter`, e.g. reinforcements arriving
* **The GM removes a participant**, or the rules with `leave_encounter`, e.g. a character fleeing off the map. Its slot goes. If it was its turn, the turn ends, as if ended
* An entity which has left can no longer be in the way of removing it from the world (see What cannot be removed in docs/engine/gm.md)
* An Encounter whose participants are all gone ends by itself, recorded on the Timeline

## The order of turns

* **The GM moves a slot**, to before or after another, or to first. The order stays that way for the rest of the Encounter, and whose turn it is does not change. The Timeline records the new order
* **The GM brings a slot up now**, e.g. a hidden character opening a fight: it takes the current place, whoever was up comes straight after it, and its turn starts. The order stays that way, as for a slot moved
* **Delaying**: on their turn, before acting, a player chooses Delay, and picks a later slot to go after. Their slot moves there, for good, as an earlier edition and another d20 game do it, and the next slot comes up. There is no "last" of its own: a delay needs a later slot to go after. A turn already used cannot be delayed
* **Who is next** is the next slot someone can take, as one whose creature `acts` refuses, such as a dead one, is skipped as its turn comes: the summary's `turns` says it as `next`, and the turn order marks it On deck (the play-test of 2026-12-09 found "next: Cultist" naming a dead one). After the last slot it is the first of the next round, where those who have acted act again
* **Rolling each round**: with `rolled = "each_round"` in `turns`, each participant rolls again as a round starts, and the order is the new totals, as in a card-initiative game. `"once"` is the default

## Group Initiative

With `group` in `turns`, identical creatures roll once, so six ghouls are not six rolls for the GM:

```hcl
turns {
  ...
  group = self.definition          # optional; participants giving the same group share one roll
}
```

* Participants whose `group` gives the same value, other than `null`, roll once: the first of them in entity order rolls, and the rest have the same total. Their slots are together, in entity order. With `fills = self` each still acts in their own slot, one after another. One slot the whole group shares is `fills` (see Slots, not characters)
* `null` is a group of one, so a character with no definition rolls alone
* Someone joining a group already in the Encounter takes its total, and goes after the last of it. With `rolled = "each_round"`, the group rolls once each round
* The Timeline records the roll once, for the first, and the order as for any roll

## How hard a fight is

As the GM chooses who takes part, the game system says how hard the fight looks:

```hcl
function "danger" {
  param "with" {}
  value = sum([for e in param.with : e.THREAT if e.SIDE == "dark"]) > length(param.with) ? "Hard" : "Fair"
}

turns {
  ...
  difficulty = danger              # optional; a function of the participants
}
```

* `difficulty` names a function with one parameter, given the list of participants, and `charming-rpg check` holds it to that. What it gives is shown as text, e.g. "Hard", or "12 of 20"
* It is worked out for the GM in the Start Encounter dialog, as the ticks change, and for the Encounter in play
* It is the game's own: the engine gives it the list, and shows what it says. The engine knows nothing of challenge ratings. A function cannot change the world, so working it out changes nothing
* An error in it is shown as the difficulty, with what went wrong, and does not stop the Encounter

## Readied actions

A held action, readied in a fifth edition game's words, is an action a character chose on their turn, with its inputs, waiting for a trigger: "I strike the ghoul if it hurts anyone". What it can wait for is the game's `ready` blocks (see Held actions in docs/dsl/rolls.md). The engine knows holds, triggers and Prompts.

* **Where it is kept**: in the turns state, not in a status or an attribute. It lives and dies with turns. One hold for each character; readying again replaces it
* **The trigger**: when an event is sent, after the rules on it have run in that Pass, each held action whose `ready` is `on` that event, and whose `when` is true, is offered, in the order the holds were made. `engine.moved` is offered at each step of a walk, as a reaction on it is, so "when a foe comes within reach" stops a walk part way, if the action does
* **A roll's moment** cannot be waited for: a `ready` block `on` `engine.roll_made`, `engine.roll_resolved` or `engine.roll_settled` is refused, as those are not sent through a Pass. Wait for an event the roll's rules emit
* **An action wanting a place** chosen as it is taken, e.g. a walk, cannot be held, as its place would be chosen as it is held
* **Asking**: the holder's player is asked through the Prompt reactions use, "Strike Ghoul now? (When one of the watch is hurt)", or the GM for a character no seat plays. If the action could not be taken now, e.g. its `when` is false or its input is no longer an option, or the costs cannot be paid, nobody is asked, and it waits on
* **Yes** pays the costs, and the action runs as its actor, with the inputs it was held with, after the trigger, as a reaction does. It uses up nobody's turn, and asks for no time. Its effects are processed in later Passes, under the Pass limit. A held action set off by another held action still fires once
* **A trigger in the same tick as the hold**: the hold, and the turn it ended, are part of the tick a Prompt stops, so a creature whose turn comes straight after can set it off before anything is kept. Nothing of a stopped tick is kept, as for any Prompt, and No keeps the hold
* **The GM fires one** at any time, with no Prompt and no costs. It is how a GM settles "that counts as the door opening", and stands in for triggers in the player's own words
* The Timeline records holding it, the trigger, the answer, the action, and a hold ending unused

## Out of turn

* A player acting out of turn is refused, with whose turn it is, and it is on the Timeline. With a GM who answers by hand (`gm = "manual"`), the player is told "The GM is asked to allow it.", as the GM is offered Allow (see Allowing a refused action). Reactions and Prompts are not turns, and work as they did
* **The list says what will happen** (the play-test before going live found actions offered live, and refused as they were taken): a player's list of actions, out of turn, has each action but stopping a sustained use unavailable, with whose turn it is; with a GM who answers by hand it has each live with the note "Not your turn: the GM is asked to allow it", as taking one asks the GM. The GM acting for the player is not told, as the GM may always act. A game's `free` actions are refused out of turn too: nothing in the engine exempts them
* **The GM can act for anyone at any time.** It is recorded as `GM`, and uses up nobody's turn unless it was theirs, so it is also how a table fixes a forgotten action: a bonus action, a second strike or a free ability the player remembers too late (see Accommodating players in docs/engine/gm.md)
* **Second strikes and other extra actions** are a game's own rules: `acts`, `actions = 0`, `free`, and budgets kept in attributes with a `refill`

## Reactions for creatures nobody plays

The language is `unplayed` and `on = engine.turn_started` or `engine.turn_ended` on a reaction (see Reactions in docs/dsl/rolls.md).

| Name | Meaning |
|---|---|
| **Unplayed** | A creature no seat plays: a monster, or a character the rules or the GM run |
| **Rules' answer** | A reaction taken by the rules for an unplayed creature, as its `unplayed` condition says |

```hcl
reaction "opportunity_attack" {
  actor    = creature
  on       = engine.moved
  when     = trigger.from != null && distance(self, trigger.from) <= 5 && distance(self, trigger.to) > 5
  unplayed = self.REACTIONS > 0          # optional; when the rules take it for a creature nobody plays
  costs {
    REACTIONS = 1
  }
  # ...
}

reaction "legendary_action" {
  actor    = monster
  on       = engine.turn_ended
  when     = trigger.target != self && self.LEGENDARY_LEFT > 0
  unplayed = true
  costs {
    LEGENDARY_LEFT = 1
  }
  # ...
}
```

* **Who is asked, in order**: the seats' characters first, as on any reaction, whoever answers for them. Then each actor of the reaction's `actor` type which no seat plays, in entity order: the rules take the reaction for it at once, with no Prompt, when its `when`, `require` and costs hold and `unplayed` is true. This is the same on a roll, on a move, and on a turn's start or end
* **Without `unplayed`**, a creature nobody plays is not offered the reaction at all
* **On the Timeline** it is a `Reaction` entry answered by the rules (`by` is `Rules`), as a player's answer is by the player or the GM
* **A turn's events** are sent when a reaction is on them, as they are when a rule or a status is, with `trigger.target` whose turn it is. So a legendary action is a reaction on `engine.turn_ended` with costs, after another creature's turn
* One reaction taken can cause more, bounded by the tick's budget of steps (see The budget of steps in docs/engine/ticks.md)
* A reaction spends an ability's uses with the `use` effect; its `costs` are on attributes
* Not built: a Prompt to the GM for a creature nobody plays. The GM acts for it by commands

## Who takes a turn nobody plays

* A slot only characters no player plays can fill belongs to the GM
* **With `gm = auto`, the rules take it**: `event` is emitted at the character, and rules on it act, then the turn ends. With no `event`, the turn simply ends
* **With `gm = manual`, it waits for the GM**, who acts for the creature, or tells the rules to take it
* The GM can switch the mode, and hand any character to the rules, whatever the mode (see The GM's hands free in docs/engine/gm.md)
* A commanded entity's turn is taken by the seat playing its commander (see Zones in play in docs/engine/maps.md)
