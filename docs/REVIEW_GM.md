# A review of the GM's side

A review of what a GM can do, on 2026-11-09: what is built, what the GM screen is like to run a fight on, and how both measure up against what GMs complain about in other virtual tabletops. GM Combat Tools are a must-have (see GM Combat Tools in docs/features/combat.md).

## How it was run

* **What is built**: read from the MVP documents (MVP3.6, 7.5, 7.6, 7.7, 8, 10, 13, 14, 18, 19, 20, 26, 28), FEATURES.md, BACKLOG.md, docs/API.md, and the page's `app.js` and `map.js`
* **At the table**: a fifth edition scenario, served by `charming-rpg serve` over HTTP, opened on the page with the world's GM token. Chromium at 1440 by 900. An Encounter of the five characters and the four foes, two turns ended, one goblin looked at. Not tried: maps from scratch, fog, triggers, people and approvals
* **Elsewhere**: what GMs say of virtual tabletops, a closed character builder's maps and a virtual tabletop, in 2023 to 2026 where it could be found. Reddit could not be read directly, so much of it is from EN World, the tools' own forums and issue trackers. How strong each finding is says how many sources say it

## Verdict

The engine is ahead of the page. Most of what GMs fight other tools for is already here underneath: rules which run without modules, undo of whole ticks with the dice, Explain on any number, hidden information which does not leak, difficulty worked out as an Encounter is chosen, and the rules playing what nobody plays.

The GM screen does not show it. It is a debugging view of the world more than a GM's screen. In a fight with nine creatures the GM cannot see, without hunting, who is hurt, who is next, or what a monster can do. The three things GMs praise most in other tools (the combat tracker as the hub, a stat block at hand, and damage applied in one step) are the three things the page lacks.

## What is built

On the page:

* **Time**: approve or hold a request for time, pass time by an amount, answer or cancel any Prompt for a player, the GM's mode (automatic or manual)
* **Turns**: start an Encounter from a list of who could take part, with its difficulty; end it; move a slot up or down, remove it, bring the ticked into turns; end a turn, or let the rules take it; fire a held action; give an action, take it back, or allow one refused out of turn; commands on everything ticked; undo of the last 20 ticks, dice and all
* **The world**: the world list with tick boxes, change a simple attribute, move, remove, add; start and end statuses; act for anything with its own actions; its views; Why? on its numbers; let the rules play it, or play it yourself
* **Maps**: walls, doors, land, areas, triggers, fog (reveal all, hide all, reset), light, layers, overlay switches, maps, undo; drag any token; see as any character; free move; reminders on the map
* **People**: free a seat, invitations, remove a member, replace tokens, offers of library characters, edits and levels to approve or send back
* **Information**: the Timeline, for the GM alone, and the Event Log

In the API but not on the page: delay and ready for whoever's turn it is, possession and swap (`play`, `end_play`), how long a status lasts, list and object attributes, and the GM's commands in the TTY.

## At the table

What the GM sees, in the order a GM meets it:

1. **The world list is the rules' data, not the scene** (worst). Of 129 entities, nine are in the room. Below them come "Brannoc's classes: Fighter", "Brannoc's origin_feat: Savage Attacker", every weapon mastery, every pack and every scimitar, each group with its own "Select all here", the whole height of the page and more. The GM's first panel is mostly noise
2. **A monster has no stat block.** Choosing the goblin shows every stored attribute in alphabetical order: ACTIONS, ATTACKING, ATTACKS_LEFT, AURA_DICE, AURA_SIZE, AURA_TYPE, BARBARIAN_LEVEL, BARDIC_DIE... Its hit points and armour class are somewhere below. The `creature` view is no better: a long list of base scores and their increases, each on two lines, in a modal over the map
3. **No damage or healing in one step.** To take 7 hit points off the goblin the GM finds its hit points among a hundred rows, presses Change, and types the new number. Resistance, temporary hit points and dying are left to the GM's arithmetic, though the engine knows them
4. **The turn order is names alone.** No hit points, no conditions, no initiative, no "on deck". When something is chosen, its attribute list pushes the turn order off the screen
5. **Two foes cannot be told apart.** Both are "Goblin warrior", in the world list, the Encounter dialog and the turn order. Tokens say "Gw" for both
6. **53 statuses in one run.** Starting one means scanning "Start Bardic Inspiration, Start Uncanny Dodge, Start Studied..." for Prone. The conditions are among spells and class features, in the order the game system declares them
7. **The rules act without a word.** Ending two turns moved the skeleton across the room. The GM saw its token move, and nothing said what it did or why, unless the GM went to the Log
8. **Smaller**:
   * The Encounter dialog's tick boxes are scattered down the middle, far from their names
   * Views are named by their keys: `play`, `character_sheet`, `creature`
   * "Change" wraps to "Cha / nge" in the narrow column
   * The map has 15 tools in one column, the players' and the GM's mixed
   * Status buttons have no `lasts`, so "Poisoned for a minute" is not possible on the page

What works: acting for the goblin is good. Its options are its real attacks at each target with the bonus, "Shortbow Wren (+4)", which no other tool does without modules. Difficulty worked out as the GM ticks who takes part is good. "turn: Wren" in the heading is good.

## Against what GMs complain about elsewhere

| What GMs complain of | How strong | Charming |
|---|---|---|
| The tool's learning curve falls on the GM (virtual tabletops) | Strong | **At risk.** The page shows the engine's model, not the game's. A GM must know that hit points are an attribute to change |
| Prep time lost to tinkering and modules (virtual tabletops) | Strong | **Strength.** A game system is content; nothing to install |
| Modules break on updates, mid-campaign (virtual tabletops and their automation modules) | Strong | **Strength**, if game systems keep their versions (see Chapters in docs/engine/worlds.md). Worth saying so plainly |
| Slow on big maps with lighting (virtual tabletops) | Strong | **Unknown.** `speed.rs` holds a 200 by 200 map to 50 ms an action on the server; the page with fog and many lights is not measured |
| Fog, walls and vision take long to set up (virtual tabletops, a closed character builder) | Strong | **Partly.** Walls are drawn by hand. No import of Universal VTT map files, which GMs praise for bringing walls and lights with the map |
| Too many windows, no real GM screen (virtual tabletops) | Moderate, old | **Weakness.** One long column of everything; views open as modals over the map |
| Combat tracker friction, many monsters, groups (virtual tabletops) | Moderate | **Weakness on the page.** The engine has group Initiative and difficulty; the page's tracker is names and buttons |
| Hidden rolls leak (virtual tabletops) | Moderate | **Strength.** Visibility is enforced by the server, and the Timeline is kept from players |
| Automation says no; homebrew and improvising are hard (virtual tabletops and their automation modules) | Moderate | **Mixed.** Every result can be undone, explained and edited. But there is no quick override of one roll or result as it happens, and no quick monster or NPC |
| Players drift and miss their turn | Moderate | **Partly.** The heading names whose turn it is; there is no "on deck", and no nudge |
| Material scattered across apps, bought again per platform | Moderate | **Strength**, by design: one engine, content in files |
| Tools too thin for a campaign (virtual tabletops) | Moderate | **Strength.** Chapters, a library, statuses, time |
| Automation hard to debug in session (a virtual tabletop's automation module) | Moderate | **Strength.** Explain and the Timeline say how each number was worked out |
| GMs want to see and override any automated result | Weak to moderate | **Partly.** Undo and edits do it after the fact; changing a roll as it is made is excluded (The GM in docs/engine/gm.md) |

What GMs praise elsewhere, which Charming lacks: the combat tracker as the GM's hub, with hit points, armour class, conditions and attacks for each monster (a virtual tabletop); adding a monster to the map and the tracker in one step (a virtual tabletop); a log entry when a fight ends (a virtual tabletop); starting in a minute from a link (virtual tabletops).

## What is missing

From FEATURES.md and the MVPs, not built:

* **Combat**: placing who takes part on the map as an Encounter starts; changing a roll or result as it happens; skipping a turn; rough health for players ("bloodied", which content can do); future scheduled events in view
* **Quick play**: a monster or NPC made on the spot from a definition, placed and in turns at once; a game system's own default GM screen (The GM's screen in docs/page/gm-screen.md, Excluded)
* **Secrecy**: revealing something to players, and secret rolls the GM chooses to make (Visibility in docs/engine/visibility.md, Excluded)
* **Notes**: GM notes, secret notes on entities, handouts, and a session log or recap (docs/features/notes.md; marked to be decided)
* **People**: changing a member's role, co-GMs as a role, spectators (Who is who in a world in docs/server/roles.md, Excluded)
* **The GM in the TTY**: commands, chapters, the mode switch

## Suggestions, best value for effort first

1. **A tracker which is the GM's hub** (page, with a little content). Each slot: name, hit points as a bar and a number, armour class, conditions as chips, and the initiative it rolled; the one up highlighted and the next marked "on deck". Hit points and armour class need a declared form, so the page knows which attribute is which in any game system: a game system names its health and defence for the tracker, as `turns` names Initiative. Pinned, so choosing something does not push it off screen
2. **Damage and healing in one step** (page, and content in a fifth edition game). On a slot or a token: "Damage 7", "Heal 7". The game system already has actions or commands for taking damage, with resistance and dying; the page needs a box which runs the game's own, not one which sets a number
3. **A stat block for whatever is chosen** (content and page). Show the game system's view for its type first, as a player's sheet is shown, with the raw attributes behind "Edit values". A fifth edition game needs a compact monster view: armour class, hit points, speed, abilities, actions. The `creature` view should be that, beside the map, not over it
4. **The world list shows the scene** (page). The room's creatures and things first; what is held, learnt or chosen folded under its owner, closed. Search by name. Numbered names for duplicates on the page and the tokens: Goblin warrior 1 and 2, Gw1 and Gw2 (or a `name` template in content)
5. **What the rules did, said** (page). When the rules play a turn, a line on the GM's screen, "Skeleton moved to C4 and attacked Brannoc: miss", from the Log, with Undo beside it
6. **Statuses chosen, not scanned** (page and content). A search box, and the game's conditions first: a status could be marked as a condition, which a GM starts by hand, as distinct from those a spell or feature starts
7. **Monsters onto the map and into turns in one step** (page). "Add..." from a game system's monsters, placed where the GM clicks, numbered, and in the turn order if an Encounter is on
8. **Small fixes** (page): the Encounter dialog's layout, views by their labels, "Change" not wrapping, the map's tools grouped as the players' and the GM's, `lasts` when starting a status
9. **Later**: importing Universal VTT map files with their walls and lights; changing a roll as it is made; secret GM rolls; GM notes and a session log; co-GMs

1 to 3 are the must-have GM Combat Tools in practice: without them the engine's combat rules are run blind. They need one decision first, about the declared form for health and defence, since the engine knows no game.

## Since this review

MVP 34 built suggestions 1 to 6, and the windows GMs ask for (see The GM's table on the page in docs/page/gm-screen.md). The decision about health and defence was taken another way: not a declared form for each, but a sheet's `line`, `card` and `badge`, which a game system writes with whatever it has, so the tracker shows a fifth edition game's hit points, armour and conditions without the engine knowing which is which. The GM's screen is panels the GM lays out across windows and monitors, kept on the server, with a table display for the players' screen. 7 and 8, and the rest of what is missing, are not built.

By 2026-12-06, 8 was built too, and of What is missing: asking for a roll, secret rolls by the GM's choice, pictures shown to players, and statuses started with how long they last. What is left, and what other tools have beyond this review, is in docs/REVIEW_FEATURES.md.

## Out of date in the documents

Found while reading, worth putting right. All four are right now (checked in docs/REVIEW_FEATURES.md):

* Maps in docs/features/maps.md says "None of it is built"; Maps in docs/engine/maps.md is built
* Architecture in docs/features/architecture.md says "Not built yet: Explain and pools"; Explain in docs/engine/explain.md built Explain
* GM edits in docs/engine/gm.md, Excluded still lists editing on the page, which The GM's screen in docs/page/gm-screen.md added
* Advancement in docs/engine/characters.md's status for steps 4, 5 and 7 says "the API and the page not yet"; step 9 says both are built
