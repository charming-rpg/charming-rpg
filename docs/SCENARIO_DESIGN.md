# Scenario Design

How a GM designs a scenario: the steps most GMs follow, whatever the game system, and what to do well at each. The steps say what to write. Writing it well, after them, says how to write it in the language, and how to avoid mistakes the checker cannot always find.

It gives the workflow at a high level, a step at a time, and Writing it well has examples from the scenarios Charming comes with. A worked example, a fifth edition scenario taken through the steps, is in [a fifth edition game's repository](https://github.com/charming-rpg/charming-rpg-system-fifth/blob/trunk/docs/DROWNED_TEMPLE_DESIGN.md).

The words it uses, a status, a definition, a trigger, are each said in a line in [the glossary](GLOSSARY.md), with where to read more.

## The workflow

A GM rarely works through these in order, once. They loop: a villain suggests a place, the place suggests a trap, the trap changes what the villain knows. But each is a question the scenario must answer before it is played, and a GM who skips one usually finds out at the table.

1. **Know the table**: who plays, what game, for how long
2. **Find the situation**: a problem, not a plot
3. **Cast it**: who wants what
4. **Place it**: where it happens
5. **Lay the trail**: what the players can find out, and how
6. **Set the challenges**: what stands in the way
7. **Wind the clock**: what happens if the players do nothing
8. **Shape it**: the way in, the turns, the ways it can end
9. **Reward and change**: what the players gain, and what the world remembers
10. **Prepare the table**: what the GM needs to hand while playing
11. **Test it**: walk through it, then play it
12. **Run it and look back**: what happened, and what comes next

### 1. Know the table

Before any idea, the constraints. They decide everything after.

* **The game system**: what it rewards, what it makes easy and hard. A dungeon crawl suits a game of tactical fights and spells; it fights a game about heists and fallout
* **The players' characters**: how many, how strong, what they are good at, and what they care about. A scenario built for four fighters breaks when two of them are a bard and a thief
* **The time**: one evening, or a campaign. A one-shot needs a way in within minutes, and an ending within hours
* **The tone and the limits**: what the table wants (horror, comedy, intrigue), and what it does not want at all

*Produces*: a short brief, e.g. "a fifth edition game, four characters of level 3, one evening, a haunted crypt, no harm to children".

### 2. Find the situation

A scenario is a situation the players walk into, not a story they are told. Write the problem as it stands before they arrive: something is wrong, someone is responsible, and it will get worse.

* **One sentence**: "The dead in the old crypt are walking, because the priest who should keep them at rest has been paid to stop"
* **Why now**: what has just changed, so the players arrive at the moment it matters
* **Why them**: what draws the characters in. Give more than one hook, as players refuse the first
* **What it holds**: the content notes a player may want to know before they play, in the words a player would use: "undead", "drowning", "a captive beaten". Say only what the scenario holds, as it is written, and what you would want to be told. They are `content_notes` in the `scenario` block (see Content notes in docs/dsl/scenarios.md), shown with the scenario where a GM chooses it, in the workshop's list of designs, and in the world's Safety setting, where each is marked if it meets a line or veil the table has set

*Produces*: the premise, two or three hooks, and the content notes.

### 3. Cast it

The people (and creatures, and factions) who make the situation, each with something they want and something they will do to get it. Players push; the cast pushes back.

* **For each**: what they want, what they know, what they hide, and how they react to the players
* **Few, and distinct**: three people the players remember beat ten they confuse. Give each one thing to see or hear at once, a limp, a phrase, a smell
* **Opposition with a reason**: a villain who wants something can be bargained with, tricked or outwitted, not only fought

*Produces*: a cast list, with each one's want, secret and a line to play them by.

### 4. Place it

Where the scenario happens, at the level of detail it needs. Most places need a name and a sentence; few need a map.

* **Places that matter**: where something is found, decided or fought. Others are passed through in a sentence
* **A map where position matters**: in a fight, a chase, or a place to explore. Not for a tavern conversation (see Designing a map, in Writing it well)
* **More than one way through**: a locked door with a window beside it. Players who find the other way feel clever

*Produces*: a list of places, and maps for the few that need them.

### 5. Lay the trail

What the players must learn to act, and every way they can learn it. Information the players never find did not happen.

* **Every needed fact by three routes**: a clue found, a person asked, a roll made. One route fails more often than a GM expects
* **What a failed roll still gives**: the fact, at a cost, rather than nothing
* **Secrets apart from the obvious**: what anyone sees on arrival, what a search finds, and what only the right question reveals

*Produces*: the facts the players need, each with its routes.

### 6. Set the challenges

What stands between the players and what they want: fights, but also talk, traps, puzzles, hazards, chases and choices.

* **Vary them**: a scenario of four fights in a row plays as one long one. Mix a fight with a negotiation, a trap with a chase
* **Fit the party**: as strong as the players' characters can bear, with the game's own measure where it has one (see the encounter builder in MVP44.md)
* **More than one answer**: a guard can be fought, bribed, avoided or befriended. Write what each costs, not which is right
* **Stakes**: what is lost on a failure, and what is gained on a success. A challenge with nothing at stake is a delay

*Produces*: each challenge, with who or what is in it, how hard it is, and what follows from each outcome.

### 7. Wind the clock

What the cast does while the players are elsewhere. A situation that waits for the players is not a situation.

* **A timeline of the worst case**: what happens on each day, or at each hour, if no one interferes
* **Signs the players can see**: each step on it shows itself, so they know time is passing
* **What changes it**: which of the players' actions slow it, speed it or stop it

*Produces*: a timeline of events, with their signs.

### 8. Shape it

How the scenario starts, the moments it will probably reach, and the ways it can end, without fixing the path between them.

* **Start in motion**: the first scene asks something of the players within minutes
* **Moments, not a sequence**: scenes the players will likely reach, joined by the trail and the clock, in any order they choose
* **A climax with a choice**: the end turns on a decision the players make, not only a roll
* **Several endings**: what happens if they win, lose, half-win, or side with the villain
* **Who answers for time**: a GM, or the rules (see Choose a manual GM for a game of many rules, in Writing it well)

*Produces*: the opening, the likely scenes, and the endings.

### 9. Reward and change

What the players take away, and what the world remembers.

* **Rewards that fit the game**: treasure, experience, allies, a reputation. Each game system says what it rewards
* **Consequences**: what each ending changes. A village saved, a priest disgraced, a debt owed
* **What carries on**: the people, places and things a later chapter will meet again (see Chapters, in Writing it well)

*Produces*: rewards by outcome, and the world after each ending.

### 10. Prepare the table

What the GM needs to hand while the players are waiting. The aim is never to stop the game to look something up.

* **Read-aloud text**: what the players see on entering a place, short enough to read in a breath
* **The cast at a glance**: name, want, and the line to play them by
* **Random tables**: names, rumours, wandering creatures, for what the players ask that the scenario did not expect
* **Reminders**: what triggers when, and what the GM must not forget to roll or reveal

*Produces*: notes the GM can run the scenario from without reading it again.

### 11. Test it

Look for where it breaks before the players find it.

* **Walk through it**: as each kind of player. The one who attacks everyone, the one who talks to everyone, the one who ignores the hook
* **Ask what if**: they kill the only witness, skip the dungeon, side with the villain. Each should still leave a way on
* **Play it**: alone or with a friend, at least the fights and the opening. Numbers that look right on paper rarely are

*Produces*: a list of fixes, and a scenario that survives its players.

### 12. Run it and look back

After the session, while it is fresh.

* **What happened**: what the players did, who they met, what they now know and owe
* **What worked**: which scenes the players enjoyed, which dragged
* **What comes next**: what the cast does now, and the hooks for the next chapter

*Produces*: notes for the next session, and lessons for the next scenario.

## In Charming

Where each step lives in a scenario, for an author who has designed one on paper and now writes it:

| Step | In Charming |
|---|---|
| Know the table | The game system the scenario names; the seats and the characters in them |
| Cast it | Entities, from the game system's definitions, such as a `monster` |
| Place it | Places, and maps with walls, doors, regions and light (Maps in docs/engine/maps.md) |
| Lay the trail | Attributes kept secret with `visible`, revealed by actions and rules (Visibility in docs/engine/visibility.md) |
| Set the challenges | Encounters, with difficulty from the game system (Turns and Encounters in docs/engine/turns.md, and MVP44.md) |
| Wind the clock | Scheduled events and rules on time (Time in docs/engine/time.md) |
| Reward and change | `ending` blocks, with what the GM reads out and their rewards (Endings in docs/dsl/scenarios.md); effects of rules and encounters; chapters (Chapters in docs/engine/worlds.md) |
| Prepare the table | Labels and descriptions, read-aloud on an encounter (MVP44.md), tables (Tables in docs/dsl/tables.md), `remind` on a map |
| Test it | `charming-rpg check`, and play-testing in the workshop (MVP44.md) |
| Run it and look back | The Timeline, which keeps everything that happened |

## Writing it well

### Files

#### Keep a scenario's files in one directory

A game system or scenario is one directory. The files directly in it are read, and three folders inside it: `maps/` for maps, `text/` for text in files of its own, and, in a game system, `theme/`. Any other sub-directory is not read, and nothing warns you, so a file moved into `rooms/` silently stops being part of the scenario. Split long content into several files side by side, e.g. `places.charmrpg` and `people.charmrpg`.

### Comments

#### Write comments as terraform-docs reads them

Game files are HCL, so write their comments in the conventions [terraform-docs](https://terraform-docs.io/) reads in Terraform's: tools can then tell which comment goes with what, as Charming's own graph does, showing the comment above a block with the block (see The graph in MVP44.md).

* **A file starts with a header**: a comment saying what the file holds, then a blank line before its first block
* **A block's comment is directly above it**, with no blank line between. That is the comment which goes with it. A comment followed by a blank line goes with nothing after it, and is shown with no block
* **A comment heading a section of several blocks starts `##`**, and is followed by a blank line, e.g. `## Traps: they make an obstacle harder, until they are sprung`, so it is not taken for the comment of the first block after it
* **Use `#`**, not `//` or `/* */`, so every file reads alike
* **Say what a block is for, and why**, for the next author. What a player or GM reads goes in the block's own `label`, `description` and `help`, which Charming shows, not in a comment. This is where Charming differs from Terraform, whose `description` is the documentation

```hcl
# Procedures (see Procedures and Functions in docs/dsl/procedures.md): rolls and effects written once, and used by actions and rules
# like built-in effects

# Damage, used by Hit and Throw. Its requirement makes both unavailable
# against a creature which is already bonked.
procedure "bonk" {
  ...
}
```

`charming-rpg fmt --check` warns of a file with no comment first, a comment written with `//` or `/* */`, and a `#` comment set apart by a blank line from the block below it. The warnings fail nothing, as a comment set apart may be meant: write it `##` if it heads a section.

### Chapters

A scenario can continue a world (see Chapters in docs/engine/worlds.md). **An entity whose key the world already has is that entity**, so keys say what is the same thing from one chapter to the next.

#### Use a new key for a new thing

```hcl
# Yesterday's Rabbit is `rabbit`. This is another one.
entity "second_rabbit" {
  type = creature
  name = "Other Rabbit"
}
```

If this were `entity "rabbit"`, the world's Rabbit would be used, perhaps already bonked, and the new values ignored.

#### Use the same key for the same thing

The Cave is `cave` in every chapter. A key is not only a name for this scenario: it is that thing's identity for a whole campaign. Prefer a key which will still be right later, `old_mill` rather than `location_3`.

#### Declare everything your rules name

A scenario can only name what it declares, so a chapter declares the characters and places it expects, with starting values. Those values make it playable alone. When it continues a world, they are ignored.

#### Do not trust starting values in a chapter

A carried character has whatever it earned, so `THROW = 40` may be 40.1, and the Stone may be anywhere. Write rules which read the world, and make sure a chapter can be finished if the party arrives without something, e.g. by adding a new item under a new key.

#### Change carried things with `engine.chapter_started`

To put a character to sleep, or let a night pass, use a rule `on = engine.chapter_started`. It only runs when the scenario continues a world, so it does not touch a scenario played alone. With `gm = "manual"`, the GM chooses when it runs, so players may act first.

#### Put what must last in the game system

Rules, modifiers and actions in a scenario end with it. A custom item keeps its `definition`, but nothing else written for it (Content Layers would keep the rest, in a layer under the scenario: see Content Layers in docs/dsl/content-layers.md).

#### Check it as a chapter

Run `charming-rpg check --after <earlier scenario> <game system> <scenario>`. It warns of a key which seems to mean something else, and `--warnings-as-errors` makes those warnings fail, as it does any warning, for your own tests (see Checking first in docs/engine/worlds.md). A key with a different type is always an error, as the chapter could not start. It cannot find a place with the same type and name which you meant to be a different place, so read your keys against the chapter before.

#### Play it both ways

Play a chapter alone and after the one before it. Things carried over are what the first misses.

### Rolls

#### Make it a grade if it is a step on one scale, and an extra if not

A grade is how well a roll went: a partial is better than a miss, and worse than a full success. Something which can happen at more than one grade is an extra: a glitch on a hit or a miss, or a skill improving on any success. A test: if a better roll could lose it, it is not a grade.

#### Keep `succeeds` for rolls which only pass or fail

An outcome is worth declaring when something reads more than success. A roll with two grades and nothing else is `succeeds`, which is shorter.

#### Write each grade's condition in full

The grade is the highest whose condition holds, and conditions are not added together. A special success which must also be a success says so: `special = this.total <= let.chance && this.natural <= 5`.

#### Declare a die when its faces are not 1 to M

`NdM` with a rule is enough when the faces are numbered 1 to M, whatever the game makes of them: a hit on 4 or more is `face >= 4`. Declare a `die` when the faces themselves differ: a fate-dice game's -1, 0 and 1, a tens die, or symbols. Then the Timeline shows what the player would see on the table.

#### Give a term a name only when something reads it apart

`dice = "2d[ability] + 1d[difficulty]"` adds its terms together, and that is all most pools need. Use `terms` when a rule reads each term, as a trait die beside a wild die.

#### Let the outcome cancel symbols

Symbols are counted, never cancelled, by the engine. Say what cancels what once, in the outcome's grades and extras, so every roll of the kind agrees.

### Things: spells, items, monsters and the rest

A spell, a magic item, a monster, a feat, a class feature and a species trait look different, and are written the same way. Each is a **definition**, a row of a table or a block, and has three parts, each with one place:

| Part | Where it goes | Examples, from a fantasy game |
| --- | --- | --- |
| **What it is**: its name, level, rarity, school, size, challenge | Its values: the row's columns, or the block's attributes | A spell's `SPELL_LEVEL` and `SCHOOL`; a monster's `NATURAL_AC` and `CR`; a weapon's `DICE_COUNT` and `MASTERY` |
| **What it gives** whoever holds or has it: a bonus, a value set, a change to rolls, a rule, an ability | A **grant**: a status for what is passive, an ability for what it lets them do (see What a definition gives in docs/dsl/abilities.md) | The Cloak of Protection's grant of its status; a feat's `grants`; a class's `progression` |
| **What it lets them do**: an action, with its rolls and effects | An **action** naming its ability, `ability = healing_word` | Healing Word's action; every spell's cast |

#### Put what it is in its row, and nothing a formula searches for

A column is a fact about the thing. A column which a formula elsewhere looks for, to add to a number, e.g. an item's `AC_BONUS` read by a creature's Armour Class, is a bag of properties (see Language limits 7 in docs/dsl/language-rules.md): a new item needs a new column and a new formula, and Explain cannot name the item. Write what it gives as a grant instead, and its number is a status's bonus, which Explain names.

#### Write what it gives as a grant

A grant gives a status or an ability to whoever holds the thing, while its `when` holds. It is the one way for everything which gives: an item worn or attuned, a feat, a species, a class at a level. Write it:

* **In its block**, for a definition written as a block
* **Apart, with `of`**, beside a row which makes the definition, e.g. a design's own magic item, so the row keeps the simple stuff. The workshop's What it gives writes these
* **From a column**, for a table whose rows give one status alike, `status = row.GIVES`, an empty cell giving nothing, as a game's magic items may. Keep the column for what the table's rows share; anything more is a grant apart

A roll modifier which finds its thing by comparing definitions, `when = self.definition == definition.boots_of_elvenkind`, is the same thing done by convention: make it a status's own roll modifier, and grant the status.

#### Write what it lets them do as an action naming its ability

An action with `ability = healing_word` is offered once for each holder who has it ready. One action for one ability is written by hand. Many alike, e.g. every spell which makes a save against damage, are a **pattern table**: one row for each, naming the ability in a column, and one action with `for_each` over the table, such as a `spell_save_targets.csv` (see Making blocks from a table in docs/dsl/tables.md). A spell's row keeps what it is; the pattern table's row says how it is cast.

#### Name what you belong to

Every block beside a thing names it: an action by `ability`, a grant apart by `of`, a pattern table's row by its column. So the graph, the checker and the workshop can find everything a thing does from the thing, and a definition renamed is an error at each place which names it, not a rule which silently stops.

### Explain

#### Give every attribute a label

Explain shows a value's reads by label: "Red's Stride 60". With no label it shows the name, "STRIDE", which reads like a variable. A slot's name is shown as it is, so name slots as a player would say them: `hand`, `armour`.

#### Write a formula a player could follow

A player who may see all a formula reads is shown it as written. `8 + self.FINESSE + default(self.armour.GUARD, 0)` reads well; a long chain of `? :` does not. Put a step with a meaning of its own in a derived attribute of its own, with a label, and it explains in turn.

#### Keep a secret as an attribute with `visible`

A hidden read is shown as "something you cannot see", and its formula is not shown at all. So a secret part of a value is an attribute of its own, with `visible`, not a number written into a formula, which would show.

### Expressions

#### Look fixed things up by key, not with a chain of `? :`

Text and numbers which only depend on a key belong in a table, read by the key:

```hcl
value = table.abilities[param.ability].NAME     # not "STR" ? "Strength" : ("DEX" ? ...)
```

A chain gives its last branch for anything it does not know, so a misspelt "DXE" is Charisma. A table refuses a key it does not have, with an error which names it. A small map of constants can be written in place, `{ STR = roll_tag.str_save, DEX = roll_tag.dex_save }[param.ability]`, and `try(..., [])` gives a value for a key which may be missing.

#### Write a chain of `? :` one branch to a line

Where `switch` or `threshold` does not fit, write a chain with each branch on a line of its own, its `(` at the end of the line before: `charming-rpg fmt` keeps the branches lined up under the first, not a step deeper each.

#### Pick an attribute with `switch`

`switch(param.ability, { STR = param.who.STR_MOD, DEX = param.who.DEX_MOD, ... }, null)` works out only the case it takes, so Explain says a Stealth bonus read Dexterity alone. `{ STR = ..., DEX = ... }[param.ability]` works out every value in the braces before it picks one, and a chain of `? :` gives its last branch for anything it does not know. Give `null` for any other where nothing else is right, so a misspelt "DXE" shows as an error, not Charisma. Where the value is an enum, write a case for each of its values and nothing for any other: `charming-rpg check` then names a value with no case.

#### Compare an empty slot directly

Reading an attribute of an empty slot gives `null`, and `null == "human"` is false, so `self.species.KEY == "human"` needs no `default`. Use `default` where the empty case needs a value: in arithmetic, in `<` and `>`, and for `!=`. `null != ""` is true, so `default(self.background.TOOL_KIND, "") != ""` keeps its `default`.

#### Keep each fact in one place

Read a list from the table which has it, `options = [for r in table.skills : r.SKILL]`, rather than writing the names out again, and read a class's hit die from the class, not from a chain of class names. Two copies drift apart, and nothing checks that they agree.

#### Ask whether something is in range with `in_range`

`distance(a, b)` is nothing when the two are not on one map, e.g. one carried to another map and not yet placed, and comparing nothing with a number stops the tick. `in_range(a, b, 30)` is false then, so write a range as `in_range`, and keep `distance` for what reads the number itself, such as `order_by`. `charming-rpg check` warns of a `distance` compared with no guard.

#### Work a value out once

In an action, procedure or command, a value used in several places goes in `let`, worked out once and recorded once on the Timeline. A `let` which needs a roll is worked out straight after the roll, or after the last call whose results it reads, so a call written after that can read it, e.g. a critical hit worked out once and given to the damage.

#### Write a pattern once, as a procedure

When several actions do the same steps with different numbers, such as a spell attack doing its dice of damage on a hit, make it a procedure with parameters and `result` values, and let each action add what is its own. One `cantrip_attack` can serve four cantrips, and a cantrip that slows adds its slowing.

#### Build long text from short functions

A sheet line such as "+5 to hit, 1d6+3 piercing, 80/320 feet" reads better as a function for each part, `damage_text` and `range_text`, than as one template with conditionals inside it. Each part can be read, and changed, alone.

### The GM

#### Put damage and healing in procedures

The GM's commands, and your actions, should change Life the same way, with the same resistances and the same events. Write `damage` once, as a procedure, and have both use it. A command which changes Life itself skips everything your game does on being hurt.

#### Offer the GM what a table asks for

A command is worth writing for what a GM does to many at once, or often: damage, healing, a save for everyone. Anything once only is an edit.

#### Hand out treasure by a command, to someone or to the party

Treasure written only in an encounter's text ends up in the chat. A command with a parameter of `type = definition(item)` offers the GM every item by name, and makes the one chosen where your sheet lists it. Give the party somewhere of its own to hold what is found, so the GM gives it once and the players share it out later, rather than the GM deciding who carries what mid-scene.

A fight's treasure can be given in one press, too: an `encounter` takes `effect` blocks, as an ending does, calling the same procedures with `to = entity.treasure`, and `rewards`, the words on the GM's button, "Give the treasure: 30 gold, a jade fish". Keep `treasure` as the prose the GM reads (see An encounter's treasure in docs/dsl/content-layers.md).

#### Choose a manual GM for a game of many rules

A scenario's `gm` is the GM its world starts with: `"auto"` has the rules answer every request for time and play every turn no player has, and `"manual"` leaves both to a GM, who can still hand a creature to the rules. Choose `"manual"` for a large game, such as a fifth edition one. An automatic GM does not serve it yet:

* **It answers for time, even where the answer is no.** Attuning takes an hour, which an automatic GM refuses, "the automatic GM stopped after 0 rounds", in red, though the attunement took
* **It applies what a player sends, unseen.** A level or an edit is applied at once, so the GM never sees it under **Edits** in **People**, to apply or send back

A game of few rules, such as Uugh!, suits an automatic GM, for a table with no one to run it. A GM can switch at any time, on the Time tab, under **Who plays**, **GM: manual** (see "An automatic GM" in [the GM's guide](help/gm#an-automatic-gm)).

### Maps

#### Give a place a map only when where things stand matters

A place with `grid = "none"` is what a place always was, and is the right choice wherever nobody asks how far away something is. A tavern where the talk matters wants no grid, and a fight in it does. Each map costs the GM time to lay out, and costs players moves. Add `grid` when distance, walls or who can see whom change what people do.

#### Use fog when not knowing is part of the game

`fog = "sight"` works out what each character can see, so it wants walls written with care, and every seat needs a way to find things. A game of open battles is better with `fog = "off"`. A map where the GM only wants to hold back the next room can use `"manual"`, which works nothing out.

#### Use `remind` for what you would otherwise have to remember

A note changes nothing, so use them freely. Save `stop` for a moment you must not miss, as a player can tell something stopped them, and `effect` for what the rules should do with no GM at all.

#### Say who a trigger is for

A map's trigger is for the characters in seats unless it says `who`. A reminder for a creature the GM plays, such as a priest reaching the altar, never fires without `who = each == entity.priest`; and a door which moves only the seated leaves a freed captive, or the monsters, behind. A door is everyone's: `who = is_a(each, entity_type.creature)`, or your game's type for what moves.

#### Take a creature through a door when it stops there

A trigger with an `effect` which moves a creature to another map should be `on = "stop"`: it fires where a walk ends. `on = "enter"` fires on each cell crossed, so a walk or a dash past the door is carried through it mid-stride. Put each map's way in on a cell beyond its door, so arriving does not send them straight back.

#### Give a picture to a layer, not the rules

Rules cannot read a picture. Walls, land and regions go on the map, and a picture is only how it looks. With fog, a player is sent a picture in tiles of 2 cells, so something tiny on a neighbouring cell can be in what they hold. Keep what must stay secret on a layer of its own, with a `visible` or a sense.

#### Keep `ambient` above 0 unless darkness is the point

With `ambient = 0`, a character with no light and no other sense finds nothing, and can only feel its way a step at a time. Give a dark room a torch, or a sense with no `light`.

### Designing a map

#### Choose the kind of map for how the game counts

Use `"square"` for a game which counts squares, `"hex"` for one which counts hexes, and `"measured"` for one with rulers and inches. Pick it first. Changing `grid` later drops walls, terrain, regions and doors' lines, as they mean nothing on another grid.

Set `diagonals` in the game system, not on each map, so that every map in a game counts the same way.

#### Make it as small as the scene

A map can be 500 cells a side, and most scenes want far less. A room of 20 by 14 fits a screen with no panning, and every cell you add is a cell a player can walk into and find empty. A fight which moves on can be a second map.

Use one map for each floor, as a map has no height, joined by an `entry` on each and a trigger which moves whoever stops on the stairs to the other map's entry.

#### Draw walls for what they stop, not how they look

A wall is a rule, and a picture is not. If a line on the picture should stop someone, draw a wall on it.

```hcl
wall {
  points = [point(4, 2), point(9, 2)]
  stops  = ["move"]                    # a window: you can see through it
}
```

Close the corners of a room, and draw walls right up to a door, as sight goes through any gap. Walls are on cell corners on a square map, so a wall between two rooms has no thickness and needs no cells of its own.

#### Make anything that changes a door

A plain `wall` never changes. If it can open, break or rise, it is an entity with a `barrier`, so an action can change it. This goes for a portcullis, a drawbridge and a wall of ice as well.

#### Use terrain for how it feels, and regions for what happens

Terrain answers "what is this ground?", and a `cost` reads it, so mud is slow. A region answers "has someone gone in?", and sends `engine.entered`, so a rule can spring a trap. If it needs both, use both.

#### Give every way in an `entry`

An `entry` says where someone arrives, and from where. Without one, a character moved to the map by the rules, or by a new chapter, is placed on the free cell nearest the fight (the middle of the map if nothing stands there), which is rarely where you mean.

#### Remember what the tray hides

What has no position on a map is not there yet for players: they cannot see it, name it, or aim at it. Give things `at` if players should find them from the start, and leave out `at` for what the GM brings in by hand.

#### Leave a way round

A character with one route through a map can be stopped by one door. Two ways to any room make a better fight, and a better chase. Keep a route short too: nothing finds a route of more than 200 steps, so a long way round a large map is left out of what a player can reach.

#### Decide who may react to what they cannot see

On a map with fog, a reaction on `engine.moved` is offered only to a character who finds the walker, as a question would tell its player something is there. That suits an opportunity attack. Add `unseen = true` for what needs no eyes, such as a tripwire or a ward, and accept that the Prompt tells its player something moved.

#### Write `when` and `require` for what a character knows

The list of actions leaves out what its player cannot know, so a `require` reading something unseen counts as met. The action is listed, and taking it can still be refused. Write a condition about what the character can tell, e.g. `perceives(self, entity.imp)`, and put the surprise in the rule.

#### Check it as a player

Use **See as** with each character before play. Walk the map once with `fog = "sight"`, and look for what you can see that you should not, and for rooms with no light. `charming-rpg check` finds a map past its limits, and warns of `"sees"` with no `fog = "sight"`, but only playing shows a gap in a wall.
