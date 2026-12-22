# Worlds

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A world is one game: a game system and a scenario, loaded from DSL files, played through views. A world can go on after its scenario, into the next chapter (see Chapters).

## Creating a world

* Creating a world reads the game system's and the scenario's `.charmrpg` files (and their tables and text files), checks them, and reports every error, as `charming-rpg check` does. If there are none, it stores the resulting definitions in a new world file, chooses the seed (see Random numbers in docs/engine/randomness.md), and creates the scenario's entities, in the order of their file path, then their position in the file (see Ordering in docs/dsl/language-rules.md)
* The `becomes` condition of each watcher and rule is worked out and recorded as its starting state, so one already true does not fire (see Watchers at world creation in docs/dsl/language-rules.md)
* The Timeline starts with the world's creation and its seed

## Names told apart

Two goblins made from one definition are both "Goblin warrior", so a player choosing which to attack, the Event Log and the Timeline could not tell them apart. The engine tells them apart, in the name every client is given:

* **The second of a name is numbered as it is made**: "Goblin warrior", then "Goblin warrior 2", "Goblin warrior 3". The first keeps its name, so a lone goblin is never "Goblin warrior 1"
* **Only what stands on a map**: an entity whose type has a `token` (see Maps in docs/engine/maps.md). Two coppers in a purse stay "Copper"
* **As it is made**: a world's own entities in their order as it is created, a chapter's as it starts, and anything made in play, by `create` or the GM. The number is stored with the entity, so its name, and what the Timeline says of it, never changes as others come and go
* **No number is given twice**: the world keeps the highest number given to each name, so a goblin made after "Goblin warrior 3" is removed is "Goblin warrior 4". A name is the entity's own as it is made, under any Overlay
* **The same for everyone**, the GM and every player, so a player who meets "Goblin warrior 3" can tell there are others. A name a status gives, such as a disguise, has no number
* **On a map**, a numbered token's short label carries the number, "Gw" and "Gw2". Tokens whose labels, made from their names, would read alike, "Br" for Brannoc and Bramble, or "BA" for Bryn Ashford and "Ba" for a Bandit, which differ only by case, are given the first three letters of their first words, or four, as soon as that tells them apart; the rule reads only the names, so it is the same for every viewer and every time. A label a `token` block gives is never changed
* **Numbers can be hidden** by each person, on the page (see Opening a world in PAGE.md). The summary lists the numbered names of what the viewer can see, each with the name without its number, so a client can take the numbers out of everything it shows, the Log too. One an Overlay renames has no number, so is not listed
* **A prepared encounter's creature may have a `label`**, its name in play in place of its definition's, so the Timeline says it as the creature is made; those of one block are numbered as any two alike are (see The `encounter` block in MVP44.md)
* **The GM can rename anything** (see What can be edited in docs/engine/gm.md). The GM's name replaces the entity's own, number and all, and is never numbered. The page numbers what still shares a name in one place, e.g. two the GM named alike (see The GM's table on the page in PAGE.md)
* **A name's possessive**: a name which ends in `s` takes the apostrophe alone, "Temple guards' turn.", where another has "'s", "Ovin Sallow's turn.", wherever the engine says whose something is, in the Log and the Timeline's words, in a message written with a name followed by `'s` too (`possessive`, `words.rs`, and `render_for`); the page does the same for the names it says (`possessive`, `words.js`)

## Actions which are the same choice

An action is listed once for each choice of its inputs, so a card held twice is two options, and so are attacks on two goblins. The first is one choice made twice over; the second is two. The engine says which is which, so a client can show the first as one, "Play Sprint ×2", and never merges the second:

* **The same choice**: two options of one action, for one actor, with the same label, the same reason it cannot be taken, and the same inputs, but for things the actor holds, inside it at any depth, which nothing tells apart. Each such pair is in the same place, made from one definition, with the same values, name and description, no number, no status on it and nothing inside it
* **Never the same choice**: options whose inputs differ in anything else, such as a creature, a place, or a thing which is not the actor's own, however alike. Two goblins, two offers in a shop, or two things the GM named alike are each a choice of their own
* An option which is the same choice as an earlier one says where in the list that one is, as `same_as`. The list is otherwise unchanged, so a client which shows every option, such as the TTY, can ignore it

## Errors in actions

An error in the game's own rules, found as an action is listed (a `when`, a requirement, a cost or an input which cannot be worked out), lists the action unavailable, with the error and the file and line it is at, "Error: ... (at spells.charmrpg:567:15)", for the GM to report. A player is not shown a file of the server's: `hide_errors_from_player` says "cannot be taken now: the game has an error; tell the GM" in its place, in the API's `actions`, `actions/choices` (`Choosing::for_player`) and the action lists of views and sheets; the GM, acting for anyone, keeps the error. An action whose label cannot be worked out is listed by its name made from its id, "Cast be understood". Not built: a rule's error met as an action is taken is still said with its file and line in the refusal a player is told. **The place is out of the sentence** (decided by the user, 2026-12-19, refining the batch 49 decision above, not reversing it: the GM still has the file and line): the GM reads the sentence plain, "`1d1`: a die has from 2 to 1000 sides, not 1", and the place, as the content has it ("the game system's files, line 433", not the server's path), is in a small fold under it, "For the author", in the dialog of a refused command and in the page's message (`authorplace.js`, which takes it from what the API says of a failure: `unavailable`, `reason`, `error` and `errors`; the engine still writes "(at file:line:column)" at the end of the message, as `charming-rpg check` and the workshop show it); a player has it nowhere. **It is kept whole in two places**: the Timeline's entry of a rejected action, a halted tick or an error in a message, which says it in full to the GM who reads the Timeline, and the server's log, where each distinct failure is one `warn` line of the target `charming::content`, "a rule of the game failed: ... (at file:line:column)", the first time a text is met in the process and every hundredth time after, saying how often ("a rule of the game failed, 200 times now: ..."), so a rule polled every second neither fills the log nor goes quiet in it, which the Grafana stack reads (see Traces, logs and metrics in docs/server/api-server.md; only a server's build has it, the `trace` feature). Tested in `crates/charming-rpg-server/tests/content_log.rs`, built as the server builds the engine, and `web-tests/tests/broken-actions.spec.js`. Not built: the fold in every place the page shows a refusal, only in a command's dialog and the page's message.

An input's `count`, `min` and `max` which read an input chosen after the one which lists the action are not worked out as the list is made (see Several inputs in docs/dsl/actions.md), so such an action is listed and judged as the input is chosen.

## Actions listed by what they cost

An action's `costs` are paid from attributes (see Abilities in docs/dsl/abilities.md). So a client can group the list by what each costs in a turn, the game says it, and the engine knows no game:

* **`costs`**, on each option listed: for each cost the action writes, in the order written, its `attribute`, its `label` (the attribute's, else its name) and its `amount`, and `turn` if the attribute is a budget which fills again as a turn starts (a `refill` on `engine.turn_started`), the place it has among those the game lists. A cost of a slot (`{ at = ..., by = ... }`) gives its `by`
* **A walk which spends a budget**: an action with a `walk` effect which `spends` an attribute of the actor which fills again as a turn starts, e.g. a fifth edition game's Move, which spends its movement left, lists that attribute as a cost, with an `amount` of 0, as the path chosen later says how much. The effect's `when` must hold as it is listed (a fifth edition game's Move spends only in an encounter), and a forced walk, which pays nothing, is no cost. The game writes nothing more, and the engine names no game's budget
* **As it is known when listed**: a cost which reads an input not chosen yet, which fails, or which is nothing, is left out. An option with no cost has none, and the field is left out
* **Another way to pay**: an action with `instead` blocks (see Costs in docs/dsl/abilities.md) lists the costs of the way which would pay it, the first which can: so a hasted creature's Dash which has no action left lists "Hasted action", and `costs` names that budget, with its `turn` if it fills again each turn. Where no way can pay, it lists unavailable, with the words of the action's own `costs`
* **What a client does with it** is its own. The page groups a player's actions under the budget, by `turn`, e.g. a fifth edition game's Actions, Bonus actions, Reactions (see Playing in PAGE.md)

## Actions changed by modifiers

What can be written is in Action modifiers in docs/dsl/actions.md. This is how they are listed and taken.

* **An action as its modifiers change it is an action of its own**: its settings, costs, requirements, effects, label and message are those of the action with each modifier's added, and its `when` holds only where each modifier's `fits` and `when` do. Listing, judging its inputs, taking it and running it then work as for any action, so nothing downstream knows it was changed
* **They are made once**, the first time any is asked for, for every action with `settings` and every set of modifiers, at most one of each group, in the order declared, and kept with the game's other indexes, never stored. So a set given in any order, or twice, is the same action. A game keeps at most 20,000; past that, a set changes nothing
* **Settings are worked out** from `self` and `source`, before the inputs, as `setting`, with every name the game declares and `null` for those the action lacks. A modifier's setting reads the action's as it was, by putting the action's expression where it reads `setting.<name>`
* **Costs**: each is the action's and the modifier's added, at least 0, worked out and judged as any action's costs, so whether the actor can pay is asked of the sum before anything is paid
* **Listing**: with modifiers chosen, only the actions they change are listed, each with them as `with` in its inputs. The modifiers on offer are those of the actor's type, with their `ability` held, which change at least one action listed now; the list works out each one's actions to know
* **Taking**: an action given `with` is found in the list as the modifiers change it, so one which no longer fits, two of a group, or one unknown are refused as "That action is not available."
* **Replay**: `with` is an input on the Timeline, and the action is made again from it, so a replay runs it as it was taken

## Saving and Resuming

* There is no separate save step. Every tick is committed to the world file as it happens, so the world file is always up to date, and quitting at any point loses nothing
* Resuming a world uses only the definitions stored in the world file, never the `.charmrpg` files. Changing the `.charmrpg` files does not affect existing worlds; to play with changed files, create a new world. This holds for everything loaded from the files: functions and procedures, tables and the blocks made from them, the `time` block, an action's `takes` and the scenario's `gm` are all stored with the other definitions
* The world file also stores the world's state: its entities, the random number generator's state, the Game Time, any outstanding request for time, and the Queue of scheduled events (see Time in docs/engine/time.md). So a scheduled event fires on time after quitting and resuming
* Resuming is recorded on the Timeline

## Role of the Database

The engine holds the game world in memory, and runs ticks, recalculation and watchers against that in-memory model. The database does not answer gameplay queries. It
* Stores the definitions loaded from the DSL when the world is created, in one transaction with the file's tables, its layout version and the world's start. A new file stays empty until then, so a crash leaves an empty file, which says "was never finished" as it is opened, never one half made
* Commits each tick as a single transaction, so a tick is either saved completely or not at all. It writes only the entities and values which differ from what the connection last wrote, and the first commit of a connection writes them all; a commit which fails leaves what was known as it was. What a tick does to the worlds kept for undo is in the same transaction: the world before it kept, or those after an undo or a restart forgotten. So are a chapter's start and a change of Content Layers, which forget them all
* Changes the world in memory only once its tick is committed, so a commit which fails leaves the engine and the file as they were. A stretch of time is committed as it ends, its ticks together, or a part at a time on the API server, and the world in memory goes back to how it was as the stretch began, or as its last part left it, if that fails (see Time passing in docs/engine/time.md)
* Appends Timeline entries, in the same transaction as the tick they belong to. Rejected actions and halted ticks are recorded in a transaction of their own, as there is no tick to commit
* Loads a game world back into memory when it is resumed, its definitions, its world and the newest entries of its Timeline, and reads older entries as they are asked for (see The Timeline in memory in docs/engine/timeline.md), after SQLite's `quick_check` finds the file whole: one which is damaged is not opened, and nothing is written to it, saying "is damaged ... Restore it from a backup" (see Backing up in docs/server/stack.md)
* Holds the world file alone while it is open, by the system's lock on the file beside it, `<world file>-lock`, as SQLite names its journal, so a second program, such as `charming-rpg play` on a world a server has open, or another server, is refused with "is open in another program", and writes nothing over the first. Opening waits a second for the lock, as one world's worker closes and the next opens it. The lock goes as the world closes, or as its process ends however it ends; its file is left, as removing it could let two hold it. The lock is not SQLite's own, so a program reading the file with SQLite alone, such as `sqlite3`, is not stopped, and on Windows the lock does not stop SQLite's reads and writes
* Records its own schema version, in SQLite's `user_version` (see Old worlds)
* Keeps SQLite's rollback journal, not WAL. WAL was measured 30% faster storing a tick on a disc, and not taken: its `-wal` and `-shm` files beside a world would reach copying, removing and opening one, and backups, which rely on a world being one file

## Storage Design

A world is one SQLite file, so a game can be copied or backed up as a single file: while it is open, by `charming-rpg backup`, as a copy of a file being written can be torn (see Backing up in docs/server/stack.md). The design is hybrid: what the engine relies on is a real column, and anything a game system defines is JSON, so adding an attribute in the DSL needs no database migration.

| Table | Contents |
|---|---|
| `definition_sets` | hash, data: a set of definitions (everything loaded from the game files, the source texts included) as one JSON document, compressed with DEFLATE. The hash is the lower case hex SHA-256 of the uncompressed JSON, so a set is kept once, however often it is used. A fifth edition game's come to 23 MB of JSON, and to about 1.6 MB kept |
| `entities` | id, key (its name in the scenario), type, definition, location_id, location_holder (the slot or container of the location it is in), owner, attributes JSON, text (its name and description templates) |
| `timeline` | id, tick, pass, sequence, real time, kind, actor, cause (the id of the entry which led to this one), target entity, payload JSON (e.g. before and after values, and messages and reasons as segments). Append-only |
| `world` | the world's settings and state, by key, e.g. the current tick, the scenario, whether it has ended. Its key `definitions` is the hash of the set in use; a chapter's, and a change of house rules, keep the hash of the set they replaced, as `definitions.<chapter>` and `definitions.<chapter>.before.<tick>`, never a copy |

* Derived Attributes are not stored; they are worked out when read (see Recalculation in docs/engine/ticks.md)
* Recursive queries over `location_id` can walk the location tree, e.g. for debugging
* Other tables keep what is not part of the game state: `kept`, the world before each of the last few ticks, for undo (see Undo in docs/engine/gm.md); `layouts`, each member's layout of the page's windows (see The GM's table on the page in PAGE.md); `title`, the name its GM gave the world (see A world's name in SERVER.md); and `assets` and `tiles`, pictures for map layers (see SERVER.md). None of them is on the Timeline, as nothing in a game reads them
* The engine reaches storage only through a small storage interface (load the world, commit a tick, append Timeline entries, and read entries back: each in turn, a range of them by id, or the newest before an entry about some entities or of a kind), so it does not depend on SQLite. The interface is kept free of SQLite's own behaviour, so another store, such as PostgreSQL, can be added beside it. An in-memory store is used by tests

## Old worlds

* **A world of an older layout is upgraded as it opens**, from layout 9 on. The layout version of a world file (`SCHEMA_VERSION` in `crates/charming-rpg-storage/src/lib.rs`, kept in SQLite's `user_version`) rises when what is stored changes, with a step in `crates/charming-rpg-storage/src/upgrade.rs` from the version before, which writes in what that version added. As a world of an older layout opens, after SQLite finds it whole, each step from its version runs in turn, and the new version is written, in one transaction, so a file is upgraded whole or not at all; then it opens as any other. An upgrade changes nothing a game reads, so it is not on the Timeline. What each step does:
  * **9 to 10**: a world keeps the library character in each seat, which 9 did not, so none is known. The API server then seats the one the users' store has in a seat again from its library, as 9 did after an undo, and what the character gained in the world since it was seated is lost (see Leaving a world in docs/engine/statuses.md)
  * **10 to 11**: a recipe's `make` may have a name, and none had: nothing is written
  * **11 to 12**: a barrier as a fog group last saw it says whether it was locked, and is written as not, in the world and each world kept for undo, as no door was drawn locked before
  * **12 to 13**: the definitions are kept compressed, once each, in `definition_sets` (see Role of the Database), in place of a row for each item in `definitions`. The rows are read as 12 read them, each effect's status made one value as 14 to 15 makes it, as they are read as today's definitions, and written as a set, the key `definitions` names it, and each whole copy a chapter or a change of house rules kept in `world` becomes the hash of its set, so a copy which is the same as another is kept once. The old table is dropped, and, as the transaction commits, the file is vacuumed, so the space is given back. A world file stays whole on its own: `charming-rpg play`, `charming-rpg backup` and a world copied to another server need nothing else
  * **13 to 14**: a scenario may say its content notes (see Content notes in docs/dsl/scenarios.md), and none did: nothing is written
  * **14 to 15**: the status a `status` or `end_status` effect starts or ends is a name or an expression which gives it, kept as one value, `{"Named": name}` or `{"Given": expression}`, where 14 kept `status`, empty if an expression gave it, beside `status_from`. Each set of definitions is read, its effects changed, and kept again under its new hash, as the keys of `world` which name sets are written again
  * **15 to 16**: an `on_edit` line may be `"raise"` (see Editing a character in docs/dsl/choice-processes.md), and none was: nothing is written
  * **16 to 17**: an attribute's `logged` may be a condition, who is told its changes (see Entity types and attributes in docs/dsl/entity-types.md), kept as `logged_to` beside it, and none was: nothing is written
  * **17 to 18**: a game system's `time` block may name `larger` units (see Time in docs/dsl/time.md), and none did: nothing is written
  * **18 to 19**: a command may be offered for the whole party, `party` (see Commands in docs/dsl/commands.md), and none was: it is left out when false, so nothing is written
  * **21 to 22**: a map may have sites, a fog group what it has found of them, a world who came in by which, and a walk companions (see Sites in docs/dsl/maps.md), and none had: each is left out when empty, so nothing is written
  * **22 to 23**: a path input may say what its cost `counts` (see Inputs from a client in docs/dsl/actions.md), and none did: it is left out when it does not say, so nothing is written
  * **23 to 24**: a table may be a random table, with `dice`, `label` and `said`, and a roll may roll on one, `table`, recording the row it chose (see Random tables in docs/dsl/tables.md), and none did: each is left out when it has none, so nothing is written
  * **24 to 25**: an encounter's creature may have a `count`, and the GM's start of one the GM's `counts` of its creatures (see The `encounter` block in MVP44.md), and none did: each is left out when it has none, so nothing is written
  * **25 to 26**: a table's column may be of type `encounter`, a table of wandering creatures (see Random tables in docs/dsl/tables.md), and none was, so nothing is written
  * **26 to 27**: a slot, a container and a view may have a `label` (see Entity Types in DSL.md), and none had: each is left out when it has none, so nothing is written
  * **27 to 28**: a scenario may say the least age it suits, `min_age` (see Content notes in docs/dsl/scenarios.md, and Age in MVP62.md), and none did: it is left out when it does not say, so nothing is written
  * **28 to 29**: a game system may say what it is for, `kind` (see What a game system is for in DSL.md), and none did: it is left out for a game, so nothing is written
  * **29 to 30**: an attribute may say what a cost of it says when it cannot be paid, `unpaid` (see Costs in docs/dsl/abilities.md); an attribute's `refill` may name `recovery` and `by`, and an event may say `on` (see An event heard as several in docs/dsl/events.md); and none did: each is left out when it does not say, so nothing is written
  * **30 to 31**: a `text` step may take several lines, `multiline` (see Choice processes in docs/dsl/choice-processes.md), and none did: it is left out when false, so nothing is written
  * **31 to 32**: a message may hold words for the GM alone, `for_gm` (see Log messages in docs/dsl/text-templates.md), and none did: none is written, so nothing changes
  * **33 to 34**: a command's number may be shared between those it runs on, `share` (see Commands in docs/dsl/commands.md), and none was: it is left out when false, so nothing is written
  * **34 to 35**: a `roll` may have a `label`, what a player reads it as (see A roll's label in DSL.md), and none had: it is left out when empty, so nothing is written
  * **35 to 36**: an entity type may give attributes it inherits defaults of its own, `defaults` (see Defaults of a type's own in docs/dsl/entity-types.md), and none did: they are left out when empty, so nothing is written
  * **36 to 37**: a game may say how the workshop's Editor lists its kinds, `workshops` (see The workshop block in docs/dsl/workshop.md), and none did: they are left out when empty, so nothing is written
  * **37 to 38**: a workshop's kind may hold kinds within it, `kinds`, each with what it `narrows` by (see The workshop block in docs/dsl/workshop.md), and none did: they are left out when empty, so nothing is written
  * **38 to 39**: a world has a name, which its GM chooses, in a table of its own, `title` (see A world's name in SERVER.md), and none had: each is named for its scenario, as a world made with no name is. A world whose definitions cannot be read there is left with none, and shows its id
  * **39 to 40**: an `area` input may `ask` a question of who it catches before it is taken (see Inputs from a client in docs/dsl/actions.md), and none did: it is left out when it says nothing, so nothing is written
  * **40 to 41**: a message may hold words for the GM and one player alone, `Segment::Told`, and a container may name its `discard` (see The GM's own asks, and Decks in docs/dsl/containers.md), and none did: neither is written
  * **41 to 42**: a scenario may say which scenario and endings it `follows`, a world which ending its chapter follows from, `previous_ending`, and a chapter's `ChapterStarted` the ending it follows and the one reached (see Endings in docs/dsl/scenarios.md), and none did: each is left out when there is none, so nothing is written
  * **42 to 43**: a world keeps its own seats, `seats` (see Seats in docs/engine/seats.md), which were the scenario's: they are written as the scenario's, by their keys, in its order, in the world, its chapter's start and each world kept for undo
  * **43 to 44**: a type may be the party's store, `party_store`, and a command may say `help`, `note` and `party_at` (see Commands in docs/dsl/commands.md); none did, and each is left out when it says nothing, so the step changes nothing
  * **44 to 45**: a world keeps the prepared encounters which made up the fight which ended last, `last_encounter`, and the running fight those which began it, `prepared`, each with what was left out and how many of each creature came (see Commands in docs/dsl/commands.md); none did, and each is left out when there is none, so the step changes nothing
  * **45 to 46**: a request for time keeps each request it is made of, `asks`, and a scheduled event the `key` it is cancelled by (see `unschedule` in docs/dsl/effects.md); none did, and each is left out when there is none, so the step changes nothing: a request stored without its asks is read as the one request it says
  * **46 to 47**: a session's attendance says which GMs ran it, `ran`, as does the `session started` entry, and a session played away is kept as one (see Attendance in docs/engine/seats.md); none did, and each is left out when there is none, so the step changes nothing
  * **47 to 48**: an ending's `read_aloud`, `notes` and `rewards` and an encounter's `read_aloud`, `notes` and `treasure` are templates, an expression each, where they were text (see Words read as they are shown in docs/dsl/text-templates.md); each is kept as the text it was, in the world's definitions and every copy a chapter or change kept
  * **48 to 49**: a choice step may be a `forget` step (see Choice processes in docs/dsl/choice-processes.md), kept as `forget` on the step; none was, and it is left out when false, so the step changes nothing
  * **49 to 50**: an attribute and a column may be `folded`, and a column may be its row's own key by default, `own_key` (see DSL.md); none was, and each is left out when false, so nothing changes
  * **53 to 54**: a column may say `not_copied`, that a copy of its row leaves it empty (see DSL.md); none did, and it is left out when false, so nothing changes
  * **54 to 55**: a command may say `when`, whether it is offered on an entity (see Commands in docs/dsl/commands.md); none did, and it is left out when none is said, so nothing changes
  * **55 to 56**: a Timeline entry says which of the seats and what they play were on another map from its subject as it was recorded, `apart`, and which were there, `present` (see Visibility in docs/engine/visibility.md), each in a column of the `timeline` table; the step adds the column, empty, and an entry with none is read by where its subject and the viewer are now. A new entry costs the ids of the seats and what they play, a few bytes each, about 15 for a party of four
  * **56 to 57**: a prepared encounter may have `rewards` and `effect`s, a world keeps the encounters whose treasure the GM gave, `treasure_given`, and the Timeline has a `treasure asked` entry (see An encounter's treasure in docs/dsl/content-layers.md); none did, and each is left out when there is none, so the step changes nothing
  * **57 to 58**: an ask may say `players_may_ask`, the params a player may choose as they ask the GM for it, and a world keeps the requests players have made and the GM has not answered, `ask_requests` (see Asks a player may ask for in docs/dsl/asks.md); none did, and each is left out when empty, so the step changes nothing
  * **58 to 59**: an action may have `instead` blocks, other ways to pay for it (see Costs in docs/dsl/abilities.md), and an action or an ability may say `announces`, with the effect `stop_act` (see Stopping an act in docs/dsl/rolls.md); none did, and each is left out when not used, so the step changes nothing
  * **59 to 60**: a reaction may say `announces` and its `source` (see Reactions in docs/dsl/rolls.md); none did, and each is left out when not used, so the step changes nothing
  * **60 to 61**: a step of making a character may be of kind `picture` (see A `picture` step in DSL.md); none was, so the step changes nothing; and an edit kept on a seat may say what it readies, `readied` (see Advancement in docs/engine/characters.md), which none did, so an older world loads as it was
  * **61 to 62**: a roll modifier may `maximise` the dice of a roll (see A roll's dice maximised in docs/dsl/rolls.md), a status may declare `param`s which the effect starting it gives, with `params` in the effect (see A status's own params in docs/dsl/statuses.md), and a die in a roll's record may say `maximised_from`; none did, and each is left out when not used, so the step changes nothing. An instance keeps its params among what it started with, in the `stored` of its entity, so no world file holds a new field
  * **66 to 67**: an entity type may be a `companion`, a `choose` step may make companions and a `roll` step may be `on` one (see Companions in docs/dsl/choice-processes.md); none was, and each is left out when not so, so the step changes nothing
  * **67 to 68**: a status may `pin` its target where it is, and be carried by an item (`carried_by`, `carried_in`), and a move on the Timeline says it was `forced` (see Held in place in docs/dsl/statuses.md); none did, and each is left out when empty: nothing is written
  * **68 to 69**: a `roll` step may name `also` attributes and keep its totals `in_order` (see Choice processes in docs/dsl/choice-processes.md); none did, and each is left out when empty or false: nothing is written
  * **69 to 70**: a command may run on `one` entity alone, which the GM names (see Commands in docs/dsl/commands.md); none did, and it is left out when false: nothing is written
  * **70 to 71**: a parameter of a command, ask, event or offered procedure may have an `option_label` (see Asks in docs/dsl/asks.md); none did, and it is left out when absent: nothing is written
  * **71 to 72**: a game's `space` may declare `larger` units of distance (see Maps in docs/dsl/maps.md); none did, and it is left out when empty: nothing is written
  * **73 to 74**: a `token` may say its `height` (see Height in docs/engine/maps.md); none did, and it is left out when absent: nothing is written
  * **74 to 75**: a random table may say `rolled_by`, the command its roll runs (see Random tables in docs/dsl/tables.md); none did, and it is left out when absent: nothing is written
  * **75 to 76**: a scenario may give a `choose` step `character_rule`s and say its `starting_level` (see Characters fitting a scenario in docs/dsl/scenarios.md); none did, and each is left out when empty or none: nothing is written
  * **76 to 77**: an action may say `in_sight` (see Actions in docs/dsl/actions.md); none did, and it is left out when absent, so a world of layout 76 opens as it is
  * **77 to 78**: a `reaction` may be `required`, its Prompt not to be answered no (see Required reactions in docs/dsl/rolls.md), and none was: it is left out when false, so nothing is written
  * **78 to 79**: a sheet's `track` may say `bands` (see Tracks in docs/dsl/sheets.md), a `map` its `free_move` (see docs/dsl/maps.md), and an effect may be `remind` (see docs/dsl/effects.md); none did, and each is left out when false or absent, so nothing is written. A sheet's `page` may say `visible`, a field it always had, which content now uses and which is left out when absent, so no world file of layout 78 differs from layout 79 in what it holds
  * **79 to 80**: a `status` or `create` may be kept up only where a condition holds (see Sustaining in docs/dsl/statuses.md), and an action keeps which of its `let` values its inputs and costs read (see docs/dsl/actions.md); none did, so nothing is changed
* **A world older than layout 9, or newer than this Charming**, is refused, with "made by a different version of Charming". The API server answers a request to such a world with `409`, naming the world and not its file. There are no aliases. Back up before upgrading a server (see Backing up in docs/server/stack.md), as a world once upgraded is not opened by the Charming before
* **Each step is tested from a world as that layout kept it** (`crates/charming-rpg-storage/tests/old_worlds.rs`): a world of each older layout, its definitions and statuses written back as that layout wrote them, opens and plays on. A step which reads the definitions reads them as today's types, so a later change to their shape is made in it too, or such a world cannot open: from 1 December 2026 a world of layout 9 to 12 could not, until its statuses were made one value as it was read
* **The version is guarded by a test.** `crates/charming-rpg-storage/tests/layout.rs` plays every game system and scenario in `content/`, `web-tests/content/` and a game system published apart, takes the shape of everything stored (the definitions, the world and the Timeline's entries, with a map's keys, which are data, left out), and compares it with `crates/charming-rpg-storage/tests/layout/v<version>.txt`. A change to what is stored without a new `SCHEMA_VERSION` fails it, naming the paths added and removed. After raising the version, `CHARMING_WRITE_LAYOUT=1 cargo test -p charming-rpg-storage --test layout` writes the new file (see Changing what a world file stores in docs/DEVELOPERS.md). It sees only what the content uses, but for fields left out when empty which it is given on purpose (`held_from`, `due`, an origin's `source`), so a change to those is caught however content shifts
* A world file must have every value, and says which it lacks. `#[serde(default)]` stays only where a value is left out when written, as with `skip_serializing_if`, or where the module does not read it. `Decimal` still reads a bare whole number, as a client may send one

## Ending the scenario

* The tick in which `end_scenario` runs completes normally: the scenario ends once the rest of the tick is done. After it, no actions are accepted but those which say `after_end` (see Endings in docs/dsl/scenarios.md), and any request for time is cancelled (see Time in docs/engine/time.md)
* **Endings**: a scenario's `ending` blocks are the ways it can end (see Endings in docs/dsl/scenarios.md). A rule ends with one by `end_scenario`'s `ending`; the GM ends with any of them, or with none, whatever their `likely` says, in a tick of its own (`Game::end_scenario`), refused once it has ended. Its label is said, then its read-aloud, then its effects run, the rewards, each caused by `ending <name>`, then `ScenarioEnded`. An effect which fails halts the tick, and it has not ended. The world keeps the ending reached, and the summary gives it, `ending`, with its label, read-aloud and rewards, never its notes
* **Rewards chosen**: `charming_rpg_dsl::chosen::Reward` is one of the game's procedures offered by its `label` (see Procedures offered as rewards in docs/dsl/procedures.md), its values and whom it is given to, each character in a seat or one entity by key. `Reward::effects` builds the `EffectDef` the loader reads from the block `Reward::hcl` writes, `Reward::of` reads the rewards back from an ending's effects, or says why it could not have been made so, and `ending_hcl` writes a whole `ending` block, in the order and layout `charming-rpg fmt` leaves it. workshop.wasm gives the page `ending`, which writes the block, and `{"edit": "set_block"}` puts a block whole in a file, in place of the one at `at` or after the others (see The text and the structure in MVP44.md). Tested in `crates/charming-rpg-dsl/tests/rewards.rs`, and against a fifth edition scenario's endings in a test of its own repository
* **Its words are worked out as they are shown**: `Game::endings` and `Game::prepared` work an ending's `read_aloud`, `notes` and `rewards` and an encounter's `read_aloud`, `notes` and `treasure` out each time, with no `self`, so a renamed character is named as it is now, and the ending's own Log lines (`read_aloud`, then "Rewards: ...") as it ends, named as any message names an entity. A part which fails reads `ERROR`, with an error entry on the Timeline after the line, and `problems` in the offer (see Words read as they are shown in docs/dsl/text-templates.md)
* **On the Timeline**: the GM's end is an `end asked` entry, `ending sesk_freed` or `with no ending`, which causes what follows
* **The next chapter**: as one starts, the ending reached becomes the last chapter's, `World::previous_ending`, which the new scenario reads as `previous_ending()`, and the new chapter has not ended, so its summary has no `ending` until it ends itself. `Game::start_scenario` follows the ending reached; `Game::start_scenario_following` follows the one the GM chose, or none, refused for an ending neither the old scenario has nor the new one `follows`. The chapter's report says the ending reached, `reached`, the endings it may follow, `endings`, and the one it follows, `follows`, and its `ChapterStarted` entry keeps the one it follows and the one reached, so `previous_ending()` is explained from the Timeline. A restart of the chapter keeps what it follows, as it goes back to where the chapter began (tested in `crates/charming-rpg-engine/tests/endings.rs`)
* The TTY then offers only `restart` and `quit`, besides the commands which only read

## Chapters

A world outlasts its scenario. The GM starts another scenario of the same game system in the same world, and everything which was there is still there: Uugh's Throw of 40.1, the Stone in hand, the Rabbit which got away. Each scenario played in a world is a **chapter**, numbered from 1, so a world which never starts a second plays as it always did. The engine knows no game: what a chapter's story is, and what a character keeps, stay in the content. A scenario used as a chapter is an ordinary scenario, played alone as well, and `charming-rpg check` treats it as one. A campaign is one world with scenarios added, not separate worlds with characters moving between them; the library is for characters moving between campaigns (see Library characters in seats in docs/engine/characters.md).

### Starting the next chapter

* The GM chooses a scenario for the same game system, or the world's creator does, as a world with an automatic GM may have no GM (see Who is who in a world in docs/server/roles.md). It can be done at any time, unless a Prompt or a request for time is waiting, as a stopped tick relies on the definitions it began with. If the scenario has not ended, it is ended first, with no ending unless the GM names one it follows, and the Timeline says the GM ended it, as a group often abandons a story and nothing else lets the GM end one
* The world's definitions are replaced by those of the new scenario and the game system as they are now. The old scenario's rules, actions and views stop applying. The chapter's number is in the summary
* **A game system older than the one the world uses is refused**: "This world uses Uugh! 0.2.0, and the server has 0.1.0."
* **Nothing is half done**: starting is one transaction in `Storage::start_chapter`, which replaces the definitions, writes the world and appends the entries together, so a failed start leaves the world as it was

### What carries over

Everything in the world stays, and the scenario adds to it. A scenario needs no new syntax.

* **An entity whose key the world already has is that entity.** The scenario's values for it are ignored, and the world's are kept. So `entity "uugh"` gives a new world its Uugh, and gives a continuing world the one which has been playing. The scenario of a campaign's chapter declares the characters and places it expects, with starting values, which make it playable alone and are ignored when it continues a world
* **A new key is a new entity**, built as usual, with an id after the world's highest. Ids of existing entities never change
* **Anything the scenario does not mention stays**, where it is. The GM can see it, and can move or remove it (see GM edits in docs/engine/gm.md). Nobody's rules refer to it, as a scenario can only name what it declares
* **Seats**: the world's seats the new scenario names are kept, and a seat the world has which it did not name, such as one added in play, goes after them (see A seat added in play in docs/engine/seats.md). A carried character which is a seat there is placed at the scenario's `location`, and carries what it holds; other carried entities stay where they are. Whoever holds a seat keeps it. A seat which has gone is freed, and its holder told, once the chapter has started
* **Companions** of a seat which moves go with it, whether a chapter moves it or a move of any kind takes it to another map (a rule, a site, the GM's Move or Bring everyone here: those of its companions which stood on the map it left), to the nearest free cell to it, keeping their values and what they hold (see Companions in docs/engine/characters.md). One which is no companion, a creature a seat commands, stays where it is, as other carried entities do
* **Content Layers**: the layers under the scenario go on into the next chapter, loaded over the new scenario, and those over it as the GM keeps them (see Content Layers in docs/dsl/content-layers.md)
* **Game Time carries on counting**, and `time.now` is not set back to 0. A world has one calendar, however many scenarios it has held, and events scheduled before the chapter still fall due. The random generator carries on from where it was, so a seeded campaign gives the same rolls for the same choices across chapters
* **What does not carry over**: `ended`, as the new chapter has not ended; an Encounter and its turns, which end with the chapter; each `becomes`, which is worked out afresh from the new rules, as for a new world, so nothing fires because a chapter started; and a scheduled event whose event no longer exists, which is dropped and the Timeline says so. Other scheduled events still happen
* **What a key means across chapters is the author's convention**, as what carries over is found by key and not declared. A different place with the same name as an earlier one gets past `charming-rpg check --after`, which can only warn of a key whose type, definition or name changed. `docs/SCENARIO_DESIGN.md` says how to choose keys. A value naming an entity which has gone is possible, as ids are never reused but a carried attribute can name something removed in an earlier chapter

### When definitions have changed

The new definitions may be newer than what the world's entities were made with. Each entity is matched against them:

| What changed | What happens |
|---|---|
| A new attribute | Takes its default, as a new entity would |
| An attribute has gone | Its value is dropped, and the Timeline records what it was |
| An attribute's value no longer fits its type | The chapter cannot start |
| A key is now a different type in the scenario | The chapter cannot start |
| The entity's type has gone | The chapter cannot start |
| Its `definition` has gone | The old definition is kept, as a scenario's custom item must still be that item |

A rename looks like one attribute going and another arriving. The check shows it, and the GM puts it right with an edit. Migrations written in the language are not built (see What MVP 8 left in BACKLOG.md).

A custom item keeps its `definition` into the next chapter, and nothing else written for it: its rules, watchers, roll modifiers, reactions and actions end with the scenario, and the check lists every one. What is meant to last belongs in the game system, or in a Content Layer under the scenario (see Content Layers in docs/dsl/content-layers.md). A status the new definitions lack ends first, as a tick with its `on_end`, while the old definitions are there to run it (see Leaving a world in docs/engine/statuses.md). The definitions of earlier chapters are kept, so old Timeline entries can still be explained.

### As a chapter begins

Starting values are ignored for what carries over, so a chapter changes what it carries with rules on `engine.chapter_started` (see The engine's events in docs/dsl/naming.md). Next Morning puts everyone to sleep and asks for the night:

```hcl
rule "night_comes" {
  on = engine.chapter_started

  message = "Night come. Everyone sleep."

  effect "request_time" {
    amount = 8
    reason = "The night"
  }
}
```

* It runs once, in a tick of its own, after the chapter has started, with no target, and is held by the Pass limit like any other tick. Played alone, as chapter 1, a scenario does not send it
* **An automatic GM runs it at once**, and answers any request for time it makes as usual. **With `gm = manual` it waits**, and play can go on, until the GM runs it (`Game::run_chapter_event`, `Game::chapter_event_waiting`), so the GM can set the scene first. Any time it asks for is then a request like any other, so the GM can still hold the night. Starting another chapter first replaces what was waiting. A scenario with no such rules leaves the GM nothing to do
* If it halts, the chapter has still started. Nothing the rules did is kept, and the GM can run it again
* A restart goes back to before it ran, so an automatic GM runs it again and a human GM chooses again

### Checking first

The GM asks what would happen, and nothing changes (`Game::check_scenario`): what carries over, what is new, what is left unmentioned, every value dropped or added, every seat freed, every scheduled event dropped, and anything stopping the chapter from starting, with what to do about it. All of it is reported, not only the first problem, as `charming-rpg check` does. `Game::start_scenario` acts on the same plan, so what the GM reads is what happens (see Start the next chapter in docs/API.md for the report).

**Checking while writing**: `charming-rpg check --after <earlier scenario> <game system> <scenario>` checks a scenario as a chapter following another, for its author, with no world, both against that one game system (`charming_rpg_dsl::chapters`):

* The same key with a different definition or name is a warning, as the two may not be the same thing: "`cave` is a place named Cave in morning_bonk, and a place named Ice Cave here", with "if this is a different place, give it a new key". A different name can be meant, so it does not fail the check unless `--warnings-as-errors` is given, for an author's own tests (see Load-time Checks in docs/dsl/load-time-checks.md)
* The same key with a different type is an error, as the chapter could not start
* Names are compared as written, so a name worked out by an expression is the same only if the expression is

### On the Timeline

Starting a chapter is one tick, recorded as the GM's (as `auto GM` for the chapter's event), and each of these is an entry caused by the first: `ChapterStarted`, with the chapter's number, the scenario's and game system's versions, and the ending it follows (see Ending the scenario); `ScenarioEnded`, if it had not ended; and each entity created, each attribute dropped or added, each entity moved, each scheduled event dropped, and the turns ending. The `ChapterStarted` entry comes before `ScenarioEnded`, so that everything has one cause. `engine.chapter_started` is a tick of its own, which begins with a `ChapterEvent` entry caused by `ChapterStarted`.

### Where a chapter is stored

The `world` table keeps `chapter`, `chapter_start` (the `World` as the chapter began) and `definitions.<chapter>` for each chapter which has ended, as above (see Storage Design). Chapter 1's `chapter_start` is never written, as the world is complete as it stands. `build_world` is shared by a new world and a new chapter, with attributes worked out once all entities exist. A custom item's kept definition has no place in a file, as its file belongs to an earlier chapter, so an expression inside it may point at a line of the wrong file in an error message. A signed-in creator of a world with an automatic GM is a player: if it goes on with a `gm = manual` scenario they can run its start, but only someone with the GM's role can answer its requests for time.

## Restarting

* Restarting puts the entities back as the definitions stored in the world file make them, or, in a chapter after the first, as that chapter began (`chapter_start`, see Chapters), so a campaign's gains are not lost, and chapter 1 restarts as it always has. A character's gains from the chapter being restarted are lost, and gains from earlier chapters are not. A chosen seed gives the same rolls again, otherwise there is new luck. The tick count starts again from 0, and Game Time goes back to 0, or to where the chapter began
* Statuses, swaps and possessions are reset with everything else. The GM's mode and who the rules play are kept (see The GM's mode in docs/engine/gm.md)
* The Timeline is kept, with a restart entry. Nothing is removed from it
* The seed: see Random numbers in docs/engine/randomness.md
* The Event Log can be read whole, or only since the latest restart, which is what the log panel shows
* **A world restarted plays its scenario again**, and can end another way than it did

## The engine's API

The engine is a Rust library (`charming-rpg-engine`), driven in-process by the TTY, the API server and the tests. Its core calls:
* Create a world from a game system directory and a scenario directory, and resume a world from its file
* Build a view model, by the view's name and, for a view with `subject_type`, its subject entity
* List the actions available: each option has the action's name, its chosen inputs (e.g. `target` = the Rabbit's entity id), its label, and whether it is available, with the reason if not
* Submit an action, as its name and inputs, e.g. `submit("throw", { target: <entity id> })`. The result is accepted (with the tick number) or rejected (with the reason)
* Restart the scenario
* Read the Event Log and the full Timeline
* `words_match` and `Game::find_nearby`, so every front end matches typed names as the TTY does (see The terminal in docs/server/terminal.md)

Each of these has a form for one character, for several players (see Acting in docs/engine/seats.md). A front end builds its view models again after each action. The API server tells its clients of changes (see Updates in docs/API.md).
