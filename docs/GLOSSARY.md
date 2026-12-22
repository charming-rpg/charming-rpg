# Charming Glossary for Game Authors

The words you will meet when writing a game system or scenario. DSL.md has the full details.

## Things in the game

* **Entity** - anything in the game world: a character, a creature, an item, a place
* **Entity type** - what kind of entity something is (`entity_type "creature"`), and which attributes, slots and containers it has. A type can `extend` another and get everything it has
* **Definition** - a reusable description of an entity, e.g. the Stone (`definition "stone"`). Entities made from it get its values
* **Attribute** - a value an entity has, written in CAPITALS, e.g. `STR`, `LIF`. Changed with `set` or `change`
* **Derived attribute** - an attribute calculated from others, like a spreadsheet cell, e.g. `HIT_BONK`. Always up to date; never changed directly
* **Built-in attributes** - every entity has `name`, `description`, `location` and `type`
* **Slot** - holds at most one entity, e.g. a `hand`
* **Container** - holds any number of entities, e.g. an `inventory`
* **Location** - where an entity is: in a place, or in another entity's slot or container. Changed with `move`
* **Action modifier** - something which changes an action as it is chosen, for a price, e.g. Metamagic (`action_modifier "distant_spell"`). It fits the actions with the `settings` it reads, and changes them, their costs and their effects

## Names you can use in expressions

* **`self`** - the entity the rule, attribute or action belongs to. In an action, the one doing it
* **`input`** - what the player chose for an action, e.g. `input.target`
* **`setting`** - an action's settings, values an action modifier may change, e.g. `setting.range`
* **`trigger`** - the event which started a rule; `trigger.target` is who it happened to, and its arguments are there too, e.g. `trigger.amount`
* **Origin** - the act an event came from, `trigger.origin`: its `kind`, e.g. `"action"`, its `actor`, who acted, its `action`, its `source`, the ability used, and its `id`, the same for everything one act set off. `null` where nobody acted, e.g. time passing. A status's is `instance.origin`, and a roll's `origin` (see Origins in docs/dsl/rules.md)
* **`each`** - in a `select`, each entity being considered; in a `reroll`'s `dice`, each die of the roll
* **`subject`** - in a panel, the entity the view is showing
* **`viewer`** - the character of whoever is looking at a view or sheet, and in a `visible` condition, who is asking
* **Seat** - a character a scenario offers to play, listed in `players`
* **`entity.rabbit`**, **`entity_type.item`**, **`event.bonked`** - the full way to name a block. In arguments which expect a block (`actor = character`, `location = cave`), the bare name is enough

## Actions

* **`when`** - if false, the action is not listed at all (e.g. "Wake up" once awake)
* **`require`** - if its condition is false, the action is listed as unavailable, with the `reason`
* **`input`** - what the action is done to. The action is listed once for each choice of its first input, and any others are asked for in turn as it is taken
* **Several** - an input with `count`, or `min` and `max`, chooses a list, e.g. up to two allies. With `repeat`, one option can be chosen more than once, e.g. three darts at two foes
* **Wanted input** - one asked for as the action is taken, after it is listed: a later input, or a route, point or area
* **`effect`** - a change to the world, e.g. `set`, `change`, `reset`, `move`, `create`, `remove`, `emit`, `status`, `end_status`, `end_sustain`, `play`, `end_play`, `end_scenario`, `request_time` and `schedule` (see Effects in docs/dsl/effects.md); and to a roll being made, `reroll`, `add_to_roll` and `replace_roll`. A procedure is used as an effect too
* **One moment** - all of an action's values are worked out before any of its effects happen, so `self.hand` means what was in the hand before the action, in every effect
* **Command** - something the game system offers the GM, run on each entity the GM selects, with values the GM gives, e.g. Deal damage (`command "deal_damage"`). An action for the GM

## Statuses

* **Status** - something lasting on an entity, which came from somewhere, e.g. blessed, bleeding 3, or Uugh cursed into a sheep. Each time one starts it is an **instance**, an entity of its own on its target. The entity underneath is not touched
* **Source** - where an instance came from: the one taking the action, or whose rule it is, unless the `status` effect says
* **Use** - everything one `status` effect made at once, e.g. a Bless on three targets. `instance.use` reads it, with its `source`, `sustain` and `instances`, and `end_status` with `use = instance.use` ends it on every target. It has ended once none of its instances is left, and the Timeline says so (`use ended`)
* **`values`** - what the status replaces, worked out when read, so it can turn something into something else
* **`stores`** - what the instance holds for itself, e.g. a sheep's own Life. Changes land here, and go with it
* **Kept** - anything a status does not mention reads and changes the entity underneath
* **`bonus`** - adds to a number while the instance lasts, worked out as it starts. Different bonuses add, unless a `stacking` says otherwise
* **`stacking`** - how numbers from different sources combine: `"highest"` counts the best bonus and the worst penalty once, `"sum"` adds them, up to an optional `cap`, and `"first"` counts the first
* **`final`** - a number nothing raises, e.g. a grappled creature's speed of 0, after every bonus
* **`repeat`** - what the same status landing again does: `"restart"`, `"keep"`, `"longest"`, `"stack"` (one instance with more `stacks`) or `"separate"` (one more instance, up to `max`)
* **`charges`** - how many times an instance can be used in rolls before it ends
* **`until`** - a condition which ends an instance when it comes true, checked at the end of each Pass
* **`ends_on`** - an event which ends an instance, e.g. `turn_end = source` for "until the end of your next turn"
* **Rules of a status** - `rule` blocks inside a status, run once for each instance, which change only its target and the instance, e.g. a poison stinging each turn
* **`closes`** - slots and containers which read as empty, and keep what is in them
* **`under`** - in `values` and `stores`, the next status down
* **`instance`** - in `on_start`, `on_end`, a bonus, `until` and a status's rules, the instance
* **`underlying(self).LIF`** - the entity's own value, beneath every status
* **`has_status`, `statuses`, `sustaining`** - functions asking whether an entity has a status, which instances are on it, and which uses it keeps up
* **`lasts`** - how many units of Game Time an instance lasts, given by the `status` effect; with none it lasts until ended
* **`group`** - a new status in a group ends the one already there
* **`counts_as`** - the statuses a status includes, e.g. Paralyzed counts as Incapacitated, so `has_status(e, status.incapacitated)` finds it. It is not an instance of them, and ending it ends only itself (see Statuses in docs/dsl/statuses.md)
* **Sustain** - a kind of effort a source keeps up, e.g. concentration, with a `limit` of uses at once. `when_full` says what one more does: `"end_oldest"`, `"choose"` or `"refuse"`. `while` ends them all when it is false. The source can always stop one, with the engine's `end_sustain` action

## Abilities

* **Ability Kind** - an entity type with an `ability` block, e.g. a spell, a rite or a stunt, with attributes of its own. The engine knows none of them
* **Ability** - one a character has, made from a definition of its kind: an entity on its holder, as a status's instance is. In an action with `ability`, it is `source`
* **Ready** - an ability which can be used now. A kind with a `ready` block names it, e.g. "Prepared", and can `limit` how many; without one, every ability is ready
* **Uses** - how many times an ability can be used before a recovery gives them back, read by its kind's `uses`
* **Grant** - what a definition gives whatever is made from it: its `grants`, abilities it always has, and `grant` blocks, each one ability or status, maybe only when something is true (see What a definition gives in docs/dsl/abilities.md)
* **Granted** - an ability given by what is held in a slot, e.g. a lantern's Flare, which goes when it is put down
* **Costs** - what an action's actor pays from its attributes as it is taken, e.g. `MANA = 2`
* **Recovery** - a `recovery` block, e.g. a long rest or dawn: what it refills, and which abilities' uses it gives back, through the `recover` effect
* **`learn`, `forget`, `prepare`, `recover`** - effects which give an ability, take one away, ready one or not, and recover
* **`abilities`, `ready_abilities`, `uses_left`** - functions listing an entity's abilities, those ready, and the uses one has left
* **`definitions`** - a function listing the game's definitions of an entity type, e.g. `definitions(entity_type.cantrip)`, for a parameter's or an input's `options`

## Tables

* **Table** - a `table` block: rows of data, from a CSV file beside it (`source`) or written in HCL (`rows`), with a `column` block declaring each column's type
* **`type`** on a table - the entity type whose attributes its columns are, so they need no `column` blocks
* **Key** - the column which names each row. A block made from a row is named by its key, e.g. `definition.stone`
* **Pattern table** - a table with a row for each of many things alike, e.g. every spell which makes a save against damage, and one action with `for_each` over it, so each row says how one is used (see Write what it lets them do as an action naming its ability in SCENARIO_DESIGN.md)
* **`for_each`** - on a block, makes a copy of it for each row of a table, or each name in a list. In a copy, `row.<column>` is the row's value and `row.key` its key
* **`attributes = row`** - in a block with `for_each`, an attribute for each column, but the key and those in `ignore`
* **`table.<name>[<key>]`** - a row, looked up by its key, e.g. `table.rarities["rare"].PRICE`
* **Range** - a key of numbers, `1-3`, `4-5` or `6+`, looked up with `lookup(table.<name>, <number>)`

## Decks

* **Deck** - a container with `ordered = true`. Its cards are ordinary entities, and `self.deck[0]` is the top one
* **Table deck** - a deck in a container on an entity which belongs to no character
* **`capacity`** - the most a container can hold, e.g. a hand of 5. A `move` into a full one halts the tick, and a `draw` stops
* **`shuffle`** - puts a deck in a random order, from the world's generator. `gather` brings in other containers first
* **`draw`** - moves cards from the top of a deck. `until` means "back up to this many", and `refill` is the discard pile to shuffle in when it runs out
* **`create`** - makes a new entity from a definition in play, e.g. a card someone bought. `then` is the event which finds it
* **`slice` and `insert`** - a new list made from part of a list, or with one more item in it. Store it back with `set`
* **`route(from, to)`** - the way an entity would go, for a rule to give a `walk`, e.g. a bully chasing a character
* **`sum(list)`** - the numbers in a list added up, e.g. `sum([for t in self.tricks : t.BUILDS])`
* **`ends_turn`** - on an action: taking it ends your turn, in a game with turns, so a player has a way to say they are done in any client
* **`remove`** - takes an entity out of the world, e.g. a card used up. It halts the tick if something still refers to it
* **`holder`** - on a scenario's entity, the slot or container of its `location` it starts in

## Dice and skills

* **`roll` block** - rolls dice once an action is chosen, e.g. `roll "check" { dice = "1d100" }`; the `check` procedure has one like it, with dice which depend on its flags. Its result is `roll.check.total`, and can be used in `let`, `message` and effects. Procedures can have roll blocks too
* **Dice notation** - `NdM`: N dice with M sides, e.g. `1d100`, `2d6`. Terms are joined by `+`, e.g. `2d[ability] + 1d[difficulty]`, and a declared die is `Nd[name]`, e.g. `4d[fate]`. Each term may keep the highest or lowest, `kh` and `kl`, and explode, `!` and `!!` (see Dice notation in docs/dsl/dice.md, and COOKBOOK.md, Roll the game's own dice)
* **`die`** - a kind of die a game declares, with its faces, each a number, symbols, or both, e.g. `die "fate" { faces = [-1, -1, 0, 0, 1, 1] }`
* **`symbol`** - something a face can show which is not a number, e.g. a symbol-dice game's success and threat. `this.symbols.threat` counts them on a roll's kept dice
* **Exploding** - a die at its highest face is thrown again: `!` adds a new die, e.g. `5d10!`, and `!!` adds to the same die, e.g. `1d8!!`. `!>=8` explodes on 8 or more. Exploding is part of the notation, not a roll modifier
* **`term`** - a block naming one part of a roll's dice, in place of `dice`, e.g. `term "wild" { dice = "1d6!!" }`, read apart as `this.terms.wild.total`
* **Skill** - in "Uugh!", a percentage rolled against with 1d100, which improves by 0.1 when used well (see COOKBOOK.md, Add a skill). Skills are written in the DSL; the engine only rolls dice
* **Special success** - in "Uugh!", a success with a roll of at most a fifth of the skill, e.g. 6 or less at 30: the grade `outcome.skill.special`. The Vorpal Bunny's special bite is a vorpal bite
* **Seed** - the number the dice are worked out from. The same seed and the same choices give the same rolls: `charming-rpg new ... --seed 1`
* **`kh` and `kl`** - keep the highest or lowest dice, e.g. `2d20kh1` (a fifth edition game advantage) or `2d100kl1` (advantage in "Uugh!", where lower is better). Keeping is part of the notation, not a roll modifier, though a roll modifier's flag may choose it
* **Roll modifier** - a lasting thing in the world which changes rolls: sets a **flag** (e.g. advantage), which the roll block interprets, or **adds** dice or a number. It belongs to an entity, and changes the rolls of whoever carries it, or rolls made against it
* **`against`** - the roll's target, e.g. `against = input.target`, for modifiers on the target
* **`succeeds`** - what success means for a roll, e.g. `succeeds = this.total <= let.chance`; the outcome is `roll.check.succeeded`
* **`outcome`** - how a kind of roll can come out, more than pass or fail: its **grades**, lowest first, e.g. miss, partial and full, and **extras** beside them. A roll names one with `outcome = move`, in place of `succeeds`, and its grade is `roll.steady.grade`, e.g. `outcome.move.partial` (see COOKBOOK.md, Grade a roll: a partial success)
* **Grade** - one of an outcome's results, in order, so grades of one outcome compare: `roll.check.grade >= outcome.skill.success`. A roll has the highest grade whose condition holds, or the outcome's **default**
* **Extra** - something else a roll shows, beside its grade, true or false or a number, e.g. a skill improving, or a glitch: `roll.check.extra.improves`
* **Margin** - how far a roll went over or under what it needed, if the roll block gives a `margin`, e.g. a fate-dice game's shifts: `roll.prowl.margin`. Grades and extras can read it as `this.margin`
* **Explain** - how a value has what it is: what a derived value read, each status's bonus, and whether it counted. On the page, a value on a sheet is a button which asks why; in the TTY, `why guard` (see Explain in docs/engine/explain.md)
* **Attribute provenance** - all that says why an attribute has its value: its explanation, and for a stored value, its history of changes
* **Values before the roll** - `let` values which do not need a roll are worked out first, so labels can use them, e.g. "Throw Stone at Rabbit (40%)"
* **Flags in labels** - a label can read the flags its roll would have, e.g. `roll.check.flags.advantage`, or `call.throw.flags.advantage` through a named call, to show "(40%, advantage)". The total and outcome are only known once the action is chosen
* **`rolled`** - every die of a roll, kept or not, e.g. `join(roll.check.rolled, " and ")` gives "54 and 62"
* **Numbers** can have up to 3 decimal places, e.g. `0.1` or `40.1`, and are always exact

## Functions and procedures

* **`function`** - a calculation with a name, e.g. `bonk_of(self.hand, "weapon")`. It uses only its parameters, so it means the same everywhere (see COOKBOOK.md)
* **`procedure`** - requirements, values, rolls and effects with a name, used as an effect, e.g. `effect "bonk" { target = input.target  amount = 3 }`. Its requirements are the action's too
* **`param`** - a function's or procedure's parameters, e.g. `param.target`. `type = attribute(number)` passes an attribute itself, e.g. `skill = self.THROW`, so the procedure can change it
* **Named call** - a call with a second name, `effect "skill_check" "throw" { ... }`, whose **results** are read as `call.throw.success`
* **`result`** - the values a procedure gives its caller. Those which need no roll, e.g. a chance, can be shown in labels
* **Division** - `a / b`, to 3 decimal places. `floor`, `ceil` and `round` give whole numbers, e.g. `ceil(self.THROW_BONK / 2)`; dividing by 0 is an error

## Time

* **Game Time** - how much time has passed in the game, in the game system's unit, e.g. rounds. Read it as `time.now`
* **Request for time** - an action, or `request_time`, asking for time to pass. Only the GM makes time pass
* **Automatic GM** - `gm = "auto"` in a scenario, the default: approves every request for time at once, for games without a GM. The GM can switch it on and off at the table
* **Played by the rules** - a character the GM handed to the rules: in turns, the rules take its turns, whatever the GM's mode
* **Queue** - events waiting for a time, put there by `schedule`, e.g. a scare wearing off three rounds later
* **`takes`** - how much time an action takes, if not the game system's usual amount, e.g. `takes = 0`
* **Encounter** - a fight or other scene played in turns, started and ended by the GM or by the rules (`start_encounter`, `end_encounter`) in a game whose `turns` say `mode = "encounter"`. A **prepared encounter** is an `encounter` block in a scenario: its creatures, where they stand, and the GM's notes, started in one step (see Turns and Encounters in docs/engine/turns.md)
* **Participant** - an entity taking part in an Encounter, with a slot of its own in the order of turns. It can join part way through, with `join_encounter`, and leave, with `leave_encounter`
* **Undo** - the GM putting the world back as it was before one of the last few ticks, dice and all. It adds to the Timeline, and removes nothing
* **Held action** - an action a character chose on their turn, with its inputs, to take later when something happens: readied, in a fifth edition game's words. Its player is asked through a Prompt as it happens. It ends unused as their next turn starts
* **`ready`** - a block saying what a held action can wait for: an event and a condition, as a reaction's `on` and `when`, e.g. "When one of the watch is hurt"
* **Group** - participants who share one Initiative roll, as the `turns` block's `group` says, e.g. every ghoul made from one definition
* **Difficulty** - what the game system says about how hard an Encounter with some participants is, from the function the `turns` block's `difficulty` names

## Rolls after they are made

* **`engine.roll_made`, `engine.roll_resolved`, `engine.roll_settled`** - the engine's events for a roll being made: after its dice, after its outcome, and once it is final. Rules and reactions on the first two can change the roll, read as `trigger.roll`; on `engine.roll_settled` they can read it but not change it, and a change there is refused when the game loads
* **`reroll`, `add_to_roll`, `replace_roll`** - effects which change the roll being made
* **Reaction** - a choice a player is asked to make part way through something else, e.g. Duck when a bite is rolled at Uugh
* **Prompt** - the question a reaction asks. The game waits for the answer; the GM can answer for the player
* **Costs** - what a reaction spends on a yes, e.g. `REACTIONS = 1`. If it cannot be paid, the reaction is not offered

## Maps

* **`walk`** - an effect which moves something along a route, a step at a time. Each step can be answered by rules and reactions, so an opportunity attack can stop it (see Walking in docs/dsl/maps.md)
* **`engine.moved`** - the engine's event for each step of a walk
* **`stop_walk`** - an effect which ends a walk. `then` on a `walk` is an event sent when it stops, which can read `trigger.steps` and `trigger.stopped`
* **`forced`** - marks a walk as a push or pull, which pays nothing; `away_from` and `towards` give its path
* **`spends`** - the attribute a walk pays from at each step. The walk stops if a step would take it below 0
* **`face`** - an effect which turns something on a map
* **`path`, `point`, `area` inputs** - what an action can ask a client for, other than an entity (see Inputs from a client in docs/dsl/actions.md)
* **Route** - the cells or corners a walk goes by. The engine can find one, or a client can send its own
* **`each.distance`, `each.terrain`** - in a path's `cost`, how long a step is, and the terrain it ends on
* **Known map** - a map as one player may know it, which is all a route is worked out from
* **Zone** - an area which goes where its bearer goes, with triggers on those it reaches, e.g. a cloud or an aura: a `zone` in an entity type, or in a status, around its target while it lasts (see Zones in docs/dsl/maps.md)
* **Reach** - every cell a character can get to by an action, with what each costs
* **`at`** - a point on a map: where an entity starts, or where `move` puts it. For a barrier, a list: where it runs
* **Barrier** - an entity which is a wall rules can change, such as a door (`barrier` in an entity type)
* **Region** - a named part of a map, which rules read and react to with `engine.entered` and `engine.left`
* **Terrain** - a name on cells, with no meaning of its own, which a path's `cost` can read
* **Sense** - a way of finding things, declared in `space`, e.g. sight, darkvision or heat vision. `sees` in a `token` gives a character one, and `appears` says how something looks to one
* **Light** - a number, 0 for dark. A map has `ambient`, a `light` in a `token` gives more nearby, and a sense with `light = true` needs above 0
* **Fog** - what a map keeps from players: `off`, `manual`, or `sight`. A cell is unseen, remembered or visible, for each sense
* **Layer** - a picture over the ground, which shows in the cells a viewer may see it in. It changes what is shown, and never what is so
* **Mark** - a note on a layer, at a point or over an area
* **`fog_group`** - who shares what they have seen, an expression over a character. By default each seat has its own
* **Free move** - a player moving their own token with no action, where the GM, scenario or game system turns it on. It always warns
* **Trigger** - something on a map which watches for what happens there, then reminds the GM, stops a walk or runs effects
* **Spent** - a trigger which has fired as often as its `repeat` allows, until the GM sets it again
* **Drawing** - a line, shape or text on a map, for planning. It is table talk, not part of the game
* **Tile** - a piece of a layer's picture, sent to a player once a cell in it is known to them
* **Reminder** - a note for the GM alone, which changes nothing in the game
* **Ruler** - measuring on the page by the game's rules. **Ping** - a flash on the map for everyone, which is not on the Timeline
* **Module** - the engine in the browser, which works out previews from what the viewer was sent: `creation.wasm` for making a character and its sheet, and `maps.wasm` for a map; and `workshop.wasm`, a file's structure, for the workshop
* **`entry`** - where on a map something arriving by `move` stands, with no `at`
* **`self.position`, `self.map`, `self.facing`** - where an entity stands, which map it is on, and which way it faces
* **`distance`, `adjacent`, `direction`, `terrain_at`, `regions_at`, `line_clear`, `can_see`, `perceives`, `light_at`** - functions which read a map (see Reading a map in docs/dsl/maps.md)
* **`play`, `end_play`** - a seat plays another entity for a while, or nothing, e.g. two characters exchanging bodies. Nothing moves with it, and each entity keeps what it has. `played_by(seat)` and `seat_playing(entity)` ask who is in what
* **`engine.control_changed`** - the engine's event to a seat when what it plays changes
* **`engine.turn_started`, `engine.turn_ended`** - the engine's events as a character's turn starts and ends, e.g. to refill its movement

## Events

* **Event arguments** - values an `emit` gives in its `args` block, read by rules as `trigger.<name>`, e.g. `trigger.amount`. Who acted needs no argument: it is `trigger.origin.actor`

## Rules

* **Event** - something which happened, e.g. `bonked`, sent with `emit`. Its `message` goes in the Event Log
* **`rule` with `on`** - runs when an event happens
* **`rule` with `becomes`** - runs once when a condition changes from false to true, e.g. `becomes = self.LIF <= 0`. A condition which is already true when the game starts does not count
* **`watcher`** - like a `becomes` rule, but may only `emit` events
* **`priority`** - `"first"` or `"last"`: when a rule runs among the rules on the same event; otherwise rules run in the order they are written
* **Tick** - everything one change sets off, settled at once: an action, one unit of Game Time passing, a GM's edit or an answer. It is kept whole, or halted and undone whole, with the reason on the Timeline (see Ticks and passes in docs/engine/ticks.md)
* **Pass** - one round of a tick: the events waiting are sent to the rules on them, then watchers and `until` are checked. A tick runs Passes until no events remain, at most 100
* **Timeline** - the world's record of everything that happened, each entry with what caused it: every change, roll, rejected action and halted tick. It is only added to, never edited (see The Timeline in docs/engine/timeline.md)
* **Step budget** - the most work one tick may do: 1,000,000 steps. Each rule run, effect and value worked out takes one, and each list or text made takes its size as well. Rules which keep setting each other off, or a list which keeps growing, halt the tick, which says what used the steps (see The budget of steps in docs/engine/ticks.md)

## Empty slots and "nothing"

* An empty slot is **nothing** (`null`). Reading through it gives nothing, e.g. `self.hand.BONK` with an empty hand
* You cannot do arithmetic with nothing. Say what nothing means with `default(self.hand.BONK, 0)`
* `contains(self.hand.TAGS, "weapon")` is simply false when the hand is empty

## Views

* **Panel** - one part of a screen: `attributes`, `summary`, `entity_list`, `actions` or `log`
* **View** - a screen made of panels, e.g. `play`, `character_sheet`

## Sheets

* **Sheet** - a game system's declared form of an entity, in pages, e.g. a character sheet (`sheet "character"`). A view shows it with `sheet = character` in place of `panels`, and making a character shows the same sheet beside the steps (see Sheets in docs/dsl/sheets.md)
* **Page** - one tab of a sheet. **Column** - groups side by side, `narrow`, `medium` or `wide`, stacked on a phone. **Group** - a box on a page, with a heading, holding components
* **Component** - one of a fixed set of parts of a sheet, e.g. a `stat`, a `row`, a `track` or a `list`. Every game system has the same ones, so the page and the TTY know how to draw them
* **`repeat`** - the parts inside, once for each entry of a list, a table or a selector, with `each` as the entry
* **Path** - where a value is in a sheet, e.g. `character/abilities/INT/Arcana`, by which it is explained
* **Theme** - a stylesheet and SVG pictures which say how a sheet looks, shared in `content/themes`, or a game system's own. It names **shapes**, **marks** (named states of a row, e.g. trained) and **sources** (a colour for where something came from, by its entity type)
* **`drafting`** - true in a sheet's expressions while its character is being made; `draft.left.<budget>` is what is left of a budget then
* **`written_by = "player"`** - on an attribute: its player may write it, e.g. notes, as well as the GM

## Editing a character

* **Edit** - a draft made from a finished character's choices, to change some of them (see Editing a character in play in docs/engine/characters.md). The change is applied to the character as play left it, so Life lost stays lost
* **`revisit`** - on a step: whether an edit may change it, `"always"`, `"gm"` (in a world, the GM applies it or sends it back) or `"never"` (fixed once made)
* **Edit policy** - how an edit's change meets an attribute, in `on_edit`: `"add"` the difference, `"replace"` with the new value, `"keep"` what play made, or `"raise"` to at least the new value
* **Clash** - a value play changed since the character was made, which the edit changes too: the player says which to keep
* **Edit request** - an edit of a seated character waiting for the GM
* **Sent back** - an offer or an edit request the GM did not take, with the GM's reason

## Scenarios, endings and layers

* **Scenario** - a `scenario` block: the game system it names, its seats (`players`), the entities and maps it starts with, and who is GM (`gm = "auto"` or `"manual"`)
* **Chapter** - a scenario which carries on a world after an earlier one. An entity whose key the world already has is that entity, so keys say what is the same thing from one chapter to the next (see Chapters in SCENARIO_DESIGN.md)
* **`content_notes`, `min_age`** - on a scenario: what it holds which a player may want to know before they play, in a few words each, e.g. "drowning", and the least age it suits. The table's safety tools show them (see Content notes in docs/dsl/scenarios.md)
* **Ending** - an `ending` block: one way a scenario can end, with what the GM reads out (`read_aloud`), its `rewards` in words, and the effects which give them through the game's rules. A rule's `end_scenario` with `ending = ending.name` reaches it, or the GM chooses. `likely` marks the one the table seems to have played to
* **Content Layer** - house rules or homebrew written over a game system or a scenario without copying either: a folder with a `layer` block, **patches** and blocks of its own, e.g. `content/layers/house_rules`. A world has a stack of them, under or over its scenario (`--under`, `--over`)
* **Patch** - a small change in a layer to one block or one table row beneath it, e.g. `patch "wet_stones" { target = definition.stone ... }`. It changes only what is beneath it; where two set one value, the later wins, with a warning
* **Recipe** - a feature a game system offers a GM to make in one step: a few typed questions, then the blocks they make, e.g. a trap. Only a game system declares one
* **Clock** - a `clock` block: a progress track for the scene which belongs to no character, such as "the alarm", with its `segments`. Read as `clock.alarm`, changed with `set` and `change`. When it fills, `engine.clock_filled` is sent
* **Random table** - a `table` with `dice`: a roll chooses its row, by the range the total falls in. With a `label`, the GM can roll on it from the Dice tab
* **Site** - a place drawn on a map, such as a town on a region, which leads to another map, and back. A player stands on it and goes in, and comes out onto the same cell (see Sites in docs/dsl/maps.md)
* **Session** - the GM starts and ends one, and counts it for each character who played. `sessions_played(entity)` reads the count (see Sessions in docs/engine/seats.md)
* **Selector** - a `select` block which chooses entities by clauses (`from`, `in`, `within`, `where`, `order_by`, `limit`), in action inputs, panel lists and a sheet's `repeat`. Not built in rules

## Characters and asks

* **Choice process** - a `choice_process` block: how a character is made, in steps, with at most one in a game system. A character being made is a draft, in no world
* **Ask** - an `ask` block: something the GM asks of a character, such as "make a Perception check, DC 15", which its player answers as their own decision. It is a command which the subject's player answers

## Tools

* `charming-rpg check <dir>...` - find mistakes, with suggestions
* `charming-rpg fmt <dir>...` - tidy the layout of your files
* `charming-rpg new <system> <scenario> <world file>` - start a game (`--seed`, `--under`, `--over`); `charming-rpg play <world file>` - carry on
* `charming-rpg graph <dir>...` - draw each block and what it reads, changes, emits and calls; `charming-rpg dice <notation>` - the chances of dice, exactly; `charming-rpg serve` - serve worlds over HTTP
* `charming-rpg design <dir>...` - what a scenario may add to its game system; `charming-rpg sheet --draft <type> <dir>...` - a first sheet for an entity type, made from its form's sections; `charming-rpg pack`, `unpack` and `verify` - archives of a scenario or house rules; `charming-rpg --help` lists the rest
* In a game, `timeline` shows everything that happened and why, for finding out what a rule did
