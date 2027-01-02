# A review of the features

A check, on 2026-12-06, of what FEATURES.md describes against what is built, and of what is built against what GMs find in other virtual tabletops. docs/REVIEW_GM.md and docs/REVIEW_GM_NEEDS.md, of 2026-11-09, did this for the GM's side; much they found missing has been built since, so this takes up what they leave.

## How it was done

* **What FEATURES.md describes**: each section read against the reference documents' "Not built" lines (DSL.md, ENGINE.md, PAGE.md, SERVER.md), the MVP documents in progress, and BACKLOG.md
* **What is built**: from those documents, and the page's code where a document seemed out of date (a token's portrait, in `mapdraw.js`)
* **Other tools**: REVIEW_GM.md's survey of what GMs say of virtual tabletops stands, and is not done again. To it is added what those tools are known to offer, such as compendiums, calendars and drawn dice. That part is from what the tools offer, not from what GMs say of them, so it is weaker evidence
* **Not looked at**: a fifth edition game's rules against SRD 5.2.1; the workshop (see docs/REVIEW_WORKSHOP.md); what blocks shipping (see Shipping the MVP in BACKLOG.md)

## Verdict

The engine is ahead of most virtual tabletops: rules with no modules to install, Explain on any number, undo with the dice, secrecy kept by the server, chapters, and safety tools. What it lacks falls in two kinds:

1. **Deep features FEATURES.md designs, not built**: Activation States, Resolution Pipelines, perception and illusion, standing answers to reactions, Time Modes and calendars. Most are in BACKLOG.md. The riskiest is Resolution Pipelines, rules changing an event's arguments before a later rule applies them, as it changes how a tick works out values
2. **What a GM coming from another tool looks for first**: maps imported with their walls and lights, a monster onto the map and into the turns in one step, a compendium to look things up in outside a world, notes and a recap, a calendar, and dice drawn as they roll. None of these is risky; each is what a newcomer judges Charming by in the first hour

## Built since the reviews of November

What REVIEW_GM.md and REVIEW_GM_NEEDS.md found missing, and is built now:

* **The GM's table** (MVP 34): the turn order as a tracker of each creature's `line`, a stat block for the chosen, damage and healing in one step by the game's own commands, the party panel, what the rules did, and panels across windows and monitors (see The GM's table on the page in docs/page/gm-screen.md)
* **Statuses chosen, not scanned**: the conditions first, a search, and how long one lasts as it starts (see The GM's table on the page in docs/page/gm-screen.md)
* **The GM asks for a roll**: Ask..., which the player rolls as their own (see Asks in docs/dsl/asks.md, and Asking and answering in ENGINE.md)
* **Secret rolls by the GM's choice**: a command run secretly (see Secret rolls in docs/engine/visibility.md). Not built: revealing one later
* **Showing the players something**: pictures shown to some seats or all, sound on three channels, and portraits on tokens (see Assets in a world in docs/server/api-server.md)
* **Clocks which belong to the scene**, in the banner (see Playing in docs/page/playing.md)
* **Safety at the table**: lines and veils, the X-card and Pause, content notes (see Safety tools in docs/server/api-server.md)
* **Discord**: posting to a group's channels (MVP38.md), built but not yet tried against Discord itself

## What FEATURES.md has, not built

Each is recorded where its "Not built" line is; the last column says whether BACKLOG.md has a section for it.

| Feature | Recorded in | In BACKLOG.md |
|---|---|---|
| **Activation States**: attunement, donning, an implant powered | DSL.md, Activation States and Text; STATES.md | Activation States, reviewed against statuses and slots |
| **Resolution Pipelines**: rules changing an event's arguments; a rule on an action | DSL.md, Events, and Rules and watchers | Resolution Pipelines and working out again only what changed |
| **Perception, illusion and disguise**: names by viewer, an unidentified sword, partial knowledge | DSL.md, Modified names and descriptions; ENGINE.md, Visibility and Statuses | Only within Activation States, reviewed against statuses and slots |
| **Standing answers and time limits** on Prompts and reactions, and deputies | DSL.md, Reactions; ENGINE.md, Players and seats | For asks alone (Asks in docs/dsl/asks.md: the GM's answer, withdrawing, and a time limit); added, Standing answers and time limits for reactions |
| **Time Modes, Phases of a turn**, calendars and times of day, moving a scheduled event | ENGINE.md, Time | Calendars and times of day |
| **What is coming**: scheduled events and statuses ending, in view | GM Combat Tools in docs/features/combat.md | Added, What is coming, in view of the GM |
| **Changing a roll as it is made** | ENGINE.md, The GM | No; excluded on purpose (the GM undoes and acts again) |
| **Redo**, and a player undoing their own last action | ENGINE.md, Undo | Only within A world rebuilt from its Timeline |
| **Statuses**: suppressed, extended, moved; `renew` and upkeep; one the GM makes up | ENGINE.md, Statuses | Statuses: what is left |
| **Characters**: made in a world under a scenario's limits, templates and quick NPCs, starting equipment, lifepaths | ENGINE.md, Creation | Making a character: what is left |
| **A sheet printed or exported** | ENGINE.md, Creation | Sheets: what is left |
| **Notes on entities**, a journal for the GM, and a session's recap from the Timeline | PAGE.md, The GM's table on the page; Notes in docs/features/notes.md (to be decided) | Added, Notes on entities, and a session's recap |
| **Dice and symbols drawn**; a player's own pools; spending results after a roll | PAGE.md, Dice on the page; Custom Dice and Pool Results in docs/features/dice.md | Added, Dice drawn as they roll |
| **Maps**: a picture for a token from content, height, cover, a map on a map, illusions, light running down | ENGINE.md, Not built on maps | An overland map, linked to its places (built, see Sites in docs/dsl/maps.md); added, A token's picture from its definition |
| **Capacity by weight** and encumbrance | ENGINE.md, Decks and making entities | Lists, containers and messages |
| **Shops, economy and crafting** | Shops and Economy in docs/features/inventory.md | No |
| **Explain** for past ticks, for events and rules which did or did not fire, and for inactive rules; a rule debugger | ENGINE.md, Explain; Authoring Tools in docs/features/authoring-tools.md | Only within A world rebuilt from its Timeline |
| **Rulebook Rendering** | docs/features/rulebook.md | Only within Intro packs for game systems and scenarios |
| **Game Balance Analysis** | Timeline in docs/features/persistence.md | No |
| **The AI GM assistant**, over MCP | UI in docs/features/ui.md; ENGINE.md, The GM's hands free | No |
| **Roles**: changing a member's, spectators, asking to join, invitations by link | SERVER.md, Who is who in a world; PAGE.md | Roles in a world: changing them, asking to join, and watching |

Open Questions in docs/features/open-questions.md are still open, most about the order rules and Watchers run in.

## Against other tools

| What other tools have | Which | Charming |
|---|---|---|
| Maps imported with their walls and lights (Universal VTT files) | virtual tabletops | **Not built**: walls are drawn by hand (Maps from other tools in BACKLOG.md). Tile sets help draw a map (Tile sets in docs/dsl/maps.md, MVP58.md) |
| A monster onto the map and into the turns in one step | virtual tabletops | **Not built** (Monsters onto the map and into the turns in one step in BACKLOG.md); the encounter builder places a prepared encounter's |
| A compendium: every spell, monster and rule, searched and read outside a game | virtual tabletops | **Not built**. A definition is shown by its name inside a world; Principle 5 in docs/features/principles.md says "Not yet" for the rest. Added, A game system's compendium, in BACKLOG.md |
| A picture on every token | All | **In part**: a portrait set on an entity is drawn on its token; a definition cannot give one, so a game's goblins are letters until the GM sets each |
| Changing a roll or result as it happens | a virtual tabletop | **Excluded**: undo and act again, or edit what it changed |
| Reactions answered without stopping play | a virtual tabletop's automation modules, where GMs complain of prompts | **Not built**: every reaction is a Prompt; standing answers and time limits are designed and not built |
| A calendar and the time of day | virtual tabletops (one a module) | **Not built** (Calendars and times of day in BACKLOG.md) |
| A journal, notes on anything, a recap | All | **In part**: handouts, notes on the GM's map, a player's notes; not notes on entities or a recap |
| Dice drawn as they roll | virtual tabletops (one a module) | **Not built**: a roll is its numbers and its dice in words |
| Joining from a link, watching | virtual tabletops | **Not built**: invitations by link, spectators |
| Content shared between GMs, or bought | Marketplaces, modules | **Archives alone** (Sharing a design with other GMs in BACKLOG.md) |
| Characters and content imported from other tools | Most | **Not built**; a homebrew layout tool is in BACKLOG.md. a closed character builder is never done (Nothing from closed sites and tools in AGENTS.md), a gap kept on purpose |
| Chat, voice and video | Most | **Never built**, on purpose: integrated with Discord instead |
| Scheduling the next session: a date, who can come, reminders | a virtual tabletop, Discord's events | **Never built**, on purpose (decided 2026-12-06): the group's own calendar keeps it, and the world keeps a link to it, not built yet (Scheduling sessions: integrated, never built, in BACKLOG.md) |
| Height, cover, a hex or overland map | virtual tabletops | **Not built** (Not built on maps in docs/engine/maps.md) |

## Against an AI game master

Added on 2027-01-01, at the user's asking: an open-source AI game master (`https://github.com/Lebbitheplow/open-game-master`, MIT), begun in July 2026 and released almost daily (v0.54.0 on 2027-01-01). A language model of the group's choice, on their own machine or a service, runs a fifth edition game on SRD 5.1, and the server holds the rules. It is the closest yet to Charming in one thing: the numbers are the server's, never the narrator's. It was read, not run: its README, its lists of engines, rules and licences, its roadmap, and a little of its code. What it says it does is its own word.

| | The AI game master | Charming |
|---|---|---|
| Who runs the game | A model; or a person, with the model taking monsters' turns or covering an absence | A person, or the rules alone (`gm = auto`). **The AI GM assistant is not built** |
| Whose rules | One game, in its code. A world pack renames things and "does not change a single rule"; classes, monsters and items can be homebrew | Any game, written in the language, with nothing of it in the engine |
| How much of its game is held | Counted by its own audit of 2026-09-30: 135 of 139 combat rules, 200 of 319 spells and 108 of 237 magic items, each rule with a test named beside it | Each game's own to say; a game published apart counts its own |
| Why a number is what it is | A log of each change to a sheet, and what each roll was | Explain on any number, from the Timeline |
| Undo | A change to one sheet, without what followed from it elsewhere; or the whole world back to a chapter's start | Any of the last 20 ticks, whole, with the dice |
| Playing with no GM to be found | **What it is for** | Only a game whose rules can run it |
| Maps | Made for each fight from a seed, or imported from Universal VTT files with their walls and lights | Drawn by hand or from tile sets; **import not built** |
| A compendium | The whole SRD, read in the app, in several languages | **Not built** |
| A calendar, a recap, drawn dice | All three; real dice by Bluetooth too | **Not built**; a player can enter their own rolls |
| Voice | Its own, with side rooms, and quieter with distance | **Never built**, on purpose |
| Pictures and narration | Made by a model, if the group sets one up | **Out of scope**: pictures and sounds are brought, not made |
| Languages | The interface in seven, and the story told in 15 | English |
| Safety tools | Lines and veils, the X-card | The same, with Pause and content notes |
| Where it runs | Apps for the desktop and Android which host a world themselves, or a server | A server, or the command line |

What it says to Charming:

* **It is for another table.** It answers "we have no GM"; Charming answers "our GM has too much to do". Its human GM mode is where the two meet
* **The same gaps again.** Maps from other tools, a compendium, a calendar, a recap and drawn dice are each in the table above this one, and in BACKLOG.md. It adds weight to them and no new section
* **Its count of rules is worth copying** by a game system: each rule listed as held, left to the GM or left out, with the test which holds it. Its second audit found far less held than the first had said, as the first's tests covered only what someone had thought to write down
* **If the AI GM assistant is ever built**, it shows the shape: the model proposes, through the same commands a GM has, and the engine rolls and decides. It also checks the narrator's prose against what the dice decided, and sends a contradiction back once to be written again; an assistant here would need the same

## Suggestions

After what BACKLOG.md says the MVP should ship with, most value for the risk first:

1. **Settle Resolution Pipelines before more depends on them** (high risk). A fifth edition game works out resistance and the rest in the attacker's procedure; each rule added that way is one more to move. The study is already asked for in BACKLOG.md
2. **Standing answers and time limits for reactions** (medium). Other tools' tables complain of being stopped by prompts, and Charming asks every reaction. It changes how a Prompt closes, on the Timeline and in replays, so it is better decided early
3. **A token's picture from its definition** (low). Cheap, and what a newcomer sees first: a map of letters looks unfinished
4. **A monster onto the map and into the turns in one step** (low), already in BACKLOG.md
5. **A game system's compendium** (low), so the GM never leaves Charming to look something up (Principle 5)
6. **Notes on entities, and a session's recap** (low), with Sessions in docs/engine/seats.md, which give the recap its bounds

## Out of date in the documents

Found while reading, and put right with this review:

* Architecture in docs/features/architecture.md, said "Not built yet: Explain and pools"; both are built
* ENGINE.md's Not built on maps, and PAGE.md's Standing circles, said tokens have no art; a portrait is drawn on its token
* All four points of REVIEW_GM.md's Out of date in the documents are now right in the documents they name
