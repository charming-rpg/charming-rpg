# The GM

Part of [How a World Runs](../../ENGINE.md), which lists every section.

The GM can override anything, and never needs to leave Charming to do it (see Principles at the Table in docs/features/principles.md). The GM sees everything (see Visibility), answers requests for time (see The GM's answer), can answer any Prompt for a player (see Prompts and stopped ticks in docs/engine/rolls.md), and can act for any character at any time (see Out of turn). This section is the rest of the GM's tools.

Words used for the GM's tools at the table:

| Word | What it is |
| --- | --- |
| Participant | An entity taking part in an Encounter, with a slot of its own (see Turns and Encounters in docs/engine/turns.md) |
| Command | Something a game system offers the GM to run on one or more entities, with values the GM gives, e.g. Deal damage, Heal, Make a save (see Commands in docs/dsl/commands.md) |
| Selection | The entities the GM has chosen on the GM's screen, which a command runs on. It is the page's own, not stored |
| Undo | Putting the world back to how it was before one or more ticks, recorded as a tick of its own |
| Edit | The GM changing the world directly, setting nothing off |
| Ask | The GM asking one character or several for a roll, which each player answers |

The engine knows participants, slots, commands, asks and ticks. What damage, a save or a blast means is content.

Not built: changing a roll or a result as it is made (the GM undoes and acts again, or edits what it changed); a combat log of its own (the Event Log and the Timeline are it).

## GM edits

The GM can change the world directly, at any time, without an action to do it: the bridge is rebuilt, the innkeeper has moved to Oakvale, the party's forgotten bonus action is put right. It is how the GM exposes a sheet which `visible` keeps private, and how the GM changes the world between chapters. Every edit is on the Timeline, and corrections add entries, never remove them. Its `Edited` entry holds the edit asked for, as well as causing each change it made, so a replay from the Timeline makes it again; one recorded before this, and a character's edit, which keeps its change on the character, hold none. An edit changes the world and sets nothing off, so the GM stays in control of consequences. The protocol is in Editing the world in docs/API.md, which lists every kind of edit, those of maps, statuses and seats too.

Several other changes are edits too, and follow the rules below: a free move (see Free move), a player writing a note (see Notes), switching the GM's mode and handing a character to the rules (see Both are GM edits), a character's edit or level applied in a world (see Editing a character in play in docs/engine/characters.md), a seat taken by a library character, and the GM starting or ending a status (see Rules which watch a value).

Not built: editing in `charming-rpg remote` and the TTY; changing an entity's description or type; editing definitions and rules; reasons shown to players.

### What can be edited

* **Set an attribute** to a value. It must be a stored attribute of that entity, and a value its type allows. Hidden attributes can be set. A derived attribute cannot, as it is worked out. One set to the value it has is done, `accepted` with the tick the world is at, and records nothing, as it changes nothing
* **Move an entity**, to a place, or a slot or container, with the same checks as the `move` effect. A full container refuses it, as a `move` into one fails
* **Create an entity**, of a type or from a definition, with a name, a key if it is wanted, and a description, what is seen there, said in words, in place of its definition's (a place made in a world has one; it is in the edit on the Timeline). Attributes come from what is given, then the definition, then the type's defaults, and one with none of these must be given. It is made where it is given, or in a slot or container of that, e.g. a Potion of Healing in Brannoc's pack: it is made, then moved there with the same checks as Move, in the same tick, so one the slot or container cannot take is refused, and nothing is made. A slot or container with nowhere is refused, "`pack` is a slot or container of something, so it needs `location`, what has it"
* **Remove an entity**, for good (see What cannot be removed)
* **Rename an entity**: the GM's name, in place of its own and any number the engine gave it (see Names told apart in docs/engine/worlds.md). It cannot be empty, or the name it has already. **A player renames the character their seat plays**, as a scenario's own character is made theirs, and nothing else (`Game::rename_as_player`): a name of plain text on one line, at most 100 characters, as a library character's is, and anyone else is refused, "Only its player and the GM can rename it." It is an edit with `by`, as a note is, and its `renamed` entry is by them, its actor the character as it was named, where the GM's is by the GM. The GM can rename it again. Nothing a rule reads changes, and a library character in a seat takes its new name back with it
* **Show a picture**, one of the world's, by its number, to some seats or everyone, or **hide** it from some or everyone (`World::shown`); and **set a portrait**, an entity's picture, or take it off (`World::portraits`), which a player may do for the character their seat plays. The engine knows a picture by its number and label alone: its file is the server's (see Assets in a world in docs/server/api-server.md). The Log tells those shown, and nobody else; a showing for some seats, and a portrait, are for the GM alone on the Timeline, as a viewer is shown a portrait only of what they can see (`Game::portrait_of`). Nothing reads them, so they change no result. The module leaves them out

* **Reveal a hidden grant** of an item to its bearer's player before it is given (see Hidden until it is given in docs/dsl/abilities.md): `GrantRevealed` on the Timeline, with the item as its target. One which is not hidden, or not there, is refused
* **End a status** a definition's `grant` gives: refused, with "Everbright ward is given by Ring of the Everbright Warder, so it lasts while that gives it.", as the GM ends it by what gives it (see What a definition gives in docs/dsl/abilities.md)

Each can carry a reason in words, which only the Timeline shows.

**What the Event Log says of an edit** (new in API 1.333.0): a value the game `logged` is said as any change of it is, "Red's life went from 5 to 2.", and as the GM's where the GM's edit changed it, "The GM set Red's life from 5 to 2." (new in API 1.335.0, to those who may see the value; a change by the rules is said as before, and the GM's reason is not in it). An edit sets nothing off (see below), so no message of a game can say that it gave or took something, and the engine says it in general terms, with no game knowledge, in the Log entry's own line, caused by the edit and read from it: an entity moved into, or made in, a slot or container of another (not a rearrangement within the same one), "The GM gave Bramble Hale Torches."; one moved out of a slot or container to elsewhere, "The GM took Stone from Hero."; a status started, "The GM put Dazed on Hero."; and one the GM ended, "The GM took Dazed off Hero." A status which ended by the rules, an `end_status` effect (Dispel Magic ending Mage Armor, a broken concentration ending the spell it held), its `until` or an event of its `ends_on`, is said as "Mage Armor ends on Ilse.", to those who may see both, as a game's own message names the cast and not what it ended (`crates/charming-rpg-engine/tests/statuses.rs`). A status which ended another way is said with the cause after a colon, "Blessed ends on Ovin Sallow and Cultist: it runs out.": its `lasts` ran out (it runs out), it was started again, another in its group replaced it, its charges are used up, what sustained it is no longer kept up (a broken concentration) or it left its zone. One cause's endings of one status are one line naming every holder (a Bless on three runs out in one line, not three); a rule's own ending is a line to each holder, as above. Not said, as their own lines say it or the viewer sees it: a status gone with its entity, a character going back to a library, a new chapter or changed house rules, or an item which stopped giving it (`crates/charming-rpg-engine/tests/status_instances.rs`, `sustain.rs`, `zones.rs`, a test of its own repository). They are said in the names and labels the game gives, to those who may see the character and the thing (a status's `visible` says whether it is told), as any line is; an edit kept from players says nothing to them. A move to a place, with no slot or container, is no such line, as the map shows it (`crates/charming-rpg-engine/tests/edit_lines.rs`), but for a character in a seat which the GM's edit sets down on a map, which its player and the others at the table are told, as the map moving it with no word is not news enough (batch 53; the Dinner Bell's second table): "The GM placed Tuck Pennywhistle in the sack store.", in the first region there which the viewer may see, by its label, else "The GM placed Tuck Pennywhistle on The cellar." A creature the GM places is not told, nor is a character set down off the map, in the tray (`crates/charming-rpg-engine/tests/placed_lines.rs`).

### An edit sets nothing off

* No rules run, no events are emitted, and no time is requested
* **Setting Life to 0 changes the number.** A rule with `becomes` which watches it does not fire, then or on the next tick: the condition is taken to already be true, and fires only if it turns false and true again. If the GM wants the consequence, they run it themselves, e.g. with a command
* **A status's `until` is the one thing which follows**: a status whose `until` the edit makes true (Pipsqueak's Insensible, with WIL raised above 0; a status whose other is taken off) ends with the edit, which is its cause on the Timeline, with its `on_end`, as it would at the next Pass. It is a status ending, not a rule firing: nothing else runs (see How one ends in docs/dsl/statuses.md). Undo puts back a world which was already settled, so it is not checked
* The random generator does not move, so rolls after an edit are the ones which were coming
* What is worked out at the end of every Pass is still worked out after an edit, as part of the world as it is: what an ability-granting item grants (see Abilities in docs/engine/abilities.md), and the statuses definitions' `grant` blocks give, with their `on_start` and `on_end` (see What a definition gives in docs/dsl/abilities.md); and a sustained status's `while`, at the end of the next Pass

### When the GM can edit

* At any time, in turns too, and after a scenario has ended
* **Not while a Prompt waits**: part of a tick is in hand, and it reruns from the world as it was (see How a stopped tick is kept: replay in docs/engine/rolls.md). An edit then is refused, saying whose question waits and what it asks, in the game's words, e.g. "Tamsin's question waits: Roll 1d20 for Religion. Answer it first, as only one question waits at a time." It does not say who must answer, which the engine does not know (the GM may play Tamsin); the summary does (see Who answers). A secret one says whose, not what. Only one Prompt waits at a time, as the stopped tick is one tick; a second check waits until it is answered

### What cannot be removed

Removing must not leave the world broken, so it is refused, saying why, for something:

* which is a seat of the scenario
* which holds or contains anything: move those out first
* which an attribute of another entity refers to: change that first
* with a scheduled event waiting for it
* which is taking part in turns
* which a status on something else refers to

An id is never used again, so the Timeline's references to something removed never come to mean something else. The `remove` effect uses the same code, so the same things stop it (see `create` in docs/engine/decks.md).

### Edits on the Timeline

* An edit is a tick, by `GM`: an `edited` entry with the reason, and what it changed caused by that: the usual `attribute changed` and `moved`, `entity created` and `entity removed`, or `renamed`, with the name before and after
* An edit which is refused is recorded as a halted tick, as any which cannot be done
* A logged attribute shows in the Event Log as any change does, subject to Visibility
* **A character's edit applied in a world** is a GM edit tick, by `GM`, whether the GM applied it or an `"always"` edit applied itself. Its `edited` entry says who asked and what changed, with the step labels: "Ann's Red retrained: Skills, Fencing 2 → 0, Lore 0 → 2". Every `attribute changed`, `entity created` and `entity removed` it makes is caused by that entry, as is an `EditRolled` entry for each roll it made
* **A request sent back** is an `EditSentBack` entry, with the GM's reason, for the GM alone, as an entry cannot be shown to one player. The player sees the reason on their edit
* **A library character taking a seat** is an `edited` entry too, whose reason lists the edits made in the library since it last played: "Red takes this seat, edited since it last played: Skills: Fencing 2 → 0, Lore 0 → 2", by the GM who accepted it, or by its player seat's key where its player brought it (see Edits on an offer in docs/engine/characters.md)
* **Values held to a `max` or `min`** are written after the rest, in a seat's character and in a character's edit, whatever their names sort as, so each is held to the limit the new values make, not the old one: a new a fifth edition game character comes in at its full hit points, and a level adds its hit points to the current ones

## Commands

A command is the game system's own rules, run by the GM on a selection (see Commands in docs/dsl/commands.md). It is how "everyone in the blast takes 8 fire", "all of you make a save" and "heal the party by 5" go through the game's own damage, with its resistances, for each target, in one step.

* **Running on a selection**: the GM picks a command, fills in its values once, and it runs for each selected entity of its `for` type, in entity order. A selected entity of another type is left out, and the answer names those left out
* **One tick for all of them**. Each entity's run is caused by the command's entry. One whose `require` fails is skipped, with its reason on the Timeline, and the rest go on. A run which halts halts the tick, so all of it happens or none does
* **It sets things off**, unlike an edit: rules run, events are emitted, and reactions and Prompts happen, as for any action. A command is the game's rules, and an edit is the GM saying what is so
* **It asks for no time** and uses up nobody's turn
* **On the Timeline**: `command deal_damage {amount: 8, kind: "fire"} on [Uugh, Rabbit] by GM`, and Explain gives a change it caused as "Deal damage, by the GM"
* Commands are listed for the GM only. A player never sees them
* **After the end**: once the scenario has ended no tick can start, so a command or an ask is refused ("The scenario has ended.") and none is listed. A world between chapters is changed by the GM's edits, which set nothing off, or by starting the next chapter (see Chapters in docs/engine/worlds.md); the only play left is an action which says `after_end`, such as sharing out a treasure (see Endings in docs/dsl/scenarios.md)
* The GM may run a command secretly (see Secret rolls in docs/engine/visibility.md)
* A game puts damage and healing in procedures, so commands and actions share them (see SCENARIO_DESIGN.md)

## Rolling on a table

The GM rolls on any random table with a `label` (see Random tables in docs/dsl/tables.md), as a printed table is rolled at the table: what the crowd shouts, a trinket, what wanders in.

* **One tick of its own**, with no entity: a `table asked` entry, `on What the crowd shouts`, or `on ..., secretly`, causes the roll and a message, "The GM rolls on What the crowd shouts: 4. Again!". It changes nothing, asks for no time and uses up nobody's turn
* **It is the world's roll**, from its seeded generator, with no tags, so no one's roll modifiers count, and recorded with its row as every roll on a table is
* **Secretly**, the roll and its message are the GM's alone, and nobody is offered a reaction to it, as for a secret command (see Secret rolls in docs/engine/visibility.md); in the open, a reaction to `engine.roll_made` hears it as any roll
* `Game::random_tables` lists those the GM may roll on, by label, `Game::roll_table` rolls one, refused for a table with no label or no dice, while a Prompt waits, and once the scenario has ended, and `Game::table_rolled` gives the roll a tick made, with its row. Tested in `crates/charming-rpg-engine/tests/random_tables.rs`

## Undo

* **The GM undoes the last tick**, or the last few, up to 20. The world is put back as it was before the earliest of them, and that is recorded as a tick of its own: `undone: ticks 41 to 43 by GM`
* **Anything can be undone**: an action, a command, an edit, a turn ending, time passing, a rule an automatic GM ran, an ask or its answer. A tick which stopped for a Prompt is abandoned when it is undone, as at a restart
* **The random generator goes back too**, so the same action taken again rolls the same dice. Undo puts right mistakes, and is not a way to roll again. A GM who wants a new roll can say so with an edit
* **Nothing leaves the Timeline.** The undone entries stay, and the undo entry names them. Explain's history of a stored value leaves out changes which were undone, as they did not happen
* **The Event Log adds a line**, "The GM undid Throw, by Uugh.", subject to Visibility like any other. What was written before stays, as players read the log as it came. An undo of a secret roll is not told to players
* **Not across a restart or a chapter**: undo goes back no further than the last restart, chapter start, or the 20th tick before now
* **Undoing time passing** leaves no request for time waiting: the GM's answer is recorded between ticks, so the world kept before a unit of time has it answered. The GM can move time on again
* **Asks**: undoing the tick an ask was answered in opens it again. Undoing the tick it was asked in removes it
* **Who**: the GM only
* Not built: redo, undoing an undo (the GM acts again), and a player undoing their own last action

### What is kept

Storage keeps the world as it was before each of the last 20 ticks, in the world file's `kept` table, as it keeps the world at a chapter's start (`chapter_start` in `crates/charming-rpg-storage/src/lib.rs`). A restart, a new chapter or a change of Content Layers clears them, in the same transaction as it is stored, and an undo forgets those it took back the same way. Keeping the world before a tick also forgets any kept for a later tick, which no undo can reach. Ticks which change nothing in the world, e.g. a refused action, keep nothing, and are undone with the ticks around them.

Each is the whole world as JSON, though a tick changes little of it: a fifth edition scenario's is 186 KB, so its 20 come to about 3.7 MB of the file, and keeping one is about a quarter of what storing a tick costs, 265 µs of 990 µs, 171 µs of it writing the JSON (`fight_speed` in charming-rpg-storage). A stretch of time keeps only the worlds before its last 20 ticks, so a long one pays this 20 times, not once a unit. Not built: keeping only what differs from the world after it. Every step of an old world's upgrade which changes the world changes each world kept too (see Old worlds in docs/engine/worlds.md), so a difference would have to be put back together before each step and taken again after, and undo read through a chain of them, for a saving a player waits for once an action.

## Deciding a roll

The GM can override anything (see Principles at the Table in docs/features/principles.md), and a roll made cannot be changed: the rules have gone on from its outcome. So deciding a roll puts the world back, and does it again with the outcome the GM chose.

* **From the roll's own line** on the GM's Timeline, for the **latest roll** only. The GM chooses success or failure, or, where the roll's outcome has grades, one of them. Earlier rolls say why not: a later roll has been made, so undoing that far would undo it too; or the roll can no longer be undone (undo goes back 20 ticks); or it was thrown with the player's own dice, which cannot be thrown the same again; or it was made by something other than an action, a command, an ask asked secretly or an answer to an ask
* **What happens**: the roll's tick, and every tick after it, is undone (see Undo), a GM edit, `decide_roll`, records the decision (`RollDecided` on the Timeline, with the roller, the roll's name, the outcome and the grade), and what began the tick, the action with its inputs, the command or the answer, is taken again. The generator went back with the undo, so the same dice come
* **The roll's moment uses it**: as the roll named so is made by that roller again, after `engine.roll_made` and before its outcome is worked out, the decision is used and goes: the outcome is the GM's whatever the dice say, as `set_outcome` makes it, a `decided` step with the GM as its source, "the GM". A grade chosen is the roll's grade, and whether it succeeds is the outcome's. The rules then go on from it, as from any outcome. Explain and the Timeline name the GM
* **Even once the scenario has ended**, as a roll which ended it is the one the GM most wants to turn. Not while a Prompt waits
* **Replays**: the undo, the edit and the action are each on the Timeline and each an input, so a world rebuilt from its Timeline is the same world (`crates/charming-rpg-engine/tests/decide_roll.rs`)
* **A reaction in the tick** is asked again as the action is taken again, and the GM answers it as before
* The API is in Deciding a roll in docs/API.md, the page in The Timeline in PAGE.md
* **A secret ask's roll** is decided as any is: the ask is asked secretly again after the undo, with what the GM chose for each answered, and the same dice come. It reads "the roll decided by the GM" in Explain's history of a value its tick changed, as the Timeline says it of the roll (the cause names the act, "Swing, by Hero, the roll decided by the GM")
* Not built: deciding an earlier roll, which would need the ticks after it taken again, and their dice with them (see BACKLOG.md for the options)

## Accommodating players

* **Giving a turn back**: the GM gives a character one more action, now, whoever's turn it is. Its player takes it, and it counts against nobody's turn. The Timeline says it was allowed by the GM. If the player does not take it, the GM can take it back
* **Allowing a refused action**: an action refused for being out of turn is shown to the GM, with **Allow**, which plays it as it was asked, recorded as allowed by the GM. An action is named by its label as the GM reads it; one whose label cannot be worked out where it is read, for it names what grants the action, is named by its key spoken, "Misty step", never the key. Only the last one for each character is offered, and only until something else happens to that character, or the turn it was asked in ends. **Refuse** answers it the other way: it is on the Timeline (`Refused`, caused by the GM), its character's player is told in the Log, "The GM did not allow Red's Jab.", and it is no longer offered Allowing gives its character an action, then plays it, so the Timeline has both. If it is refused for another reason, the action given is taken back

## The GM's hands free

The GM chooses who the rules play, and whether the GM is automatic, at the table, so the minor creatures play themselves and the GM runs the ones that matter. How a creature behaves is content, as ever: a rule on the `turns` block's `event`, as Vigil's `the_dark_attacks` is (see Choose the nearest few in COOKBOOK.md). Who the rules play and the GM's mode are the engine's, kept in the world beside free move. Nothing in the language changes for them, so a game system whose rules can take a turn needs no change.

Not built: a library of behaviour rules, e.g. "attack the nearest"; the AI GM assistant driving creatures (see docs/features/ui.md).

### The rules play a character

* The GM marks any character as **played by the rules**, and unmarks it, for as long as the GM says. A seat's character can be marked too, for a player who is away
* In turns, a slot whose characters the rules play is taken by the rules, as an automatic GM's is: the `turns` block's `event` is sent to the character, rules on it act, then the turn ends. Whatever the GM's mode
* A slot is taken by the rules only if everyone who may fill it is played by the rules, or nobody plays them and the GM is automatic. Otherwise it waits
* Marking the character whose turn it is now has the rules take it at once
* Prompts are not changed: a held action or reaction of a character the rules play still asks its player, or the GM. Answering yes or no is a decision the rules do not know how to make. An ask is different: a character the rules play is answered by the rules (see Asking and answering)
* The GM can still act for them at any time

### The GM's mode

* The scenario's `gm` is the mode a world **starts** with. The GM switches it, automatic or manual, at any time
* **Switching to automatic** with a request for time waiting approves it straight after, as the automatic GM would have. A slot only the GM could fill, waiting, is taken by the rules at once
* **Switching to manual** leaves nothing waiting
* A restart keeps the current mode, and who the rules play. A new chapter starts in its scenario's mode, and keeps who the rules play of those still there
* A world file with no mode or list of its own starts with the scenario's mode and nobody played by the rules

### Time while exploring

* **Time runs while exploring**, a GM's setting for a manual GM: outside an Encounter, each request for time is approved as it is asked, as an automatic GM's is, so a party exploring takes actions of a round each with no Approve for each. In an Encounter, and for everything but time, the GM still answers. It is off as a world starts, and is a GM edit, as the mode is (`Edit::TimeRuns`); the summary's `time_runs` says it
* Found by a fifth edition scenario's third session, where every action outside a fight but walking waited for the GM, and the players' pages greyed until the GM noticed

### Both are GM edits

Like free move (see Free move in docs/engine/maps.md), switching the mode and handing a character to the rules are edits: one tick each, recorded on the Timeline with the GM's reason, sent as an `edit` notice, and undone as any edit is.

```json
{"kind": "gm", "mode": "manual"}
{"kind": "rules_play", "entity": "ghoul", "on": true}
```

* A switch to the mode the GM is in, or handing over a character the rules already play, is refused before any tick, so nothing is recorded
* The rules taking a turn after a switch is a turn tick of its own, after the edit's, as it can stop at a Prompt and an edit cannot

## What the rules did, said

* **A turn the rules took** ends with `Ended` and `by_rules: true` on the Timeline, and the Event Log says so, e.g. "Ghoul done, by the rules"
* **What the rules did** is the turns the rules took since someone else last ended one, and since the last Encounter ended, oldest first, at most 20, leaving out what was undone. Each has whose turn it was, its tick, the Event Log's lines for what it did, and what that tick was while it can still be undone
* **Its lines** are from the turn's start, or from the start of the tick the rules took it in if that is later, as when the GM hands a turn to the rules part way through. They are the Event Log's lines as content writes them, e.g. "Ogre's life went from 5 to 6.", not a summary
* **When it did nothing**, the turn has `nothing` instead of lines, why in game terms from what the game declares: the game names no `event` for a turn, no rule is on it, its rules are not for that kind of creature ("not for a character"), or its rules found nothing to do just now. The page says it under the creature's name, in place of "Nothing to say". It does not say why a rule's `when` failed
* **Undo** of one undoes the tick the turn was in, and everything after it, as undo goes by ticks. That tick may hold what set the turn off, such as the GM ending the turn before
* The GM is given them with the turn (`by_rules`, see docs/API.md); a player is given none

## Asking and answering

The `ask` block is in Asks in docs/dsl/asks.md, and the protocol in Asks in docs/API.md.

The GM's most common act in most games is "roll for it". An ask is how the GM asks one character or several for a roll, and each player answers in their own time, as their own decision.

| Name | Meaning |
|---|---|
| **Ask** | A block of a game system's, `ask "check"`. Also the GM's act of asking: "the GM asks Red and Sable for a Perception check" |
| **Open ask** | An ask put to one entity, waiting for its answer. One ask of three characters is three open asks |
| **Answer** | The decision on an open ask: the inputs chosen, and the ask then run. Made by the player who plays the entity, by the GM for them, or by the rules |
| **Secret** | Of an ask or a command run by the GM, that only the GM is told of it (see Secret rolls in docs/engine/visibility.md) |
| **Own dice** | Of an answer, that its player rolls real dice for it and enters the faces, in place of the world's generator (see Real dice in docs/engine/randomness.md) |

* **Asking is a tick of the GM's.** The GM asks as a command is run: on what is ticked, on the chosen entity, or from a sheet's `actions`, giving the params, and whether it is secret. On the Timeline, `Asked` records the ask, its params, whether it is secret, and each entity asked. Then for each entity: `AskOpened`, with its question, for an entity of the ask's `for` type whose `require` holds; `AskSkipped`, with its reason, for the rest; or `AskAnswered` at once, for one answered by the rules
* **The Event Log says it**, to whoever can see who is asked, from `question`, as the engine writes "Red's turn.": "The GM asks Red and Sable: Perception check.", and "(Bob is not asked: Bob is asleep)" for one skipped
* **An open ask waits in the world**, kept with the tick (`world.asks`: an asking for each time the GM asks, its open asks, and the results `together` reads), so undo and restart need nothing of their own. It is named by the Timeline entry which opened it, as the asker is told that entry's number
* **Play goes on while it waits.** Actions, turns, Game Time and other asks are not held up by it. Asking the whole party, each player has their own open ask at once. Answered with the computer's dice, each is answered at once. Answered with own dice, each throw stops the tick at a Prompt, and only one tick is stopped at a time, so the next waits until that throw is entered (the page greys it and says so), and the GM cannot ask another until then: "Tamsin's question waits: Roll 1d20 for Religion. Answer it first, as only one question waits at a time." The GM sees every open ask among what waits, and can answer it for the player, or withdraw it
* **Answering is a tick of its own**, the player's, the GM's for them, or the rules', recorded as `AskAnswered`, with who answered and the inputs chosen. The ask then runs once, with `self` the entity, as a command runs for one entity. Its rolls may stop the tick for a Prompt, as any roll may
* **`require` is checked again as it is answered**: an answer it refuses is refused with its reason, and the ask stays open. The inputs are checked as an action's are
* **Its actor is the entity asked.** Its rolls are that entity's, so the roll modifiers and reactions which are the entity's count, and its player is offered reactions on its rolls as on any of its own
* **It costs nothing, takes no time and uses no turn**, as a command does
* **Whoever plays the entity answers**, at the time it is answered: its seat's player, or whoever has possessed it or commands it (see Players and seats in docs/engine/seats.md). A player answers only their own; the GM answers anyone's, recorded as the GM's for them
* **An entity nobody plays is answered by the rules at once**, in the tick it was asked in, with the first option of each input, as the rules answer a reaction for an actor nobody plays. So the GM asks the whole room, goblins and all, in one go. A character the rules play is the same
* **Withdrawn**: the GM can withdraw an open ask, recorded as `AskWithdrawn`. The Event Log says "(The GM no longer asks Bob.)"
* **Undo** undoes ticks, as ever (see Undo)
* **Explain**: an answer is a cause like any other. Each of its rolls and changes links back to the answer, and the answer to the ask. Explain names it, e.g. "Weather it, by Ann", or "Weather it, by the GM for Ann"
* **Rolls a rule makes** are never asked: a rule's roll has no player to ask
* **Several open asks of one asking** may be answered in any order. Rolls draw from the world's generator in the order the answers come, which the Timeline records, so a replay draws the same
* Not built: timeouts and standing answers for open asks, as for Prompts (see Suspension in docs/features/evaluation.md); costs on an ask; revealing a secret roll later (see BACKLOG.md)

## Asks a player may ask for

A player may ask the GM for a roll, as they ask for time, when the ask says `players_may_ask` (see Asks a player may ask for in docs/dsl/asks.md). The engine knows no check: the ask is content's, and what the engine gives is the waiting, the answer and the Timeline.

* **A request is a tick of the player's character** (`AskRequested`, target the character to be asked, with the ask, the values the player chose and a note of at most 300 characters, e.g. who it is about). It is kept in the world (`ask_requests`, oldest first), so undo, restart and replay need nothing of their own, and named by its Timeline entry, which is what the GM approves or refuses it by
* **It is checked as it is made**: the ask must say `players_may_ask`, be for the character's type, take only the params it names, fit its params' types and options, and its `require` must hold with the params as they would be, else it is refused with the reason, in the ask's words. A request the GM already has, the same ask, character and values, is refused. Nothing is asked of anyone until it is approved
* **The GM approves it**, a tick of the GM's (`AskRequestAnswered`, `approved`, with every param it will be asked with, caused by the request), then asks as the GM's own ask does: `Asked`, caused by the approval, and then each part as any ask has (see Asking and answering). The GM may give values over the player's, any param, such as a DC the player is never told, or the skill they asked for: the values given are the params, the player's choices where the GM gives none. The player is then asked, and answers as to any ask, with the computer's dice or their own
* **Or refuses it** (`AskRequestAnswered`, not `approved`, with the reason if the GM gave one, caused by the request), and nothing is asked. Those who can see the character read "(The GM does not ask Wren for Check: Not now.)"
* **An automatic GM approves at once**, in the same call, with the player's choices and the params' defaults for the rest. A request made while a Prompt waits, after the scenario ended, or between sessions ("Between sessions, only downtime.", see Sessions), is refused, and none is offered after the end or between sessions, as an ask is
* **Who may read it**: the GM, every request, and a player those of the character they play or command (`Game::ask_requests`), each with what it asks for in words, "Check (Insight)", the label of the ask and the params the player chose which are not the param's default. The summary says how many (`ask_requests`). The Event Log says "Wren asks the GM for Check (Insight): to read Hssik." to those who can see Wren. `Game::ask_request_offers` lists the asks a player may ask for, with the params they choose
* **A request is not withdrawn by its player**: the GM refuses it. Not built: a player's withdrawing it, and a limit on how many a player may have waiting
* Tested in `crates/charming-rpg-engine/tests/ask_requests.rs` and `crates/charming-rpg-server/tests/asks.rs`

## The GM's own asks

The GM often asks a player to roll something no game declares: a fate die, a d12, read as the GM likes ("how does the stranger take the party?"), or a roll on a random table. The GM's own ask is every game's, not content's: the engine knows no game, and the GM chooses the dice or the table as they ask. The API is in The GM's own asks in docs/API.md, the page in Dice on the GM's screen in PAGE.md.

* **What is asked for**: dice, any the game can roll, in its notation, its declared dice too, e.g. `1d12` or `4d[fate]`, refused before anything is asked if the game cannot roll them; a roll on one of the random tables the GM may roll on, those with a `label` (see Random tables in docs/dsl/tables.md); or a card drawn from a deck the game or scenario declares, an ordered container which names its `discard` (see Decks in docs/dsl/containers.md). `Game::decks` lists those in the world, in entity order, each named by what has it, "Madame Zora's fortune deck", with how many cards it and its discard hold
* **Of whom**: one entity or several, as any ask: each a seat plays waits for its player, and one nobody plays, or which the rules play, is answered by the rules at once (see Asking and answering)
* **A reason**, which the player reads, up to 300 characters, e.g. "Fate: how does the ferryman take you?", is its question, and the Log says it, "The GM asks Red: Fate: how does the ferryman take you?". With none, the question says what is asked for, "Roll 1d12". The player is shown what is asked for too, "Roll 1d12" or "Roll on Fate", and has nothing to choose
* **Who sees what came of it**, the GM's to say: everyone who can see who was asked; the player asked and the GM, whose line is words for those two alone (`Segment::Told`), left out of every other Event Log; or the GM alone, which is asked secretly, so nobody is asked and each is answered at once, by the GM, as a secret ask is (see Secret rolls in docs/engine/visibility.md)
* **The player answers as they answer any ask**, with Roll for me, or their own die, entered as any throw is (see Real dice in docs/engine/randomness.md), the reason being what the throw is for, "Roll 1d12 for Fate: how does the ferryman take you?"
* **A card** is drawn by the server, from the top of the deck, in its own order, as every draw is, onto the discard the deck declares, as a `move`, and a `drawn` entry says so. A deck run out is gathered again from its discard and shuffled first, as a `draw`'s `refill` is; with both empty nothing is drawn, and the Log says "Red finds Madame Zora's fortune deck empty." The Log says the card by its name, "Red draws The Tower from Madame Zora's fortune deck.", to those the ask lets see it, whoever may see the card itself; the card on the discard is seen as the discard's `contents_visible` says, as anything a secret ask changes is, so a deck for secret draws keeps its discard from the players. Who rolled lately gives the card, its name, its `description` and its definition's `image`, for the page to show as a card. A player draws one; no die of their own is thrown for it
* **The roll** is the entity's, with no tags, so no one's roll modifiers count, and it beats nothing. A roll on a table chooses its row by its total, as the GM's own roll on one does, and is recorded with its row. The Event Log says it, "Red rolls 1d12: 7.", "Red rolls 2d6: 3 and 5, 8 in all.", or "Red rolls on Fate: 7. An omen, neither good nor bad.", the row as the table's `said` says it
* **On the Timeline** as any asking is, under a name no game gives an ask, `engine.roll`, `engine.table` or `engine.draw`, with what the GM chose in its values: `dice`, `table`, or `deck` and `container`, then `reason`, and `seen`. So `Asked`, `AskOpened`, `AskAnswered`, the roll and its line explain it from the Timeline alone, and undo, withdrawing and deciding the roll are as for any ask
* **Who rolled lately**: `Game::asked_lately` lists the answers to the GM's own asks, newest first, at most 20, leaving out what was undone, each with who, what was asked, the reason, the total, the row as it is said, the card drawn, who sees it, who answered, the Log's line, and when, its tick and real time. The GM is given every one; a player those whose outcome they may see. The Timeline's index keeps where each answer is, so it reads no more than it lists
* Tested in `crates/charming-rpg-engine/tests/gm_asks.rs` and `crates/charming-rpg-server/tests/asks.rs`

## Together

The block is `together` in Asks in docs/dsl/asks.md. Several asked at once is often one roll of the group's: a fifth edition game's group check succeeds if at least half the group succeed, and in a clocks-and-position game a group action takes the best result.

* **`together` runs once**, when the last open ask of one asking is answered or withdrawn, in that tick, after the answer. It is recorded as `Together` on the Timeline
* **`answers`** has one entry for each entity which answered, in entity order, not the order they were answered in, so a group's result does not depend on who clicked first. One withdrawn, or skipped as it was asked, is not in it
* **It is nobody's**: it has no roll, and what it does is the GM's, as a command's is
* **How many have answered**: the GM is told, for each open ask of an asking with `together`, how many of those still part of it have answered, the rules' answers among them, and one withdrawn not counted, e.g. "1 of 2 answered". A player is not told it
