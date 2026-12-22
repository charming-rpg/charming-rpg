# The Timeline

Part of [How a World Runs](../../ENGINE.md), which lists every section.

The Timeline is the complete, append-only record of a world: every change, every roll, every rejected action and halted tick, each with a link to its cause. Corrections, undo and restarts add entries, and never remove or edit them (see The Timeline is complete in AGENTS.md). Each part of the engine below says what it records; this section is what all entries share.

## Entries

Every entry records its tick, Pass, sequence number in the Pass, real time, actor (the player, the GM, the engine, or the action, rule or watcher), and its cause, the entry which led to it. So any change can be followed back to the action or the passing of time which started it.

It also records, as it is written, which of the seats and what they play were then on another map from its subject, `apart`, and which not, `present`, so what a player's Log tells them does not change as they move (see Visibility in docs/engine/visibility.md).

Entries are recorded for
* Actions submitted, and rejected actions, with the reason (e.g. "Rabbit too far to hit")
* Events emitted by actions, rules and watchers
* Rule and watcher runs, with the rule, its entity and the event or condition which set it off
* State changes: stored attribute values before and after, and moves, from and to
* Halted ticks, when the Pass limit is hit or an error occurs, with the rules involved or the error. Their changes are not committed, but the entry is
* Errors in Derived Attributes and in parts of text
* The world created, with its seed, the game resumed (once for as long as nothing is recorded after it, so a world opened and closed again and again does not grow its Timeline), the scenario ended, and restarts

The Timeline is append-only. Restarting adds a restart entry rather than clearing history.

**What an entry was done for**: each event, rule run and roll also records its `origin`, the entry of the act it was done for, or none (see Origins). It differs from following the causes back where what lasts acts for whoever made it, and in a map's trigger. The entry's text names the act where its causes do not say so already, as the nearest of them which records an origin has another, or none: a status's rule acting for whoever started the status, or a scheduled event for whoever scheduled it, e.g. `#10 t3.p2.1 rule poisoned.sting [Hero] (cause #9) (for #3 Imp's poison) by rule poisoned.sting`. What follows from it does not name it again. A read of an origin says who did what, and the act's entry, e.g. `this.origin = Hero's zap (#5)`.

Messages (action and event messages, reasons, the end of the scenario) are stored as segments (`Segment` in `crates/charming-rpg-engine/src/timeline.rs`, see Log messages in docs/dsl/text-templates.md): literal text, with values fixed at the time; an entity reference, stored as its id and named when the log is read; and a name written into a template, `${x.name}`, stored as the id beside the name as it was, which reads the same for ever, and "Something" to a viewer who cannot see the entity.

**The Event Log** is the part of the Timeline a player wants to read: action and event messages, changes to `logged` attributes (to all, or to those a condition lets, as `visible` does), and the rolls a game logs. The full Timeline, with rule runs, values worked out and before and after values, can be read for debugging (`timeline` in the TTY; see Timeline in docs/API.md). The raw Timeline is the GM's alone.

### Rolls in the Event Log

A game system's `log_rolls` names the kinds of roll, by their roll tags, whose dice the Event Log shows, so a player sees what they rolled and not only what it came to (see The `system` block in DSL.md). Each such roll is a line before what its action says, in words and not in the program's: who rolled, what with, each of the roll's own dice, those kept if any were not, and what was added, with its amount first and in brackets what gave it and its dice, e.g. "Wren rolls with advantage: 12 and 7, 12 kept." (disadvantage likewise; "with advantage" or "with disadvantage" is said where the roll's own flags say it, as keeping the higher of two d20 is advantage in a roll-over game and disadvantage in a roll-under one, and the engine knows no game; with no flag, a GM's asking for one included, the line says which die was kept, "Wren rolls the lower of 2d20: 8 and 6, 6 kept."; other dice which keep some say so, "4d6, keeping the highest 3"; what gave the advantage or disadvantage is named after the dice, as what gave an addition is, "Zombie rolls with disadvantage: 18 and 9, 9 kept, disadvantage (Sapped)." and a status whose last charge the roll spent still names itself there, as its roll modifier does on the Timeline) or "Wren rolls 1d6: 3, + 7 (Sneak Attack, 2d6), 10 in all.". What gave an addition is named as a player knows it, the status or the rule, never by the program's name for a modifier, and not at all where it is the roller's own sheet, such as Initiative's Dexterity, "+ 3" and not "+ 3 (Wren)"; the roll of the turns says what it is for by its label, "Wren rolls with advantage for initiative: 12 and 7, 12 kept, + 3, 15 in all."; Explain keeps the exact notation and names, for the GM. A roll's own named number, a procedure's `bonus` of 5, is said by its amount, "+ 5", not by its name or the program's name for where it was written; the GM's Timeline says kept dice as a player does, "2d20, the higher" for `2d20kh1`, with the exact notation only under Show everything. A reaction named as a thing, not asked, in the Event Log's "(GM answered yes for Hero: Cast Shield)" and on the Timeline, is its `label` without the trailing question mark, "Cast Shield" for "Cast Shield?", where the label can be said by itself, and its key as words where it needs the roll to be said; the prompt stays the question. A secret roll is not shown to a player, and who rolled is named as the viewer may know them. A fifth edition game names its d20 tests and its healing, so a spell's, a potion's or Second Wind's roll is said with what added to it or scaled it. Its attack lines say theirs, "Brannoc attacks Goblin warrior: 14 (d20 11 +3) against AC 12. A hit." (a weapon's, a spell's, a monster's and a monk's strikes alike). Its check and save lines say their own working too, as a game's messages can, "Ilse tries Arcana: 14 (d20 11 +3) against 12, a success." (with two dice, "d20 11 and 5, 11 kept, +3"; Reliable Talent's 10 and Indomitable Might's Strength score say so, "15 (d20 4, counted as 10, +5)" and "25 (d20 11 +9, raised to 25 by Indomitable Might)"), since a bonus added outside the roll is not among the roll's own steps. A game which names no tags shows no rolls, as before. Found by a fifth edition scenario's sessions, where a player could not check a roll from the Log

## The Timeline in memory

A world does not hold its whole Timeline in memory: a year of weekly sessions is a million entries or more, some 300 bytes each held. As a world opens it holds the newest 10,000 entries (`HELD_ENTRIES` in `crates/charming-rpg-engine/src/entries.rs`), and every entry recorded while it is open; a world just made holds all of its own. The rest stay in the file, and are read from it, 1,000 at a time, as a reader asks. On the API server a world closes when no one has used it for a while, so each session opens it again and starts from its newest entries.

* **Entries are numbered from 1**, each one more than the entry before it, so an entry's id says where it is, and one is read from the file by its id
* **What the engine looks up across the whole Timeline is kept beside the entries held**, worked out as the world opens, in the one pass which reads every entry, and kept up as entries are recorded: each status instance's start, what was removed, each undo, restart, session and chapter, the turns ended, who acted when, the changes to each stored attribute of each entity, and the entries and ticks only the GM may know of (see Numbers a player is told in docs/engine/visibility.md). So undo, `rules_did`, who played in a session, Explain and an attribute's history read only the entries they need
* **Readers which go further back read the file**: the Event Log a page at a time, newest or oldest first; a journal, by the entries about its entity and its statuses, newest first, until it has its lines; the Timeline after an entry (`?after=`, see Timeline in docs/API.md); an entry by its id, for Explain, causes and what led to a change; and `Game::timeline()`, the whole Timeline, for transcripts, replays and the TTY's `timeline`. A read which fails gives the error where the reader can; the Event Log and a journal, which cannot, give a line in its place, with the reason for the GM, and "(The Event Log could not be read.)" for a player
* **Nothing else changes**: entries are appended as before, every entry is in the file and can be read and explained, and replays and every reader give what they gave holding the whole Timeline, in the same order. `crates/charming-rpg-engine/tests/held_timeline.rs` opens random walks through every test game again holding 1, 3 and 17 entries, compares every reader, for the GM and each seat, with the world holding all, then plays both on and compares what they store; `the_file_reads_the_entries_asked_for` in `crates/charming-rpg-storage/tests/round_trip.rs` holds SQLite's reads to the Timeline
* Reading the Timeline notes it as read whole, as it did, for Pages kept

`crates/charming-rpg-storage/tests/timeline_speed.rs` measures it, in a release build: a fifth edition scenario's party taking Long Rests, each of 9,779 entries, its rules run each unit, then the world opened as the API server opens it, in a process of its own. Measured on 2026-12-06, before and after, on the same files:

| Long Rests (entries, file) | 1 (9,785, 11 MB) | 10 (97,796, 18 MB) | 50 (488,956, 48 MB) |
| --- | --- | --- | --- |
| Opening | 231 ms -> 206 ms | 322 ms -> 219 ms | 803 ms -> 536 ms |
| Memory after opening | 87 MB -> 88 MB | 112 MB -> 90 MB | 226 MB -> 90 MB |
| The log's newest page, for a player | 53 µs -> 9 µs | 294 µs -> 9 µs | 16.7 ms -> 9 µs |
| The whole Event Log since the restart, for a player | 0.2 ms -> 0.2 ms | 8.5 ms -> 29 ms | 809 ms -> 184 ms |
| A journal, for a player | 0.7 ms -> 7 µs | 65 ms -> 2.5 ms | 7.3 s -> 7.2 ms |
| An attribute's history | 14 µs -> 0.7 µs | 192 µs -> 201 µs | 1.6 ms -> 0.45 ms |
| What the rules did | 16 µs -> 3 µs | 179 µs -> 4 µs | 2.0 ms -> 3 µs |
| Who played this session | 7 µs -> 1 µs | 51 µs -> 1 µs | 1.1 ms -> 1 µs |
| What can be undone | 9 µs -> 12 µs | 6 µs -> 12 µs | 5 µs -> 12 µs |
| The log's first page, for a player | 10 µs -> 16 µs | 7 µs -> 291 µs | 11 µs -> 290 µs |
| The whole Timeline as JSON | 1.8 ms -> 1.0 ms | 11 ms -> 38 ms | 68 ms -> 247 ms |

Memory no longer grows with the Timeline, the 87 MB being the definitions, the world and the program. Opening still reads every entry once, for what is kept beside them, so it grows by about 0.5 seconds for each half a million entries. Reading the oldest entries, or the whole Timeline, reads the file, and costs more than reading them held: a page from the start of the log is 0.3 ms, and the whole Timeline about four times as long as when it was held. A tick reads nothing older than what it holds, so a Short Rest took 0.6 to 0.7 seconds, run each unit, at every size, before and after. The journal and the Event Log since a restart were quadratic, finding each status's start from the beginning for every line.

**The file is not vacuumed as it goes.** SQLite's `auto_vacuum` would give back the pages undo and restarts free as they are freed, but SQLite keeps a page freed and uses it again for what is written next, so the space it frees is bounded: in the world of 50 Long Rests, 0.4 MB of the 47.6 MB were free, of the 7.6 MB of worlds kept for undo, the most it can free, against 37 MB of Timeline, which is append-only and frees nothing. `auto_vacuum` can only be turned on for an existing file by a `VACUUM`, rewriting every world as it is upgraded, and it adds writes to every commit. `charming-rpg backup` copies by `VACUUM INTO`, so a backup has no free pages, and the upgrade to layout 13 vacuums the file once

## Rolls and values

Every random check can be explained from the Timeline alone: the roll, everything it was compared against, and the outcome, without running the game again.

* **Every roll is an entry**: its name and full roll record (its tags, the dice notation, each die with its sides, face and whether it was kept, the steps which made the result, `natural` and `total`; see Rolls as records in docs/dsl/rolls.md), and the generator's state before and after the roll. Its cause is the action, or the call, which made it
* **A roll on a random table** has `table` in its record: the table's name, the key of the row its total chose, the row, and how it is said, worked out as its moment ends, so a roll changed in its moment chooses by its final total (see Random tables in docs/dsl/tables.md). A row which rolls another table makes that roll after it, an entry of its own caused by the first, and the first's record keeps it as `then`, with its own `then` for a third, so Explain says each roll
* **A roll's modifiers** are steps in its record, each with its source: `flag` (e.g. "advantage from shiny_shell on Shiny shell"), `added` (e.g. "-1d20 = -7 from unaware on Rabbit"), and `kept` (which dice were kept). Added dice are recorded as dice with their source, and dropped dice as not kept
* **A roll's outcome** is recorded with what `succeeds` read, e.g. `this.total = 36` and `chance = 40`, as the comparison is in the roll block, not in a `let` value
* **Every `let` value is an entry**, in order: its name, its value, and the values it read (e.g. `chance = 40` from `skill 40`, `item_mod 10`, `difficulty -10`). This is how modifiers, chances and outcomes are recorded, whatever a game calls them: the engine knows nothing of skills, so it records every value an action works out
* **Every effect's `when`** is recorded with the effect, including the effects skipped, so a skipped improvement shows as `when = false`, not as nothing

For example, a throw whose action works out its chance in `let` values:

```
#21 t5.p1.1 action throw target=Rabbit [Uugh] by user
#22 t5.p1.2 roll throw 1d100 = 36 [Uugh] (cause #21) by action throw
#23 t5.p1.3 value skill = 40 (from THROW of Uugh = 40) [Uugh] (cause #21) by action throw
#24 t5.p1.4 value item_mod = 10 (from THROW_MOD of Stone = 10) [Uugh] (cause #21) by action throw
#25 t5.p1.5 value difficulty = -10 (from DISTANCE of Rabbit = "far") [Uugh] (cause #21) by action throw
#26 t5.p1.6 value chance = 40 (from skill = 40, item_mod = 10, difficulty = -10) [Uugh] (cause #21) by action throw
#27 t5.p1.7 value hit = true (from roll throw = 36, chance = 40) [Uugh] (cause #21) by action throw
#28 t5.p1.8 value improves = true (from hit = true, roll throw = 36, skill = 40) [Uugh] (cause #21) by action throw
#29 t5.p1.9 message "Uugh throw Stone at Rabbit: rolled 36, needed 40 or less (Throw 40, Stone 10, distance -10). Bonk!" [Uugh] (cause #21) by action throw
#30 t5.p1.10 condition effect 1 (change) when = true (cause #21) by action throw
#31 t5.p1.11 condition effect 2 (change) when = true (cause #21) by action throw
#32 t5.p1.12 attribute changed LIF 2 -> -1 [Rabbit] (cause #21) by action throw
#33 t5.p1.13 attribute changed THROW 40 -> 40.1 [Uugh] (cause #21) by action throw
```

As modifiers are recorded as values, an author gives each modifier its own `let` value, or its own argument to a procedure, rather than adding them up in one expression, so each is seen apart.

The page and the API say each entry a second way, `Game::entry_words`: as the table says it, with the game's labels for attributes, actions and statuses in place of keys, and no ids, causes or arrows, e.g. "Ettin: Hit Points 31 to 22" and "Ettin: roll hit 1d20 = 21 ...", the dice of a roll as above but for what added to it named by what holds it ("Blessed", not "roll modifier blessed on Blessed"). An entry which changes nothing the table would name, a value worked out, a condition read, a call, a rule run, an event sent, a seed, an attribute set to what it was, a message with no words, has none, and is `quiet`: the GM's Timeline folds it and shows it on asking (see The Timeline in PAGE.md). The record is as it was: only its words are said twice.

What rolls, reactions and Prompts add is in Rolls, reactions and Prompts on the Timeline; dice, in Dice on the Timeline.

## Function and procedure calls

* **A function call**: a value worked out with a function records what the function read, as if written out (e.g. `BONK of Stone = 1`), and the call with its result (e.g. `bonk_of(Stone, "throwable") = 1`)
* **A procedure call** is an entry, with the procedure, its name in the caller if it has one, and its arguments, each with what it was worked out from. It is the cause of the call's values, rolls, results, conditions and effects, and of the calls inside it, so Explain can show "Throw 40 -> 40.1, from skill_check, called by Throw". In the TTY: `call skill_check throw (skill = THROW of Uugh = 40, modifier = 0 from item_mod = 10, difficulty = -10, target = Rabbit, tags = ["throw"])`
* **Results** are recorded as values named `result <name>`, e.g. `result hit = true (from roll check succeeded = true)`. Everything a procedure does is `by procedure <name>`
* **A skipped call**, whose requirement failed in a rule, is recorded with the reason, e.g. `call hurt (who = Hero, amount = 2) skipped: Hero is already down`
* **A call for each** item of a `for_each` is made once for each, in order, as `each`, each its own entry and each with its requirements held on its own: one which fails is skipped, and the others go on. Its results are one, so such a call has no name, and its procedure makes no rolls and gives none
* A roll inside a procedure records everything a roll in an action does: modifiers, kept and dropped dice, additions and outcome

## Who acted

* An entry's `actor` is the character's key, e.g. `uugh`
* **The GM acting for a character is recorded as `GM`**, with the character as the entry's target, so a GM's move can be told from a player's. Restarting is the GM's, and is recorded as `GM`
* **The rules answering for a creature nobody plays** are recorded as `Rules` (see Reactions for creatures nobody plays in docs/engine/turns.md)
* **Nothing about a person is in the world file.** Which user played a character is known only while they hold the seat. This keeps the Timeline append-only and still lets a user be removed, and a copied world file reads well. So the Timeline cannot say which person played a character on a past evening

## Origins

An entry's `cause` is what led to it. Its **origin** is the act it was done for: who acted, what they did, and with what. Content reads it as `trigger.origin`, `instance.origin` and a roll's `origin` (see Origins in docs/dsl/rules.md). The engine knows no game: it does not know what damage is, or who should be credited with it. It knows who acted, and carries it, by these rules and no others:

1. **An act starts one.** An action; a reaction answered yes, with the reactor as actor; a held action as it fires, as its holder's action; a GM's command, one origin with no actor for everything it runs on; an ask's answer, with the one asked as actor, and its `together`, with none; a turn the rules take, by `turns`' `event`, with whose turn it is as actor; and a map's trigger as it fires, with none. Its `id` is the act's entry
2. **Effects carry the origin they run with.** `emit` gives it to its event; `schedule` keeps it until the event is due, in a later tick; `status` gives it to each instance it starts; `create` to what it makes. A procedure runs with its caller's
3. **A rule runs with its event's origin**, and its effects carry it on. So "Uugh!"'s `provoked`, sent by `bonk`, called by Hit, has Hit as its origin
4. **What lasts acts for whoever uses it.** A status's rules and `on_end`, and a zone's triggers and the status it gives, are woken by something. If that is an act by the status's target, or the zone's bearer, or by whatever holds it in a slot or container, at any depth, their effects carry that act: the holder's own acts stay theirs. Otherwise, an act by anyone else or none at all, they carry what made it: the instance's origin, or that of the `create` which made the zone's bearer. A poison stinging as a turn starts is its poisoner's; Fire Shield burning whoever hits the wizard is the wizard's casting
5. **A rule with `becomes`, and a watcher**, run with the act behind the latest change, in the tick, to the entity whose condition became true, as the `BecameTrue` entry is caused by that change; with no act, none. So a change a reaction made in another's action is the reaction's
6. **A reaction** reads what it answers as `trigger.origin`, and its effects carry its own (rule 1). An opportunity attack's damage is the one who struck, not the one who moved
7. **A map's trigger** reads what set it off, e.g. the walker's move, as `trigger.origin`, and its effects carry its own. A dart trap's damage is nobody's
8. **A GM's edit** sets nothing off, so carries nothing. A status the GM starts has no origin

Where nobody acted, there is none: Game Time passing, a turn starting or ending, and the world or a chapter starting, and what follows from them, even where an action asked for the time.

How the engine carries it:

* **Within a tick, it follows the causes.** An entry's origin is found by following its causes back to the nearest act in the tick (`TickRun::origin_of` in `crates/charming-rpg-engine/src/game/origins.rs`), so rules 2, 3, 5 and 6 cost nothing to keep. Where an entry is done for an act its causes do not lead to, by rule 4, a scheduled event, or a map's or zone's trigger firing, the tick pins its origin, and the walk takes a pin first
* **What outlives the tick keeps a copy.** Each scheduled event keeps its origin, and the world keeps one for each status instance and each entity a `create` made, which goes with it. It is copied, never linked, so ending or removing what made something changes nothing it carries. An actor removed since reads as none, and so does an ability forgotten since; the rest reads as it was
* **A roll** has the origin of the act it is made in, worked out once as it is made, whoever rolls it
* **On the Timeline**, each event, rule run and roll records its origin as the run ends, once every pin is known (see Entries). A replay runs the same acts in the same order, so it records the same

Not built:
* A recharge rolled on an event (see Abilities in docs/dsl/abilities.md) has the origin of what woke it, as an ability keeps no origin of what gave it
* A status a zone gives runs its `on_start` before it has the zone's origin, so `on_start` reads the origin its causes lead to
* An effect choosing which origin it carries, the act which woke a status or what made it, where rule 4 is wrong for a game (see Origins: what is left in BACKLOG.md)
