# Charming Backlog

Things found during playtests and building, which are not yet part of any MVP. Each says why it matters, what it needs, and its **Risk**: how likely it is to force a redesign of something already built (the language, the tick, storage or the Timeline), and how much that would cost if found late.

The items are in order of what stands between Charming and **an MVP which can be shipped**, as Shipping the MVP says below: first what blocks shipping, then what the MVP should ship with, then the rest, riskiest first, so that problems with the design show up while there is little built on it. A section is placed by the most pressing thing in it, and the list under Shipping the MVP says which part of each that is.

When an item is scheduled, it moves into that MVP's document, and is removed from here. Built items move to the reference documents (DSL.md, ENGINE.md, PAGE.md, SERVER.md and docs/API.md) and are removed from here. The shape of concepts, an attribute with a maximum, clocks, external templates and writing the same thing many times are in MVP36.md.

# Shipping the MVP

**The MVP shipped** is the alpha: a group's own Charming server, the stack of `docker-compose.yml` behind a proxy, run by one operator for the people they invite, who need not all know each other. On it a GM designs a scenario like a fifth edition scenario in the workshop, without a programmer, and runs it for a table, a newcomer on a phone among the players, over several sessions and chapters, with nobody fixing the world by hand; and nothing a group keeps there is lost, read or spoilt by anyone else signed in. Everyone signs in with Google or Discord, which anyone with an account there may do, and a world is joined only by its GM's invitation (see Signing in with Google or Discord alone: what is left). Not in it: passwords kept by the server, several servers sharing worlds, or thousands of users.

**Blocks shipping**: each would lose a group's campaign, let one user harm another's game, or fix a format others will build on, which is cheap to change only now. Most costly first.

Nothing known for sure loses what a group keeps (see Role of the Database in docs/engine/worlds.md, and Backing up in docs/server/stack.md). What is left of the stores is after shipping, and none of it loses what a group keeps (What a review of the stores found); nor does the speed of a fight, every seat's page built again on every notice, after shipping too (What a review of the Rust code found). A backup on a schedule is the operator's cron (see Backing up in docs/server/stack.md). What is left of the speed of making a character or a world is after shipping (What the performance data of a session found).

Nothing known lets one signed in harm another's game. What is left harms no one's game, and is after shipping: a theme's checks still a list rather than a parser, while only the operator writes content, until players write their own sheet look (What players send, and Players customising sheets); and a signed-in user who is no member telling a world is there by its answer (What a security review of the API found). A key added with the session alone is under priority 19, as it decides what a signature proves (What a review of the API's changes of December 2026 found).

Nothing known is now or never. What the Timeline records, so a world could be rebuilt from it, is not needed to ship, and is after shipping (A world rebuilt from its Timeline). What is left of the API's shape is in What is left of the API's shape.

Nothing known stops the table. The next session played on the page is where more would be found, and whatever stops it goes here. The GM's page was seen once to stop drawing while it said live: not reproduced, and held less now (see Flaky behaviour on the page).

**Should ship with it**: the MVP's promise kept well. Ranked as the people at the table would rank it (the user, 2026-12-09): what a GM and players feel every minute of an evening first, then what brings them back next week, then what a GM preparing alone meets, then what nobody at the table feels but shipping needs. The play-tests' own verdicts say why. A GM on 2026-12-03: "Would I run a campaign on this? Not yet… The fights were good… better than a virtual tabletop… What stops me is the GM's hands", their first fix "Keep the map still"; the newcomer: "What nearly lost me was not the rules but the screen moving under me and the long list" (`<records>/playtest/temple-perf/`). Nobody's verdict named a fifth edition game's rules.

At the table, every minute:
2. **My turn at a glance**: batch 51 put a player's own character on screen outside a fight and told them of changes to it; batch 52 kept a phone's HP in the dock in a fight and said a GM's edit of a value as the GM's; the scenario's table of 2026-12-20 found the phone's zoom bar no longer over the player; what is left is a live table's check that what happens to a player now reaches them where they look, whose causes batch 64 found by reading alone, and what the GM hands over in the talk, with nothing on the page (What a fifth edition scenario's table of 2026-12-20 found)
3. **The GM's hands**: what is left is what a drag's path crosses (the user, 2026-12-11), and what a GM said of players' inventories (What a GM said of players' inventories); the scenario's table of 2026-12-20 found Give item on To hand, a fight's treasure in one press and a player's ask for a check held there; a drop on a trap already sprung does not ask, rightly (What a fifth edition scenario's table of 2026-12-20 found). What is left of Fate dice is after shipping (Fate dice: a player's roll or draw the GM asks for). Deciding a roll further back than the latest is after shipping, and an automatic GM applies a player's level as it is finished, as the Review now says (both the user, 2026-12-10) (What the session of a fifth edition scenario of 2026-12-03 found). Batch 51 put reminders in every GM window, Fit to what is known and the GM's map at 1366 by 768 from 390px to 456px; batch 52 put every tool in reach at 1366 by 768, made Fit after a move frame what is known, with 32px cells at least on a phone (decided by the user, 2026-12-17), ringed a reminder plainly with Show on map in every window, and ticked for a fight only those on its map; what is left is a look at a table (What the Dinner Bell's table of 2026-12-16 found); and from the second table, Ask and Commands leaving their ticks after a drag moved the party (What the Dinner Bell's second table, of 2026-12-17, found)

Next week, a campaign:
5. **The next session**: the next session played over several evenings says what more
6. **A newcomer's first evening**: nothing known is left for the alpha. Whether the step list says how far there is to go is after shipping, until players say which they prefer (the user, 2026-12-18)
7. **A fifth edition game's rules, where they stop the GM mid-fight**: what is left is the spells still left to the GM by hand, 198 of a character's and 215 of a monster's (What the play-tests of 2026-12-05 found, What a session at the table found, and Ending attunement in a fifth edition game)

A GM preparing, alone and at leisure (D in the priority pass, below):
9. **D: The forms played through.** What is left is in What MVPs 47 and 48 left; and What a new GM building a fifth edition scenario found
11. **D: The graph and the blocks, found and read by a GM.** What is left of the graph is the study's recommendation, for the user to decide: a recipe's What it does in this game, opening the Graph at what its blocks name (The graph and recipes together: a study, and `docs/STUDY_GRAPH_RECIPES.md`). What is left of the blocks is in Long text in the blocks: what is left, and Lists in the blocks: what is left
12. **The workshop for a GM new to it**: one visual language, Show me for the rest of the check's errors, the Editor welcoming a GM new to it, a card for an item, a table editor for CSV files, the guide's later steps as steps of it, and what is left of drawing the maps in the workshop, where batch 63 drew walls, doors, land, areas and light with no world (A table editor for CSV files, The guide's later steps, as steps, The workshop for a GM new to it: what is left, Drawing a design's maps before its party, What the user found in the workshop, and on a GM's first screen, What a review of the Editor found, and the builds of a fifth edition scenario in the sections after it: What building a fifth edition scenario with the Party found, and What a new GM building a fifth edition scenario found); and from a GM rebuilding a fifth edition scenario, what is left of conditions as sentences (What a GM rebuilding a fifth edition scenario found).

What nobody at the table feels, but shipping needs:
15. **Tests which run by themselves**: the users' store's tests failing in PostgreSQL with no cause known (What a third pass over the code found), the page's tests which failed once and are not explained (Running the page's tests automatically); and a commit waiting only for the tests its change needs (Tests: running only what a change needs: what is left)
16. **Signing in with Google or Discord alone** (see Who may sign in in docs/server/signing-in.md): what is left is a real Google application tried by someone who is not a test user of it, a real Discord one tried, and moving an account from a password to a provider (Signing in with Google or Discord alone: what is left)
17. **Discord tried against Discord itself**: MVP38.md is built and parked, and no test has posted to a real webhook; a group playing an evening with a real Discord says whether it ships as it is, or is left out of the alpha (Chat and voice: integrated, never built). Discord decoupled by a fire-and-forget queue, internal or external to Charming, is to decide (the user, 2026-12-16). Offering it as a world is set up, a link to any place to talk, and a way out for other services are after shipping. Most groups have a Discord already, so this is a door to it, not a need
18. **A fifth edition game in a repository of its own**, cross-referenced, so a takedown aimed at a fifth edition game reaches a fifth edition game alone: its content, tests and scripts moved (done), a fifth edition game built as a module an operator installs, its name in the engine's repository only as a link, and no trademark left there, and a pass making the code's names readable, descriptive and accurate, before the engine's repository is made anew for its first release (a fifth edition game in a repository of its own)
19. **Safety said to a newcomer**, and **agreements recorded and signed**, taken into MVP62.md (2026-12-08), with their words drafted for a legal review done offline; and a key added with the session alone, which decides what a signature on an agreement proves, to decide with the legal review (What a review of the API's changes of December 2026 found)

**The feature freeze of 2026-12-10** (the user): most of what came into Should ship in the weeks before came from features added meanwhile, each play-test of a new feature finding more, so no new feature is started until the MVP ships, and the list is held to what the people at the table would feel.
* **Parked MVPs**: MVP36.md (the language's shape), MVP38.md (Discord) and MVP58.md (stamps). What is built of each stays; no more of it is built before shipping but what a numbered priority above names. Chapters (MVP 8), Content Layers (MVP 51), tile sets (MVP 53) and overland maps (MVP 61) were parked likewise and are folded into the reference documents (2026-12-16), as endings (MVP 45) and sessions (MVP 60) are; what is left of each is after shipping, in What MVP 8 left, What MVP 51 left, What MVP 53 left, What MVP 61 left, What MVP 45 left and What MVP 60 left, and is built only as far as a priority names it. Those still being built, MVP44.md and MVP62.md, are built only as far as a priority names them
* **A finding comes into Should ship** only by naming the numbered priority it belongs to; otherwise it goes under After shipping. A new feature's own play-test findings are fixed, or deferred with a reason, before it is merged, not added here
* **What was moved**: the items the sections under Should ship held which no priority names, or which nobody at the table would feel in the alpha, are in Deferred at the feature freeze, at the end of After shipping, each under the section it came from (93 items); and six sections went whole: A stream for every page after signing in, Who is online in the GM's People, What MVP 55 left, What MVP 56 left, Sharing a design with other GMs, and The page drawn by Preact. Should ship held some 285 items before, and 171 after
* **Progress** is counted in numbered priorities closed, each with what "done" means for it, not in items

Everything else is **after shipping**, riskiest first, under its own heading.

**The priority pass of November 2026** went over everything here against two goals, which the MVP above takes in: **a GM can design a scenario like a fifth edition scenario** in the workshop, without a programmer; and **a table can play a fifth edition scenario end to end**, a GM and a newcomer on a phone among the players, with nobody fixing the world by hand. Three sessions and two builds of a fifth edition scenario in the workshop found what stands in the way (see docs/REVIEW_TEMPLE.md). **P** is the table playing, **D** the GM designing.

# Blocks shipping

Nothing known (2026-12-13): Shipping the MVP, above, says what was checked, and where what was left went. Whatever is found goes here, most costly first.

# Should ship with it

## What a fifth edition scenario's table of 2026-12-20 found

A fifth edition scenario was played on the live server on 2026-12-20, on trunk (API 1.350.0), by four AI agents, one to a seat: a GM at 1920x1080 with a second window, and a stretch at 1366x768; Wren at 1440x900; Ilse, a caster, at 1366x768; Tamsin, a newcomer, on a phone at 390x844. To the ending, Sesk freed, in about an hour. The summary, the four logs and their pictures are in `<records>/playtest/temple-1220/` (`summary.md`, `table/`); numbers below are the logs' (GM, A Wren, B Ilse, C Tamsin). The GM would run a campaign on it, the first a fifth edition game table to say so ("Not yet" on 2026-12-03); all three players would come back. The map held still, its zoom unchanged after every dialog; every damage and save spell, Ovin's too, played by the rules; a player's ask for a check, reminders across two windows, a fight's treasure in one press, and the phone's zoom bar off the player, all held.

My turn at a glance (2):
* **What happens to a player, checked at a table**: a crit for 10 shown only by the phone dock's number, the Meanwhile box stale for minutes, nothing on a phone saying a fight started or ended, concentration broken and Mage Armor ended by Dispel Magic not in the Log (C 41, 30, 26, 46; A 34; B 21; GM 35), and the phone's map placed too high (C 21, 35, 40) and Burning Hands' list cut (B 46): each cause was found by reading the page and fixed, with no test failing before for the dropped notices, the phone's map or the list, so the next table says whether they hold
* **What the GM hands over in the talk**: Ovin's key is in his pack since batch 65, taken from him when he falls and unlocking the cage; the eggs given are said to Wren by a fifth edition game's `give_item` (a test holds it), and batch 64's Meanwhile likely keeps the line the table missed: the next table says whether a thing given reaches its player (A 39; B 39)

After shipping:
* A torch, lamp, lantern or candle gives no light in play: an item has no lit state (batch 65 gave a token several lights, for Light's Dim Light)
* No menu on a token: right-click in play opens Add a trigger for its cell (GM 61); Give item opens on all 862 of a fifth edition game's items, the scenario's own not first, as a definition does not say whether a scenario or its system declared it (GM 60); Move to map… asks for no cell, the creatures waiting in Not placed there (GM 49)
* Ready a spell, or an attack on a foe not yet in reach: a held action has every input chosen as it is readied (Held actions in docs/dsl/rolls.md), and choosing them as it fires is a language change
* The house rules' words to a player and the GM ("The house rules add…", "…and they reach Sable", "The game's rules changed, from version…") wait for real players
* The program's words: "Waiting for Ilse's player, player2" (B 23, C 54, GM 62), "Meanwhile: a question.", "for Check (Religion)", "Error: the first of these requests stopped before it was answered" after a move (A 38), Add… listing kinds by id (GM 69), Sesk "Something" after healing (A 37, B 60); "Left this turn" under another's turn, "60 of 30", "To hit 70%" on the dead (A 21)
* A slot's choice saying nothing of what a higher slot does or how many are left (B 12, 48; C 18); counts starting at 0 (B 37, 63; C 43); attacks on friends and the yielded near the top (B 24, 50; C 33, 51); Share out offered after the ending, then refused (GM 74, A 44, B 67); picked-up daggers to the pack (A 26); a join link in an open tab doing nothing until reload (B 5, C 6)
* The Meanwhile band over the party (B 14, 20, 27); status pills wrapping tall (GM 24, 57); the dead's actions on To hand and Turns (GM 27, 57); gm2's Turns 2.5 screens tall (GM 33); a session's start wrapping the header, the map 26px down (GM 8, 71); thrown daggers hidden under the target (A 17, 36); the phone sheet's spells scrolling inside it (C 10, 11); the Log opening at its oldest (C 31); the world list by id (GM 3)

**Risk**: low to medium. The page's, and a fifth edition game's content; the sign-in's silence touches what a GM's action is trusted to do.

## What a look at the scenario's ending and the character maker found

A play-tester looked on the live server on 2026-12-18 (trunk), as the GM at 1920x1080 and 1366x768 and a player at 1440x900 and 390x844 (`<records>/playtest/b57-look/LOG.md`, pictures in `table/`). The Temple's ending, `sesk_freed`, held still at every size, on the Map and the Party tabs, the wheel over the dialog moving nothing, so priority 1 was closed; the fade at a step's foot reads as more below at 1440x900, and the 9th-level Expertise of a bard and a ranger is offered and right. What is left, worst first:

Batch 58 (2026-12-18) fixed the worst of it: the ending card over the map scrolls and takes the wheel at 1366x768, and Read the ending aloud shows the rewards; a seated character's token on the GM's map, and one's own on a player's, has a gold ring of a least size on screen and, for the GM, its name; the character maker's page no longer stretches past its panels; its fade is short and says "More below"; and a ranger's Deft Explorer asks two languages, Thieves' Cant once with a rogue level (see docs/page/ and a fifth edition game's PLAN.md).

A check on the live server after batch 58 (trunk; `<records>/playtest/b58-check/LOG.md`, pictures in `table/`) found the traffic light on a fifth edition game's monsters, a fifth edition game's turn box at 1440x900 and 1366x768, a fifth edition game's Move out of a fight, a phone's own token and the Bell's d6 and save all hold, and what is below.

The GM's hands (3):
* The ending card no longer sliding 16px as a dialog opens is mended in code but not seen: headless Chromium's scroll bars take no room, so a real display says. On the Party tab it still moves as the page scrolls, as it keeps off the cards and figures the GM reads: kept so (batch 58), to look at again if a table minds it

After shipping:
* A video of a newcomer wants a user with nothing: `newplayer@example.org` on the live server already had a world, a Dicey character and an unfinished a fifth edition game draft, seen in the recording of 2026-12-15

**Risk**: low. The page, and a fifth edition game's content.

## What the Dinner Bell's second table, of 2026-12-17, found

The Dinner Bell was played again on 2026-12-17, on trunk, by four AI agents at the same seats as the first table (a GM at 1920x1080 with a second window, players at 1440x900 and 1366x768, a newcomer on a phone at 390x844), to its ending in about an hour, each seat checking the first table's list. The combined summary, the four logs and some 490 pictures are in `<records>/playtest/bell-1217/` (`summary.md`, `table/`); log numbers below are the seats' (GM, A Nettle, B Bramble, C Tuck). All three players would come back next week. The GM would not yet run a campaign: "the page hides what it does to a mouse, and moving tokens in a dungeon fights the GM". Nothing the first table found done well was worse.

Most of the first table's rules are fixed: Be Understood, moving with free move off, initiative, morale, Grit, the level line, a paw swap, the lantern refilled, one reaction roll, the hireling's order, a creature's attack, reach, repair and the light counting down.

Batch 53 (2026-12-17) fixed the three worst: a status may say `stops_acting`, and the reason an action is unavailable names it ("Nettle Whitlow cannot act now: Insensible. …"), with its chip on the card, sheet and the GM's party cards, and Pipsqueak's Insensible and Unable to move end with `until` once the score is above zero (see Statuses in docs/dsl/statuses.md); the GM's map says how many are chosen and what a drag does, with Drag one alone, Alt and Clear, only those on the map shown make a group, the GM's Come out unticks those it took out, and a seat's character the GM sets down is told in the Log ("The GM placed Tuck Pennywhistle in the sack store."); and Bring treasure home shares among the player mice alone, naming them, and a hoard is not shared with a hireling nobody hired. A player's own drag taking the others was not reproduced: no walk of Pipsqueak's takes companions, and the jumps the players saw were the GM's group drops.

Batch 56 (2026-12-18) fixed most of the rest: roll lines say "with advantage" only where the roll's own flags say so, else which die was kept; Pipsqueak's attacks and gambits on friends are their own actions, last; a game keeps an action out of the fold with `in_sight`, as Pipsqueak's Move and Travel; Look on a mouse says its HP, scores and conditions, and the Log says when one is down or dead; a player's notice puts what was decided before dice and changes; a GM's edit ends a status whose `until` now holds (decided by the user, 2026-12-18); a creature's sheet in Pipsqueak, so To hand, Turns and Chosen show its HP, scores, Attack and Damage, Down marked in Turns, and a track's `bands = true` a traffic light for the GM alone (the user, 2026-12-18); Bring the others beside the one who went, a hireling following its party to another map, and a rest clearing its Exhausted; a map's own `free_move`, off on the Bell's hex map and a fifth edition game's Greywater Fens; a `remind` effect, so Pipsqueak's encounter checks and omens come to the GM's card with Roll a reaction; the GM's map keeping its zoom; Pass time's hint in the game's units; Who rolls' names choosing one alone; the map's key saying what the players cannot see; a player's Gain a level, with its dice said; the long rest's d6 asked of each mouse owed it, and Restore only where a score is down; "A, B and C"; Tend from beside; a share saying where its odd pip stays; the hoard's sword unnamed and a full paw not offered; the 700 XP said; Give to a creature; and a `required` reaction, the critical-damage save asked of its player with no No (decided by the user, 2026-12-18; see DSL.md, ENGINE.md and PAGE.md).

A check on the live server the same day, as the GM and a player at 1920x1080, 1440x900, 1366x768 and 390x844 (`<records>/playtest/b56-check/LOG.md`, pictures in `table/`), found most of it held, and what is left below.

Batch 58 (2026-12-18) fixed most of what the check left for a player: the put-off d6 names its score, offers only scores which are down, and its question says No keeps it; the critical-damage save says the hit and what it leaves before it asks, and its line whether it held; a drag refused on a map with free move off names the action which moves there (Travel), as a hint, and tells no player to ask the GM; a fifth edition game's Move is kept in sight out of a fight; and a group's kept width never reaches past its column (see Pipsqueak's PLAN.md, docs/page/maps.md and docs/page/playing.md). For the GM: Add… is in To hand while the tray is empty; the traffic light reaches Chosen's bar and agrees with the strip, is red at 0, and Down is plain, and in To hand; and a reminder's command opens secret, titled by its button.

The GM's hands (3):
* **What batch 53 left of one drag moving the party**: Ask and Commands leave their ticks, so a second command reaches the same four (to decide with a table)

After shipping:
* **The hit shown before the save it causes**: the score's new value is not in the world while the save waits, as a Prompt commits nothing and a stopped tick is kept by replay (docs/engine/rolls.md); showing it would mean committing a tick's changes before a Prompt. Batch 58 put the hit into the question's words instead (the user, 2026-12-18)
* **Group labels**, "Other, costing no part of the turn" holding Search (a Turn), Forage for a Watch and a fifth edition game's rests, and labels with no verb, "… (a Turn), 3 options", "Ask around for … a day), 9 options" (p-05, p-11, p-39): wording waits for real players to say what reads well, not AI play-testers (the user, 2026-12-18)
* "35 turns and 9 rounds" left of an Exhausted begun a round before a Watch's rest (p-17): true, the engine's two largest units for 359 Rounds; saying it as "about a Watch" would be a form of the language for rounding, which waits for real players to say it matters (batch 60)
* The traffic light for players, as a rough "how hurt" that keeps the numbers from them (the user's note, 2026-12-18): batch 56 gave it to the GM alone, by a track's `bands`
* Friends out of sight as "Something unseen", one's own hireling too; the program's words ("9 options", "player2" in the waiting band, "(nowhere)"); Why explaining slots, not what an item does, and the Lantern's Why sticking open over the pack (B 30, 59, 75); the worlds list not ordered by last played (GM 99)

**Risk**: low. Pipsqueak's content and the page.

## What the Dinner Bell's table of 2026-12-16 found

Pipsqueak's The Dinner Bell was played through the page to its ending on 2026-12-16, by four AI agents, one to a seat: a GM at 1920x1080 with a second window, two players at 1440x900 and 1366x768, and a newcomer on a phone at 390x844. Its 39 findings, and why a fifth edition game's tables had not found those the page has whatever the game, are in `docs/REVIEW_PIPSQUEAK.md`, each marked fixed or not.

Batch 49 (2026-12-17) fixed most of it:
* moving: a Walk for every being, in a fight its 12" spent as it goes; the party sharing what it sees; free actions taking no time; the bank and the rest offered in a settlement only
* a fight: the mice saving for initiative and acting before or after their foes; reach; the turn's action as a budget, foes listed first; a creature's own attack; every die in the Log; morale only in the battle
* treasure: taken from a hoard and shared by the players, and given between mice; worn treasure earning XP; Grit; the usage dots on the sheet; a light counting down truly
* travel: the poor-weather save for each mouse and Watch, as the Watch passes; labels saying their kind, wage and ground; a consequence said by its name
* the engine: an input's `max` waiting for the input it reads, so every tablet is cast; a broken action told to a player as the GM's to mend, without the server's path; "2 watches", and a reminder's time in the game's units
* the page: Come out for everyone ticked; Pass time in the game's units; Start a fight leaving unticked those who cannot act; free move always in the GM's reach, and said when it is off (decided by the user, 2026-12-16); "no way to move" saying why; the guides of the engine, the page and the server for GMs alone (decided by the user, 2026-12-16)

Batch 50 (2026-12-17) made the five language changes the table asked for (decided by the user, 2026-12-17): a command's `options` and `default` reading `self`, so a creature's Attack offers its own attacks and those next to it, foes first; a command run on `one` entity the GM names, so a reaction is one roll and a cursed sword's -1 counts for the mouse who carries it; `larger` units of distance in `space`, so a hex says "1 mile" and Greywater "3 miles"; an `option_label` on a parameter of a command, an ask, an event or an offered procedure, so the consequences have their ids back as keys and are offered by name; and the turns' roll for those its `when` holds of, so a foe rolls no initiative (see Commands, Asks, Maps and Turns in DSL.md)

Batch 51 (2026-12-17) fixed most of what the page had (findings 21 to 24, 26, 29, 30 and 33): the card of what waits a line or two, with More, at the lower right where the party is under the lower left, never moving while shown, and on a phone a third of the screen at most; reminders in that card in every GM window, Done in one clearing all; a player's own line at the top of the side panel outside a fight, and in a phone's dock; focus kept off another action's button; the end of the Actions above a phone's band; Conditions, lights, treasure and 0 HP said to the player, and a GM's edit giving or taking a thing or a status said in the Log (decided by the user, 2026-12-17); Fit framing what the viewer knows of a dark map; and the GM's map at 1366 by 768 456px tall, from 390. A check on the live server the same day (`<records>/playtest/b51-check/LOG.md`) found each held only in part, and batch 52 (2026-12-17) fixed most of what it found: the card opened by More closing again as news comes, at most 30% of the map, moving once, as it opens, off the party; "Nettle Whitlow moves (3 times)."; a phone's dock keeping the player's line in a fight; the zoom bar off the hint under the map; "The GM set Nettle Whitlow's HP from 2 to 0."; a reminder's ring plain for four seconds, and Show on map in every window of the same browser; the GM's tools in two columns at 1366 by 768, Undo in sight, and the Map tab never scrolling the page; Fit after a move framing what is known, cells no smaller than 32px on a phone; a walking player kept in sight by as little a pan as it takes; and Start a fight ticking only those on its map and in the party's knowledge.

What is left, worst first, each under its priority in Shipping the MVP. The next table of The Dinner Bell says whether the fixes hold, as a fifth edition game's next says whether its own still do (see Why a fifth edition game's tables did not find these in `docs/REVIEW_PIPSQUEAK.md`).

The GM's hands (3):
* **At 1366 by 768** the map is 456px; 500px needs a shorter fixed To hand (see the Not built line in The map's frame in docs/page/gm-screen.md); and the map is some 90px narrower for the tools' two columns

After shipping:
* Force something with a target, a tool and a roll, so a pickaxe plays a part (finding 37)
* Travel asking the hex, on the map (finding 25)
* Joining by a code passed by hand; map labels cut off or overlapping; a large creature's token smaller than a mouse, and one downed looking whole; the Log opening at its oldest line; "Dismiss" and "Put away" for one act (finding 39)
* `charming-rpg check` refusing a label which reads a later input and cannot cope with its being `null` (finding 13; see An action's label and the inputs after the first in docs/dsl/actions.md)

**Risk**: low. The page's, and Pipsqueak's content.

## What a recording of a character being made found

A recording on 2026-12-15, for a narrated video (see Videos of a play-test in docs/DEVELOPERS.md): an AI play-tester new to the page made a 1st-level halfling rogue, Criminal, in a fifth edition game on the live server, as `newplayer@example.org`, at 1920x1080 (log, pictures and the video in `<records>/video/fifth-maker/`). Every step could be finished, with no errors. What it found, worst first, under priority 6:

Batch 47 (2026-12-16) fixed most of it: a character made for a seat said from the maker's start to its Review, the seat's card saying it waits for the GM with Withdraw, and the GM's answer told; Join it? for a code typed in; the Portrait step saying what the soft lock allows before Upload, a real Upload button, and the portrait in the sheet's preview; a search keeping its field; a weapon the class is not trained with said; a swap said as one, and the weapon preview naming both; a class's card unchanged once chosen; a rogue's Expertise listed; the background's increases after the scores and Weapon mastery after the weapons; the rules said in place of a book's tables; a kit saying what is in it, a pack it gave said; a tool's weight once; Navigator's tools out of Kits; no budget of nothing; and "Added by your choice" for "New step" (see Make a character in PAGE.md).

Batch 48 (2026-12-16) fixed the rest: the Portrait step offering the game system's own pictures, those of the options chosen (a `picture` step's `of` and `art`, decided by the user, 2026-12-16; see Choice processes in docs/dsl/choice-processes.md), kept as the game's, costing no quota, so a newcomer in no world chooses one; a dialog's body scrolling under its title bar, the page behind held; a step cut at its foot fading into Back and Next; Expertise at later levels, the bard's and the ranger's chosen and the rogue's 6th listed; the new character's card in view after Finish; a feature saying what it opens when pointed at; the sign-in line saying Email is for the operator's accounts; Join a world's heading said once; a sheet in a world headed with its character's name; Give up the seat and Free the seat for Free; a name under On the map marking its token; a sheet's pictures larger; and the way out's name kept off tokens (see Make a character, A dialog holds still and Pictures and sounds on the page in PAGE.md). What is left:

* **Steps** (after shipping, the user, 2026-12-18, not knowing yet what players at a table would prefer): the list grows from 16 to about 24 as choices add steps. Batch 48 proposes "n of N done" in the wide list's heading, with "a choice may add more"; the narrow list was kept free of totals on purpose ("a total grew as the maker was used"). A table's players say which

**Risk**: low. The character maker's page and a fifth edition game's content.

## What a review of the API's changes of December 2026 found

A review on 2026-12-08, by reading the code, of what the API server and the users' store gained since the last fixes of the reviews above (API 1.228.0 to 1.252.0): the first sign-in page and agreements signed with keys (MVP62.md), sessions, random tables and wandering creatures, sites, seats' summaries, the Endings tab's New…, Discord and invitations as links. Its report is kept with the review's working files. What is left:

To decide:
* **A key added with the session alone**: `add_key` stores any valid key for whoever is signed in, with no proof the browser holds it, so a stolen session can add a key and sign as its user. A signature proves that someone with the user's session added the key. Signing in again to add a key, a challenge signed by the new key, or MVP62.md and the signing text saying what a signature proves, is to decide with the legal review

**Risk**: low. Each is local to its route or query.

## What a GM rebuilding a fifth edition scenario found

A GM, an AI agent using only the page and as a UI/UX specialist too, rebuilt a fifth edition scenario on 2026-12-12 from its printed files, in a new, empty design on a fifth edition game: the premise, the marsh-kin and an elder with their four attacks, Ovin and Sesk, the temple's map in full and the fen's in outline, two encounters, an ending with rewards, a pre-made Brannoc at 3rd level, then a test world, a change and a second one, a version gone back to and a download. About 580 clicks in an hour, and no language typed (log and pictures in `<records>/playtest/rebuild-temple/`). Its verdict: "Mostly yes: a GM who is not a programmer could rebuild most of the adventure in the page... Three things stand most in the way: making a monster's attacks, testing a fight, and the program's words." The Major findings of docs/REVIEW_WORKSHOP.md held fixed, but for the language's names, which are still met (below). What is left, worst first, each under its priority in Shipping the MVP:

Batch 33 (2026-12-12) fixed the worst of it: a workshop monster's attacks offered by hand after Multiattack, Divine Aid said as one pool, a kit's armour saying it is worn, a fight's own Play it with the party in it, the monster attack form as a stat block's, skills with spaces kept, the finished encounter in its columns, the check's errors counted, the GM's words in toasts, and conditions said as sentences, with groups, scaled numbers and where someone is (see Endings in the workshop and Conditions as sentences in docs/page/gm-screen.md). What is left:

The workshop for a GM new to it (12):
* **Conditions as sentences, what is left**: a granted status's When, as written, is not on the editor yet, needing offers over `self`; a group negated, and a number compared with another creature's, are not offered

**Risk**: low. The page and a fifth edition game's content; a holder's mark and a column's values are small declared forms (Language limits 7).

## What the play-tests of 2026-12-05 found

A GM new to Charming, an AI agent using only the page, played MVPs 47's and 48's Definitions of Done in the workshop on 2026-12-05 (log `<records>/playtest/dod-1205/workshop/log.md`), and a session of a fifth edition scenario the same day, by a GM, an experienced player as Wren and a newcomer as Tamsin on a phone, met MVP 52's (logs in `<records>/playtest/dod-1205/table/`). What is left of what they found, worst first:

A fifth edition game, against SRD 5.2.1:
* **Spells left to the GM by hand**: 198 of a character's spells and 215 of a monster's are still the GM's, most of them out of a fight (see a fifth edition game's PLAN.md, Stage 6). Of a monster's, Shield, Spiritual Weapon, Scorching Ray, Sleep and Fly are played since batch 63, and a dryad's Charm Monster, an efreeti's Wall of Fire and a mummy lord's Insect Plague since batch 65, and Phantasmal Killer, Finger of Death and the Power Words, a character's and a monster's, since batch 66; Finger of Death's Zombie is the GM's, by a reminder when it kills a Humanoid, as a monster cannot command what it raises, which is Animate Dead's need too; a character it kills outright gets no reminder, as a fifth edition game has no instant death for a character. Nearly all left are past CR 8: Animate Dead, Telekinesis and Shapechange. Spiritual Weapon's blow as it is cast (SRD 5.2.1: "make one melee spell attack") waits for a Bonus Action, a character's and a monster's alike; Sleep's second save works its DC out from the caster's scores, which agree with the couatl's and the oni's stat blocks, where a `dc` given through `save_or_status` would hold for any. Of those played, Enhance Ability's 5 more to a passive score, Enlarge/Reduce's size itself, and Heat Metal's object dropped, are the GM's. Beacon of Hope and Dispel Magic are played since batch 47, by a roll modifier's `maximise` and a status's own `param`s (see DSL.md). Of those cast in a fight, Blink needs the Ethereal Plane, which nothing models. Gust of Wind is played (batch 62), but its push goes straight away from the caster, not along the Line, and two gusts at once cost double once; and Call Lightning's storm is said by whoever casts it, as the language has no question for the GM alone, the GM seeing it in the Log. Of flight, a Giant Insect's speeds, which are by the insect chosen, are the GM's, and a GM who gives a flyer Prone by an edit lowers it too, as an edit is taken as it is and sets off no rule
* **Dispel Magic reaches 70 of 77 spell statuses** (batches 48 and 61, decided by the user, 2026-12-16, game-system independent): the event which names a status carries the spell's level, given to the status's `level` param, the general conditions declaring it with `default = null`, with no change to the language. Left to the GM by SRD 5.2.1 (the list is in a fifth edition game's PLAN.md, Stage 6): Haste's lethargy, Spirit Guardians' slowed, a ritual's wait, Confusion's three turns (which end with it), and the GM's concentration marker. A condition a hazard's zone gives, Grease's prone or Web's restrained, has no level either, as the hazard is a place, not a creature's spell (the agent's own call)

The maps:
* **Still so from 2026-12-04**: the map's zoom changing by itself after a dialog: not reproduced on 2026-12-10 on the temple's five maps in a play world at 1366x768, through the Log, Add a trigger with each tool, and choosing maps and tokens, nor on 2026-12-12 on the temple's design through Add a trigger and the Maps dialog, whose Save letting a resize fit the map again was the one path found (`still-workshop.spec.js`). The Log's dialog in a play world left the zoom on 2026-12-13; the ending's scrolled the page under it (What the session of a fifth edition scenario of 2026-12-13 found)

**Risk**: medium. Spells left to the GM are rules a fifth edition game breaks in most fights; the rest is the page's.

## What the play-tests of 2026-12-04 found

Two play-tests through the page, AI agents using only it, of the Definitions of Done of MVPs 47, 48 and 52: a GM new to Charming in the workshop, and a session of a fifth edition scenario, played to Ovin's surrender in about 95 minutes, by a GM at 1920x1080 and 1366x768, an experienced player as Wren at 1440x900, and a newcomer as Tamsin on a phone (reports in `<records>/playtest/dod-1204/`). What they found of each MVP is in its Implementation Status.

The players:
* **Focus after an action**: Healing Word's, lost as its slot's box closed, is kept (`actions-focus.spec.js`). Drop prone under the pointer was seen again on 2026-12-13, after Search for traps (What the session of a fifth edition scenario of 2026-12-13 found); "Give something to Ilse" was not reproduced

**Risk**: low. The page's.

## What the session of a fifth edition scenario of 2026-12-03 found

A session of a fifth edition scenario played through to "Sesk freed, the village's friends" in 40 minutes: a GM at 1920x1080, an experienced player as Wren at 1440x900, and a newcomer as Tamsin at 1366x768. Both players would come back; the GM would not run a campaign on it yet, though "the fights were better than a virtual tabletop".

Bugs:
* **A GM's drag passes what lies on its way**: a drop asks where its cell has a map trigger or a zone's trigger which does something, as a trap's (see Actions on the map in docs/page/maps.md), and is otherwise placed, "placed, not walked", so a shut `door` (`doors.charmrpg`) or a trap crossed on the way to a cell with none is still passed by a drag. Decided (the user, 2026-12-11), a drop stays a placement unless the GM walks it; after a play-test says GMs miss it, the server works out what a straight line from start to drop crosses, shut barriers and trigger or zone cells, e.g. "Placing them passes through The slab over the stair, which is shut; walking would stop at it", for the GM alone. The table of 2026-12-20 found a drop past the slab placed, with the stair's reminder saying it did not fire, as decided. A drop onto the temple's flagstone asks while it is armed (a test of its own repository, `maps-triggers.spec.js`), and says nothing once it has gone off, as at that table; its notice names the flagstone to the GM alone, a player reading "on" and the map's name. Bring the others putting a character on an unfound trap's cell does not tell the GM

**Risk**: low to medium. The drag is the page's and the GM's; a fifth edition game's are content.

## Tests: running only what a change needs: what is left

The groups are split by crate, and `scripts/test.sh changed` picks them from the files changed (see Tests by group in docs/DEVELOPERS.md). Still so:

* **A change to the engine's code still runs most of the groups**, as the storage, server, CLI and wasm tests depend on it; the layout test (a minute) is most of the wait. Wanted: the layout test only when a stored type, the content or the DSL's types changed, and the engine's groups chosen by the module changed (`src/sight` runs `engine-maps`), if a dependency check as reliable as the crates' can be made
* **A commit's smoke set** is 11 programs to link, about a minute under load, whatever changed

**Risk**: low. It changes the scripts and hooks, not what any test checks.

## The workshop for a GM new to it: what is left

A UI review in November 2026 used the workshop as a GM who had never seen Charming, at 1280 to 2560 pixels wide, in light and dark. Three rounds of it were fixed (see The scenario guide and Recipes in the workshop in docs/page/gm-screen.md). What is left:

* **One visual language**, the second review's largest finding, a design decision as a whole:
  * One terracotta means everything: pressed tabs and toggles, the pressed Guide me, main actions and Structure's keywords. Filled is to be the one action, a pressed tab another look, an underline or tint, and red for errors alone
  * A flat type scale: a section's heading, a step's question and its labels within 1px of each other, and the workshop drops the first screen's headings and panels
  * Many actions 12 px: Add file, Go to text, Add attribute, Add block, ⋯, New encounter, Add an empty one, Text
  * The first screen wears the parchment theme, its red #8a2f1b, and the workshop the page's own, #8a3b12, with other corners and headings; which the page as a whole wears is part of it
  * Files, Editor and Graph are quieter tabs, `ws-quiet-tab`, with no background until one is open, as they are for those who know the language; a play-tester (2026-11-28) read Graph as a different kind of button, so the quieter look does not say why it is quieter. Whether a design's graph is for every GM, and so not quieter, is part of it
* **The check's errors**: a message the table in `problems.js` does not know goes to its line in the text, with no Show me; and a fifth edition game's guide skipped is untested, as the page's tests have no a game system published apart

* **The workshop is overwhelming when first opened** (the user, 2026-12-06): a new GM opening the workshop still meets too much at once, though the reviews above fixed each part they named. Not yet looked into: what a new GM sees first, how many tabs, buttons and panels, and what they are asked to choose before they know the words. To find out by watching a GM new to it open a design for the first time, and to answer with one thing to do first and the rest out of the way until wanted; most likely with One visual language and a flat type scale, above

**Risk**: low. The page and content alone.

## Drawing a design's maps before its party

Batch 63 built the backlog's way (b): a GM draws a design's walls (square and hex), doors, land, areas and light in the workshop's Places and maps tab, by Open in the map tools under a place's picture, with no world and no party; each stroke is made in a world kept in memory, which needs no party, and its files written to the design as any change of its text, with its undo (see Drawing a design's maps in docs/page/gm-screen.md, and `POST /designs/{design}/maps/edit` in docs/API.md). Draw the maps and Take its maps are as they were, for walking a test world. What is left:

* **The other tools**: fog, sites and layers (triggers are drawn since batch 65, those on cells or areas alone), the Land tool's Fill and Ground paint, a door's asks and dragging its circle, and a measured map's land and areas, each a "Not built" line in docs/page/gm-screen.md
* **Open in the map tools says two things**: under the Files tab's and the guide's pictures it still opens a test world, as `workshop.spec.js` pins; the batch recommends every picture drawing in the tab, which changes those tests (to decide, the user)
* **The tab's clicks are its own**: `designdraw.js` has its own wall and door clicks, beside `map.js`'s, as the world's `MapPanel` is bound to a world's session; the drawing, hints and words are shared

**Risk**: low. The page, and an edit of the server's which takes only the map's drawing.

## The guide's later steps, as steps

Asked for by the user, 2026-12-06. The scenario guide asks eight steps (see The scenario guide in docs/page/gm-screen.md), and its last, Test it, ends with what it does not ask: "What the guide does not ask is done in the blocks and the text, with the cookbook's recipes", then four of docs/SCENARIO_DESIGN.md's steps, each by the cookbook recipes for it (`LATER` in `guide.js`): Lay the trail, Wind the clock, Shape it and Prepare the table. A GM new to the workshop meets them as a list of names at the end, to be written by hand in HCL, which is what the guide is there to spare them. Each should be a step of the guide, with a form, in docs/SCENARIO_DESIGN.md's order and words:

* **Lay the trail** (step 5): what the players must learn, each fact with its routes, a clue found, a person asked, a roll made, and what a failed roll still gives. Made as what the language has: a secret kept with `visible` and shown by an action or a rule, a reminder on a map, a check at a place. A form "A fact to find", with its routes, each one of those, and the fact's sentence for the GM to read when it is found; So far lists the facts, with how many routes each has, and warns of a fact with one route
* **Wind the clock** (step 7): what happens if the players do nothing, as a timeline, each step at a time (a day, an hour) with what happens, its sign the players can see, and what slows or stops it. Made with `schedule` and rules on time (Time in docs/engine/time.md), or a `clock` (MVP36.md, step 15) where it moves by what the players do; a form for a step of it, and the timeline drawn in order
* **Shape it** (step 8): the opening, the first scene and what it asks of the players, read aloud as the world starts (`engine.world_started`); the likely scenes, which the trail and the clock join; and who answers for time, the GM or the rules (see Choose a manual GM for a game of many rules, in docs/SCENARIO_DESIGN.md). The endings are the guide's step 7 already, which this follows
* **Prepare the table** (step 10): the read-aloud of each place and encounter, with those missing one listed; the cast at a glance, name, want and the line to play them by, as a table; random tables, names, rumours and wandering creatures, as random tables with a label, which the GM rolls from the Dice tab (see Random tables in docs/dsl/tables.md), made with A table editor for CSV files, below; and the reminders, the map's triggers which remind the GM, listed with where each is, so a GM sees what will remind them and what will not
* **Your own things** (the user, 2026-12-07): the guide has steps for the table, the places, the cast, the challenges, the fights and the endings, but none for what the scenario adds to the game, its own items, spells, monsters and the rest, which a GM now makes only in the Editor, or as an ending's reward by New item… A step before the cast, as the cast and the fights are likely to need the design's own monsters, with a section for each kind the game lets a scenario add, worked out from the game system as the Editor's forms are (see Forms derived from the game system in MVP44.md: for a fifth edition game monsters, spells and magic items), each with So far, the design's own of that kind as a table, and New…, opening that kind's form; and the cast and the fights offering the design's own monsters first where they choose a creature
* **Reward and change** (step 9), which the guide's endings step covers in part, and **Run it and look back** (step 12) are not in the list; the first wants what each ending changes for a next chapter (see Endings in docs/dsl/scenarios.md), the second what a world played from the design found, and are to be weighed with these
* **What it needs first**: Add a trigger, which reminders and the trail use, is in the workshop's drawing of a design's map since batch 65, for triggers on cells or areas. A step with nothing in the design yet, as a clock, should be skipped as any step is, and Test it should not need them

**Risk**: low to medium. The page, and forms writing what the language already has; a fact with its routes, and a step of a clock, are ways of writing triggers and scheduled events, not new concepts, unless a fact found is wanted on the Timeline as such, which would be a declared form (Language limits 7).

## A table editor for CSV files

The user, 2026-12-04: game systems and scenarios need a table editor for their CSV files (see Tables in docs/dsl/tables.md). The workshop's Structure view shows a CSV file as a grid: a text box for each cell, Copy and Remove on each row, and the first few rows until Show all (`workshop.js`). That is enough for a dozen rows of a scenario's treasure, not for a game system's tables: a fifth edition game's `spells.csv` has 1,641 lines and 25 columns, `magic_items.csv` 1,246 and 17, `monsters.csv` 633 and 43, and `monster_attacks.csv` 419 and 53, across 73 CSV files in the content. Wanted:
* **Columns as the `table` block declares them**: a cell is edited as its type says, its `column`'s or, for a column with none, the attribute of the table's `type` it fills: a number as a number, a definition or an enum chosen from those the game has, true or false as a tick, a set or a list as its items, split by the column's `separator`, a template as text with its references checked; with each column's `label` and `help`, and its `default` shown in an empty cell
* **The check at the cell**: `charming-rpg check`'s errors for a CSV file, which name its line and column (e.g. `items.csv:3:5: error: two is not a number (column BONK)`), drawn on the cell they are about, as the editor's text view draws them on a line
* **A large table worked through**: rows drawn as they scroll into view, the header and the key column held in place, sorting and filtering by a column, finding a row by its key, and moving cell to cell by the keyboard as in a spreadsheet
* **Rows and columns**: adding, copying, removing and moving rows; adding a column, with its `column` block written into the HCL beside it, and renaming one in both
* **Pasting from a spreadsheet**, tab-separated as one copies cells from LibreOffice or Google Sheets, over the cells chosen, and copying out the same way
* **What a row makes**: a row of a table with a `type`, which makes a definition, opens its card or form beside the grid, as the Editor shows a definition, so a GM sees the spell or item the row is
* **The file stays the file**: what is saved is CSV as DSL.md says it (RFC 4180, the first row naming the columns), rows kept in their order and quoting as it was where nothing changed, so a change reads as a small difference in version control; and a Content Layer's table which `adds_to` another shows the rows it adds beside those it adds to

**Risk**: low. It is the page, with the workshop's module already reading a file's structure; typed cells need the `table` block's columns sent with the file's structure, which the module has.

## What the user found in the workshop, and on a GM's first screen

Found by the user in November 2026, using the workshop on a fifth edition game at 2560x1440.

* **Blocks and forms, by no rule** (the user, 2026-11-29): the workshop shows a design's parts as blocks in some places and as forms in others: Files opens on the text and blocks, the Editor on blocks, the guide's steps on forms and recipes, the Party tab on the character maker, and the Endings tab on its own form. A GM cannot tell which they will meet, or why. To decide: one view first everywhere, with the other one click away from the same part, and the page saying which it is. A new entry made in the Editor opens in its blocks, as every Editor entry has since e892cd0b, not its form (the user, 2026-12-12)

**Risk**: low. The page alone.

## What a review of the Editor found

The user found the Editor tab "very unwelcoming" (2026-12-10). A GM new to Charming, an AI agent using only the page, as a UI/UX specialist too, used it on a fifth edition game at 1280 to 2560 pixels wide, in light and dark, in a design of its own (report, log and pictures in `<records>/playtest/editor-1210/`). Its verdict: "a capable engine's inspector, not a GM's workshop"; the one view which feels like a game, the stat block of Card and Whole sheet, is a strip at the far right. Fixed at once: the list of a kind's entries running over the form, and a new monster's XP and side. What is left, worst first:

* **Where views, sheets and recipes are made** (the user, 2026-12-11): nothing in the workshop but the text in Files makes or changes a view, a panel, a sheet or a recipe. The Editor's kinds are definitions alone, and a layer's The game's rules lists Kinds of thing, Definitions, Actions, Statuses, Rules, Roll modifiers, Reactions, Commands, Procedures, Functions and Making a character, but none of these. Decided by the user:
  * **Recipes**: a scenario rightly declares none (see Recipes in docs/dsl/recipes.md), but a house-rules or homebrew layer should, as it adds to the game as its game system does, e.g. a recipe for its own kind of trap. The loader already takes one in a layer, refusing it only in a scenario (to check that a layer's recipe is offered with the game's); what is missing is the workshop: making and changing one in the layer's design
  * **Sheets**: a homebrew monster, spell or item may need a sheet of its own, and a layer's new concept surely does. E.g. house rules adding wings, a new entity type with Speed, Style and the rest, which no sheet of the game's shows: wanted, a sheet for it made in the layer's design, starting from the one the Editor already drafts from its sections (see A sheet made from sections in MVP44.md), and the game's own sheets changed by a patch, e.g. a creature's sheet given a group for its wings
* **The Editor named for what it holds** (the user, 2026-12-11): the tab should be "Custom …" (the words to choose, e.g. "Custom things" or "Custom content"), as what it holds is the design's own monsters, items, spells and statuses, and "Editor" says nothing of that. Its line under the tabs (`about`), the help which names it, and the guide's steps and the GM page which open it change with it
* **A kind's filters, gone with the list beside the tree** (the user, 2026-12-11): the list of a kind's entries beside the tree went, as the tree holds them, and Find finds them by name or key; its filters went with it, e.g. a fifth edition game's monsters by Size or Challenge, or Uugh's items by Tags weapon, each value saying how many it finds. Wanted: the chosen kind's filters under its heading, narrowing its entries in the tree, or the encounter builder's catalogue's, if the kinds within a kind do not already say the same
* **A row made into a block, for rules of its own** (the user, 2026-12-11): a monster, item or spell of the design's own is a row of a CSV file, which holds values alone. One which needs more, a rule, a power or a type of its own, must be written by hand in Files as a block, as a fifth edition game's mimic is (a game system published apart, an `entity_type "mimic"` extending `monster`, and a `definition` holding the values its row would). Wanted: "Make it a complex monster" (item, spell, the words to choose) on one of the design's own rows, writing its values as a `definition` block in place of the row, with a type of its own extending the row's if asked, so the blocks can then add what it does
* **The game's own values, two small words**: one written as a block, not a row, says `true` and `false` as written where a row says Yes and No; and an enum with an empty value, such as a fifth edition game's Rarity, offers it as " (the default)"
* **A monster's form, what is left**: XP is not worked out from Challenge in the form, as only the game says one is worked out from the other (a game which wants it writes it in its rules, and the form then shows the number the rules give); a list of definitions or of fixed values is chips and a list of any words now is, but a list of numbers is still text with semicolons; and the stat block's essentials are in the game's own order of sections, which the page does not reorder by how often each is read
* **Small jolts**, not looked at again since the tree replaced the list beside it: counts late after a copy (not seen in batch 36 on a fifth edition game at 1366); a chosen kind's label on three lines; chosen shown three ways
* **Three looks for one workshop** (One visual language, above): the first screen painted parchment, the workshop flat beige, Files slate blocks, the Editor plain fields; the Editor's headings 1rem, as its text

**Risk**: low. The page, and a fifth edition game's content.

## What building a fifth edition scenario with the Party found

A GM, an AI agent using only the page, built a fifth edition scenario again in November 2026, after MVP 46: the map, both encounters, both triggers, the treasure, an ending, and a party of five made with the character maker in the Party tab, then played a round and a half in a test world. Every part went in and checked clean, with no raw text typed; the blocks stood in where the forms did not reach. Its verdict: a GM could build a fifth edition scenario in the workshop today, but not with forms alone. What is left, most valuable first:

* **Where the forms stop.** Five parts needed the blocks: starting the map, the pit trap, the labels of the pit and the far wall, the treasure entity, and the ending. Each has a form now (see Triggers for the GM, Recipes in the workshop and Endings in the workshop in docs/page/gm-screen.md); a play-test is to build them so (see 9 in Shipping the MVP)

**Risk**: low to medium. The GM's own values beside a design's choices, and triggers which send events from the map's tools, add forms over what the language holds; the rest is the page.

## What a new GM building a fifth edition scenario found

A GM new to Charming, an AI agent using only the page, built a fifth edition scenario in November 2026 from a printed adventure (the map, the party at 3rd level, both fights, the pit and the treasure), not from its file, through the scenario guide, the recipes, the character maker, the map's tools, the encounter wizard and the Endings tab, then played it in three test worlds. Every part went in; the blocks were needed once, for the pit's prone, and no document. Its verdict: a new GM could just about build and run it in an evening, but what is made in a test world did not all come back to the design, and three of the four characters came out short of the printed sheet with no word of it. Each finding was checked against the code, the documents and SRD 5.2.1's own words. What is left, most valuable first:

* **Ilse's spellbook**: a character block's `abilities_learnt` (batch 66) holds an ability known and not ready, as Teach an ability writes; a fifth edition game's own Ilse, whose spellbook holds more than she prepares, is untried with it
* **Fights in waves**: creatures of one encounter arriving part-way, such as the two goblins behind the party. A second encounter started mid-fight joins the one running, which the wizard now says; one encounter in waves is a design change
* **A walk keeps to an enemy's reach** where another route costs the same: routes know no danger, so it needs a cost the game declares
* **Skilled** offers skills only, where SRD 5.2.1 gives "any combination of three skills or tools" (noted in a fifth edition game's creation.charmrpg and PLAN.md); a step has one `from`
* **Skills, Skillful and Skilled are three steps** (the user, 2026-12-07): each adds skills to `self.trained`, the class's from its list, a human's one of any, and Skilled's three, but the character maker asks them as separate steps, so a player chooses skills three times, each step knowing the others only by `has_skill` refusing a skill already had. A class taken later asks again (`class_skill` in `levels.charmrpg`). To consider the best way: one Skills step asking every source together, each choice said with where it comes from ("Rogue: 4 from its list; Skillful: 1 of any; Skilled: 3 of any"), which a step with one `from` and one `where` cannot say; the steps kept apart but shown on one page; or a step made of parts, each with its own count and `where`, which is a change to the language (DSL.md, the loader and the shapes). Skilled's tools, above, are part of the same question
* **Preparing spells**: a bard, sorcerer and warlock replace one on gaining a level now (batch 31); what is left is in A Short Rest's other features, in What the play-tests of 2026-12-04 found
* **Where the party starts**: Starts at… (batch 48) chooses one cell for one character; a group placed on one picture is not built

**Risk**: low to medium. A mark on holders and fights in waves change the language; the rest is the page and a fifth edition game's content.

## What MVPs 47 and 48 left

Triggers and endings are made with forms (see Triggers for the GM, and Endings in the workshop, in PAGE.md). What is not built of them, each small:

* **A `when` chosen on the page**, such as the temple's slab not yet shifted, `!entity.slab.SHIFTED`: a condition on the world is written, in the blocks or the text. Why: a GM wanting "only the first time" or "while the door is shut" must leave the form. Add a trigger's Once covers the commonest. Batch 48 found it is not small: a trigger chosen on the page is built in code, not HCL, so the engine in the browser needs no parser (Triggers chosen, not written, in ENGINE.md), and a `when` needs a structured condition in the new trigger and its edit, Rust building the expression for each kind of clause the Conditions editor offers, reading it back, Take its maps writing it, the editor's offers served for a world, and the module's size; or the engine given the parser for expressions, at a larger size. A batch of its own
* **A trigger around a token, or on something done or seen**, is left out by Take its maps, saying so; only a trigger on a region or cells is taken to the design (see Exporting a map in docs/engine/maps.md)
* **Who in the blocks**: the blocks' choice for `who` offers every entity type the game has, not only those on a map, as the blocks know no world, and show an event's options and defaults only where they are written out (the page's Who offers each kind by its own label, and the game's character type as "Any character, seat or not", since batch 48)
* **The endings' graph**: a hand-written ending is not a node in the design's graph, so its place is read from its span, and the graph does not show which rule reaches which ending
* **An encounter's treasure** stays words, given by the GM's Give gold and Give an item, not rewards given through the rules when the encounter ends (see Recipes in docs/dsl/recipes.md)
* **An ending's rewards in a game system's own endings**, and the next chapter reading the ending reached (see Endings in docs/dsl/scenarios.md)

**Risk**: low. Each is a form or the page; none changes the language or what a world stores.

## The graph and recipes together: a study

Asked for by the user on 2026-12-11, under priority 11, and written in batch 63: `docs/STUDY_GRAPH_RECIPES.md`. It found the graph has no node for a map's trigger or a scenario's entity, so a trap's trigger shows the rule which hears it but nothing which sends it; that blocks a recipe wrote carry no mark of it; and that neither is in the browser's module. It recommends, for the user to decide:

* **Into priority 11**: each recipe's **What it does in this game**, opening the Graph at the nodes its blocks name, one wire each way, from the game system alone (about 3 to 5 days; a `shows` list on `GET .../recipes`; no change to the language)
* **After shipping**, in order: triggers and a scenario's entities as nodes of the graph; a recipe's blocks drawn before they are written; the graph offering recipes on a node; a recipe's blocks marked as its own, the one change to the language

**Risk**: low. The page and the server's graph; no change to the language unless the last.

## Long text in the blocks: what is left

The workshop's blocks show prose, a field whose shape's `value` is `prose` (an encounter's `notes`, `read_aloud` and `treasure`, an ending's `read_aloud` and `notes`, and a scenario's `description`), in a box which grows to what it holds, and in a window of its own for long text. Left:

* **Text worked out**, with `${...}` in it: shown and written as the language writes it, where it could say what it works out to for an example. Batch 66 found nothing in the Editor which works out one field for an example, so it would need the server to work a template out, a new request

**Risk**: low. The page alone.

## Lists in the blocks: what is left

The workshop's blocks draw a list of names or entities written simply, e.g. a scenario's `players = [brannoc, wren, ilse, tamsin, novice]`, said in its sentence by names, "Ren and Sam", and as a row of sockets on focus, each with its × to take it out and a + to add another, picked from the entities of every file of the design for a list of them, and moved by Alt with ← and → or dragged by its grip, a list laid out one item to a line keeping its layout (batch 66); the brackets and commas are the page's to write. A list worked out, e.g. `[for c in ...]`, and one with fixed options, such as a trigger's `on`, are a socket of their own, as written. Left:
* **Other lists**: a `list` of anything, and points (see A creature of several, and points, as blocks), are text as written; a map's `cells` are said by how many and picked on the map (see Cells in the blocks in MVP44.md)

**Risk**: low. The page alone.

## What a session at the table found

A GM and two players played a session of a fifth edition game's Crypt through the page in November 2026: session zero, exploring, a fight of three rounds, and a rest and a level afterwards (see docs/REVIEW_TABLE.md, whose numbers are given here). What is left, most valuable first.

A fifth edition game's content, in a game system published apart (14 to 19):
* **A rest's hours**: a Short Rest passes 1 hour and a Long Rest 8, 600 and 4,800 of a fifth edition game's rounds, asked for as `long`, which an automatic GM passes beyond its limit and a manual GM approves without being asked to be sure (see The automatic GM's limit in ENGINE.md, and `request_time` in docs/dsl/effects.md), and so does Attune's hour. A Long Rest is ended early by a fight starting, a spell which spends a slot, or damage, with a Short Rest's benefits after an hour, and the GM may interrupt, resume or finish it (batch 28, `resting_long` in a fifth edition game). A rest held or stopped, a Short Rest interrupted, and a ritual or attunement's hour broken off cancel what they scheduled and withdraw their request for time (batch 31, `unschedule` in docs/dsl/effects.md). What is left: a quiet rest adds some 9,600 entries to its Timeline (see Long stretches, quickly, in Calendars and times of day)

**Risk**: low. The Timeline's length over a quiet stretch.

## Ending attunement in a fifth edition game

`ATTUNED` on a fifth edition game item is set by `attune`, and `end_attunement` sets it back, in a Short Rest spent focused on the item, as SRD 5.2.1's Ending Attunement allows, but for a cursed item (`CURSED`); death ends it too, cursed or not (`death_ends_attunement`, as the Dead condition says), and so does another creature attuning to it, and 24 hours more than 100 feet away (batch 31, `attunement_far_starts`). What is left:
* **An item made attuned by hand**, with no `ATTUNED_TO`, has no creature, so the distance rule passes it by, and stays attuned until the GM ends it; the scenarios rely on it being its holder's, and a test pins it (batch 66). To decide: keep it (recommended), or name its carrier at the next round
* **Every round reads attuned items** since batch 66, so a GM's edit moving an item or its creature far starts the day's count, as an edit sets off no `becomes` rule (An edit sets nothing off, in docs/engine/gm.md). A `becomes` rule read again after an edit would let a fifth edition game drop the round's look; to weigh against what the GM's edits are trusted to do

**Risk**: low. Content in a game system published apart, with a test in its own repository.

## Flaky behaviour on the page

What the page has been seen to do once, and could not be made to do again. Each is kept with what was ruled out, so the next sighting starts there, and moves to a section of its own, or a fix, once it is caught. Flaky tests are in Running the page's tests automatically.

* **A play-test of a round ended by a player's End turn under a manual GM**, with the browser's console kept: the GM's page once stopped drawing while it said live (2026-12-02), and was not caught again. The likely cause, a drawing held by a press, is guarded (see Drawing what was heard in docs/page/module.md); the other cause named then, `render()` throwing on a round over, a round asked of a manual GM or a chosen creature whose turn ended, was not found: it would now show the bar, and the console says what threw

**Risk**: medium. A GM who trusts "live" waits for players who have finished; and what was ruled out leaves the page's own drawing, which every screen relies on.

## What players said of making a character

What a player new to the game said in November 2026, of making a character in a fifth edition game on the page. What they asked for:

* **Ready-made characters**: Make a character offers "Take a ready-made one" from the party of a scenario on the server, each made by `choices`, copied into the library as it is (batch 31, see Make a character in PAGE.md). What is left is a game system's own, offered to every player, which needs a place in the language: batch 31 recommends a top-level `example` block in a game system, with its `choices` and `description`, finished by `charming-rpg check` and listed above the scenarios' parties, after shipping (the user, 2026-12-12; see Example characters for each game system).

**Risk**: low. The library's card, and a game system's own ready-made characters, which need a place in the language.

## What a review of the page and the server keeping in step found

A review on 2026-11-30, in three parts read from the code (worlds in play; everything outside a world, which has no stream; and the model, coalescing, resending, the module and versions). Each was checked against the code. Left, in the model, the module and versions:

* **A tab with no stream open** on a server with no sign-in learns of an upgrade only when it next asks (see Versions in docs/page/module.md); a signed-in tab learns from the user's own stream

**Risk**: low. What is left is local to the page or the model.

## What a third pass over the code found

A third pass, in November 2026, ran clippy's pedantic lints with limits on length and complexity, looked for repeated blocks, and read each crate and the page. What it left, by what is wrong:

The server:
* **The users' store's tests failed twice in PostgreSQL**, each test as it opened a new database, saying only "db error", and could not be made to fail again in twenty runs, nor in twenty more under load on 2026-12-01. The cause is not known. A migration has two minutes, the throwaway database does not wait for the disc, and an error carries PostgreSQL's own words and its causes, so if it comes again it says why. Two trees still should not share one `CHARMING_TEST_DATABASE_URL`, as a dozen processes reach PostgreSQL's hundred connections

**Risk**: low, but the PostgreSQL failure's cause is not known.

## Chat and voice: integrated, never built

**Integrate, never build.** Charming never has chat, voice or video of its own. It is not what Charming is for, it would grow without end (moderation, history, notifications, calls, recording), and it carries legal weight a group's own server should not: keeping and deleting what people say, reports of abuse, and consent to record. Groups already talk somewhere, most in Discord, and Charming goes there: it posts what happens in the game to the group's channel, and knows where the group meets to talk.

Discord is built, as MVP38.md designs it: a players', a GMs' and a voice channel (see Discord in docs/server/api-server.md). To ship, the integration must be obvious, easy and documented:

* **Tried against Discord itself**: MVP38.md is built, but no test has posted to a real webhook (see Risks in MVP38.md). A group links a real server, plays an evening, and what it finds is fixed, before MVP38.md moves into the reference documents
* **Discord decoupled by a fire-and-forget queue** (the user, 2026-12-16): the world hands each line to a queue and goes on, never knowing whether, when or how it was posted, and something else drains the queue to Discord. Today each linked channel's poster is a `tokio` task inside the server, living only while its world is open, which reads what to post as a job on the world's own thread, and keeps lines Discord has not taken in the server's memory, with `posted_to` written once Discord says yes (see Posting in MVP38.md). The world does not wait for a post, but the poster is tied to the world's thread, its opening and closing, and the server's process. To decide, with what each costs:
  * **Internal**: an outbox written with the Timeline on the world's thread, in the same transaction, so a line is queued exactly when its entry is; a worker of the server's own, apart from any world, drains it with its own retries and Discord's limits, and marks what was posted. Nothing new for the operator to run, and nothing lost or posted twice across a restart
  * **External**: the same outbox, or the event stream the API already serves, read by a process of its own (a `charming-discord` container beside the server), or lines pushed to a queue service (NATS, Redis Streams); Discord's client, token and failures then live outside Charming, which also opens the door to other services (Teams, Matrix) without changing the server. One more container, and a way for it to reach the outbox or a world's stream
  * Either way the poster no longer reads on the world's thread, and the world's speed no longer depends on how many channels are linked. Found while `a_world_never_waits_for_discord` failed under load (batch 48): twenty shouts took 5 to 10 seconds with Discord hanging, a quarter to half a second each on average, under the poster's 2-second timeout, so the test now holds each shout to it, not the twenty together; whether the posters' reads slowed them was not measured

What MVP38.md leaves out, each after shipping, and none needed for the above:

* **Reading Discord**: chat into the world, slash commands such as `/roll`, a player acting from Discord. Each needs a Discord bot, registered with Discord, with a token the operator keeps
* **Doing anything in voice**: joining, playing sound (see Audio Play in docs/features/assets.md), recording, or showing who is speaking on their token. MVP38.md keeps only the voice channel's link
* **Teams and Zoom's chat**: Teams' incoming webhooks are being replaced by Workflows, and Zoom's chat needs an app registered with Zoom
* **A channel for each player**, posting what their character alone sees, with a webhook for each seat
* **The players' channel as the whole party**, which needs sight for several viewers at once (see A table display seeing as the whole party)
* **Pictures, maps and handouts** posted to Discord (see Handouts in docs/features/assets.md)
* **A session summary** posted at the end of an evening (see Session log in docs/features/communication.md)
* **Messages edited or deleted** when the GM undoes something
* **Discord in the TTY and `charming-rpg remote`**, which have no world settings

**Risk**: low. It is a client of what the Timeline and notices already give.

## A fifth edition game in a repository of its own

**A fifth edition game is published apart from the engine**, in a repository of its own, cross-referenced, so a takedown aimed at a fifth edition game reaches a fifth edition game alone and not Charming. Charming knows no game, so nothing in the engine needs a fifth edition game; a fifth edition game's content, tests, scripts and worked example are now in [its repository](https://github.com/charming-rpg/charming-rpg-system-fifth), which runs its tests against Charming's crates checked out beside it; the engine plays content of its own in their place (`crates/charming-rpg-storage/tests/layout/content/` and `crates/charming-rpg-dsl/tests/shape_fixtures/`). Where a complaint would most likely land is a trademark, so the engine's repository names none.

What is left:

* **The names** (the user, 2026-12-21): both repositories are in the GitHub organisation `charming-rpg` (https://github.com/charming-rpg), with their full names, so a clone or a fork still says what it is: a fifth edition game's is `charming-rpg/charming-rpg-system-fifth`, and the engine's `charming-rpg/charming-rpg`. The new repository is `charming-rpg-system-fifth`, by the convention for content published apart, `charming-rpg-<kind>-<name>` (see Publishing content in a repository in docs/dsl/files.md), and the engine's repository is made anew as `charming-rpg`, which says it is for role-playing games, as `.charmrpg` does, and is not taken for the Rust charting library `charming`. A scenario's repository is named for the scenario alone, not its game system. The crates (`charming-rpg-dsl` and the rest) and the command (`charming-rpg`) were renamed to match (the user, 2026-12-21)
* **A fifth edition game as a module an operator installs** (the user, 2026-12-21): a fifth edition game is built, released and installed as a package, not a folder copied in or mounted: an archive of a new kind, `system`, in the archive format (see Archives in docs/server/api-server.md). Its manifest gives the game system's id, name and version, the Charming versions it is for, its licence and attribution (the SRD's, word for word), and every file with its hash. It is made the same each time by a command of Charming's, in a fifth edition game's repository's release, and installed by the operator, never a GM, checked as it comes in as every archive is (limits, paths, hashes, then `charming-rpg check`). It replaces `lan.yml`'s mounts, and "mount it to play it". To decide: whether its scenarios are carried in it or are archives of their own; whether the server reads it in place or unpacks it into the content directory; what a newer version does to worlds made on an older one; and signing (see Signing archives). A new kind of archive, past the feature freeze, asked for by the user as part of this priority
* **Nothing from closed sites**, in either repository, as a major risk (see Nothing from closed sites and tools in AGENTS.md): the reviews' mentions of it, among other tables, go with the trademarks below. The SRD's attribution keeps its address on its publisher's site, as its licence requires
* **The histories**: decided. The engine's repository is not yet public, and is made anew for its first release, from a tree without a game system published apart, so its public history never holds a fifth edition game, though 464 of its 2,690 commits touch it (2026-12-21). A fifth edition game's repository starts anew too, from the tree at the move, with no history (the user, 2026-12-21): SRD_LICENCE.md records where a fifth edition game once went outside the SRD, and an old commit would publish it. This repository stays private, as the record of both
* **Names a newcomer can read, before either repository is made** (asked for by the user, 2026-12-01): Names on the wire and in world files, `CHARMING_*` settings and the stack's service names were left by the crates' rename, for this pass. A pass over every variable, function, method, type, field and module, in the crates, the page's scripts and the scripts, for names which are human readable, descriptive, accurate and useful, so whoever reads the first public tree learns the code from it. A name says what the thing is or does, in the words the documents use (the Timeline, a seat, a status, a draft), not how it was built or what it once was; one which no longer says what it does is renamed, as docs/features/abilities.md still says Overlays for statuses; and one letter, as `w`, `g` or `h`, only where the code around it keeps it to a few lines, or it is the convention of the whole file, said once at its head. In Rust, a name is mostly brought in by `use` rather than written out by its path where it is used (the user, 2026-12-01): one step of path is fine, an enum's variant by its enum, `Effect::StartStatus`, or a module's function by its module, `upgrade::upgrade`, and each step more reads worse, with no sharp limit; a long path inline, `charming_rpg_dsl::model::effects::StatusRef::Named`, wants a reason. A path is kept where it reads better or tells two names apart, e.g. `fmt::Error` beside `io::Error`, or a name used once in a file whose `use` would say less than its path. Names on the wire, in world files, in archives and in the language are reviewed by it too (the user, 2026-12-01): they are settled formats now (see Nothing known is now or never, under Shipping the MVP), but nothing outside this tree depends on them before the first release, when the API's version and Charming's own are reset, so one which reads badly can still be tuned. Each such rename changes every reader at once: the page, `charming-rpg remote`, the module, the shapes and the content for the language, and the layout's upgrade of older worlds for world files. Done before the public history starts, so the renames are not part of it, and before a fifth edition game is moved out (the user, 2026-12-01): a fifth edition game's tests, and the page's tests, know the engine's and the page's insides by name, so renaming while both are in one tree changes them in the same commit, held by the same test run, where after the split each rename would break a fifth edition game's repository until it caught up

**Risk**: low for the design, as the engine knows no game. The cost is a fifth edition game's tests no longer running on every push of the engine, which a fifth edition game's own CI against Charming's trunk makes up for.

## Running the page's tests automatically

CI runs `scripts/test-web.sh` on every pull request whose change could break the page (see Which page tests a change runs, in docs/DEVELOPERS.md), and all of it once a night, on a maintainer's machine (see `.github/workflows/ci.yml` and `deploy/runner/README.md`). `--repeat-each` with the machine loaded (e.g. by `yes` processes) reproduces races quickly. Left, tests which failed once in a whole run and passed alone, so far not reproduced:

* **`blocks.spec.js`**, "a list is a row of sockets: each taken out, added and moved", failed once on 2026-11-28: after Alt+ArrowRight moved `ren` past `sam`, the second socket was not focused. The blocks may be drawn again from the text before the focus is put back on the socket moved. Not reproduced in 38 runs under load on 2026-12-01
* **`dice.spec.js`**, "counts its symbols, and the Timeline shows each die", failed once on 2026-11-28, in 0ms, on a `toBeVisible`: its setup, which signs in, more likely than the test
* **`help.spec.js`**, "the first screen's card opens the guides", failed once on 2026-12-01, its `beforeAll`, which signs in twice, passing its 30 seconds some 16 minutes into the run, while five other trees built and ran their tests on the same machine
* **Signing in, its request lost as the computer's networks changed**: Chromium drops requests (`net::ERR_NETWORK_CHANGED`) when another stack's containers start or stop beside the tests, and the sign-in form is not sent again. Found on 2026-12-26 in the traces of four tests which failed so in one run, and made to happen: of some 35,000 requests none failed with nothing started, and 2,823 of as many with a container started every two seconds. `signedIn` now begins again, and says so. It is likely, not known, to be what the sightings below were, as other trees' stacks ran beside each; to take out once whole runs stay quiet: on 2026-12-06, each once in a whole run while five other trees built and ran their tests: `offers-live.spec.js:62` and `telemetry.spec.js:124` together (its `beforeEach`'s sign-in again on 2026-12-23, once in 60 runs with seventy `yes` processes running: the other failure of this test, its pagehide check, was a race in the test, fixed); `edits.spec.js:181`, a 30-second timeout; and `table-notices.spec.js:333`, waiting for "Your characters" after signing in (`signedIn` in `helpers.js`), as `help.spec.js`'s and `dice.spec.js`'s were. The code exchange is sent once, so a lost answer or 20 seconds would be needed, where these failed at 8; the likelier cause is the exchange and the first screen's reads passing 8 seconds under load, to be told apart by a trace of one (`signedIn` already waits for `window.charming.ready`, in `readWelcome`). Also once each: `table-notices.spec.js:215`, waiting for "Your characters", and `maps.spec.js:2939`, "a pinch zooms the map", the only test signing in with `hasTouch`, whose request to Dex was aborted (`-1` in its trace) so the page never left for the sign-in; it failed once more run alone straight after, and passed three times over after that
* **"Draw the maps with the map's tools" not found after a reload and Draw the maps**, the same wait each time: `workshop.spec.js:1409`, "a door taken up with the Doors tool is taken out of the design with the maps", in whole runs on 2026-12-09 and twice on 2026-12-10, and `still-workshop.spec.js:126`, "a Save in the Maps dialog leaves the zoom the GM chose…", in a run of nine files on 2026-12-12, and `still-workshop.spec.js:160`, "Free move turned on says so…", in a whole run the same day; each passed alone straight after, `still-workshop.spec.js` ten times of ten. Batch 62 found a cause in the page: Draw the maps, Play, Check and Publish could be pressed before the design was read, and are now held until it is (two tests hold the design's read back to show it). None of the three failed in some 67 runs each under load, before or after, so they stay here until whole runs stay quiet
* **`endings-chosen.spec.js:67` and `workshop.spec.js:1779`** failed once each, waiting for a test world to open from the workshop, and passed alone straight after
* **`gm-page.spec.js:90`**, "My Players lists a GM's players, and the characters they show", failed once in a whole run of batch 55's merge on 2026-12-18 and passed on its retry
* **`gm-bars.spec.js:40`**, "End turn's own button stays in one place on every tab", failed once on the runner on 2026-12-22 on its 30-second limit: its trace shows no hang, only five API calls of 2 to 6 seconds each while the runner was busy, in a test of some eighty steps. Not reproduced in 10 runs under load; it has 90 seconds now. If it comes again, look at why `GET /worlds/ID` and `POST .../time` took 6 seconds on the world with traps
* **`maps.spec.js:2309`**, "opening the Layers tool does not take the map's view away", failed once in a whole run of four shards on 2026-12-10, the map's frame 90px higher with Layers open than before it, and passed in the whole of `maps.spec.js` straight after. It is likely the same as the Layers case of `still-large.spec.js` (see The screen holds still, priority 1), where opening Layers scrolls the page 91px down to show its options, there every time: on the page tests' small map, only sometimes
* **`guide-skips.spec.js:126`**, a design made through the guide with steps skipped, hangs to its 30-second limit now and then (on 2026-12-13 once in a whole run, and 3 times in 84 and once in 84 with `--repeat-each 4`, on batch 36's merge and on trunk before it), passing in about 3 seconds otherwise; what it reads then is a design half made, e.g. "encounter `pit_fight` needs `place`" in Tryout, or the page closed while it was at the ending's step. Batch 62 replaced its fixed `waitForTimeout(1500)` with waits on the page's own word that the design is saved; no fault in the page fitting it was found, nor one making an encounter in Tryout
* **`editor-graph.spec.js:108`** was flaky in a run of 2026-12-23 (PR #16) and none of 10 runs under load failed (on 2026-12-24, 28 of 30 passed under load of 64 `yes` processes, the 2 others failing in `beforeAll`'s sign-in; and 20 of 20 with each graph answer held 0 to 2.5 seconds; `graph.js` has no timer or loop which draws the side again): a press on Open in the Editor retried for 30 seconds, the button "not stable" then "detached from the DOM", as if the graph's side panel was drawn again and again. The trace was not kept whole (the run's retry passed)
* **`guide.spec.js:132`**, "Add a place puts it on another map…", failed once in a whole run of batch 38's merge on 2026-12-14, the page saying "The design has no scenario block yet." where it wanted "Say where on Trap Pit it is": the design read before its scenario was written. It passed in the run before, and three times of three alone straight after. Batch 62 found a cause in the page: a tab chosen before the workshop's module came was drawn without it, so the Places and maps form had no scenario to write to; the tab now waits for the module (a test holds `workshop.wasm` back to show it). To take out once whole runs stay quiet
* **`endings-chosen.spec.js:395`**, "an ending's id is its first few words… and numbered where taken", failed once in a whole run of batch 43's merge on 2026-12-15, the endings file read before the second ending, `sesk_freed_the_villages_2`, was in it, and passed on its retry. Batches 42 and 43 changed the Endings tab (each ending's `reached`, and the warning card for an automatic GM, which Duel Prizes is not); if it comes again, look for the test reading the file before the tab's save has been kept
* **`workshop.spec.js:127`**, "a GM makes a design, and its text and structure follow each other", failed once on batch 45's merge on 2026-12-15, run alone after the whole suite had passed it: the blocks pane's first block hidden for 8 seconds after Files, and passed on its retry
* **`endings-tab.spec.js:264`**, "an ending opens on its block…", and **`live-drawing.spec.js:67`**, "an error while drawing is said, with Reload…", failed once each in a whole run of four shards on 2026-12-19, the first finding no Blocks button, the second no Reload, and passed on their retries. Neither failed in 15 runs each alone straight after

**Risk**: low.

## Signing in with Google or Discord alone: what is left

Setup turns on Google and Discord for anyone with an account, and Dex's passwords only when asked for (see Who may sign in and How the page offers signing in in docs/server/signing-in.md, and Limits for those signed in in docs/server/api-server.md). What is left:
* **A real application tried**: a real Google application, in testing mode, has signed in on a server behind Envoy (three accounts, six times, 2026-12-16 to 2026-12-19), so Dex's address beyond `dex.localhost` works. Google then refused to renew one of those sign-ins on 2026-12-20 ("Token has been expired or revoked"), within five days of the first, for a cause not known. Not yet tried: someone who is not a test user of it, and Discord. Left to settle: Google's consent screen at every sign-in, a home page and privacy policy for Google's consent screen (MVP62.md's texts may serve), Discord's verified email, and one person signing in by both being two users, each settled or said plainly for an operator
* **Moving an account**: users who signed in with a password before keep their worlds and library only under that account, so a server which had them needs a way to give a user's things to their new Google or Discord account, or says they start again

Later, if strangers signing in is a problem: only the invited may sign in, the `--oidc-allowed` list kept in the users' store, a GM's invitation adding the email it is sent to, and an operator adding one on Operator functions, with no restart.

**Risk**: low. Turning off passwords on a server which has them is the one step which can lock someone out, and setup keeps them where they were on.

# After shipping

## What a GM said of players' inventories (2026-12-22)

A GM's feedback, passed on by the user: players forget what they carry when the GM brings it up, and the GM wants to search for an item and be told who carries it, with its stats and description. Most of it is built: the world list's **Find by name** shows every thing so named and opens the inventory of whoever holds it, in every place, and **Open** shows it in Chosen with its card and description (see The GM's table on the page in docs/page/gm-screen.md). Batch 66 put a line over the list, for each name found, saying who has it and where, e.g. "Rope: Wren (Pack), Brannoc (Belt)", each opening it in Chosen. What is left:

* **A search of more than names**: "light", "healing" or "potion" finds a Lantern or a Potion of Healing only where the word is in its name. A search of an item's kind and description too, for the world list as for the pickers, which have it as not built (see Pickers in docs/page/module.md)
* **Pointing an item out to its holder**: the cause is the player forgetting, not the GM. From Chosen, e.g. **Remind Wren**, which shows the item on Wren's sheet, marked, with a line saying the GM pointed it out, so the GM does not say it aloud and wait for it to be found. Wants a design, and more than one GM asking for it

**Risk**: low. A search of descriptions touches what the server sends the page of each thing.

## A world's or game's own icon

Charming's own icon is on the tab (batch 57; see docs/page/playing.md). Whether a world or a game system shows its own, a theme's icon, is for after shipping.

**Risk**: low. The page.

## A character sheet as PDF

Moved into Should ship by the user on 2026-12-15, as priority 4, which was closed on 2026-12-18 (the user), nothing known being left of it but what follows. Batch 47 built Print on every sheet: the sheet's pages one after another, whole, for the browser's Save as PDF (see Printing a sheet in docs/page/sheets-and-themes.md). A fifth edition game's sheet, looked at on the live server on 2026-12-16, prints on seven A4 pages, nothing cut off. The paper is always light, whatever the screen's scheme (chosen by the agent which built it). What is left:
* **A sheet to play from on paper**, with empty boxes for what changes in play (hit points, slots used), needs content to say which values those are, e.g. a form for print, so it is a language change (DSL.md, the loader and the shapes), unless the user brings it in

**Risk**: low. The page alone.

## Fate dice: a player's roll or draw the GM asks for

The GM's own asks of a player for a die, a random table or a card are in The GM's own asks in docs/engine/gm.md, Decks in docs/dsl/containers.md, and The Dice tab in PAGE.md. What is left, after shipping:
* **A physical deck in a player's hand**, its card entered as a die is: the world's deck and the table's kept in step, the order, the discard and who holds what (the user, 2026-12-11)
* **Filling the twelve quickly**: a row of a random table holding the scenario's content other than prepared encounters (a monster, an item, a handout, a status), filled by dragging in the workshop, and offered to start when rolled, as the GM chooses
* **Who answered lately on a player's own screen**, beyond the dialog after a draw

**Risk**: low. A row's content is new to the language and the workshop.

## Scheduling sessions: integrated, never built

**Integrate, never build** (decided by the user, 2026-12-06). When a group next meets, who can come, and a reminder the day before are a calendar's, not Charming's. Calendars for people are much harder than they look: time zones, and daylight saving starting on different dates in each; sessions which repeat, every other Thursday but not over the holidays, and one moved without moving the rest; invitations, answers and polls for a date; reminders by mail and by phone; and each member's own calendar, Google's, Outlook's, Apple's or Nextcloud's, kept in step. Groups already have one, most in Discord's events or a shared calendar, and Charming goes there, as it does for chat (see Chat and voice: integrated, never built).

What Charming keeps is what was played: a session started and ended by the GM, and who came (see Sessions and Attendance in docs/engine/seats.md). Who said they would come is the calendar's, and is never read as attendance.

**The integration is a link** (chosen by the user, 2026-12-06; see When the group next meets in docs/server/api-server.md).

Not chosen, and each possible later:
* **The next session told where the group talks**: the GM's "next session" text, as they write it, posted to the players' Discord channel by the webhook which exists (see Discord in docs/server/api-server.md). Charming does not work the time out, so a time zone is the GM's words
* **Discord's scheduled events**, made and read by Charming, need a Discord bot with a token the operator keeps, which MVP38.md leaves out (see Reading Discord, in Chat and voice: integrated, never built)

Never built: a date for the next session worked out or stored by Charming, a feed of sessions to subscribe to (iCalendar), reminders, and answers to an invitation.

**Risk**: low. It is a link beside the world, as the voice channel's is; nothing the rules read changes.

## Shorter forms a sweep of the content found

A sweep of every game system against the language's latest forms counted the patterns content still writes the long way. The forms of low risk went into MVP36.md (A second sweep); `[a, b if cond]` was not taken, as it is not HCL. What is left wants a design of its own. Most valuable first:

1. **Lists declared once, which the checker knows.** a fifth edition game writes its 13 damage types out in full 15 times, and its 18 skills 5 times, so `"bludgeonng"` passes `charming-rpg check`. A declared set of names, read as `damage_type.fire` and usable as an attribute's type, would be checked as a status's name is. The 15 conditions, listed by hand for a worn item's immunities, could be read from the game in the same way, as every status with `condition = true`. **Risk**: medium; a new concept, which a fifth edition game's damage, resistance and immunity would move to
2. **Auras, as a declared form.** a fifth edition game's Auras of Protection, Courage and Devotion each repeat "a character on my side, with this feature, not incapacitated, within N feet". An aura on an ability or status, with its radius, who it covers and while what, would say it once, and the map could draw it. Auras are common outside a fifth edition game too, and a declared form is what Language limit 7 asks for. **Risk**: medium; wants a design

3. **Why one cannot act: what is left.** A status which says `stops_acting` is named in the reason, "Wren cannot act now: Paralyzed." (see Who cannot act in docs/dsl/entity-types.md). What `acts` alone stops is still only "cannot act now", as a condition gives no reason.
   * **A fifth edition game says it twice.** Its creature's `acts = !incapacitated(self)` (`creatures.charmrpg`) lists Incapacitated, Dead, Asleep and Drowsy, with Paralyzed and the rest by `counts_as`; and the same eight statuses say `stops_acting`. The two agree today, but a status added to one and not the other either stops a creature with no reason given, or gives the reason only on some. A fifth edition game's `acts` could keep only what no status says, `self.HP > 0` (a character at 0 starts Unconscious by `falls_unconscious` in `combat.charmrpg`; a monster at 0 is the case left), with `incapacitated()` kept for its 26 other callers. Or the checker could warn where a type's `acts` names a status which says `stops_acting`. Pipsqueak has no `acts` now, so has only the one
   * **0 Hit Points** with no status, a monster's, is "cannot act now" alone, where the GM wants "0 Hit Points"
   * Explain has nothing for a refused action beyond its reason, so a general way to say which part of a condition made it false, which a `when` and a `require` would use too, is still wanted for `acts`
   * The Timeline does not record a reaction passed over, so a reaction not taken by one who cannot act is silent, as one whose `when` is false
   * The page folds the actions on the reason's words, "cannot act now", with or without a reason after it, where a mark in the API would be firmer

   **Risk**: low for a fifth edition game's `acts`, which `fifth-play` and `fifth-gm` cover; medium for the rest

A second sweep, of a fifth edition game alone on 2026-12-06, counted repeated lines and expressions across its 28,000 lines of `.charmrpg`, and found these too:

4. **Parts shared between actions.** Casting with a slot is written out in 61 actions (27 on 2026-12-06), and each spell taken from the GM's hands adds another, with 204 still to take: the "Which slot?" input over `cast_levels(...)`, with the same `option_label` 45 times; two `require` blocks, one of them 49 times; and `costs` with `SLOTS = { at = max(0, input.level - 1), by = input.level > 0 ? 1 : 0 }` and `SLOT_SPELL_LEFT = input.level > 0 ? 1 : 0`. About 15 lines each, some 920 in all. A monster's power says what it costs in 5 lines, 18 times over. A named part an action takes in, holding inputs, requires and costs, would say it once. It must be a declared form, which Explain and the workshop can name, not text pasted in (Language limits 7). **Risk**: medium; wants a design, and an action's parts merged in a defined order
5. **A cost chosen by a value.** The first of several costs which can be paid is `instead` (see Abilities in docs/dsl/abilities.md), and doors and items could use it: they still pay `INTERACTIONS = free_interaction(self) ? 1 : 0` beside `ACTIONS = utilize(self) ? 1 : 0` 10 times, which is "the free interaction, else the Utilize action". What has no form is a cost whose attribute a table names: monster powers and others pay by a column, `row.BONUS ? 1 : 0` and `row.COST == "bonus action" ? 1 : 0`. **Risk**: medium; what is listed unavailable, and Explain, must say which was paid
6. **An attribute keyed by a definition.** a fifth edition game keeps 12 `<CLASS>_LEVEL` attributes and 4 `HIT_D6` to `HIT_D12`, each set by its own line of `class_of(self).KEY == "wizard" ? 1 : 0` in `creation.charmrpg` and `levels.charmrpg`, and read some 200 times. `self.LEVELS[definition.wizard]` would be one attribute, and a new class needs no new one. DSL.md already calls such paths "valid in principle … not built" (see References). **Risk**: high; a new attribute type, which world files store

Counted again in that sweep, for those above: `? 1 : 0` 164 times, of which 4, 5 and 6 take some 90; the 13 damage types written out 5 times, `["STR", "DEX", "CON", "INT", "WIS", "CHA"]` 6, the 18 skills twice and the conditions twice; `self.definition == definition.x` 17 times and `has_feature` 114 (see a fifth edition game's things by one pattern).

A third sweep, of every game system on 2026-12-19, read all 66,000 lines with the language's own parser. The forms it found wanting are built. What it found which the language can already say, each a cleanup with no change in play. **Risk**: low, each held by its game's tests:
* **Pipsqueak**: its three magic swords, 134 lines which `for_each` over three rows would say once; and "in a paw", `[self.main_paw, self.off_paw]`, searched by hand 30 times in `spells.charmrpg`
* **Conditions as text**: `condition_named` and `rider_status` are 66 lines which give each name its own status. A column can be `type = status`, which also catches a misspelt one as the game loads
* **Plain definitions as rows**: some 126 of a fifth edition game's gear, species and languages, 850 lines, differ only in their values. Long text reads worse in a CSV, so only where it is short
* **Said twice**: `save_of` (`sheet.charmrpg`) is `save_bonus` (`functions.charmrpg`); and `bloodied` is written out three times in `sheet.charmrpg`
* **Hard to read**: `skill_bonus_with`, `subclass_grants` (the same test for each of four classes), `class_scores_rolled`, `parts_text`, and `opportunity_attack`'s `when`, each 60 to 120 parts, nested 9 to 12 deep
* **Scenarios**: `gm_bonk` and `two_bonk` share 133 lines, and `campus_enrol` and `campus_dash` 221, which `extends` would share, unless each is kept whole as an example to read

One loss from the forms built: since Scorching Ray's rays became one effect with `for_each`, its Explain and Timeline no longer say a ray's target came "from input.rays = [...]", found comparing old and new engines on 2026-12-20. Whatever else goes over an input with `for_each` on a call may lose the same. **Risk**: low

Two cleanups of a fifth edition game remain. A feat is chosen with its own choices, the list and then the ability, which wants a choice with choices of its own. And `mastery.charmrpg:102`'s five Weapon Mastery definitions are listed by hand, as they are rows of `features.csv` sharing no attribute, type or grant, so saying it once wants a column, not a cleanup

Considered and not worth it: `within(a, b, n)` for `distance(a, b) <= n` (17 uses of `distance`, already clear), and `number(bool)`, which `count` covers. Not the language's: a fifth edition game gives conditions as text and maps them back with `condition_named`, where its inputs could offer statuses.

## Resolution Pipelines and working out again only what changed

The user, 2026-12-02: investigate how the two meet, before either is built. **Resolution Pipelines** (docs/features/combat.md) need rules on a stage's event to change its arguments before a later rule applies them, e.g. a hit's 12 damage halved by resistance, then 3 taken off, then applied (Not built, in Event arguments in DSL.md); today a fifth edition game works it all out in the attacker's procedure. **Working out again only what changed** is the graph of what each expression read, followed round until nothing more changes (Previews worked out again only where what they read has changed, and a seat's page built again only where it may differ, see Pages kept in docs/engine/ticks.md). Questions to answer:
* **Order against a fixed point.** A pipeline is ordered: each stage's rules run once, in a defined order, and a later one sees what an earlier one did. Following changes round until nothing changes is unordered and may run a thing again. Running a stage's rule again would apply it twice (damage halved twice), so only pure expressions, derived values, names, previews and views, may be worked out again; effects and a stage's rules never are. Where is that line drawn, and does `charming-rpg check` hold it?
* **What an expression read, when it reads an argument.** A derived value or a preview read during a stage may read `trigger.<arg>`, which a later rule of the same stage changes. Is an argument a value the graph follows, as an attribute is, so what read it is worked out again, or is it fixed for each rule as it runs, as now?
* **Previews of what goes through a pipeline.** An action's chance, or a preview of damage, would need the target's own rules at each stage (its resistance, a Shield waiting), so what a preview reads reaches into other entities' rules and statuses, and a change to any of them changes it. Is the preview then worked out by running the pipeline on a copy, as `prepared_difficulty` does, and what does the graph then record?
* **Explain and the Timeline.** Each stage's value, and which rule changed it from what, must be on the Timeline (The Timeline is complete, in AGENTS.md), so Explain can say "12, halved by resistance to 6, less 3 by Heavy Armor Master". A value worked out again by the graph is not a new entry; one changed by a stage is
* **Loops.** A stage's rule which changes a value another stage's rule reads, or a derived value read by the stage which set it off, could loop. The bound and the report of Previews worked out again apply; does a pipeline need its own

Wanted: a short study, with a worked example from a fifth edition game (an attack against a creature with resistance, Shield and Heavy Armor Master, previewed and then made), deciding the shape of each before either is built, so neither is built in a way the other must undo.

**Risk**: high. Both change how a tick works out values and how the Timeline records them, and a fifth edition game's combat would move onto pipelines.

## A world rebuilt from its Timeline

The world file holds the world as it is now, and the world before each of the last 20 ticks, for undo (see Undo in docs/engine/gm.md). So the world as it was at tick 41 of 300 is gone, which is why Explain for past ticks is not built. Event sourcing would keep enough to rebuild the world at any tick. There are two ways:

* **Replaying the inputs.** The world at any tick is its start, the definitions, and every recorded input run through the engine again. Most of it is there: the engine is deterministic (see Determinism in AGENTS.md), every input which starts a tick is on the Timeline with its values, and a tick stopped for a Prompt is already run again with its answers. It needs the starting world and each chapter's definitions kept, a world kept every so many ticks rather than only the last 20, so reaching tick 290 does not replay 290 ticks, and a check that every input is recorded in full: a GM's map edits, pictures and seats may not be. The hard part is versions: a replay is exact only under the same engine, so a world kept records the engine's version, and a replay starts from one kept by the same version
* **Folding the changes.** The world at any tick is every change entry applied in order, with no engine. It holds across versions, but many changes have no entry today: the random generator's state, the queue of scheduled events, `becomes` states, the order of turns and held actions, what fog has shown each seat, zones' counts, walks part way, requests for time. An event's arguments are stored as words, not values. And a tick changes the world directly in many places, so every change would go through one place which records it, or the fold would drift from the world without anyone knowing. That reaches most of the engine

What it would give: Explain at any past moment, undo past 20 ticks and redo, a world branched from a past tick ("what if it had missed?"), a disputed result checked, and a bug found from a player's world file alone.

First steps, which cost little and decide the rest:
1. **A replay test** is built, as `crates/charming-rpg-engine/tests/replay.rs`: each scenario in `content/` is played from two seeds, then again in a new world from nothing but the inputs on its Timeline, and the Timelines and worlds are the same, for every game. What it leaves:
   * **A character's edit or level** applied in a world (`apply_character_edit`) holds no edit, so it cannot be made again from the Timeline, and nor can an edit recorded before the edit was kept
   * **A tick which halts before making any entry records nothing** (`finish` in `game/run.rs`); every action makes its entry first, so it should not happen
   * **A world with a Prompt still waiting** cannot be rebuilt from its Timeline alone until it is answered, as its tick's start is in the world; the replay test answers what waits before it compares. Recording what started a tick as it stops would close that
   * **Not yet driven**: commands, asks, turns, chapters, edits other than renaming and setting a value, free moves, swaps and character edits, and a fifth edition game, in a game system published apart, whose games are slow
2. **A fold test, as a measure only**: fold the change entries and list what differs from the world, which says how far folding is

**Open question: is it worth it?** Large companies, such as a large publisher, record everything, in case it can be mined later. That need not apply to a small fan deployment, where a group plays a campaign on its own server and nobody mines anything. What a GM would use is Explain of the past, longer undo, and branching; whether those are worth kept worlds, larger files, and the discipline of folding is not known. The first steps answer part of it, as the replay test costs little and finds bugs in determinism either way.

**Risk**: medium to high. Whatever is not recorded now cannot be rebuilt later, so the cheapest time to decide is before real campaigns are kept; folding changes how the whole engine writes the world.

## Calendars and times of day

Game Time is a count of one unit, the `unit` of the game system's `time` block, e.g. a fifth edition game's round of 6 seconds, and every unit passes as its own tick (see Time in docs/dsl/time.md). A game cannot yet say what day it is, whether it is night, or how long ago something was in words a table uses; nor count in more than one unit, as a campaign travelling for days and fighting in rounds needs. Time is said in the unit and the `larger` units a game declares (`time_amount` in `game/time.rs`), so a Long Rest of 8 hours reads "8 hours", but nothing counts in more than one unit, and Ending attunement's 24 hours or a week's travel cannot be written as such. docs/features/core-concepts.md means Game Time as "in-world calendar and clock time, mapped from ticks according to the current Time Mode"; ENGINE.md lists calendars and times of day as not built. Asked about by the user on 2026-12-03, as rests came to pass time.

What it needs:
* **Units the game declares**, each a whole number of the one below it: for a fifth edition game, the round, a minute of 10 rounds, an hour of 60 minutes, a day of 24 hours, a week of 7 days, a year of 365 days (or as its calendar says, below). The tick stays the smallest unit, so `time.now` and every stored time keep counting as now, and a world from before reads unchanged; the maths stays whole numbers (Stable maths in AGENTS.md). Content may write an amount in any unit, `takes = 1 hour`, `lasts = "8 hours"` or `hours(8)`, whichever the language's shorter forms (MVP36.md) settle on, and `charming-rpg check` holds it to a unit the game has
* **Time said in words**: how long ago, "two days ago", in the Log and a character's notes (an amount is said in its largest units already, see Time in words in DSL.md)
* **A calendar**, the game system's, which a scenario may replace or set the start of: the length of a day and a year, months or seasons and their names (of uneven length, with days outside any month, as made-up calendars have), weekdays, and where the campaign starts, e.g. "the 3rd of Thaw, year 1172, an hour before dawn". `time.now` then has a date: content reads it (`time.day`, `time.month`, `time.year`, `time.hour`, or functions), the GM's screen and the players' header show it, and a session's start and end (see Attendance in docs/engine/seats.md) are dated by it as well as by the real date. The moon's phases and holidays are the calendar's content, read as any value is
* **Reminders in the table's time**: found by a play-test on 2026-12-09, a GM at 1366x768 through a fifth edition scenario's first fight and a Short Rest (`<records>/playtest/still-1209/table/`): a reminder says "Round 3600" six hours in, as a fifth edition game counts time in rounds, which a time of day would answer
* **Times of day**: dawn, day, dusk and night, from the calendar's hour (and season, where days lengthen), read by rules (light on a map with `ambient`, a creature which hunts at night, a shop which shuts) and shown at a glance. "Until dawn" as an amount: a Long Rest begun at 11 at night lasts until the morning, `request_time` and `advance_time` taking "until" a time of day, worked out by the engine from the calendar
* **The GM moving time in the table's words**: Advance time by minutes, hours or days, or to the next dawn, with what would happen meanwhile (scheduled events, statuses ending) listed before it passes (see The GM's tools for time and turns)
* **Long stretches, quickly**: a quiet stretch passes in one step to the next thing due (see A quiet stretch in Time passing in docs/engine/time.md). A time event's rules which say they run only at each hour or when something is due, so a stretch with rules which read the time (as a clock ticking) need not run each unit, which needs the language to say it; a week's travel or a month's rest is one long request, which passes in parts (`MAX_LONG_TIME`), and is quick when quiet, with 2 Timeline entries each unit; and a Long Rest's interruptions, which are a rule's to make (see A rest's hours: what is left, in What a session at the table found)
* **Time Modes**, switching between free and structured time (see Time and Turns in docs/features/time.md), go with it: rounds in a fight, minutes while exploring, hours or days while travelling (see Travel on a region in a fifth edition game's a game system published apart), each a unit of the calendar

**Risk**: medium to high. Units which are multiples of the tick change nothing stored, but how content writes an amount touches every `takes`, `lasts`, `after` and `request_time`, in the language, the loader, the shapes and every game; and passing time other than a tick at a time changes the engine's loop, which every rule on the time event relies on, so it is best decided before more content counts in rounds.

## Draw rules: how a deck may be drawn from

Asked for by the user on 2026-12-11, after deciding how the GM asks a player for a card (see Fate dice: a player's roll or draw the GM asks for): a declared deck should be able to define a **draw rule set**, which says how draws may be taken from it. A deck now is an ordered container, and how it is drawn from is said by each `draw` effect that names it (`from`, `to`, `count` or `until`, `refill`; see `draw` in docs/engine/decks.md), so two actions drawing from one deck may draw it differently, and nothing of the deck's own says what a draw of it may be.

Wanted, to be designed in an MVP of its own, after shipping (the feature freeze of 2026-12-10 starts no new MVP before):
* **The deck's own draw rules**, declared with it, which every draw of it is held to: how many may be drawn, from where (the top, the bottom, a card chosen, a card seen first), what happens to the rest (kept, put back, put on the bottom, shuffled in), and what follows a draw
* **Rules sensitive to context and modifiers**: a draw rule may depend on who draws, what is happening and what modifies them, e.g. drawing two and keeping one with a feature, a card drawn face up in a fight, or a status stopping a draw, as a roll's dice are changed by advantage. So draw rules need the same answers modifiers have for rolls: what they read, in what order they apply, and how they are recorded on the Timeline and explained
* **The GM's ask of a card** using the deck's draw rules when it has them, and a plain draw of one onto its discard when it has none, as Fate dice are decided

**Risk**: medium to high. It moves part of what a `draw` effect says into the deck's declaration, which every game with decks and their content reads, and a rule sensitive to context and modifiers is a new form of rule, with its own order, recording and Explain. Design it before any content relies on a deck's discard (Fate dice), so the two fit.

## A character's history, kept with the character

A character should carry the record of everything significant it has lived through: the worlds and chapters it played, the endings reached and rewards given, levels gained, items found and lost, foes defeated, the times it fell and was raised, the GM's edits of it, and notes such as "swore an oath to the Drowned King". Today a library character keeps only what it is now (`Character` in `crates/charming-rpg-storage/src/users/types.rs`: its attributes and items); what happened to it is on each world's Timeline, which is lost with the world, and is never seen from the character.

What it needs:
* **What counts as significant**, said by the game system, not the engine: e.g. an event or a change marked to be kept in a character's history, with the game's words for it, beside what the engine always keeps (a world joined and left, a chapter's ending, a level, a GM's edit)
* **Recorded with the character as it happens**, or gathered from the world's Timeline as the character is taken back, a chapter ends or the world is removed, so a character's history outlasts its worlds. Each entry names the world, chapter and Game Time it happened in, and links back to its Timeline entry while that world still exists
* **Read lazily**: a long campaign's history may run to thousands of entries, so the library list, a seat's sheet and a world's summary carry none of it; the character's own page reads it a page at a time, newest first, as Explain's history of a stored value is read (see Explain in docs/engine/explain.md)
* **Seen as the character is**: a player's history shows what they could see happen; the GM's, all of it. A secret kept from the player stays secret in the record
* **Copied with the character**: a character duplicated, or brought into another world, takes its history; one made again from nothing starts a new one

It touches A world rebuilt from its Timeline, above: what a world does not record cannot be put in a character's history later.

**Risk**: medium. A new store beside the library character, and a rule in the language for what to keep; it changes no world, but the shape of an entry is kept by every character once made.

## The maps a character has been on, in its journal

Asked for by the user on 2026-12-05: a player can look back over the maps their character has played on, each a journal entry, e.g. "a fifth edition scenario, the fen: 3 to 4 November, Session 12", opening the map as the character last knew it. Today a player sees only the map their character is on now, and once it leaves, or the world is gone, what it saw of a place is not to be had again; the Journal keeps the last 20 events, as words.

What it needs:
* **A record for each map visited**: when the character arrived and left, in game time and by session where sessions exist (see Attendance in docs/engine/seats.md), and the map as the character knew it as it left: the cells, walls, doors and grounds its fog group had found, as `GET /maps/{map}` sends that player (see Fog in docs/API.md), not the map as the GM has it or as it is now, as a map is edited in play and rooms may be found later
* **Only what the player could know**: nothing the fog hid, no hidden region, trap or token, and creatures as last seen or left out, which is the table's choice; the GM sees every character's record, as written
* **In the journal**: each visit an entry among the character's others, newest first, opening a picture of the map drawn by the page as the workshop's pictures are (see Blocks and maps in MVP44.md), read only, with where the character went if the game keeps its moves, and the player's own notes on it
* **Kept with the character**, so it outlasts the world and goes with a library character into its next world and chapter (see A character's history, kept with the character, above, which this is a part of)
* **Bounded**: a map known is kept once for each visit, as its known cells, not as a picture; a long campaign's visits are read a page at a time, and a visit which knew nothing new of a map it was on before may be kept as a date alone

Drawing the record on the server, as a picture kept for good, is the one use where a per-viewer picture does not go stale, but the page drawing the stored known cells as it draws any map keeps one look (see the measurements of 2026-12-05 in Blocks and maps in MVP44.md).

**Risk**: medium. A per-character record of what its fog group knew, kept outside the world, adds to the character's store, and must keep a secret kept from the player as the live map does; its shape is best decided with A character's history.

## Hirelings for player characters

Asked for by the user, 2026-12-05: a player character may hire someone, a porter, a guard, a guide or a mercenary, who goes with them and does as they say. SRD 5.2.1's Hirelings, under Services, has two kinds and what they cost, a skilled hireling (a mercenary, an artisan, a scribe) at least 2 GP a day and an untrained one (a labourer, a porter) 2 SP a day, and says no more of how they are played.

Much of it is built: an entity type's `commanded_by` (see DSL.md) gives a seat the actions and turns of what its character commands, a summoned steed today, and a `companion` type is made with a character and kept with it (see Companions in docs/engine/characters.md), so a hireling commanded by the character who hired them is played by that character's seat, "Hireling: Spear on Goblin", and the rules or the GM take them as they would take the character. What it needs:
* **Hiring**: offered where the party can find someone, by the scenario or the GM, e.g. in a village: who, at what pay a day, made from a definition, with the coin taken from the character who hires them, each a change on the Timeline. The GM can always add one, or let one go
* **Pay as time goes**: a day's wage taken from their employer as days pass (see Time and Turns in docs/features/time.md), and what happens when it is not paid, which is the game's rule, not the engine's: SRD 5.2.1 says nothing, so a fifth edition game's is a choice to make and say in its PLAN.md
* **In the encounter builder**: counted with the party, or not, as the GM chooses, for an encounter's difficulty (see The encounter builder in MVP44.md)
* **In content**: a fifth edition game's hirelings from SRD 5.2.1's stat blocks (a Guard, a Bandit, a Commoner), and a scenario which offers some, with a test of one hired, commanded, paid and let go

**Risk**: medium. Mostly content, on `commanded_by`; being kept across chapters and with library characters touches storage and chapters (see Chapters in docs/engine/worlds.md).

## Opening worlds made by an older Charming: what is left

A world file from layout 9 on is upgraded as it opens, a step for each version, in one transaction (see Old worlds in docs/engine/worlds.md). A world older than 9 is refused; a library character seated in a world of 9 is seated again from its library as it opens, losing what it gained there since; nothing tells the GM that a world was upgraded, nor keeps the file as it was, so a server taken back to the version before cannot open it (back it up first, see Backing up in docs/server/stack.md); and no step yet has taken a field away, though some have moved or reshaped one (12 to 13, 14 to 15). Within one layout, what the review of the stores found is not wrong today, as every file Charming writes has these, but is kept by habit rather than by the code:
* **Some stored values default when missing** (31 of `World`'s fields, `rng`, `seed_fixed`, `chapter_event`, `free_move` and `reminders` among them), against Old worlds in docs/engine/worlds.md, which says a world file must have every value: a file without `rng` would start its generator again at 0. A field added later the same way, without a new layout version, would be read as its default from every world made before it
* **The tables added since version 3 are made as a world opens** (`assets`, `tiles`, `kept`, `layouts` and `sounds`), with no new version. Every world of layout 10 has them from the start, so this does nothing now; an upgrade step could make them
* **A stored definition which no longer reads** says "cannot read the stored definitions" with serde's words

**Risk**: medium. The layout test (`crates/charming-rpg-storage/tests/layout.rs`) sees only what the content uses, and the definitions are stored as the model serialises them, so migrations reach the DSL's model too.

## Saying why a roll was changed

When advantage and disadvantage cancel, the Event Log shows one die without saying why. The Timeline explains it, but the player does not see the Timeline. A game's `log_rolls` has the Log say a roll's dice, those kept, and what added to it, "Wren rolls with advantage: 12 and 7, 12 kept." (see Rolls in the Event Log, in ENGINE.md), but not a die kept as one because the two cancelled. Messages could read the roll's steps, or the engine could offer a standard explanation of a roll which games can include.

**Risk**: medium. Letting content read a roll's steps makes the roll record part of the language, and harder to change. The record has re-rolls, replaced and added dice, so it can be designed. Messages already show a total which differs from the dice ("rolled 20, total 40"), but not why.

## Standing answers and time limits for reactions

Found by docs/REVIEW_FEATURES.md, 2026-12-06. Every reaction a character could take is a Prompt, and the tick waits for it (see Reactions in docs/dsl/rolls.md). In a fifth edition game that is Shield, Uncanny Dodge, Halfling Lucky, opportunity attacks and more, each a stop in someone else's turn. GMs of other tools complain of exactly this in automated combat (see docs/REVIEW_GM.md). Suspension in docs/features/evaluation.md designs both answers, and neither is built (DSL.md's Reactions, Not built):
* **Standing answers**: a player says once how a reaction is answered, "always use Halfling Lucky", "never Shield against a roll which misses anyway", "ask me for Cutting Words only on a 15 or more"; the answer is the player's, recorded as theirs, and they can change it at any time
* **A time limit**: a Prompt not answered in a time the GM sets for the world is answered "no", as docs/features/evaluation.md says, and the Log says so
* **Deputies**: another seat or the GM answering for a player who has stepped away, by the player's leave

Questions: where a standing answer is kept (the seat, the character, or the library character, so it goes into the next world); how a condition on one is written, in the language or as the page's choices of a few; and how a time limit is replayed, as it is a time the server measured, not the world's (Real time only through the engine's Clock, in AGENTS.md). Asks have the same need (Asks in docs/dsl/asks.md: the GM's answer, withdrawing, and a time limit); one design serves both.

**Risk**: medium. It is a new way for a Prompt to close, on the Timeline and in replays, and it should be decided before more reactions are written.

## Mobs: hordes of weak enemies acting as groups

The user, 2026-12-02: support mobs, hordes of low-level enemies which act as groups, so twelve goblins or thirty cultists do not cost twelve or thirty turns, rolls and lines. What is built already takes some of it: **group Initiative** (`group` in `turns`: identical creatures roll once, their slots together, or one slot the group shares with `fills`; Group Initiative in docs/engine/turns.md); **commands and asks on a selection** (damage to all selected, all selected make a save; Commands, and Asks, in PAGE.md); **a selection by a box on the map**; and **the rules taking a turn** for creatures nobody plays. What is not:
* **One turn for the group**: in a shared slot, each member still acts alone, one after another, each with its own actions, moves and rolls. Wanted: the group's turn taken at once, "the goblins attack", each member in reach attacking whoever the GM, or the rules, chooses, the rolls made together and told as one line ("6 goblins attack Brannoc: 3 hit, 14 damage"), each roll still on the Timeline and in Explain
* **Moving together**: a group dragged as one on the map, keeping its shape, each member's movement spent, as Select many moves several now but each as a placement
* **A mob as one creature**: a game may rather have the horde be one entity with a count, whose hit points are its members', losing one as each falls, and whose attack grows with what is left, as a symbol-dice game's minion groups (below), some games' mob rules and SRD 5.2.1's swarms do (a Swarm of Bats is one creature in the SRD); its count, size and what it may do declared in content, so the engine knows no game's mob rule
* **Mob attack rules without rolls**: e.g. a table of how many attackers it takes to hit a given AC, so a horde's attack is a count, not twenty d20s; a game's own procedure, offered to the GM as the group's action
* **The GM's screen**: a group as one line in the tracker, folded, with its count, its members' hit points at a glance and the hurt ones first; one token for a mob as one creature, and a group's tokens marked as a group; damage dealt to the group spread or chosen
* **Minions**: creatures any hit drops (1 hit point, no damage from a missed save), which a game declares on the definition and the page shows apart
* **Compare a symbol-dice game's minion groups** (a game with narrative dice, and the games built on them): a group of identical minions acts as one, in one Initiative slot, making one check for the group; minions have no skills of their own, and the group counts one rank of the skill for each member beyond the first; the group's wound threshold is the sum of its members', damage is dealt to the group and drops members one at a time as each one's share is passed, and a critical injury drops one; a minion takes wounds in place of strain. It is a whole mob rule in a few lines, a count driving both the group's skill and its hit points, and a good test of whatever form this takes: it should be writable in content, with the engine knowing nothing of a symbol-dice game. A reference for the mechanism only: a symbol-dice game is not open content, so no text of it goes into Charming

Questions: is a group a declared form (a `mob` block, or `group` on an encounter's creatures), so `charming-rpg check` and the shapes know it (Language limits 7 in docs/dsl/language-rules.md), or a convention of `turns.group`; how one member breaking away, charmed or frightened, leaves the group; how a group's action works out targets fairly and the same on every replay (Determinism in AGENTS.md); and how a player's reaction to one member's attack, e.g. Shield, is offered when six attack at once.

**Risk**: medium. A group's turn changes how turns, actions and rolls are taken and recorded, which a fifth edition game's combat and the tracker rest on; a mob as one creature is content's, given the language can say a count.

## The GM asked about a reaction of a creature nobody plays

The user, 2026-12-02: if an NPC bard is hit, is the GM asked whether to use Cutting Words? No. A reaction is offered as a Prompt only to the characters seats play (the GM may answer for them); a creature no seat plays is offered one only if the reaction says `unplayed = true`, and then the rules take it at once, with no Prompt (Reactions for creatures nobody plays, in ENGINE.md, whose own "Not built: a Prompt to the GM for a creature nobody plays. The GM acts for it by commands"). A fifth edition game's `cutting_words` (`early_features.charmrpg`) has no `unplayed`, so an NPC bard never cuts a roll, and the GM has no command for it, only an edit of the roll after the fact. Of a fifth edition game's 25 reactions only Opportunity Attack, Legendary Resistance, a monster's Parry and Studied Attacks say `unplayed`; Shield, Uncanny Dodge, Deflect Attacks, Indomitable, Stroke of Luck, Countercharm, the smites and Stone's Endurance are a PC's alone, though SRD 5.2.1's NPCs and a GM's own characters of a class may have them. `unplayed = true` is no answer for most: the rules would spend the bard's Bardic Inspiration on the first success of every foe, which is the GM's choice to make (the GM has every option to hand, in Principles at the Table in docs/features/principles.md).

Wanted: a reaction of a creature nobody plays offered to the GM as a Prompt, as a seat's is offered to its player, e.g. "Vex: Cutting Words, take your d8 from Brannoc's 17?", answered by the GM, recorded with the GM as who answered and the creature as actor. Questions:
* **Which, so a fight does not stop on every goblin.** A reaction may say how it is taken for a creature nobody plays: by the rules at once (`unplayed = true`, as now), asked of the GM, or never; and the GM may turn asking off for the world, or for a creature, as a seat sets its own Prompts. The default for a reaction which says nothing is the question: asking the GM is right for a bard's Cutting Words and a mage's Shield, but would ask about every Opportunity Attack if they were not taken by the rules
* **An automatic GM** (`gm = "auto"`) has no one to ask: taken by the rules, or never, as the reaction says
* **Order and secrecy**: the seats' Prompts first and then the GM's, in entity order, as reactions are now; a Prompt to the GM is never shown to the players, and the roll it changes says it was cut only as the Log says any change to a roll (see Secret rolls in docs/engine/visibility.md)
* **The GM's screen**: a Prompt waiting for the GM in the bar where offers and levels wait, with a timer if the world gives Prompts one, so the table sees play paused without seeing why
* **Content**: a fifth edition game's reactions given what an NPC of a class needs, checked against SRD 5.2.1, with a test of an NPC bard cutting a PC's hit, and one of the GM declining

**Risk**: medium. It changes who a Prompt can go to, which the tick's waiting for Prompts, the API and the page each assume is a seat.

## Messages only those present can read

A `message` goes to everyone, wherever they are (see What is not filtered in docs/engine/visibility.md). "Rabbit calm down a little." reached a Uugh who was nowhere near. "Uugh!" works around it with a second rule, `calm_down_seen`, which only runs when a character is there. With several players that is still wrong: one who is elsewhere reads it too. It needs a message which says who can read it, using the same `visible` the rest of Visibility does.

**Risk**: medium. The Event Log is shared today, and this makes it differ by viewer, in the engine and in every client.

## Importing from a homebrew layout tool

Asked for by the user on 2026-12-05: import homebrew written in a homebrew layout tool (`https://homebrewery.naturalcrit.com/`), a free, open-source site where people write homebrew for fifth edition in Markdown with blocks of its own (`{{…}}`), laid out as the books are. A brew is prose with stat blocks, spells and items set as text, not data.

**Licence first.** What a brew holds is its author's, under whatever licence they give, or none, and many brews copy text from the books which is not in SRD 5.2.1. So an import:
* **Keeps where each thing came from**: the brew's address, its author and the licence it states, on each definition made from it, shown to the GM before anything is kept, and carried wherever the definition goes, into a world, an archive or a published scenario (as a picture fetched by address should keep its own, see What the play-tests of 2026-12-05 found)
* **Says the GM answers for it**: importing is the GM's choice, for their own table; a brew with no licence is for their table alone, and is not offered to publish or share
* **Takes nothing from a closed character builder**: a homebrew layout tool is not a closed character builder, so Nothing from closed sites and tools in AGENTS.md does not forbid it, but a brew copying a closed character builder's pages or the books' non-SRD text carries the same risk of a takedown, and the import says so where it can tell

What it would make: a Content Layer over a fifth edition game (see Content Layers in docs/dsl/content-layers.md), a monster from a stat block, a spell or an item from its block, each read from the brew's Markdown, shown in the workshop's forms for the GM to put right before it is kept, and the prose as the scenario's notes or handouts. Reading a stat block's text is guessing: what cannot be read is said, not invented. Fetching a brew by its address reaches another site from the server, as a picture by address does, with the same limits.

**Risk**: medium. Licences and takedowns, above all; and a reader of another site's Markdown, which may change.

## The OpenWorld Format, for importing and exporting places

Asked for by the user on 2026-12-18: investigate the OpenWorld Format (OWF), posted to r/osr as an open text format for hexcrawls (`https://www.reddit.com/r/osr/comments/1ynvont/an_open_textbased_file_format_for_hexcrawls_and/`), with its spec at `https://openworld.observer/spec`. Read on 2026-12-18, sections 1 to 8 word for word and the rest only in summary:
* **What it is**: version 0.13, a draft. A world is a flat list of objects with ids: locations nested by `parent`, passages joining two locations with a description at each end, and what a location holds (mob, loot, clue, npc, trap, fixture, event, encounter-table, service, document), with templates (`from`). It leaves out the story, play state, stat blocks and pictures
* **How it is written**: a folder of YAML, one file a place, exchanged as one JSON `.owf` file, with Markdown in its text. A floor plan or hex map is drawn as text (`shape`), its cells keyed by a `legend`, with `terrain` and `ground`; hexes are pointy-top, `(x, y)` with y downward, a shifted row marked by a leading `>`, and a flat-top map drawn turned (`orientation`)
* **What it keeps from players**: `visibility` of `visible`, `hidden` or `dm-only`, `discovery` as a check, and `notes` for the GM alone
* **Game rules**: none in the format. An `ext` block on any object, by namespace (`ext.mygame`), which a reader ignores where it does not know it, and catalogue hints such as `srd-5.1:dire-wolf` naming outside rule data (a fifth edition game is SRD 5.2.1, so its names would be mapped)
* **Tools**: a validator, a reader with the geometry, a viewer and an editor, MIT, under `github.com/openworld-format`, with JSON schemas

How it meets Charming: most of it has a place already. A location is a map or a site (see Sites in docs/dsl/maps.md), a passage a site's way in or a door (a `barrier`), a `shape` a map's cells with terrain and walls, a trap a trigger, an encounter-table a random table with an `encounter` column, `dm-only` the GM's notes and what a viewer is not shown, and `ext` where a game's own values would go. So an import would make a design's maps, sites and notes in the workshop, saying what it could not carry, and an export would write a design's places for other tools.

To find out before building: the rest of the spec (sections 9 to 17 and its appendices, read only in summary: the hex neighbours, whether rivers, roads between hexes and factions are said, `revealed_by` and a clue's `targets`), its changelog and examples; **the licence of the spec itself, and of files written in it, which nothing read states** (only the tools say MIT); who keeps it; and whether a draft at 0.x is settled enough to rely on.

**Risk**: low. An investigation; a reader or writer sits beside the language, as a design's files do, unless the format holds something a map cannot say, which would be a declared form (Language limits 7).

## Two GM tools to study

Named beside the OpenWorld Format in the same r/osr thread, and noted by the user on 2026-12-18, to study for ideas, not to import. Both are Obsidian plugins, found by a web search on 2026-12-18 and not yet tried:
* **Game Master Interactive Screen** (`https://www.obsidianstats.com/plugins/game-master-screen`, by Marek Meissner, installed by hand or BRAT, not from Obsidian's list): tabbed screens the GM builds from tiles placed anywhere, notes, maps, the party's live stats, a dice tray, session notes, sticky notes, a soundboard, clocks and random tables. Set beside the GM's screen and its windows (see docs/page/gm-screen.md, and The GM's hands, priority 3): which tiles a GM reaches for, whether a GM arranging their own screen beats a fixed one, and what it does across two monitors
* **Sheetsmith** (`https://community.obsidian.md/plugins/sheetsmith`, by richie735, MIT, early): a sheet for any game, laid out on a grid of cards, tables, tracks and records, with formulas linking them, saved as a layout every character of a campaign shares, each character a plain Markdown note. Set beside a game's `sheet` blocks and themes (see docs/dsl/sheets.md and docs/page/sheets-and-themes.md) and Players customising sheets: how a GM or player lays a sheet out without writing the language

**Risk**: low. A study; what it finds comes in only through a numbered priority, or after shipping.

## Homebrew items: what MVP 50 leaves

MVP 50 made a player's homebrew items (see What a definition gives in docs/dsl/abilities.md and A roll scaled in docs/dsl/rolls.md, and What it gives and Statuses in the Editor in PAGE.md). What it left:

* **Mitigation and healing as declared stages**, not each game's procedure: damage taken goes through resistance, then mitigation, in an order the game declares, and so does healing given and taken, so a "halves healing output" item is a modifier on a stage, and the Timeline and Explain show each step. docs/features/combat.md has Damage, Healing and Mitigation. It belongs with Damage in parts
* **"Senses matching rings"** is the wearer knowing where other wearers of matching rings are, within a range. It is not for an MVP, and may not be worth a building block: content can list them today, as a derived value or a sheet row reading a selector, every creature within the range holding a matching ring, and the GM can say the rest. Showing them on the map through walls would be a sense limited to some entities, which `sees` has no way to say (see Maps in docs/engine/maps.md)

* **A grant which may flicker passes `charming-rpg check`**: a `when` which reads what has not been given yet, or which reads, through derived attributes, what its own status changes, is not refused, so a grant could be given in one Pass and taken in the next until the limit on Passes stops it. It could be refused as a cycle of live bonuses is
* **The Editor's preview of an item** does not show what it gives, nor Explain on what it changes, worked out as a stand-in of the type it gives to holds it
* **What has been given and revealed stays with the world**: a library keeps a character's items by their definitions, so a hidden grant its player was told of is hidden again in the next world
* **Making a character** gives no ability a `grant` block gives until the character is in a world, as the module for the browser reads no `grant` blocks (see What the module leaves out in docs/page/module.md)

**Risk**: medium for the first, as it changes how damage and healing reach Life, as Damage in parts does. The second is content, unless it is wanted on the map. The rest are low: a check, the page, and an item's record in a library.

## What a review of the Rust code found

A quality pass over the Rust code, in November 2026. What is left, measured and judged not to pay:
* **The checker's duplicate test is a linear search per diagnostic**: it costs nothing on correct content, and 0.09 s of a 0.23 s check in the worst file within the language's limits; an index would need to follow every truncate and split-off of the speculative checks
* **A move copies every trigger**, as a snapshot, since an earlier trigger may take away a later one: 3 µs of a 2 ms move in the scenario, so `Rc` triggers would not pay
* **The Log panel and a history page scan the Timeline**: a history over 20,000 entries takes 44 µs, Explain 40 µs

**Risk**: low. Each is local, and none pays today.

## What a pass over the code's structure found

A second pass, in November 2026, looked for god types, long functions, duplication and Rust anti-patterns. The house rules hold everywhere: no floating point, no `HashMap`, no `unwrap` outside tests, and the page builds no HTML from text. Of 56 functions over 100 lines most are one short `match` arm for each variant, which is fine.

Modules doing several jobs:
* **A draft replays itself once before a change and once after**, and once for each round of taking off what breaks (`choose` builds rows only for the options newly picked now). A `StepView` has a dozen fields for one kind each, which an enum tagged by kind would hold
* **`Game<S>` still holds most of what reads a world.** Sight, maps and Explain are on `Reading`, which knows nothing of storage, but `view.rs` and `summary.rs` are not, as they read actions, abilities and the run, which would take most of `Game` with them, and drafts could then use the view and Explain
* **`TickRun`**'s fields are open to every file. The passes' counters, `queue`, `last_change` and the secrets are not grouped
* **The page's panels read the window's `session`**: MVP 34's panels, each drawn alone, still read the `session` they import, not what they are given

The same thing done in several places:
* **A sheet's panels** are drawn by `draft/view.rs` and by `view.rs`, and a value which fails shows as `NO_VALUE` ("—") in one and `ERROR_TEXT` in the other, which a player sees differently
* **Tests**: some games are copied whole (72 and 54 lines between `server/tests/maps.rs` and `fog.rs`, 85 between `engine/tests/inputs.rs` and `cli/tests/choosing.rs`). The engine's helpers written the same in several files are in `tests/support`; `game`, `errors` and the like differ from file to file, as each reads its own game

**Risk**: medium for the first group, as a game the checker passes may not play as written; low for the rest, which change how the code is arranged and nothing a player sees. `Table<'a>` and the `Builtin` enum are the largest, and repay most.

## What a third quality pass left

A pass over the Rust and the page's scripts for the usual anti-patterns, in December 2026, with clippy's pedantic and nursery lints and ESLint's stricter rules as leads. It found three panics in what authors write (the workshop's Move of an element whose string runs into the next line, a place inside a character, and `.CSV` read as HCL), and fixed them; locks held across I/O, blocking on the async runtime and panics from requests were looked for, and none found. What is left:

Small, and safe to do at any time:
* **`Option<Option<..>>`** in `entry_text.rs` `recorded_origin`, `game/effects/mod.rs` `EndStatus.from`, `game/triggers.rs` `does`, `draft/work.rs` `source_in`, `game/tick.rs`'s `emits` origin, `turns.rs` `slot_before`, and the loader's `roll_times` (`load/creation.rs`): each wants a small enum naming its two `None`s. `world/edits.rs`'s `does` may be stored, so its world layout comes first
* **Methods which use no `self`** in the loader and checker (`map_type`, `is_abstract`, `definition_of` in `load/recipes.rs`, and others) and the command's `why` (`commands.rs`), which also takes `&mut` it never uses
* **`format!` pushed onto a String**: some 60 left in the language's messages and drawings, and a dozen in the server's start-up and help, none on a hot path
* **Copied tests** (above) are still copied

Long functions with no clear seam, judged not worth the risk in this pass: the checker's effects (`check/effects.rs`, 273 lines), `guide.rs` (267), `render.rs` (223), the server's GM edits (`gm_edits.rs`, 205 and 173) and router (`routes.rs`, 179); in the page, `refresh` in `actions.js`, `opposite` in `mapundo.js`, `renderPlay` and `placeNotices` in `play.js`, and `render` in `editorform.js`.

A fourth pass, on 2026-12-28, found these besides. In the page, four functions of 560 to 670 lines hold a whole part of the screen, its state and all it draws, in one closure, so nothing in them can be read or tested alone: `create` in `model.js`, and `view` in `party.js`, `endings.js` and `guide.js`. `blocks.js` (2,526 lines) is one closure too, whose sockets, blocks and tabs could each be a file. Each wants its state passed in first, and a change of its own.

The page:
* **`worldOf`** in `creationsend.js` throws if session storage holds `null`, which only the page writes

The page's tests:
* **Fixed sleeps**: 46 which waited for the page to stop moving now wait for it (`settled` in `helpers.js`), and those which waited for an answer wait for the answer. Left: the hold-still tests' rests, most without a comment saying why; the End turn and Approve loops (`turns`, `turn-other-map`, `gm-tools`, `own-strip`, `play-phone`), which want a wait on the turn's state either way it goes; `reading-again`'s real throttles; and some 25 others (`gm-glance` 148, 170 and 172, `fit-known` 184 and 208, `maps-moving`'s module waits, `actions-list`, `actions-focus`, `builder`, `maps-drawing`, `keeping-in-step`, `player-windows`)
* **`.sheet` unscoped**, in `sheet-items.spec.js` (31, 95) and `sheets.spec.js` (135), also finds the player's own line by the map, as `pipsqueak-bell` did until this pass, when that line has loaded first
* **`gm-hands.spec.js:113`** skips its Escape check when a fight has no action menu, and so passes silently

Lints which would keep this clean, once their last hits are gone: clippy's `option_option`, `unused_self`, `needless_pass_by_ref_mut`, `unnecessary_wraps` and `case_sensitive_file_extension_comparisons` (left: the server's build script and the themes' list of names); ESLint's `no-promise-executor-return` (28 hits, most `new Promise((r) => setTimeout(r, n))`); and `eslint-plugin-playwright`'s `no-wait-for-timeout` and `missing-playwright-await`, which need the plugin in `web-tests/`.

**Risk**: low. Each is local, and changes nothing a player sees.

## A colour scheme to test skinning the page

Asked for by the user on 2026-12-11: a colour scheme unlike the page's own light and dark, to prove the page can be given another look by its colours alone. Its inspiration is the near-black and amber gold of a cyberpunk game's interface (the user named Deus Ex: Human Revolution); the scheme takes only a palette in that spirit, under a name of its own, e.g. "Amber", and nothing of the game's: no name, logo, art, typeface or interface copied, as the page and its content keep clear of others' marks (see a fifth edition game in a repository of its own).

What there is: the page's colours are mostly tokens in `style/00-colours-and-controls.css` (`--paper`, `--panel`, `--ink`, `--quiet`, `--line`, `--edge`, `--accent`, the kinds of block), set again for `prefers-color-scheme: dark`; a theme (see Themes in docs/dsl/sheets.md) styles sheets alone, inside `.sheet[data-themes~=...]`, and the first screen wears the parchment theme's look. But some 130 colours are still written out in the other parts of the stylesheet (the blocks, the map, the graph, the first screen and play), which a scheme would not reach.

Wanted:
* **The scheme**, near-black panels, amber and gold accents, a cool second accent, as a third set of the page's tokens, chosen on the page (by the user, kept by the browser), and every part of the page following it: the GM's screen, a player's page and phone, the map, sheets, the workshop, its blocks and graph, dialogs
* **What it finds**: every colour written out instead of a token, made a token or derived from one, so a scheme changes the whole page; and a test that fails on a colour written outside the tokens' part
* **Held to what light and dark are held to**: text at 4.5 to 1, a control's edge at 3 to 1, colour never carrying meaning alone (see Sheets and themes in docs/page/sheets-and-themes.md), checked by the page's tests in the new scheme as in the two others; the map's grounds, fog and tokens still told apart

**Risk**: low. The page's stylesheet and a choice kept by the browser; the language and the server are unchanged, unless a scheme comes to be content, a theme for the whole page, which is a question for then.

## Colour schemes as a user's preference, and their own

Asked for by the user on 2026-12-11, after A colour scheme to test skinning the page, above, which it builds on: the page's look follows the browser's light or dark now (`prefers-color-scheme`), and nothing else.

Wanted:
* **A preference**: each user chooses their colour scheme, light, dark, the browser's (as now, and the default), or another the server offers, such as the one above; kept with the user on the server, so it follows them to another browser or a phone, and read before the page is drawn, so it never flashes in the wrong colours
* **Schemes of their own**: a user makes a scheme from one the server offers, choosing a colour for each of the page's tokens (paper, panel, ink, quiet, line, edge, accent and the rest, the blocks' kinds among them), with the page shown in it as they choose, and keeps it; several, named, one chosen at a time
* **Held to what is readable**: each pair the page relies on (text on its panel at 4.5 to 1, a control's edge at 3 to 1) measured as the colours are chosen, and saying which fall short and where; a scheme which falls short may be kept and worn by its maker, with the warning, but is never another's default
* **Values, never a stylesheet**: a scheme is a colour for each token, checked by the server as a colour and nothing else, so a user's scheme cannot carry CSS (see What players send)
* Whether a user may share a scheme with others, or the operator offer one to everyone, is a question for then

**Risk**: low to medium. A user's preferences kept in the users' store, a small route, and the page's tokens set from them; it depends on every colour of the page being a token (A colour scheme to test skinning the page).

## A linter for style rules nothing uses

Asked for by the user on 2026-12-11. The page's stylesheet is some 12,000 lines in 24 parts (`crates/charming-rpg-server/web/style/`), and many batches have rearranged the same screens, so rules are likely left whose classes and ids no script or page makes any more. stylelint (`scripts/check-css.sh`) reads the stylesheet alone, for mistakes, and cannot know what the page makes.

Wanted: a check, run by prek beside `scripts/check-css.sh` when the stylesheet or the page's scripts change, which lists each rule whose selectors name a class or id that nothing makes, with its file and line:
* **What the page makes**, read from its scripts and HTML: class names and ids given in `class`, `className`, `classList` and the page's own helpers which build elements, with the scripts parsed (web-tests' Babel, as other checks of the page's scripts do), not searched as text
* **Names made from parts**, such as `` `kind-${kind}` ``, matched by their fixed part, or listed where they are made, so the check never calls a rule orphaned that a game's content or a theme can reach (see Themes in docs/dsl/sheets.md, and Sheets and themes in PAGE.md)
* **A second opinion from the page's tests**, if the first is not enough: the rules the browser applied over the whole page suite (the Chrome DevTools Protocol's rule usage), naming rules no test reached, as a report rather than a failure

The first run's orphans removed in the same change, each looked at, since a rule which only looks orphaned may be a theme's or a game's.

**Risk**: low. A check of the page's own files, which changes nothing a player sees.

## A scenario's tables checked against its game system's

Asked for by the user, 2026-12-22. A scenario or layer which names a game system's table, adding rows to it with `adds_to` or changing them with a patch, must use that table's columns, and the game system may have changed them since it was written: a fifth edition game removed columns from `monster_attacks` in December 2026, and its own scenario's `marsh_kin_attacks.csv` had to follow (see Publishing content in a repository in docs/dsl/files.md). `charming-rpg check` refuses a column the table does not have, with the closest name. Since [#14](https://github.com/charming-rpg/charming-rpg/issues/14) ([#27](https://github.com/charming-rpg/charming-rpg/pull/27)), added rows are read by column name, in any order, and every column left out is named at the scenario's own header. Wanted, as the check reads a scenario or layer against the game system it runs on:

* **Every heading compared at once**, at the scenario's file and its header row: the columns it lacks, those the table does not have, and for each a likely match, e.g. "`RIDER_DEPP`: did you mean `RIDER_DEEP`?", or a column the game system has dropped, "`table monster_attacks` has no column `RIDER_DEEP` any more: leave it out here"
* **Warnings where the rows can still be read**: a column missing which has a default may be read as the default, with a warning saying which, so a game system adding a column does not break every scenario at once; a misspelt or dropped column stays an error, as its values would be lost
* **A patch's columns** checked the same way, so a layer's patch of a row names columns the table has
* **In the workshop**: the same words in the design's check, with Show me opening the file at its header

**Risk**: low for the check; medium for a missing column read as its default, a change to what loads.

## A fifth edition game's things by one pattern

Asked for by the user in November 2026, after MVP 50: a spell, an item, a monster, a feat and a trait each have what they are, what they give and what they let their holder do, and each has one place for it (see Things: spells, items, monsters and the rest in docs/SCENARIO_DESIGN.md): their values, a grant, and an action naming its ability. A fifth edition game still says some of it by convention, so Explain cannot name the thing, the workshop's What it gives does not show it, and a new one needs a new formula. Counted in November 2026, and again on 2026-12-17:

* **Roll modifiers which find their thing by comparing definitions**, 12, e.g. Boots of Elvenkind, Alert, Dwarven Resilience, Fey Ancestry, Brave and Gnomish Cunning: `applies_to = trait`, `when = self.definition == definition.brave`. Each becomes a status's own roll modifier, which its definition grants
* **Monster traits found by their name as text**, `contains(self.TRAITS, "Magic Resistance")`, in Magic Resistance, Pack Tactics and Flyby's opportunity attacks: a string column a rule searches. Each trait a definition a monster's row grants, as its attacks are, or a status it grants
* **Items' `RESISTS`, `IMMUNE` and `IMMUNE_CONDITIONS`**, 8 rows of `magic_items.csv`, read by `item_resists`, `item_immunities` and `item_condition_immunities` across everything worn. Immunity to a condition is a status's `refuses`; immunity and resistance to damage are a fifth edition game's own stage of damage, so they need a status which adds to the creature's `RESIST` and `IMMUNE`, or Damage in parts, below
* **Formulas which add for a feature**, e.g. Armour Class's `has_feature(self, definition.defense_style) ? 1 : 0`: some of the 123 calls of `has_feature` are a number a status's bonus would give, named by Explain, where others are rightly a question asked of an action or a rule. Each to be sorted
* **What it gives, in the workshop** shows only grants, so it would show these once they are
* **Columns to check again**, which the audit judged shared values but which carry logic: `OR_WHEN`, `EXTRA_WHEN` and `RIDER_WHEN` in `monster_attacks.csv`, keywords (`bloodied`, `charge`, `grappling`, `target_bloodied`, `advantage`) which `hit_when` turns into conditions by a chain of branches, some used by one to three rows, a condition stored as a word; `TIMING` in `spell_hazards.csv`, six keywords combined and branched on, which may be flags; and `RIDER_HOLDS` (4 rows) and `RIDER_SELF_STATUS` (3), and species' `CASTS` (3 of 9), which read alike for each row that sets them

**Risk**: medium. It changes a fifth edition game's numbers' formulas, so every test of them must pass unchanged, as MVP 50's move of the magic items did; resistance needs a decision first.

## Spells with more than one step, in the cookbook and as recipes

Asked for by the user, 2026-12-22. docs/COOKBOOK.md shows a spell as an ability a character prepares (Give characters spells they prepare), and the pieces a spell is made of one at a time: a status which wears off, concentration, halving a roll, a creature turned into something else, an entity made in play. It shows no spell whose effect takes several steps together, which is what most of what [a fifth edition game](https://github.com/charming-rpg/charming-rpg-system-fifth) leaves to the GM needs (see 7 in Shipping the MVP). An author writing a homebrew spell, or a game system's, finds these only by reading a game system's content. Wanted, a recipe in the cookbook for each, with a short example in a made-up game, as the cookbook's others are:

* **An area, a save each, half on a success**: a shape from the caster or at a point (a cone, a cube, a sphere), each creature in it chosen by a `select`, its own save, and the damage halved for those who make it
* **More at a higher level**: dice or a flat amount added for each level above the spell's own, given as it is cast
* **A threshold, with no roll**: an effect on a creature with so many Hit Points or fewer, and something else on one with more
* **A mark which acts later**: a spell whose target, if it dies of it, rises as something else, by a status the spell gives and a rule on the death event which reads it, matched by the spell's definition, not its name
* **A save each turn to end it**, with damage while it lasts
* **What a shared rule's roll told**: an attack's own rule reading the save a shared rule rolled, e.g. failing it by 5 or more, through an event the shared rule sends carrying the total, so no second roll changes the odds
* **One row's own behaviour beside a table**: a rule or function keyed on a definition, where a column only one row sets would do it, with why (a table holds values, the DSL behaviour)
* **Creatures summoned or raised, and commanded**: an entity made in play for the caster, which acts on the caster's turn or when told

And, where a game system offers a GM a spell of their own to make, a **recipe** in the workshop (see Recipes in docs/dsl/recipes.md) asking the few questions the common ones need, damage, save, area and the level it scales by, and writing the spell's row or block; a GM's homebrew spell made in the Editor today has its values, not its steps.

**Risk**: low. Documents, and a recipe which writes content `charming-rpg check` already holds to. Each cookbook example is checked as the cookbook's others are.

## Party formations: a marching order kept and placed

Between encounters a GM often asks the players to arrange their order, who walks in front, who carries the light, who watches the rear, and lets them move freely while they do (the user, 2026-12-17, after Pipsqueak's first table, where three mice were stranded with free move off; see docs/REVIEW_PIPSQUEAK.md). Today that is free move and a drag of each token, done again at every door. What a formation would be:
* **A formation kept with the party, in the world**: a world record, kept and replayed as the rest of the world is, not the page's alone (the user, 2026-12-17): who stands where, relative to a leader, as the players arranged it, named ("Single file", "Two abreast", "Light in the middle"), with a few common ones offered, and one the party sets up itself
* **A typical one**, as the user describes it: the scout (a ranger) up front; the heavies (a knight, a paladin, a barbarian) behind; the cleric in the middle; thieves and rangers on the flanks; and the secondary heavies as the rear guard. So a formation is places by role (front, behind the front, middle, flanks, rear), each filled by a character, and the engine knows no class: the roles are positions, and a game's content may suggest who fills each, as a fifth edition game's classes would
* **Placed in one go**: the party walks, or arrives on a map, or comes out of a site, in its formation, the GM dragging only the leader; where the map will not take it (a corridor one cell wide), the nearest that fits, in the same order
* **Read by the rules**: content may ask who is in front, behind or in the middle, as a trap catches the first to step on it, an ambush falls on the rear, and light reaches those nearest its bearer
* **The players set it up between encounters**, under free move (see Free move in docs/engine/maps.md), each moving their own token, and the GM keeps it as the party's

A formation is the world's, so rules may read it: a new concept, held to a declared form the engine understands (Language limits 7), with Explain saying who stood where when a trap or an ambush chose its victim.

**Risk**: medium. A party's order read by rules is new to the language and the engine; placing a party at once touches walking together, arrivals and sites, which the GM's moves already do one token at a time.

## A split party, tracked by the GM

A future feature. A party splits: two scout ahead while the rest hold the stair, or one is captured. The GM runs each group in turn, and needs to see them apart: where each is, who is in it, what each has seen, how long each has been away, and whose scene is next. Today a world holds one Game Time (`time.now`) and one turn order (`turns` in `World`), so one group's fight is everyone's Encounter, and a group waiting in the corridor is in it or out of it by the GM's ticks alone. Sight can already be shared by group (`fog_group`, see Who sees what in docs/engine/maps.md), which a split would follow.

What it needs, to decide:
* **Groups the GM can see**: who is with whom, made by place or by the GM, shown on the GM's screen as a group each, with their map, and the players of each told which group they are in
* **An Encounter for one group**, while another explores or waits, and whether two can run at once, which the one turn order does not allow
* **Time for each group**: whether each keeps its own, to be brought together as they meet again, or the GM's one clock with a note of where each group stands in it, as most tabletops play it
* **Cutting between them**: the GM choosing whose scene it is, the others' players told they are waiting, with what they may still do (see The spotlight in a scene without turns)
* **Coming together again**: groups merged, their time reconciled, and their sight joined

**Risk**: medium. Time and turns are the world's one each today; a group's own would change the tick, Encounters and the Timeline's order.

## Dialogue trees, and an editor for them

Asked for by the user, 2026-12-03, as a future feature: a GM writes what someone the party meets may say as a tree, and edits it in the workshop. Today someone to meet is a recipe (Someone to meet… in a fifth edition game) leaving the GM a reminder as the party comes near, with their notes as text; what they know, what they will say, and what it takes to get it out of them is prose the GM reads and plays from memory.

What it needs:
* **A declared form in the language** (Language limits 7 in docs/dsl/language-rules.md), not entities carrying attributes by convention: a `dialogue` of nodes, each with what the speaker says (to read aloud) and the GM's note, and its ways on, each a line the party may say, with a `when` (they know the password, the innkeeper is friendly), a roll to pass (an `ask`, e.g. Persuasion against DC 15, by the game's own rules) and where success and failure lead, and effects on reaching a node, the language's own (a flag set, an item given, a clock ticked, an encounter started, an ending reached). `charming-rpg check` holds it to that form: a node nothing reaches, a way on to no node, a loop with no way out, and the rest, in a GM's words
* **Played at the table**: the GM's screen shows the tree of the one chosen, where they are in it and the lines open now, greyed with why for the rest; the GM picks what the players said, or skips, jumps to any node or ends it, as the GM may override anything (Principles at the Table in docs/features/principles.md). The players see what the speaker said, as the GM reads it out, and what they learnt in their notes (Notes and the AI GM Assistant in docs/features/notes.md); a secret branch stays the GM's. With an automatic GM, or a player alone, the players choose their own lines from the page
* **On the Timeline**: each node reached and line chosen, with its roll, so Explain can say why the gate opened, and an undo takes the conversation back
* **The editor**: in the workshop, the tree drawn as a graph, nodes and the lines between them, as the design's Graph tab draws blocks, made and edited with forms (a node's words, a line's condition and roll, its effects chosen as Add a trigger's are), with the text one click away; and a step of the scenario guide's cast, so someone to meet can be given one. Tried out from the editor, as a GM tests a design now, without starting a world
* **Imported**, later: a tree written in another tool, such as Ink or Yarn Spinner, read into the form, if one is common among GMs

To decide: whether a dialogue belongs to someone (an entity) or a place, or stands alone and is started by a trigger; how much of a game's social rules (attitudes, a fifth edition game's Influence action in SRD 5.2.1) a node reads, which is the game's content, not the engine's; and whether players see the lines open to them, or only what was said.

**Risk**: medium. A new concept in the language, the loader, the shapes and the Timeline, but over building blocks which exist (asks, effects, flags and triggers), and nothing built depends on it.

## Combining maps and the encounter blocks in one view

In the workshop, an encounter's blocks say where each creature stands, `at = point(20, 28)`, and a place's map is drawn elsewhere: in the encounter builder (see The encounter builder in MVP44.md), or in a test world (Draw the maps). A GM placing an ambush moves between them, and reads points as numbers.

What it needs: one view with the encounter's blocks beside the place's map, each following the other:
* **The map shows the blocks**: each creature at its points, by its colour and name, the encounter's place's map drawn as the builder draws it; the scenario's entities on that map too
* **Choosing on either**: a creature chosen in the blocks is marked on the map, and one chosen on the map takes the focus of its block
* **Adding on either**: a creature added on the map, by a click, is a `creature` block with its `at`; an entity dragged onto the map from the scenario's list is a creature moved there; a point changed by dragging on the map is the block's `at` changed, through the module's structure edits, so the text stays the source
* **Points relative to an origin** (see A prepared encounter placed anywhere, its creatures relative to it) are shown about the origin, dragged as a group
* It is the encounter builder and the blocks become one, rather than a third tool: the builder's catalogue, difficulty and map, and the blocks' sentences, in one view of an encounter

**Risk**: medium. The page, with two views of one encounter following each other as the blocks and the text do now.

## A prepared encounter placed anywhere, its creatures relative to it

A prepared encounter is fixed to one place, and each creature's `at` is a point on that place's map (see The `encounter` block in MVP44.md). So a "goblin ambush" is written once for each map it could happen on, and moving it in a room means changing every creature's point by hand, in the text, the blocks or the builder. A GM wants an ambush, a patrol or a wandering monster as a group set up once, then dropped wherever the party is, and shifted as one.

What it needs:
* **Points relative to an origin**: a creature's `at` is an offset from the encounter's origin, e.g. `point(0, 0)`, `point(1, 0)` and `point(-1, 2)` for a leader and two at its sides, not a cell of one map. The origin is the encounter's own (0, 0), which the builder shows as a mark the group moves with
* **Placed as it starts**: the GM's Start dialog asks where, by a click on any map with the group shown under the pointer, as a ghost of its creatures, before it is placed; a rule gives it in `start_encounter`, e.g. `at = trigger.target.position` or a region of the map. Each creature goes to the origin plus its offset, or the nearest free cell, as now
* **Turned as a group**: the origin may be turned in steps of the map's grid (a quarter turn on a square grid, a sixth on hexes), turning every offset and each creature's `facing` with it, so the same ambush comes from the north or from the east
* **`place` becomes where it usually is**: optional, the default where the Start dialog opens, and the map the builder draws it on; without it, the encounter is a group with no home, offered on any map
* **Moved as a group**: in the builder, dragging the origin moves every creature; in the blocks, the encounter's `origin` is one socket, and the creatures' points are left as they are
* **Kept as it is now**: an encounter which says `place` and gives no origin keeps its points as cells of that map, so nothing written changes. Whether relative points are said by the encounter, e.g. `relative = true`, or by its having no `place`, is for the change to decide

Checks a group placed anywhere needs: offsets which land in a wall or off the map at the point chosen, said in the Start dialog before it is placed, with the nearest free cells offered; and `charming-rpg check` warning where offsets are further apart than any map the scenario has.

**Language limits check**: the origin and offsets are a declared form with fixed arguments (7), worked out as it starts, from points the rules already understand; turning is by the map's own grid, in whole steps, so no point is ever fractional (see Stable maths in AGENTS.md).

**Risk**: medium. It changes what a creature's `at` means for some encounters, and where a prepared encounter's creatures are placed as it starts, which the engine does; the builder and the blocks follow.

## A GM's own encounters, kept apart from any scenario

A prepared encounter is a block of a scenario (see The `encounter` block in MVP44.md), so it is in one design or one world. A GM's favourite groups, "four goblins and a worg", "a bandit ambush", "the cult's enforcers", are wanted in every scenario and every world on a game system, as a GM's own, and today are written again in each.

What it needs:
* **Kept in the GM's library, by game system**, as a GM's saved dice pools are (see Decision 13 in MVP44.md), not in a scenario: each an `encounter` block, held to the game system as a design's is, with its creatures made from the game's definitions only, as a scenario's entities are not there
* **Points relative to its origin** (see A prepared encounter placed anywhere, its creatures relative to it), as it has no place of its own, and perhaps a random number of each (see A random number of creatures in an encounter)
* **Made and changed** in the encounter builder and the blocks, as a design's are, with Save to my library from a design's encounter, and Add to this design, which copies it into the design's text as a block of its own
* **Started on the GM's screen** in any world on its game system, placed where the GM clicks, as a prepared encounter is started, its creatures made and placed, with no change to the world's content: a world keeps the definitions it was made with (see Tables in a world in docs/dsl/tables.md), so the encounter is checked against the world's game as it starts, and refused with why if a definition it names is not there
* **Shared**, perhaps, with another GM on the server, as a design is not yet (see Excluded in MVP44.md)
* **Derived from another** (asked by the user, 2026-12-05): a new encounter started from one in the library, a design's or a published scenario's, and changed, "the bandit ambush, with a captain". Today only a design's own can be copied, by Copy encounter in the Encounters tab, beside it, with no link back; Add to this design, above, would copy too. To decide: a copy, whose changes are its own, or one which keeps a link to what it came from, so a change there reaches it, as a Content Layer patches what it is over (see Content Layers in docs/dsl/content-layers.md), with what it overrides said on it

**Language limits check**: the same `encounter` block, with no `place`, kept where a GM's library keeps their own; nothing new for the engine but starting one from the library in a world, by the effects a prepared encounter's start already uses.

**Risk**: medium. A new kind of thing in the library, and starting an encounter which is not the world's own content.

## A scenario's characters and NPCs kept in the GM's library

Asked for by the user, 2026-12-07: a GM should be able to copy a scenario's characters into their own library, and its NPCs too, to use again in another scenario or world, e.g. Brannoc made for a fifth edition scenario, or Ovin, who survived it, brought into the next campaign.

What there is: a user's library keeps characters by game system, made again by the game's rules from their choices as they come in, and refuses an entity, whose id means something only in its world (see Characters in a library in docs/server/users.md). A player's library character goes into a world's seat and back with what it gained (see Bring a library character in docs/API.md); a GM's own characters are on the first screen. Nothing takes a character from a design's Party, or from a world, into a library but its own player taking theirs back; and nothing at all takes an NPC, as a monster or person is made from a definition, not from choices, and a library holds only characters.

Wanted, to be settled:
* **Copy to my library**: on a design's Party, for its pre-made characters, and on the GM's screen, for any character in a world, a seat's or a scenario's own, as it is now, with what it has gained; the copy is the GM's, and the scenario's own is unchanged
* **NPCs too**: a creature or person of the scenario or the world, as it is now, kept in the GM's library by game system: its definition, what play or the design changed of it (its name, side, hit points, statuses, what it carries) and its picture, so a recurring villain or a favourite innkeeper is written once
* **Used again**: from the library into a design, written as an `entity` block of the design's own, and into a world by Add to the world, placed where the GM clicks, as an encounter from the library would be (see A GM's own encounters, kept apart from any scenario); a library character also offered for a seat, as a player's is
* **Checked as it comes in**: against the game system the design or world has, which may be a later version or have house rules (see Characters made before the rules changed in docs/engine/characters.md); what no longer fits is said, not dropped unsaid
* **What it carries**: items it holds are entities, which the library refuses now, so they would be kept as the definitions they were made from, as a character's kit is

**Language limits check**: an NPC kept is an entity's definition and its changed values, the same as an `entity` block in a scenario writes, so nothing new for the language; the library holding something other than a character made by choices is new for the users' store, and for the archive's `character` kind (see Archives in docs/server/api-server.md).

**Risk**: medium. A second kind of thing in a user's library, and a character or NPC copied out of a world with what refers to that world taken out.

## An encounter's own rules, on its start, its end and other events

A prepared encounter (see The `encounter` block in MVP44.md) says who comes and where they stand, and nothing of what happens in it. "The wight steps out when a skeleton falls", "the doors bar as it starts", "the bell tolls each round" and "the survivors flee once it ends" are rules written elsewhere in the scenario, each with a `when` saying the encounter is running, and an encounter's start is not an event at all: the engine sends `engine.turn_started`, `engine.turn_ended` and `engine.encounter_ended` (see The engine's events in docs/dsl/naming.md), but nothing as an Encounter starts, and the end names no prepared encounter.

What it needs:
* **The engine's events**: `engine.encounter_started`, sent as an Encounter starts (by `start_encounter` or the GM), to each who takes part, as `engine.encounter_ended` is sent as it ends, each with `trigger.encounter` the prepared encounter it was, if any; and `engine.round_started` in an Encounter's turns. With no rule on them, nothing is recorded, as with the turn's events
* **Rules in an encounter**: `rule` blocks inside an `encounter`, as a status holds its own (see Statuses in docs/dsl/statuses.md), each heard only while that encounter is running, by its creatures and whoever takes part, e.g. `rule "wight_wakes" { on = engine.died  when = trigger.target.definition == definition.skeleton ... }`; and `on_start` / `on_end` as short forms of rules on its start and end, with effects and nothing else, as a status's `on_start` is
* **Who they name**: `encounter.creature.wight` for a creature it made, so a rule can move or wake it, and `encounter` for the running one
* **On the Timeline**: each, as any rule's, with its cause the encounter's start, end or the event it heard (see The Timeline is complete in AGENTS.md)
* **The GM**: the Start dialog lists what the encounter's rules will do as it starts, and the GM can skip any, as the GM can override anything
* **In the blocks**: an encounter's rules stacked in its mouth, beside its creatures, as a status's are, its shape and the loader taking them (see Changing the language in docs/DEVELOPERS.md); the graph draws them as rules of the encounter

**Language limits check**: rules in a declared block, as a status's are, and events the engine declares (7); nothing kept on an entity by convention.

**Risk**: medium. New engine events, and rules heard only while an encounter runs, in the engine, the loader, DSL.md, the shapes and the blocks.

## Sharing a design with other GMs

A GM wants to share a scenario they are designing with other GMs on the server: a co-GM preparing the same campaign, a friend asked to look it over, or a group writing one together. Today a design is its owner's alone (see Designs in docs/API.md), and the only way to pass it on is as an archive, which the other GM imports as a design of their own, and takes again as its next version when it is sent again, by its lineage, but which then goes its own way: what they change does not come back (see Archives in docs/server/api-server.md). MVP44.md left it out: "Sharing a design with another user, designing together, and offering a design to every GM on the server" (Excluded).

What it needs, to decide:
* **Who, and what they may do**: shared with named GMs on the server, each to read (open it, check it, play-test it in a world of their own, copy it) or to edit. The owner alone removes it, renames it, and shares or stops sharing it
* **Editing together**: a design is saved as whole files with a revision, and a save of an older revision is refused (see Designs in docs/API.md). That holds two editors apart safely, but the one refused loses their work unless the page offers to merge, or shows what the other changed. A lock while one edits is simpler; live editing together is much more
* **Versions say who**: each version records who saved it, and Versions shows it, so co-designers can see who changed what, and go back
* **On the first screen**: designs shared with me, apart from my own, saying whose; and in the workshop, who it is shared with and Share..., by name or address among the server's GMs (see Users in SERVER.md)
* **Test worlds**: each GM's play-tests are their own worlds, as now
* **Offered to every GM on the server**: a design published as a scenario New world offers, which comes first for its owner alone (see Test worlds and publishing in docs/page/gm-screen.md)
* **Licence**: content adapted from the SRD keeps its CC BY 4.0 attribution wherever it goes (see LICENSE-CC-BY)

**Risk**: medium. Sharing to read is a list of readers on a design and a check on each request. Editing together needs saving to handle two editors without losing work, and the users' store and API grow a design's members.

## A random number of creatures in an encounter

A creature's `count` (a number or dice rolled as the encounter starts, see The `encounter` block in MVP44.md) and wandering creatures (a random table's column of type `encounter`, see Random tables in docs/dsl/tables.md) are built. What is left:

* **How hard it is as a range**: the builder and the Start dialog weigh dice at their mean, one number, where a designer wants the range, "Easy to Hard, most likely Medium", from the exact chances the pool builder counts (see E. The dice pool builder in MVP44.md)
* **A count in the builder's form**: the builder shows a count, "× 1d4", and weighs it, but sets it only in the blocks or the text; a field beside each creature, a number or dice, as the GM's dialog has, and its points no longer one for each
* **Roll again in the dialog**: the GM sets a number, or leaves the dice to roll as it starts; seeing the roll first, and rolling again, before anything is made, needs a roll the dialog makes and the start keeps
* **The graph and wandering creatures**: a table whose rows name encounters is drawn with no edge to them, nor from a `start_encounter` which reads a row; an edge `may start`, from the table to each encounter its rows name, would show a designer which tables can bring which fights

**Risk**: low. Each is the page's, or a column's type.

## An encounter built on the fly, on the Turns tab

Asked for by the user in November 2026: on the Turns tab a GM can start one of the scenario's prepared encounters, or start an Encounter with those already in the world (see Starting an Encounter, in The GM at the table in docs/page/gm-screen.md). A fight the scenario did not prepare, wandering monsters, the party picking a fight with someone the GM made up, or a fight grown bigger than written, means making each creature first, one by one, then placing them, then starting. Wanted: **New encounter**, beside the prepared ones, building one there and then:

* **Who**: creatures chosen from the game's catalogue and the scenario's own, with a count of each and a search, as the encounter builder offers them (see The encounter builder in MVP44.md), and those already on the map, ticked as Start Encounter ticks them
* **Where**: placed on the current map by the builder's own rules, beside the party or where the GM clicks, then moved by a click, as the builder places them; or, with no map, in the party's place
* **How hard**: the game's own measure against the party, worked out again as creatures are added, as the Start dialog shows it
* **Start**: makes and places the creatures and starts the Encounter in one step, each made and placed recorded on the Timeline as a GM's change, as a prepared encounter's are; **Add to the fight** joins a fight already running, as an encounter started in one does
* **Keep it**, perhaps: saved to the GM's own encounters for another session (see A GM's own encounters, kept apart from any scenario), or, in a play-test world, back to its design (see Decision 11 in MVP44.md, which left that out)

**Language limits check**: nothing new for the language; the engine makes creatures from definitions and starts an Encounter as a prepared encounter does, with the GM's choices in place of a block.

**Risk**: medium. The builder's catalogue, placing and difficulty are written for the workshop's map of a design; on the GM's screen they work on a world's map, where tokens move, fog hides and creatures are made in play.

## The server's operators: a message of the day, and mail to everyone

Asked for by the user in November 2026. The server's users page is built (see The server's users in docs/server/signing-in.md and PAGE.md). Wanted, for operators alone, on that page or beside it:

* **A message of the day**: text an operator writes, with an optional end date, shown on the first screen to everyone signed in, above Your worlds, until they dismiss it or it ends, and to those signing in, beside the sign-in buttons, e.g. "The server restarts at 22:00 for an update". Plain text with links, no HTML. A new message shows again to those who dismissed the last
* **Mail to many**: an email from the operator to every user, to every member of one world, or to everyone in a world of one game system or scenario, written on the page, with who it goes to counted before it is sent and the addresses never shown to the others (each sent alone, or as Bcc). It needs the server to send mail, as Invitations sent, not only shown does (an SMTP relay, its address and credentials, as the operator's settings), and the same words for what is from Charming. Users can say they want no mail but what concerns their own worlds, and are left out of mail to everyone. A world's GM could mail their own world's members the same way
* **The users page, beyond the first**: a user's characters and designs opened from their row, read only; several users ticked and blocked at once; the list paged, for a server with thousands; and "last signed in" kept apart from "last seen", as a refresh records them both now

**Risk**: medium. The users' store gains a message and mail settings; the server sends mail; each checked on the server.

## Operator functions on a phone

Found by the user, 2026-12-18, in Chrome on a Galaxy S23 (about 360 CSS pixels wide). On Operator functions the buttons at the end of each row, **Make a GM**, **Block**, **Remove…**, are off the right of the screen, and the page cannot be scrolled or pinched to reach them. Chrome's Desktop site mode, which lays the page out about 980 pixels wide, shows them. The page's viewport is `width=device-width, initial-scale=1` and allows zoom (`index.html`), so likely the users' table, with seven columns and its buttons, is wider than the phone, and something holds the page from scrolling sideways (see Operator functions in docs/page/playing.md).

Wanted:
* **Every row's buttons in reach at 360 pixels**: e.g. each user as a card on a narrow screen, or the table scrolling inside its own box, its buttons kept in sight; the same for The server's worlds and What operators did
* **A page test at 360x780**, which fails before, that each button of a row can be pressed
* Whether anything else on the page stops sideways scrolling or zoom where the page is wider than a phone, as it may be the same elsewhere (a check of the other screens at 360 pixels)

**Risk**: low. The page alone.

## Operators seeing everything

Asked for by the user on 2026-12-05: a server's operators can see everything on it: every world, as its GM sees it, with its Timeline, members and seats; every design, library character, draft and upload; and every user's own pages. Today an operator can list every world, replace its tokens and remove it, and manage users, but an operator "gives no way into a world", nor into another's character or design, which is `404` to them as to anyone (see Operators and GMs in docs/server/signing-in.md, and Who can reach a character in docs/server/users.md).

It turns a rule round, so it is a decision first:
* **Why**: whoever runs the server can read its files and database already, so keeping operators out protects nothing from them, and only makes helping a group harder: a stuck world, a report of abuse, a character lost, a design which will not load. Seeing it on the page is the honest form of what they can do anyway
* **What it changes**: the MVP's promise that "nothing a group keeps there is lost, read or spoilt by anyone else signed in" becomes "by anyone else but the server's operators", said where people sign in, as a public server's terms would; and SERVER.md's rules that an operator gives no way in, and a character's that an operator is not let in, change with it
* **Read, not act**: seeing is not playing. An operator opens a world as the GM sees it, read only, and changes nothing unless they join it as one of its people, as now; what they open is recorded in `operator_acts` beside what they do (see The server's users in docs/server/signing-in.md), and a world's GM, or a character's player, may be shown that an operator looked, and when
* **What is still private**: lines and veils given anonymously stay anonymous to operators too (see Safety tools in docs/server/api-server.md), as the X-card and safety tools are kept apart from any record; a decision for each kind of thing, said in SERVER.md
* **Where**: Operator functions lists every world, design and library with Open beside each, and a user's row opens what that user has

**Risk**: medium. Each route which refuses others by owner or membership gains an operator's read, which the tests of who may reach what must hold, as one route missed would let someone else in; and it changes what the server promises its users.

## Emptying a field in the blocks, and the text and blocks in step

Reported by the user, 2026-12-05, from using the workshop: emptying a field in the blocks to take it away does not seem to work, and the text and the blocks do not seem to stay in step well.

**Emptying a field**: a socket of an attribute which is not needed says, on pointing, "Empty it to take it out" (`blocks.js`); emptied, it should be a `remove` edit, the attribute gone from the text. It seems not to be, or not each time: to find, with a test which fails without the fix, for each kind of socket, text, prose in its window, a name from a list, a number, an expression, cells and corners, and on blur, Enter and leaving the tab.

**The text and the blocks in step**, in Text and blocks: a change in either should show in the other at once, the text kept and checked as it is now. What goes wrong is to find first: a change in the blocks not reaching the text until the file is chosen again, typing in the text redrawing the blocks while a field there is being typed in, a field's typed value lost or written back over the text's, or a structure read from text which did not parse leaving the blocks stale (the `stale` canvas) longer than it should. A play-test of the two side by side, writing each kind of change in one and reading it in the other, says which.

**Risk**: medium. Each change is a module edit made from the text it was read from; two views changing one text are where an edit can be built on text which has since changed.

## A visual expression editor

Asked for by the user, 2026-12-05. In the workshop's blocks an expression, a rule's `when`, an effect's `amount`, a trigger's `who`, is text in a socket shaped by what it gives (see 3, Expressions as blocks, in docs/STUDY_BLOCK_EDITOR.md): a GM who does not know the language reads and writes `trigger.roll.total >= self.DC && contains(trigger.target.TAGS, "undead")`. The study chose text over trees of blocks, as such a condition is seven blocks two deep, wider than the page and slower to read than the line. A visual editor need not be a tree: the ending's Likely when is already a sentence of choices, who, what and its value, a row each (`likely.js`, see Endings in the workshop in docs/page/gm-screen.md).

What it needs:
* **Opened from a socket**: an expression socket's ⋯ opens it beside the block, or in the dialog, for the field it is, a condition, a number, an entity; Done writes the text as one edit, and the text stays the source, as every socket writes the language's own words
* **Rows, not a tree**: a condition as rows joined by **all of** or **any of** (`&&`, `||`), each a sentence of choices: who (`self`, the target, the source, each, one of the scenario's own), what (an attribute by the game's label, a status, a tag, a roll's total), how it compares, and to what (a number, another attribute, a game's value), with **not** on a row, and one level of a group within, beyond which it says to write it as text
* **A number as a sum**: an amount as terms added and taken away, a value or an attribute or a roll, each times or divided by a number, with the language's `min`, `max` and rounding as choices
* **Offered from the design**: the attributes, statuses, tags, events and definitions the blocks' pick lists already know (`known` in `blocks.js`), each by its label, with the game's functions it may call by their own labels and parameters (see Functions in docs/dsl/procedures.md)
* **Read back where it can be**: an expression written by hand opens as rows where it is one they can say, and as text, with why, where it is not, e.g. a `for` or a function the editor does not know; nothing it cannot show is changed
* **Said as it is built**: the sentence it makes, "the target's Hit Points are at most half its most", and the checker's own type of it (see 3, The checker's types at the socket, in the study), so what does not fit is said before Done

**Risk**: medium. The page alone, with a reader of expressions in the browser which must agree with the language's (as `readProse` follows `charming_rpg_dsl::prose`, held to the same cases); the checker's types at the socket, which it wants, are a server change of their own.

## Managing what a GM makes: a review

Asked for by the user in November 2026: review how the workshop manages everything a GM makes, as a whole. A GM's things are spread over several places, each found and tidied its own way, and some not at all:

* **Designs**: scenarios and house rules (layers), listed on the first screen with Open, removed only from inside one (see Removing a design from the first screen, and The Workshop's designs on the first screen); their versions, downloads and uploads
* **House rules once used**: a GM's layer is kept as a folder by its id beside the world files as it is used, and stays though its design is removed or renamed, with nothing listing or removing it; a layer changed in the workshop reaches a world only at its next chapter or change of house rules (see Content Layers in docs/dsl/content-layers.md)
* **Test worlds**: made by Play and Draw the maps, listed with their design and among Your worlds; kept few, as Play again replaces the last, a design has ten at most and they go with it (see Test worlds in docs/server/api-server.md)
* **Published scenarios**: a design published keeps a folder in `worlds/scenarios/` for its worlds, which nothing lists or removes, as kept house rules do (see What MVP 55 left)
* **Custom things**: items, species and the like a design or layer adds, made with the Editor's New and Copy, found only by their kind in the Editor; and those the GM adds in a world with Add to the world, which belong to that world alone
* **Encounters**: a design's prepared encounters, in the Encounters tab, and those started in play, which nothing keeps for another scenario
* **Dice pools**: saved in the GM's library by game system, managed in the Dice tab of a world (see Saved pools in PAGE.md), not from the first screen or the workshop
* **Characters**: the library, a design's party and its drafts, the workshop's apart from the library (see For a design in docs/page/making-a-character.md)
* **Pictures and sounds**, in a library of each user's and a world's assets (see Assets in a world in docs/server/api-server.md), and themes a GM would bring (see What players send)

The review: list each kind of thing a GM makes, where it is made, listed, found, renamed, copied, removed, taken away and brought in, shared, and what else depends on it (a world on a layer, a world on a design, a character on its house rules); then what a GM should see in one place, such as a "My things" view in the workshop by kind and game system, with each one's uses, and what removing one does to what depends on it, said before it is done. Held to the Principles at the Table, and to what the user's removal already says it removes (see Removing in SERVER.md).

The GM page (see The GM page in docs/page/playing.md) lists much of this in one place already. Left from the review:

* **Uses, and removing from there**: which worlds a design or a layer is used by, a layer once used kept as a folder with nothing listing it, and what removing one does to what depends on it, said before it is done; the page only opens each where it is made
* **Renaming, copying and moving** a thing from one design to another, e.g. a monster made in one scenario wanted in the next, which today is copied by hand in the Editor
* **What a GM added in a world**, with Add to the world, and encounters started in play, which belong to that world and are not listed
* **The page is read whole**: `GET /api/v1/things` loads every design, which for a GM with many on a fifth edition game takes seconds; a list kept as each design is saved would answer at once

**Risk**: medium. A review first; what it finds may change the workshop's first screen and the users' store.

## Previews worked out again only where what they read has changed

The user's idea, 2026-12-02: a calculation graph, so the character maker previews again only the options whose expressions read something that changed. Today each option of a step is previewed as the step is drawn, a whole draft worked out by `creation.wasm` for each (`preview` in `creationpreview.js`). The answers are kept while the draft is as it was, so opening More or pointing at an option asks nothing again. But any choice changes the draft, and every option is previewed again: on a page of a fifth edition game's spells, 25 of them, choosing one still takes about a second, most of it previews which come out as they were.

* **What each preview read**: the engine already records every value an expression reads, for Explain (The Timeline is complete, in AGENTS.md). A preview could give the paths it read with its answer, such as `INT`, `classes`, `spellbook`, a budget, and the page keep them with it
* **What a choice changed**: the draft before and after, as the paths whose values differ. The module works both out already, as What changes, beside the steps, is that difference
* **Previewed again**: only an option whose reads meet what changed, the rest kept as they were. Choosing one spell changes the spellbook and its count, which every spell's preview reads, so the gain there may be small. It is larger where a choice changes what few options read, such as an ability score, or gear's coin
* **Worked out until nothing more changes** (the user, 2026-12-02): an expression worked out again may change a value others read, such as a choice of species changing DEX, which changes Armour Class and Initiative, which a feat's preview reads. So what a choice changed is not only the draft's difference: each expression worked out again adds what it changed to the set, and those it reaches are worked out in turn, until a round changes nothing. The same holds for any part of the engine which works out again only what a change reached, a seat's page among them (Every seat builds its whole page again, in What a review of the Rust code found). A loop which never settles, two values each changing the other, is stopped after a bound and reported, as `charming-rpg check` reports a limit reading its own attribute
* **The risk**: a read not recorded leaves a preview stale, showing what is no longer so. A preview is only a preview, and the server's answer is the one which counts (see Previews in docs/page/making-a-character.md), but a wrong one misleads. Test it against previewing everything again, over a fifth edition game's steps, as a fifth edition game's creation tests do the server's
* **Cheaper first**: preview only the options in sight, as a page is drawn, the rest as they scroll in, which may be enough without the graph. Previews are already worked out in a worker of their own (see Sheets in the module in docs/page/module.md)

**Risk**: medium. It changes no game result, but what the maker shows a player about each option.

## A custom monster's attacks in the blocks

The user, 2026-12-05: a custom monster's attacks do not offer the block editor. A monster of the design's own is made as the game's are, a row of the game's table (see Decision 3 in MVP44.md), and in a fifth edition game its attacks are rows of `monster_attacks.csv`, each a part of the monster (see Parts, in Forms derived from the game system, in MVP44.md): the Editor shows one as a form of about forty columns, `BONUS`, `REACH`, `DICE_COUNT`, `RIDER_CONDITION` and the rest, with no Open in the blocks, though the workshop's blocks draw the design's rules, statuses and encounters as sentences. What a column cannot say, a rider of the monster's own, has nowhere to go but the words the GM reads out (see Monster attacks' riders: what is left).

What it needs:
* **An attack as a block**: a row of a part's table drawn as a sentence the game declares, e.g. "Bite: +4 to hit, reach 5 ft., 1d6 + 2 piercing; on a hit, Grappled (escape DC 12)", each column a socket by its own kind, a die, a number, a condition, and the rest folded, as the blocks draw a block's fields; written back as the row, so the table stays the source
* **Opened from the Editor**: Open in the blocks beside each attack of the monster's form, and its attacks under the monster in the blocks, with + attack
* **A rider of its own**: where the columns cannot say it, the attack's hit as a rule of the monster's, its effects in the blocks (an effect stack, as a rule has), which the game's attack procedure runs after its own riders, so a GM's monster can do what a printed one does without a new column
* **Said by the game, not the page**: the sentence, its sockets and which columns are folded are the game's, declared beside the table (as a sheet's layout is), so the page knows no game; `charming-rpg check` holds the declaration to the table's columns

**Risk**: medium. The page alone for the sentence, from a declaration the language gains; a rider of the monster's own needs a fifth edition game's attack procedure to run it.

## Encounters scaled to a stronger or weaker party

Asked for by the user, 2026-12-05. The encounter builder says how hard a fight is by the game system's `difficulty` function, given the creatures and the party (see The encounter builder in MVP44.md, and How hard a fight is in ENGINE.md). A party stronger or weaker than what the function reads, its levels in a fifth edition game, makes that word wrong: magic items, characters built to fight, five players or two, or a party already worn down. The GM can only add or take away whole creatures, and cannot tell the builder that the party is stronger than it looks.

What it needs:
* **Creatures made tougher or weaker**: each creature of an encounter, or all of a kind, adjusted by an adjustment the game declares, e.g. a fifth edition game's "Tougher", more Hit Points and +1 to hit, or "Weaker", fewer, chosen in the builder beside its count, written in the `encounter` block so a replay makes the same creatures, and on the GM's screen to a creature already in a fight, as a GM edit on the Timeline. A declared form, as the language limits ask (see Language limits 7 in docs/dsl/language-rules.md), not attributes changed by convention: what it changes, and its name, which the sheet and Explain show, "Goblin (Tougher)". SRD 5.2.1 gives no rule for this, so a fifth edition game's adjustments are its own choice, said in its PLAN.md
* **A scale on the comparison**: the party counted as stronger or weaker than it is, e.g. "counted as 25% stronger", or "as a level higher" where the game reads levels, kept with the design for the builder, and with the world for the GM's screen, given to the game's `difficulty` function as a parameter, in thousandths, never floating point (see Stable maths in AGENTS.md), and said beside the word, "Moderate (the party counted as 25% stronger)"
* **Both read together**: an adjusted creature counts as what it is adjusted to, so the difficulty follows either change, in the builder, the wizard, the stand-in party's table of levels, and the GM's list of prepared encounters
* **In content**: a fifth edition game's adjustments and its difficulty reading the scale, with a test of a Tougher goblin made, replayed and explained, and of a party counted as stronger turning a Moderate fight Low

**Risk**: medium. The language gains declared adjustments and a parameter of `difficulty`, the engine makes adjusted creatures for a prepared encounter and records them, and the builder and the GM's screen show both.

## Activation States, reviewed against statuses and slots

The user, 2026-12-02. STATES.md, the draft of Activation States, was last changed on 2026-11-12, and never mentions statuses, which have since come to do most of what it describes:
* **Its stored states** (attuned, raging, blessed, dying) are what a status is: entered and left by effects, lasting, on the Timeline with their cause, with `values`, `bonus` and `final` changing what the entity reads as (see Statuses in docs/dsl/statuses.md). A fifth edition game's attunement is a status
* **Its derived states** (held, worn, carried) are where an item is: a fifth edition game reads `self.focus != null`, and counts a magic item as worn by the slot it is in
* **What has no counterpart yet** (a status holding its entity in place is built: `pins`, see Held in place in docs/dsl/statuses.md): states declared on a type and read as `self.state.<name>`; `while`, leaving a state when its condition fails; and rules, watchers and modifiers active only in some states (`active_when`), which Activation States in docs/features/inventory.md and its +1 sword in a backpack rest on

DSL.md's Activation States and Text is out of step with this too. It says the section is not built and its rules reserved, but: nothing in the loader or checker reserves `state`, `transition` or `self.state` (they are free only because nothing uses them); and part of its Modified names and descriptions is built, as `name` and `description` are templates worked out on every read, a status may replace them in its `values` (`check/statuses.rs`), and `base()` exists. Not built of that part: a name or description replaced for some viewers only (disguises, illusions, unidentified items).

Wanted: decide whether what is left is built on statuses and slots (e.g. a status's `while`, rules active while a status or slot holds) or as states beside them; then rework STATES.md to that, or retire it with its remaining ideas moved here or into a new MVP, and DSL.md's section and Activation States in docs/features/inventory.md made to say the same. If words stay reserved, `charming-rpg check` could refuse them, so the promise is kept by the checker, not only the document.

**Risk**: medium. It is the shape of a concept the language has not got yet, and statuses, slots and a fifth edition game already stand where it would go.

## Procedures called by name wherever a reward is given, not offered by a label

The user, 2026-12-02: investigate widening Procedures offered as rewards (DSL.md) beyond endings, **turning its intention round**. Today a procedure opts in: one with a `label` is offered to the GM in one place, an ending's rewards in the workshop's Endings tab, and one with none is not. A fifth edition game labels three: Experience (`gain_xp`), An item (`give_item`) and Gold (`give_gold`). Instead, **the place calls the procedure by name, as it calls an effect**: an ending, a trigger or an encounter's end gives `effect "give_gold" { who = each  amount = 50 }`, as any rule may already call a procedure (`effect "<name>"`, in Procedures in docs/dsl/procedures.md), and nothing on the procedure says where it may be used. Its `label` and its parameters' labels become only how the page names it and asks for its values, not a gate.

Places which would call one:
* **An ending's rewards**, as now, but written as the effect it already runs
* **A trigger's What happens** (Add a trigger, from MVP 47): a chest which gives 50 gp and a potion as it is opened, a shrine which gives experience
* **An encounter's end** (An encounter's own rules, on its start, its end and other events): the experience for the fight and what the creatures carried
* **The GM at the table**: one "Give…" calling any of the game's procedures, to one character or the party, in place of Give an item and experience each with a dialog of its own, so a procedure a game or a layer adds reaches the table without the page knowing it
* **A clock filling, a quest step, a milestone**: what it gives as it fills

Questions:
* **What the page lists.** With no opt-in, the forms could list every procedure, and a fifth edition game has 34, most of them parts of the game's rules no GM would call by hand (`monster_rider`, `end_riders`, `zone_save`). Listed by what fits the place, e.g. a procedure whose first entity parameter can take the receiver? By a label, as a name for the page, kept but no longer meaning "offered"? Or helpers marked private, the rest callable from anywhere?
* **Who receives it** where there is no "each seated character": whoever set off the trigger (`trigger.target`), the encounter's survivors, the party's treasure
* **Beside Events a GM may send**, which triggers already offer by label: an event sent and a procedure called are two ways of making the game act. Does a place offer both, and does the event's label stay an opt-in while the procedure's does not?
* **Checked as an effect is**: the values given held to the procedure's parameters, by `charming-rpg check` as any effect's arguments are, so `charming_rpg_dsl::chosen`'s `Reward` becomes an effect, not a kind of its own; each call on the Timeline with its cause; and the workshop's forms and blocks for each place (the shapes, as AGENTS.md asks)
* **What changes in content**: a fifth edition game's three labels, DSL.md's Procedures offered as rewards and Endings, and endings written by the Endings tab, which stay valid if the tab writes the effect it runs today

**Risk**: medium. It decides whether the language has one way to give the game's acts from any place, a procedure called by name, or an offered list beside it, which is cheaper to settle before more places give rewards.

## Sharing a character's sheet with the party and friends

Asked for by the user, 2026-12-07. A player shares their character's sheet with their party's other players, or with friends on the server who are not in the world, but never their private notes, nor items they have marked private. Today, in a world, what one player sees of another's character is what the game system's `visible` allows, and nothing the player chooses (see Visibility in docs/engine/visibility.md; the world's Other Players' Characters setting, in docs/features/visibility.md, is not built). Out of a world, a library character is reached only by its owner and the GMs it is shown to (`shown_to_gms`, see Who can reach a character in docs/server/users.md).

Wanted:
* **Shared with the party**: the player shares the sheet with everyone seated in the world, or with some of them, and stops sharing it again. They see it as its player does, read-only, wherever the page opens a sheet, e.g. from a party card
* **Shared with friends**: named users on the server, in a world or not, read a library character's sheet as `shown_to_gms` lets a GM read it, and never change it. To decide: whether a friend sees the character as it stands in its world, live, or the library's copy, as last taken back
* **Shared by a link** (the user, 2026-12-08): the player makes a link to the sheet, which anyone who has it can read without signing in, e.g. to show it in a group chat or a forum. The link carries a long random secret, kept by the server only as its hash, as a world token is (see Tokens on the server in docs/server/api-server.md); it is read-only, served from its own path with `noindex` and no referrer sent onwards, and the player sees each link they made, and when it was last read, and takes it back at any time. A character removed takes its links. To decide: whether a link shows the sheet live or as it was when the link was made, whether it lasts until taken back or for a time the player chooses, whether an operator may turn links off for their server, and that what it shows is what Kept back below allows, never more
* **Kept back**: the player's private notes (`NOTES` in a fifth edition game, seen by their writer and the GM, see PAGE.md), and any item its player marks private, with what is in it. A private item is still seen by the GM, and by the rules, which read everything (see Conditions read the world as it is in docs/engine/visibility.md). An item seen another way stays seen, e.g. a sword drawn in a fight, or a token on the map
* **Within the game's own rules**: sharing shows only what the game's `visible` lets the player see of their own character. It never shows what the game keeps from the player, nor overrides what the game shows others anyway

To decide: a mark set by a player, not written by the game system, is a new kind of visibility the engine honours beside `visible` (see The engine knows no game in AGENTS.md), so it wants a declared form, whether a game may forbid it (e.g. a game of secret traitors), and whether it is stored in the world file, so the Timeline records it, or in the users' store with the sharing.

**Risk**: medium. A player's own private mark changes Visibility, which every view, list and word the engine filters reads; sharing outside a world reaches the users' store, as `shown_to_gms` did. A link is the first thing the server shows to someone not signed in, so it wants a security review of its own. The page's part is small.

## Open question: players proposing items for the GM to give

The user, 2026-12-07. Should a player be able to use the workshop's features, such as making a custom item, to propose one for their GM to give them? Players often bring an item to the table: a family heirloom from their backstory, a reward they argue for, something they found in another campaign. Today only a GM, in a design they own, can make one (see Homebrew items: what MVP 50 leaves), so the player describes it in chat and the GM builds it from the description.

To decide:

* **Whether players should have this at all**, or whether a note to the GM, with the item described in words, is enough
* **What a player can make**: the Editor's item form alone, as MVP 50 made it, or anything a definition may hold. Rules of its own let a player write what runs in the GM's world
* **Where a proposal lives**: in a design of the player's own, on the world's game system; in a Content Layer (see Content Layers in docs/dsl/content-layers.md), which the GM adds to the world's stack; or as a request to the world, like a character offered to the GM
* **What the GM does with it**: reads it as its card, changes it, accepts it into the world or a layer, and gives it with Give an item, or declines it with a reason. Nothing reaches the world until the GM accepts it (see the Principles at the Table in docs/features/principles.md: the GM can override anything)
* **Whether it is kept**: a proposal accepted in one world, offered again in the next, or kept with the character in the player's library

**Risk**: low to medium. Players already read their own items, and the workshop already makes them; what is new is a player making content, and a way for the GM to accept it. The way a proposal reaches the GM decides how much is new: a layer the GM adds needs little, a request to the world needs a store and a part of the GM's screen.

## `charming-rpg check` passes arithmetic on what a draft has not given

One value which cannot be worked out shows "—" on a draft's sheet or view (see One value fails one cell in docs/engine/sheets.md). **`charming-rpg check` passes it.** An `assign` step with `values` gives each attribute nothing until it is given, so a sheet showing `floor((self.STR - 10) / 2)`, or a `require` reading `self.STR`, cannot be worked out on a new draft. `charming-rpg check` now warns of arithmetic on what may be `null`, such as a slot's attribute (see Load-time Checks in docs/dsl/load-time-checks.md), but not of this: on a sheet "—" until it is given is what a new character should look like, and warning of it would flag every ability modifier on a fifth edition game's sheet. A `require` of a step reading it is the case worth a warning, if one is found to matter.

**Risk**: low to medium. A warning of a step's `require` would add to what loads today without refusing it.

## Damage in parts

A roll's terms and what is added to it are its parts, each with declared roll tags and a source, so one roll carries a whole hit, and a game mitigates it a part at a time (see A roll's parts in docs/dsl/rolls.md and ENGINE.md). What is left:
* **Explain of a part**: Explain of hit points says the change and its cause, and the Timeline links the change to its roll, which lists the parts. Explain does not yet say a part
* **Changing one part alone**: a modifier which changes only the fire part, such as Elemental Adept's 1s counted as 2s, is a `reroll` of the term's dice where it can be, and otherwise the GM's
* **Mitigation in the engine** stays the game's, in content (see Mitigation and healing as declared stages, above)

**Risk**: low to medium. Explain of a part adds to what Explain reads; changing one part is a new kind of roll change.

## Free move switched by the GM, before a fight and in it

The user, 2026-12-02: the GM should be able to turn free move on and off, e.g. on while the players' characters are put in place before an encounter, and off once it is under way, so moving goes by the rules.

What there is: a GM's choice already wins over the scenario's and the game's (see Free move in docs/engine/maps.md, and `{"kind": "free_move", "on": …}` in docs/API.md), as a select in the map's heading, "Free move: as the rules say", "on" or "off" (`freeMoveSwitch` in `maptoolbar.js`), kept in the world, on the Timeline, and undone as an edit. What is missing:
* **Where the GM looks**: a select among the map's heading lists is not found while starting a fight. A plain toggle, showing whether it is on, on the map's strip and the Turns tab, and a line in Start encounter's dialog
* **Free move by phase**: on while exploring and off in an Encounter, with nothing to remember. A third setting beside on and off, e.g. "outside fights", which an Encounter starting turns off for its length and its end turns back on; and the same for a scenario or game to say, e.g. `free_move = "outside_encounters"` (a change to the language: DSL.md, the loader and the shapes)
* **Placing before a fight**: Start encounter offering "Let the players place their characters first", free move on until the GM starts the first turn, then off; better, within the encounter's start area, where a prepared encounter has one, a free move outside it refused
* **Free move left on into an Encounter** says nothing (23, in What a session of a fifth edition scenario found): Start encounter could say it is on, and offer to turn it off

**Risk**: low to medium. The page alone, but for a setting by phase, which adds a value to `free_move` in the scenario and the game's `space`.

## The GM's tools for time and turns

Turns are in Turns and Encounters in docs/engine/turns.md, and the GM's commands over them in The GM in docs/engine/gm.md. What is left:
* **"Uugh!" in turns**: `two_bonk` still spends a round for each action, as "Uugh!" has no `turns` yet. Adding them needs the Bunny's bite moved from a reaction to its hit onto a turn of its own, which changes its transcripts
* **GM commands in the TTY**, so a scenario with `gm = manual` can be played there. `charming-rpg remote` has them, through the API server (see The API server in docs/server/api-server.md); the TTY of `charming-rpg play` still has none
* **Readying an action in the TTY**, which has no turns controls beyond acting (see Readied actions in docs/engine/turns.md). The API and the page ready one
* **Cancelling a scheduled event**. A status ends by itself now, with `lasts`, `until` or `ends_on` (see Statuses in docs/dsl/statuses.md), so this is for anything else scheduled. Rules use `when` for now
* **Healing**, found by the Bunny Trouble playtest, is "Uugh!" content which time and an attribute's `max` now make possible: e.g. a point of Life every few rounds, up to a maximum

**Risk**: low to medium. Each adds to the turns there are.

## Grounds which face a way

Painting a fifth edition scenario's maps found three things no ground can be (see What MVP 53 left): **stairs**, **a boardwalk** and **a hearth**. Stairs and a hearth are stamps, one thing in one place, scheduled in MVP58.md, the user choosing on 2026-12-04 a picture declared in a tile set and placed by a map's `stamp` block, for the eye alone. Left here is the boardwalk, the fen's causeway, which bends: a ground is a fill across cells, drawn the same way up everywhere, as its variants and `turn` are read and kept, not drawn (see What MVP 53 left), so boards run left to right on every stretch of it.

What it needs:
* **A ground's way**: a painted area, `cells` or `area`, given a `facing`, in whole degrees as `face` takes them (see Effects in docs/dsl/effects.md), which the page turns the ground's picture by; a line, as `terrain "causeway"` is, could give it along each stretch. Variants and `turn` drawn too, so a large area of one ground repeats less
* **Hex maps as well as square**: a facing on a hex map is a multiple of 60 degrees, as `face` is there, and on a square map of 90, as a stamp's is (see MVP58.md). A ground's picture is a fill in map space, so a ground with no way draws the same on either; one which faces a way turns by the grid's steps. Every test of it is on a square map and a hex map, flat and pointy, as the map tools' tests are
* **On the page**: the GM's painting tools turn a ground's area, as they paint grounds now (see Drawing the map in docs/page/maps.md)

**Risk**: low to medium. The language, the map's stored form and the page, each a little; nothing a world plays by changes, as grounds are only drawn.

## Blocks and maps: pointing at a block marks its place on the map

Asked for by the user, 2026-12-06: in the workshop's Blocks and maps view, pointing at a block should mark, on the map's picture beside it, the part of the map the block is about, if any. Today the pictures (`MapPictures.view` in `crates/charming-rpg-server/web/mappictures.js`, in the view's Maps in this file pane, `workshop.js`) are drawn once, read only, and a click on one opens the map tools; nothing ties a block to where it is, so a GM reading a map's grounds, walls, regions and triggers as blocks must work out from the numbers which is which.

What it needs:
* **Marked as a block is pointed at or has the focus**, by keyboard too: a ground's, terrain's or region's `cells`, a wall's `points` or a door's place, a trigger's cells, an entity's or a stamp's place on the map, outlined on the picture of its map, the rest dimmed a little; a `map` block marks its whole picture. Taken away as the pointer leaves
* **Read as the blocks' cells and corners already are**: the sockets which pick on the map read a block's cells and corners and know its map (`MapCells.mapOf`, `MapCells.read` and `MapCorners.read`, in `blocks.js` and `mapcells.js`), so marking uses the same reading, and a value which is an expression rather than points says nothing rather than guess
* **Both ways, perhaps**: pointing at a part of a picture marks the blocks there, so a GM finds the block for the wall they see; for after the first way, as a picture's cell may be many blocks'
* **Said to a screen reader**: the block's own words already say where, e.g. its cells; the mark is for the eye, and nothing is announced on every move of the pointer
* **Tested** on the page: pointing at a region's block outlines its cells on the picture, and leaving it takes the outline away

**Risk**: low to medium. The page alone; the picture is redrawn on every pointer move between blocks, so it should draw the mark over the picture kept, not the whole map again.

## Movement zones: where a map's walls and doors divide it, in colours

Asked for by the user, 2026-12-09: a view of the map which shows its distinct movement zones in a coloured overlay, e.g. the cells before a door in one colour and those after it in another, translucent or opaque, so the GM sees where movement leads. On a map of many rooms, such as a fifth edition scenario or the temple, which rooms join, and which a shut door, a secret door or a wall cuts off, is read today from the walls alone.

What it needs:
* **A switch in the GM's overlay**, Movement zones (see The GM's overlay in docs/page/maps.md), off by default, with the slider each switch has, so the colours go from faint to solid
* **Zones worked out as the Land tool's Fill finds cells** (`mappaint.js`): every cell joined to another with no wall or barrier between that stops `move`, each joined set a zone, in a colour of its own. A door shut is a divide, and open is not, so opening one joins two zones as the GM watches; a locked or secret door divides as a shut one does, and could be drawn apart, e.g. its edge marked, so the GM sees which divides a player can find
* **Colours which stay apart**: neighbours unlike each other, the same zone the same colour as the map is drawn again, and none mistaken for a ground, a region or the fog; a zone's colour kept until the walls and doors change, not worked out at each frame
* **Hex and measured maps**: a hex map's cells join across their sides, as a square's do; a measured map has no cells, so its zones are worked out on its hidden lattice, as its routes are (see Maps in docs/engine/maps.md), or it is not offered there
* **Later**: zones for one creature, by the rules (a fifth edition game's `blocks`, terrain it cannot cross, a flier over a wall it cannot pass); a zone's size, in cells or the game's units; and the view offered to players, of what their characters know only

**Risk**: low. The page alone, from what the GM is already sent (walls, doors and what they stop); the flood the Land tool's Fill already does is the part to share.

## The GM bringing the whole party out to the map above

Asked for by the user, 2026-12-09: the GM brings every player's character on a map up to the map its site is on, a town or the fen up to the overland region, in one step, without each player clicking Come out. Today Come out moves whoever clicks it, with those on the entry's cell, so on a map of squares, where a party stands one to a square, each player comes out by hand or the GM does it for each (see What MVP 61 left, whose "those next to the entry coming out together" this goes beyond).

What it needs:
* **Everyone out**, the GM's, beside Come out on the map's bar and in the map's context menu: every seat's character on the map, wherever it stands, with those travelling with each (see Walking together in docs/engine/maps.md), comes out as Come out takes one, to the cell of the site each came in by, or the first site leading there. It asks first, naming who goes, and leaves out anyone the GM unticks, e.g. a character held in a cell
* **A move by the rules, as Come out is**: `engine.site_left`, `engine.left` and `engine.entered` for each, and a trigger on the arrival cell, so a toll or a gate the scenario wrote holds. This is what sets it apart from Bring everyone here (see Placing on a map in docs/engine/maps.md), which places each seat's character at an `entry` of any map and sets nothing off
* **One party on one hex**: placed as a party arriving is, crowding where the game says it may (see Placing on a map in docs/engine/maps.md), so the region's party marker counts them all
* **One edit, one step of Undo**, on the Timeline as one entry with each move under it: `The party came out to The Greywater Fens: Mara, Bryn and Tolan (by the GM)`
* **Each player's map follows their character up**, as it follows one going in, so no player is left looking at the town
* **Not in an Encounter**, or asked about first, as leaving mid-fight is the GM's to choose
* **Later**: the same the other way, Everyone in, bringing the party down a site from the region; and the monsters on the map, left where they are, said in the question

**Risk**: low. The engine's Come out already moves one character with companions by the rules; this is that, for each seat's character, in one edit.

## What the Editor is for, and its other views

Reported by the user, 2026-12-06: the purpose and flow of the workshop's Editor tab are not clear, and it does not seem to support the blocks or other views. The Editor (`crates/charming-rpg-server/web/editor.js`, see The editor in PAGE.md and MVP44.md) lists each kind of thing the game lets a scenario add, a monster, an item, a spell, with the game's own and the design's, and opens one in a form laid out by its kind's sections, with a preview as the game shows it. Its tab says "Each kind of thing in the game, as forms"; beside it, Files is the same design "as text and as blocks", and Places and maps, Encounters, Endings and Party each a part of it.

**Its purpose and flow**, to say on the tab itself and in its first screen:
* **What it is for, in a line**, where the GM starts: "Make your own monsters, items and spells, or change the game's, as forms", not a list of kinds with nothing chosen
* **Its flow, a step at a time**: choose a kind, then a thing of it or a new one; the game's own is read only in a scenario, and in house rules changed by a patch, written to `patches.charmrpg`; the design's own is written to its file as it is changed. Each step said where it happens, and where what was made went
* **How it differs from the other tabs**: Files for the whole text, the Editor for one thing of a kind; which tab a GM wants for a thing found in another, e.g. a creature in Encounters, and whether each offers the way to it in the Editor (to check)

**Its other views**: since the blocks a click away, one of the design's own written as a block, a definition or a status, has Form and Blocks, and Open in the blocks. What it does not have, to find first which the user met:
* **The game's own** has a form to read, or in house rules to patch, and no Blocks or text: a patch's block, once made, is the design's, in `patches.charmrpg`
* **A row of a table** (a `.csv` file's) has its form and no blocks, as a row has none; the text of its file is the Files tab's
* **The list of a kind** has no other view: a GM sees its things as names, not as cards, a table of their numbers or their blocks together
* **The Form/Blocks switch itself** may be what is not found: a pair of buttons above the form, not a view like Files' Text, Blocks, Text and blocks, Blocks and maps choice

**Risk**: low to medium. The page alone, but the Editor, Files and the other tabs overlap, and what each is for is a design question first: a play-test of a GM new to the workshop making a monster, an item and a house-rule change, saying aloud what they expect each tab to do, before changing it.

## Recipes for house rules

Asked for by the user, 2026-12-05: the workshop's editor of a house-rules layer should offer recipes of its own. Today a layer is offered none: "A layer has no maps or encounters for a recipe to make" (`workshop.js`, where the recipes are offered), as the recipes are a scenario's (see Recipes in the workshop in docs/page/gm-screen.md), so a GM makes a house rule with the forms for what the game lets a layer patch, or in the blocks and text.

What it needs, as each is a patch over the game:
* **A new value which refills**: an attribute added to a type of entity, with its most and when it comes back, a rest, a session or a scene, as the Karma recipe in docs/COOKBOOK.md does (see Add a house rule: Karma)
* **Spend it to change a roll**: a reaction which costs it, rolling again or adding to a roll, with the rolls it leaves out, e.g. death saves
* **Change a number of the game's**: an item's, a monster's or a class's value made larger or smaller, as the play-test's Potion of Healing healing more
* **A new thing of the game's kind**: an item, a status or a species, from the game's own forms, as the play-test's charm and homebrew species were made
* **Offered as the scenario's are**: in the Recipes list, each by a few questions, writing the patch and its blocks, and checked under the game it patches

**Risk**: low to medium. The recipes are the game's, answered on the page; one which patches the game needs the patch's form (see Content Layers in docs/dsl/content-layers.md), and each must check under every scenario of the game, not only the one it is tried on.

## A scenario linter: complete, and playable end to end

`charming-rpg check` says whether a scenario loads and its rules are well formed. It does not say whether the scenario is finished, or whether a table can play it from the start to an ending. The builds of a fifth edition scenario in the workshop, and the temple's sessions, found mistakes which checked clean: an ending whose rewards were words alone, "300 XP each", with no effect to give them; goblins added on the hidden pit; the undercroft's entry on the near side of the slab, once the slab was a door (see Endings in the workshop in docs/page/gm-screen.md); and the bell's `who` and the doors' `on`, which fired for nobody (docs/REVIEW_TEMPLE.md).

What it needs: a linter, `charming lint`, and the workshop's Check, which add heuristic checks over a loaded scenario, as warnings or hints, never errors, so a design half made is still saved and played. Each says what it found, where, and what to do, as `charming-rpg check` does, and can be waived with a reason where the designer means it. Worth trying, most valuable first:
1. **Reached**: an encounter, a place or a map no rule, trigger, entry or GM can reach, e.g. an encounter nothing starts with `gm = "auto"`, a map with no entry and no `move` into it, a door with no key, `LOCK_DC` and `FORCE_DC` both 0, before the only way on. An ending nothing can reach `charming-rpg check` warns of already, and the workshop's Test it shows it (see Endings in docs/dsl/scenarios.md)
2. **Given, not said**: an ending whose `rewards` has words and no effects; an encounter's `treasure` naming something no definition is
3. **Placed**: a creature on a wall, a hidden trap's region, off its map, or on another's cell; an entry point behind a shut door or in a wall; a trigger on a region nobody can step into
4. **Set off**: a trigger whose `who` no entity on its map can be, or whose `on` its `where` cannot have, e.g. `"stop"` on a single cell nobody can stop on
5. **The party**: a seat with no character, a character whose choices are not made, a party of a higher level made at 1st (see What building a fifth edition scenario with the Party found)
6. **Played through**: a scenario played by a driver from its start, as the replay test plays each scenario in `content/` from two seeds (`crates/charming-rpg-engine/tests/replay.rs`), taking actions, answering Prompts and asks, and ending its encounters, reporting a tick which halts, an action never accepted, and whether an ending was reached. It proves nothing, as a smoke test proves nothing, but it finds what the hand never tried

It knows no game: reached, placed and played through are the language's (maps, entries, triggers, endings, `move` and `start_encounter`), and what is a game's, such as an encounter beyond the party's budget, reads the game's own declared forms (`worth` and `difficulty`), as the encounter builder does.

**Risk**: low to medium. It adds, and refuses nothing. Reached reads the graph's wires, as `charming-rpg graph` draws them, and the maps' walls; played through needs a driver which knows no game, which the replay test already is for `content/`.

## The chosen one's actions to hand, grouped

Found by the user in November 2026: the chosen creature's actions above the map, to hand on the GM's screen (see The GM's screen in tabs in docs/page/gm-screen.md), are the right place, but they are one long row in the game's order: a goblin's Dash, Disengage, Dodge, Hide, Move and Drop prone, then a Shortbow attack on each member of the party, "Shortbow Brannoc (+4)", "Shortbow Wren (+4)" and so on, then Nimble Escape. Wanted:

* **One button for an action on several targets**: "Shortbow (+4)", the target chosen after, from the map or a list, as an action's inputs are, in place of a button for each target. An action with three or more options is already one button, from the words they share, "Shortbow … (+4) (4)", opening them in a list over the map (see The GM's screen in tabs in docs/page/gm-screen.md). Wanted: choosing the target from the map, and a label better than the words shared
* **The same label several times**: found by the user in November 2026, acting for a player's character on the GM's screen. "Javelin" is listed several times, with nothing to say whether each is a throw at a different target or one of several javelins carried. To hand and Chosen already show the same choice once, "Wield Javelin ×8", as the player's Actions list does (`same_as`). Wanted: options which are not the same choice, but read alike, each saying what tells it apart, its target or the item it uses, e.g. "Javelin at Goblin warrior"
* **Attacks in order of what they do**: found by the user in November 2026. A character's attacks, on a fifth edition game's sheet (its Attacks group) and among its actions, are in the order they are held, the main hand, the off hand, then the pack as it was filled, so the best is not first. Worth considering: sorted by the chance to hit, then by the damage, e.g. the average of its dice and bonus, best first. On the sheet it is content, a `sort_by` over the weapons carried, with a fifth edition game's attack bonus and damage worked out as `attack_line` does now, though a chance to hit needs a target's Armour Class, which a sheet has none of, so the bonus stands for it. Among the actions, the order is the game's, so it needs a key the game gives, as `sort_by` has, or the chance the label already shows, which is not yet worked out for advantage (see Chances with advantage). To decide: whether the hands still come first, as what is drawn, and whether a game's own order, such as a monster's Multiattack, wins
* **In groups**: moving, attacks, and the rest, each under a label, as a sheet groups what it lists. Actions have no group in the language (action modifiers have `group`), so a game cannot say which is which; a `group` on an action, as on a modifier, would let it, and the player's Actions list would use it too (see The Actions list in What a session at the table found)

**Risk**: low to medium. A `group` on actions is a field more in the language, in DSL.md, the loader and the shapes; the rest is the page.

## Routes round what is known to be dangerous

Asked for by the user, 2026-11-29: Move on the map should find a way round known traps and the like. A route is searched by lowest cost, then fewest steps, then fewest changes of direction (see Paths in docs/engine/maps.md), and a trap's region or a hazard costs nothing more to cross, so a token dragged past a trap the party has found, or a fire it can see, walks through it whenever that way is cheapest.

What it needs:
* **What the mover knows is dangerous, avoided**: a region with a trigger the mover's side has found or can see, a hazard's area, and terrain the game marks as harmful, kept out of the route where another way of the same cost, or within a little more, is open. What counts is the game's to say, e.g. a region or terrain marked `avoid`, so the engine still knows no game; what is unknown to the mover is never avoided, so a route gives nothing away
* **The route chosen by hand**: a corner clicked on the way, as a measured map's route is, so a player can go round what the search would not, on any map
* **Said**: the route on the map marking a danger it crosses, with its label, before the move is taken

**Risk**: low to medium. The search and `reach` gain a cost for what is avoided, the same on the server and in the module; a mark for what is avoided is in the language, which `charming-rpg check` holds to its form.

## The workshop's windows

Asked for by the user, 2026-12-06: the workshop has no pop-out views for a second monitor. The GM's screen is panels a GM lays out across windows and monitors, ↗ opening a tab in a window of its own, linked by the shared model, kept by Keep my windows (see Windows in docs/page/gm-screen.md), and a player's page is panels too (see The players' windows, below); the workshop is one window, its tabs one at a time. A GM designing on two monitors wants, e.g., the text or the blocks on one and the map, the graph or the guide on the other; the Editor's form beside the file it writes; or the design in one window and its test world in the next, played and changed side by side. Wanted:
* **Its tabs as panels**: Files (text and blocks), Editor, Graph, Places and maps, Party, Encounters, Endings and the guide, each with ↗ to open it in a window of its own at an address of its own, under a bar saying what it is, with Put back, as the GM's screen does
* **Linked**: what one window chooses, a block, a place, an encounter, an ending or a node of the graph, the others follow, so a block chosen in the text shows on the map in the next window, and a change kept in one is read again in every other. Today each part reads the design again after a keep (`ctx.onKept`), within one window; across windows it needs the design's state in the shared model, as a world's is, or a stream for the workshop (see A stream for every page after signing in), and what is not yet kept in one window, as text being typed, must not be overwritten by another's
* **Kept**: a design's layout, its windows and their tabs, kept with the GM, as Keep my windows keeps a world's, so it opens as it was left
* **A test world beside it**: Play opens the test world in a window of its own, not in place of the workshop, and Back to the design is the other window, so a GM changes and plays without losing either

**Risk**: low to medium. The page alone, but the workshop's state is the window's own today, so linking windows needs it in the shared model, with a rule for two windows changing one file at once.

## Playing cards in answer to a roll

A player answering an ask, or a Prompt for a roll, may have cards to play with it, as Kinetic Campus plays a lead card and tricks from the hand for a stunt. An ask's `input` can already be an entity from a container, chosen one or several at once (see Several inputs in docs/dsl/actions.md), so the rules can take cards. The page offers them as a list of options, though, and Kinetic Campus plays its cards as three actions in turn (`lead_stunt`, `add_trick`, then Go for it), not in one answer.

What it needs, on the page: the hand drawn as cards beside the roll, with what each would add to it, and cards chosen to support the roll:
* **A quick key**: a key for each card in the hand, e.g. 1 to 9, to add it or take it back, and one to answer with those chosen
* **A drag selector**: cards dragged from the hand onto the roll, or a box dragged round several
* What they would make of the roll, as the page previews a choice now (see Sheets in the module in docs/page/module.md), and what they cost, e.g. Cool for a trick, before it is answered

Whether a game wants more than the input it has, such as an order of cards (a lead, then tricks) or a cost which grows with each one, is for the first game to try it: Kinetic Campus's stunt as one answer would show it.

**Risk**: low to medium. The page alone, if an input of several entities is enough; a change to inputs if the order of the cards or their costs need saying.

## `known_to`

A token option letting named viewers see an entity through fog, e.g. a player's own Traps. Kinetic Campus did not need it, as a Trap is held in a slot on its obstacle (see Effects in docs/dsl/effects.md). It meets the fog work in `sight/` and `map_view/`, so it needs reading against "Keep what a player sees on the page to what they can know".

**Risk**: low to medium. It changes what a player is shown through fog, which must keep to what they can know.

## What Tables left out

Found building them (see Tables in docs/dsl/tables.md):
* **Random tables: what is left.** A table with `dice` is a random table (see Random tables in docs/dsl/tables.md). Left, of what docs/features/dice.md asks: dice written in a row's cell, e.g. "d6 x 100 pips" (a table of its own does it today, see Random tables in docs/dsl/tables.md); a row's own events and Game Effects, as a cell holds no expression: what a row does is the rule's or command's which rolled it, and a table the GM rolls from the Dice tab names that command by `rolled_by` (batch 54, which chose it over effects in a row or on the table); weights, where a printed table gives ranges; and a random table's rows offered to players as a character is made, e.g. SRD 5.2.1's trinket ("you can roll once on the Trinkets table"): a game writes it today as a `roll` step and a `choose` step of definitions whose `default` is the rolled one (see Choice processes in docs/dsl/choice-processes.md), not by naming the table
* **Tables in a map's preview**: a preview carries only the game's functions (`GameDefinition::only_maths` in `crates/charming-rpg-dsl/src/model/mod.rs`), so a function which looks up a table fails there. Carrying the tables is a line, once a game needs it
* **An `enum` key**, so `charming-rpg check` knows every value of an attribute has a row, e.g. every rarity a price. Today a key is a `number`, `string` or `range`, and a missing one is found in play
* **Other files than CSV**, and a table's file shared between game systems
* **A column cannot hold a status**, so a random table of madness gives its statuses by an effect for each row, beside the table. It follows statuses as values (see What a fifth edition game slice showed)

**Risk**: low to medium. A row's effects are a new form in a cell, or beside the table; the rest are small.

## A GM's dice on a roll not yet made

a symbol-dice game's difficulty dice are added by the GM or the target. A roll modifier with `holder = "rolled_against"` adds them, which covers the common case (see Dice notation in docs/dsl/dice.md). A GM adding them by hand, e.g. upgrading a check's difficulty for the scene, is a GM edit to a roll not yet made, which is not built. An ask (see Asks in docs/dsl/asks.md) could carry them.

**Risk**: low to medium. It is a new kind of edit, of a roll which does not exist yet, and Explain must say where the dice came from.

## A table display seeing as the whole party

A table display sees the map as one seat, chosen in its window. Where a game shares sight by `fog_group`, that is the party's sight. Where each seat sees alone, the party together would need the union of several viewers' sight, which the engine does not work out. A table display seeing as a player with no seat sees what everyone may see, which in fog is nothing.

**Risk**: low to medium. Sight for several viewers at once is new in the engine; the page needs only a choice.

## Revealing a secret roll

The GM can run an ask or a command secretly (see Secret rolls in docs/engine/visibility.md), but cannot later show the players what it was, other than by saying so. A reveal on the Timeline would change the entry and tick numbers players were given, as secret entries are not counted in them. docs/features/visibility.md also has a secret roll seen by the GM and the rolling player alone. Both need a way to tell a player of an entry after the event, and numbers which stay put when it is told.

**Risk**: low to medium. It changes what a player is told of the Timeline after the event, which the numbers given to players rely on.

## Actions offered which halt when taken

Found by the play walk on 2026-12-01: Dicey's `brace`, `duck` and `watch_the_blade` are offered when the hero already keeps two uses of `focus`, and taking one halts the tick, "already keeps up as many uses of `focus` as it can". Dicey's `focus` is `when_full = "choose"`, so it halts when every use is kept; a sustain full under `refuse` halts the same way (`sustain.rs`), and the walk of generated input allows the halt (`halts_the_content_asked_for` in `fuzz_play.rs`). An action offered should not halt: either its `when` checks there is room, which `charming-rpg check` could warn of, or a full sustain rejects the action with that reason, and the walk stops allowing it. And a GM's edit refused, such as moving something into itself or removing a seated character, comes back as `Halted`, not `Rejected`, as if the content had gone wrong.

**Risk**: low to medium. Whether a full sustain rejects or halts is the engine's rule, for every game.

## Tags on a scenario's own items, spells and monsters, and lists grouped and sorted by them

Asked for by the user, 2026-12-06. A GM who makes their own items, spells and monsters, in the workshop or in the language, has no way to say which go together, e.g. "act 1", "the crypt's loot", "boss", "the Sesk", "not yet seen". So when they need one, they scroll a list of the game's and the scenario's own definitions by name. A picker can already filter, group and sort (see Pickers in docs/page/module.md), but only by what the game gives each definition, such as a fifth edition game's Kind or a spell's School. Even those reach only some lists: the encounter builder's catalogue has them, Give an item… and Add to the world have only Kind, and nothing the GM chose does.

Wanted:
* **A definition's tags, the author's own**: a declared field, beside `name` and `description`, e.g. `tags = ["act_1", "boss"]`, read by no rule. A game value which rules read, such as Uugh's `TAGS = ["weapon"]`, stays an attribute; these are for finding things. Held to a form by `charming-rpg check`: each a short name, said in words by its own `label` if one is declared, e.g. a scenario's `tag "act_1" { label = "Act 1" }`, so a misspelt tag is found rather than making a new group. DSL.md, the loader and the shapes change together (see Changing the language in docs/DEVELOPERS.md)
* **Given in the workshop**: a Tags field in the Editor's form for a definition, items, spells, monsters and statuses alike, offering the design's tags as it is typed into, with a new one made there; and in New item… where an ending's reward makes one. A layer may tag the game's own definitions as well as its own, e.g. "allowed at this table"
* **Filtered, grouped and sorted by them**: every picker of definitions has a Tags filter when any definition in it has a tag, and **Group by** (Tags, the game's own filters such as Kind, or none) and **Sort by** (name, the game's sorts such as level or challenge, or tag). A definition with two tags is in both groups, and one with none is under "No tag", last. It is kept per list, as a picker's search is. Lists: Give an item…, Add to the world, the encounter builder's catalogue, the Editor's tree, a command's choice of definitions, and the compendium above once it is built
* **Said by the API**: a definition's `tags` in what the catalogue and the content give (see The GM's screen in docs/API.md), with a version
* **Tested**: `charming-rpg check` refusing an undeclared tag where tags are declared; a picker grouping by tag, a definition with two in both groups; and in the page, a GM tagging two items "act_1" in the Editor and finding them together under that heading in Give an item…

**Risk**: low to medium. The language grows a field read by no rule, and the pickers already have filters, groups and sorts to take it; the work is the Editor's field, and every picker of definitions given the same choices.

The rest, riskiest first: those which could change the design, then those which change what exists, then those which add without changing what exists.

## What a security review of the API found

A review of the API server in November 2026, for security and for how the API is shaped, by reading the code. What players send, above, has what it found about SVG, stylesheets and uploads. What is left:
* **A signed-in user who is no member can still tell a world's name** by `403` for one which is there and `404` for one which is not. A request with no token, or a wrong one, answers the same for both (see Tokens on the server in docs/server/api-server.md); making the signed-in case the same too would give a member of a removed world `403`, where `404` tells them it is gone

Modularity:
* **Seats are in five files** (`members.rs`, `offers.rs`, `edits.rs`, `levels.rs`, `mod.rs`), with steps across the users' store and the world which are not one transaction. Two reads judged making them methods of `Worlds` churn, as it would bring `ApiError` and the routes' words into `worlds`; the edits cleared as a seat is freed or a member removed share `Worlds::clear_edits`

Obsolete, undocumented and missing:
* **Fields kept for old servers**, such as `watching`'s and `dirty`'s defaults, could go if `charming-rpg remote` asked for a least minor version
* **The page works round the API**: it takes numbered names out of all its text by a regular expression, as the server's prose, such as the Log's lines, still names things by their numbered names; and it reads all the content for one game's creation label

**Risk**: medium. Each is local.

## What is left of the API's shape

The API holds to one rule for tags, numbers, missing values, requests, paths, status codes and names (see How answers look in docs/API.md). Still to do, none of which changes what a client reads but the last:

* **An entity in a value or an action's input is its id**: `{"kind": "entity", "value": 4}`, as a value is the game's and an input is what the Timeline keeps; one named by key wants the world to read it, which a value's reader has not. Accepting a key later breaks no client
* **The path to what is wrong is lost** within a GM's edit, a turn or a reminder, as serde reads their `kind` first, and buffers the rest, so its error names no field
* **A refusal by the game is not always on the Timeline**: an action's is, but a player's note refused, or a library character the game will not seat, is answered and not recorded
* **A Prompt waiting is `409` when the server sees it first**, as taking a character back does, and `200` with `rejected` when the game does, as seating one does; both say whose answer waits, "Waiting for Tamsin: ... Answer it first, as only one question waits at a time."
* **Errors a view found are lost** if the world is closed, by going idle or the server stopping, before something is done; the next view finds them again. No test walks every `GET` for what it records
* **Other edits which would change nothing** are edits on the Timeline: a move to where it is, a status started again, `free_move`, `accept_dice` and `time_runs` set as they are; a rename to the name it has is refused
* **A flag false** is sent by some answers and left out by others; a client reads both as false
* **A draft's `state`, and what is sent for the engine in the browser alone**, are not the API's (see Types of its own in docs/API.md): a draft's `choices` are `{"Values": ...}` and `{"Picked": [...]}`, as stored, as the engine in the browser reads a draft back for its previews. A draft as a type of the API's own, read by that engine in the API's form, would let a client read it, and is the one item here which would change what a client reads

**Risk**: low. Each is local, and none breaks a client but a draft's own form, which is documented as not the API's.

## An OpenAPI description of the API

Asked for by the user, 2026-12-01. docs/API.md is written by hand, and is the only description of the API (an OpenAPI description is in Not built, in SERVER.md). One in OpenAPI 3.1, served by the server, e.g. at `GET /api/v1/openapi.json`, and kept with the documents, would let a client's author browse it, try a request, and generate a client in their own language, and let a tool check that an answer is what it says.

What it needs:
* **Made from the code, not beside it**: from the routes and the types they read and answer (e.g. `utoipa`, or `schemars` for the types and the routes listed by hand), so it cannot drift from what the server does; a test fails on a route of the router which it leaves out, as the test of routes which read their request by hand does (see Adding a route to the API server in docs/DEVELOPERS.md). A new crate is held to `deny.toml`
* **docs/API.md keeps the words**: what a route is for, how answers look, the Versions; the description says the shapes, and each operation links to its section there. Its `info.version` is the API's version
* **The tags and kinds**: values, inputs and notices are tagged by `kind` (see How answers look in docs/API.md), which wants `oneOf` with a discriminator, and the event stream's notices, which OpenAPI does not describe well, a schema of their own
* **What is not the API's** (a draft's `state`, and what is sent for the engine in the browser alone, see Types of its own in docs/API.md) is left out of it, or marked as such

**Risk**: low. It describes what exists; but tying it to the types is easier while the names are being reviewed before the first release (see Names a newcomer can read, in a fifth edition game in a repository of its own), and the description is a settled format once published.

## Traces, logs and metrics: what is left

Charming sends traces and metrics by OTLP, and writes its log as JSON, for the Grafana stack beside it in `docker-compose.grafana.yml` (see Traces, logs and metrics in docs/server/api-server.md, and The Grafana stack in docs/server/stack.md). Left:
* **A tick's steps as a metric**: a tick's steps are in its spans alone; what else is counted is in Traces, logs and metrics in docs/server/api-server.md
* **Grafana's own sign-in**: the stack's Grafana lets in anyone who reaches it, as an administrator, which is safe only on `127.0.0.1`; the live stack publishes it on the LAN too, its visitors made Editors. To serve it with the stack behind Envoy, it would sign in by Dex, with the server's operators as its administrators
* **The page's own time** is traced and counted (see What the page measures in docs/page/module.md, and What the page sends in docs/server/api-server.md). Left:
  * **`charming.page.wait` has no exemplars**: the OpenTelemetry SDK the server uses (0.33) keeps none on histograms, so a slow point on Wait on the page opens no trace. Tempo's span metrics of the page's spans do (Click to view), and are the way in until it does
  * **An operation is the latest begun**: the page has no context which follows a promise, so a request sent while two clicks are under way carries the later one's trace. Rare, as clicks wait on each other, but a request a timer sends while a click is under way is counted in it
  * **Firefox and Safari's long tasks are guessed**: a timer every tenth of a second which comes late says how long the page was held to within that tenth, and nothing of which script held it
  * **A batch may be sent twice as a window goes**: one the shared model sent just before, whose `taken` had not reached the window, is sent by the window again
  * **The page's clock is put on the server's by when the batch was sent**, not by how long it took to arrive, so a page's spans may sit up to its request's time early or late beside the server's

**Risk**: low. Each adds to the server or the stack, and changes no world, store or answer.

## Limits set by a game system or the operator

Every limit on what users send is a constant in the code today, the same on every server and for every game: a note's 20,000 characters (`MAX_WRITTEN` in `crates/charming-rpg-engine/src/written.rs`), and in `crates/charming-rpg-server/src/api/` a character's name (100), a label (100), a reason (500), an asset's description (2,000), a layout (4 KB), drafts (20 a user), pools (500 a user), a design's upload, and the rest named `MAX_` there, with the server's own in Limits in docs/server/api-server.md. Two kinds should be set by someone else, each with today's as its default:
* **By a game system, for its own text**: a `max_length` on an attribute with `written_by = "player"`, as a draft's text step has, e.g. a short "Motto" of 80 characters beside long notes. It is a key in the language, so DSL.md, the loader and the shapes change together, and the sheet gives it to the page for the text box's own limit. A limit lower than notes already written refuses only the next write, which says so
* **By the operator, for their server**: the limits on what each user keeps and sends, e.g. drafts, pools, uploads and a world's waiting requests, as flags and environment variables of `charming-rpg serve`, so a small group's server can be generous and a public one strict. Each is said as the server starts, and `GET /api/v1/version` or the users' list gives what a client must know

**Risk**: low. Each limit is checked in one place; making it come from the game or the server's settings changes where it is read, not what is refused.

## Chances with advantage

Labels show "(40%, advantage)", but not the real chance, which is 64% for 2d100 keeping the lower. The counting is built (below); what is left is labels reading it. It must be exact (see Stable maths in AGENTS.md), so it counts outcomes rather than using floating point. Kinetic Campus works its stunts' chances out by hand meanwhile (`stunt_chance` in `patrols.charmrpg`).

Also to consider:
* **Ranges, not only one chance**: the least and most a roll can give. A chance is already given as a range where it is not worked out exactly, e.g. "between 60% and 65%" (see Dice and their chances in docs/API.md), but labels do not use it
* **An analysis of each dice pool** shipped with the content, for pools too large to count. A pool which can be counted is counted once and kept by its pool and faces

Counting is built, in `charming_rpg_engine::chances`, with `charming-rpg dice`, exactly and within limits, ranges where explosions go beyond them (see The dice pool builder in MVP44.md). Labels do not use it yet: they need the chance of the roll's condition, which reads its total, worked out where the label is.

**Risk**: low. Counting is built; labels would read it, and no game result changes.

## What a fifth edition game slice showed

A slice of the fifth edition game core rules was written and played after MVP 21, to check the size estimate in docs/REVIEW_LANGUAGE.md (see Measured there): four classes to 3rd level, 21 spells, the Conditions, items, monsters and some of the game's referee book, 5,839 lines. It is a fifth edition game, in a game system published apart, which the Docker image leaves out, and it is moving to SRD 5.2.1 (see PLAN.md there). Everything below was met while writing, playing or moving it, most costly first.

* **An ability does not say how it was gained**, e.g. a spell on two class lists, which casts with the ability of the class it came through. `learn` has a `source`, which might carry it. **Risk**: low
* **A scenario's character cannot say where an ability came from**: an entity's `abilities` are names, so none has a `source`. A character written by hand cannot have Magic Initiate's spell always prepared besides those it prepares, as SRD 5.2.1 has it (`from_feat` in a fifth edition game's `functions.charmrpg`); one written as its `choices`, as a fifth edition scenario's party is, can. A source beside a name, as a step which learns has one, would say it for one written by hand. **Risk**: low
* **An enum's default must be one of its values**, so it cannot be `null` where a value does not apply. A monster's natural weapon has no mastery, so a fifth edition game's `MASTERY` has a value `"None"`, which the page shows. **Risk**: low
* **A class's level cannot be read by its class.** Each class's level is an attribute of the character (see Advancement in docs/engine/characters.md), so whatever asks for a class's level chooses between them by its key: `class_level` in `levels.charmrpg`, the line of levels on the sheet, `PREPARED_MAX`, and twelve lines of `FIGHTER_LEVEL = self.FIGHTER_LEVEL + (this.class.KEY == "fighter" ? 1 : 0)`, one for each class, in the `finish` of `advance`. A progression already declares which attribute is its class's level (`level = self.location.FIGHTER_LEVEL`), so a built-in which reads it, and a `finish` which can raise `this.class`'s level, need no new concept. **Risk**: low
* Also met: interrupting before a step, which a held action cannot do (see Held actions in docs/dsl/rolls.md)

What fitted with no compromise: levelling up as GM commands, map triggers for traps, `create` for a conjured weapon, `point` and `area` inputs, `sustain` for concentration, reactions on a roll, group Initiative, and a rank worked out in place of sorting (Sleep, lowest Life first).

## What a fifth edition game's class features showed

Playing a fifth edition game's class and subclass features by the rules, about half of SRD 5.2.1's by count (see Stage 6 in a game system published apart), found four things the language could not say, each built since: **a choice as a reaction is taken** (MVP 31, A choice in a reaction in docs/engine/rolls.md), **changing an action as it is taken** (MVP 43, Action modifiers in docs/dsl/actions.md), **order within a tick** (MVP 41, The roll's moment in docs/engine/rolls.md), and **movement as an effect** (MVP 42, `away_from(e, from, steps)` and `route_away(e, from, steps)` in docs/dsl/maps.md, with what is left in Movement: what is left). What is left are the features still played by a stand-in:

* **Chosen before the attack, not as it hits**: Open Hand Technique and Cunning Strike, as they are not reactions; and Twinned Spell is still the GM's
* **Free actions which action modifiers could now play**: Sacred Weapon ("when you take the Attack action") is a free action, and Cunning Strike's die forgone before the roll is a flag Sneak Attack reads (see Action modifiers: what is left)
* **A condition already there as an immunity comes** ends at the next Pass, as `until` does, not at once, as a GM's edit runs no Pass by design (see An edit sets nothing off in docs/engine/gm.md)

**Risk**: low. A fifth edition game's content, over reactions and action modifiers which exist.

## Asks in docs/dsl/asks.md: the GM's answer, withdrawing, and a time limit

The user, 2026-12-02. DSL.md's Asks says what an ask is and how content writes one, and points to ENGINE.md and PAGE.md for how it is put and answered, but says nothing of what a GM can do with one a player does not answer. A reader of the language, writing an ask, should know it from DSL.md, as it bears on how the ask is written:
* **The GM answers for the player**, choosing the inputs: the answer is the character's, with its rolls, modifiers and reactions, recorded as the GM's for the player (Asks in ENGINE.md, and Answer for them on the GM's screen in PAGE.md). So an `input`'s options should make sense to the GM choosing for someone else, and its first option is what a secret ask, and an entity nobody plays, takes
* **The GM withdraws it**: closed, `AskWithdrawn` on the Timeline, "(The GM no longer asks Bob.)" in the Log; with `together`, one withdrawn is left out of `answers` and of the count, and `together` runs once the rest are answered or withdrawn. So `together` must read sense from fewer answers than were asked, even none (`length(answers) == 0`)
* **A time limit, not built**: ENGINE.md's Not built names timeouts and standing answers for open asks, as Suspension in docs/features/evaluation.md gives Prompts. When built, the ask may say what happens when time runs out, e.g. `timeout = "withdraw"` or `"first"` (the first option of each input, as the rules answer), and the GM may set the time for the world or as they ask; until then, an unanswered ask waits until the GM answers or withdraws it, and play goes on meanwhile

Wanted: a short paragraph in DSL.md's Asks with the first two, and the third as a "Not built:" line, linking to ENGINE.md; `charming-rpg check` could warn of a `together` which divides by `length(answers)` with nothing guarding none.

**Risk**: low for the document; the time limit is medium, as it is a new way for an ask to close, on the Timeline and in replays.

## Prompts with options

A choice in a Prompt, as inputs on a reaction, moved to A choice in a reaction in docs/engine/rolls.md, with a fifth edition game's Divine Smite, Divine Strike and Primal Strike using it. Left here, as each could be such an input but is not yet:

* a graded-move game's "choose 2 from this list", and a clocks-and-position game's cost, written as content
* Spending symbols after a symbol-dice game roll (see Custom Dice and Pool Results in docs/features/dice.md)
* `keep = "choice"` on a `reroll`
* A sustain's `when_full = "choose"`, which asks about each use in turn because a Prompt has only two answers (see Statuses in docs/engine/statuses.md)
* A reaction's inputs reading each other, asked one after another (see A choice in a reaction in docs/engine/rolls.md)

**Risk**: low, now that a Prompt can carry a choice.

## A name, suggested

Asked for by the user on 2026-12-05: a way to a name generator, "if there is a good one". Wanted where a name is asked: **Suggest a name** in the character maker, in Rename, and as the GM makes a creature or a villager on the fly, "Ogre 2" becoming "Grukk".

* **The content's own first**: a game system or scenario declares tables of names, by species or culture, as random tables (see Random tables in docs/dsl/tables.md), which the GM can roll on from the Dice tab, with the world's own seeded generator, so a suggestion is the same on replay and the engine knows no game. Suggest a name is a button by a name's field rolling the table for the species or culture it names, which tables of names in a fifth edition game, and a way to say which table is a creature's, would need. A group adds its own lists as a house rule
* **An app outside, if a good one is found**: the well-known generators are sites with no API and unclear terms, and asking one sends what the GM is doing to another service. One with an open API and an open licence for its lists could be a source the operator turns on, its lists' licence kept as for any content (see Importing from a homebrew layout tool). To look for before deciding

**Risk**: low. Content's tables and a button on the page; a service outside is the operator's choice.

## What a fourth pass over the code found

A fourth pass, in November 2026, measured the Rust code and the page: clippy's pedantic and nursery lints, a parser's count of each function's length and each branch's, and repeated blocks.

Long functions left, each a match of short arms, measured on 2026-12-09: the checker's `effect` (239 lines), `the_edit` (173) and `apply_edit` (143).

**Risk**: low. It changes how the code is arranged, and nothing a player sees.

## The Encounters tab and the blocks

The user, 2026-12-05: the Encounters tab does not offer the block editor. The encounter builder (see The encounter builder in MVP44.md) makes and changes an encounter by its form, its catalogue and its map, but has no way to the encounter's block: a GM who wants what the form does not say, a creature's `when`, a rule of the encounter's own, a trigger's condition, finds it only by going to the Files tab and finding the block there. The Endings tab has **Open in the blocks**, and only for an ending its form cannot make.

An encounter already opens on its own block in the tab, with the builder a click away and the triggers which start it beside it (see Blocks first, the builder a click away, in MVP44.md). What is left:
* **One written by hand which the form cannot make**, such as one with a creature's `when`, opens in the builder with what it can change, says what it cannot, and offers Open in the blocks, as an ending does, rather than being changed by the form and losing what it does not know
* **Back again**: from the encounter's block, **Open in the builder**, so the two are a click apart either way

The larger step, the builder and the blocks as one view of an encounter beside its map, is Combining maps and the encounter blocks in one view, above.

**Risk**: low. The page alone, as the Endings tab does it.

## Maps from other tools

Asked for by a play-tester on 2026-11-28: "It would be cool to be able to pull in generated maps, like the ones from Watabou" (https://watabou.itch.io/cave-generator). The GM reviews found the same of other tables: GMs praise Universal VTT files for bringing walls and lights with the map, and Charming's walls are drawn by hand (see docs/REVIEW_GM.md, and docs/REVIEW_GM_NEEDS.md).

What Watabou's generators give, as their pages said on 2026-11-28: the Cave and Glade generator a picture alone, and its author has said there is no JSON or Universal VTT export yet; the One Page Dungeon a picture, SVG and a JSON whose form is not documented. Their maps may be used "as you like: copy, modify, include in your commercial rpg adventures etc. Attribution is appreciated, but not required". The cave's hexes have no fixed size in pixels: it "depends on the map".

What it needs, in two parts:
* **A picture under the grid**, for any generator: a map's layer can have a picture now (`image` on a `layer`, and the Layers tool), but nothing fits it to the grid, so a picture whose cells are some number of pixels lines up only by luck. The GM sets how many cells it spans, or marks two corners of a cell on it, and its offset, kept as exact numbers; then draws the walls over it, or paints them with the Land tool's fill (see Tools for the GM in docs/page/maps.md). A credit line kept with the picture, as the generator's author asks, beside its licence (see Assets in a world in docs/server/api-server.md)
* **A Universal VTT file** (`.dd2vtt`, `.uvtt`), from the tools which write one: its picture, its grid's size in pixels, its walls, doors and lights, read by the server into a `map` block, as Exporting a map writes one (see Exporting a map in docs/engine/maps.md). Its points are JSON numbers, so each is read as an exact decimal with its rounding said (see Stable maths in AGENTS.md). The engine has no doors, so each door becomes one of the game's, chosen by its label as the recipe A door… chooses it; a light becomes the game's light, where it has one
* Watabou's own JSON is not worth reading until it is documented: it may change without a word

**Risk**: low. A layer's fit is two fields and the Layers tool; a file read into a `map` block is the server's, with the language as it is.

## Monster attacks' riders: what is left

A fifth edition game plays the riders SRD 5.2.1 gives a monster's attack by the hit (see Stage 6 in a game system published apart). Sixteen played riders say more than the hit plays. They are marked `RIDER_PARTLY` in `monster_attacks.csv`, so the hit says "The GM applies the rest.". Grouped by what each needs:
* **Suffocating**, which a fifth edition game has not yet: the darkmantle and the animated rug
* **Moving with its victim**: the darkmantle, attached, moving with the one it holds
* **An attack after the charge**: the allosaurus's Bite, said after its Claws' charge, not offered
* **Death as a fifth edition game has it, said**: the gibbering mouther's absorbing, and the mummy's and mummy lord's dust
* **A creature made or changed by the rider**: a shadow rising from a Humanoid it slays, and the five were-creatures' victims becoming their kind
* **Limits on the target**: the ice devil's "move or act, not both", the tarrasque's no teleporting, and the giant crocodile's and tyrannosaurus's Tail not reaching the one they hold

Beside them, the fire elemental's and magmin's Burning is played on a creature, but setting a flammable object alight is words, as a fifth edition game's attacks are at creatures and objects are not targets.

**Risk**: low. Each adds rows, columns, statuses or a kind of its own.

## Immunity: what is left

A status can refuse to start, by its target's `immune_to`, another status's `refuses` or its own `require` (see Immunity in docs/dsl/statuses.md). Left out:

* **Explain of a status which is not there** saying the last time it was refused, and why
* **What a `require` read**, recorded with `StatusRefused`, as an action's reads are, so a refusal can be explained from the Timeline alone. Its reason is recorded
* **The engine adding immunity to labels**, e.g. "Poison Spray (Skeleton is immune)". Content can, with `immune_to(e, s)`
* **The GM's list of statuses** marking one its target would refuse, with why, before the GM chooses it

**Risk**: low. Each reads what a refusal already works out.

## Action modifiers: what is left

Found building MVP 43 (see Action modifiers in docs/dsl/actions.md):
* **A held action, a reaction or a command with modifiers**. A held action is held as written
* **The TTY**, which lists only plain actions; and what the seat commands, which is not listed with modifiers
* **Explain saying what a modifier changed**, e.g. "Range 120 → 240 (Distant Spell)". The Timeline has `with`, from which the settings can be worked out again
* **A modifier's effects after the action's**, or reading its rolls and calls, e.g. Empowered Spell, which is a reaction's work, as Seeking Spell is
* **A fifth edition game's other uses**: Sacred Weapon on the Attack action, Cunning Strike, and Battle Master manoeuvres; Extended and Twinned Spell, which still spend their points and leave the rest to the GM, and Subtle Spell, which stops a Counterspell and leaves the rest
* **More than 20,000 changed actions** in a game: they are made when first asked for, and past that a set of modifiers changes nothing. A game with many groups of modifiers needs them made as they are asked for
* **Costs counted up**: a cost takes away, so a fifth edition game's Sorcery Points spent are an effect, and `when` asks that they are there. A cost which adds would say it in one place

**Risk**: low. Each adds to what modifiers can do.

## Movement: what is left

Found building MVP 42 (see Walking in docs/dsl/maps.md):
* **Pushing what stands behind**, as a line of goblins knocked over together. A game's rule on `trigger.stopped` can do it now
* **Moving through another's space as difficult terrain**, and squeezing, which a walk's `cost` can say for now
* **A reaction before a step is taken** (see Reactions on entering a cell)
* **Height**: flying, falling and jumping
* **A move given by a feature on the page**: it is a free action with a route, chosen from the action list, which then asks for the route on the map. A player might expect to drag the token, which takes the ordinary move

**Risk**: low. Each adds to what a walk can do.

## Own dice: what is left

A player's seat rolls its own dice, and the GM can accept each throw (see Own dice in docs/engine/randomness.md). Left out:

* **The GM's own dice**, for rolls of what no seat plays, such as monsters. Most GMs roll behind a screen; one who uses real dice can set a result by an edit. A setting for the GM, as a seat has, would do it
* **A player entering dice for another's roll**, such as a friend rolling for an absent player. The GM can roll it by the generator
* **Throws in the TTY of `charming-rpg play`**, which has no Prompts for faces
* **A camera reading the dice**

**Risk**: low. Each chooses whose hands a roll comes from, which `hands` in `game/hands.rs` already does.

## Signing archives

An archive carries a manifest of every file it holds and its SHA-256, so a file changed on the way is found (see Archives in docs/server/api-server.md). What it cannot say is who made it: a manifest can be written again with the files it lists. A designer sharing a scenario, and a GM taking one in, want that too.

**Signing, as an option**: a detached signature of the manifest, e.g. `charming-archive.sig`, which covers every file through their hashes. The manifest's format takes it with no change (see Format 1 is settled in Archives in docs/server/api-server.md). To decide:
* **Whose key**: the server's, saying "made by this user on this server"; or the designer's own, which says who made it wherever it goes. SSH signatures (`ssh-keygen -Y sign`) let a designer use a key they have, and one GitHub already lists; Ed25519 alone needs one new dependency
* **Trust**: Import says "signed by …" and whether the key is one the server or the GM trusts; an unsigned or unknown one is allowed, and said so. A signature which does not match is refused
* `charming-rpg verify` checks it, and `charming-rpg pack` makes it

**Risk**: low. It adds a file which nothing else reads, and changes no content or world.

## The text beside the blocks: highlighted, and showing the block under the pointer

In the workshop's Text and blocks view (see docs/STUDY_BLOCK_EDITOR.md), the text is a plain `textarea`: no syntax highlighting, and nothing to say which lines a block is. A designer learning HCL from the blocks cannot see which text a block stands for.

What it needs:
* **The text highlighted**, as the graph's text is, by its reader (`GraphView.highlight` in `graph.js`): comments, text in quotes and what is worked out in it, numbers, keywords, block names and argument names. A `textarea` cannot colour its text, so the highlighted text is drawn in a `pre` exactly behind a `textarea` whose own text is transparent but for its caret and selection, kept in step as it scrolls and as it is typed in; or the editor becomes an element of its own. The overlay keeps the `textarea`, so typing, undo, a screen reader and the page's tests are as now
* **A block under the pointer marks its lines** in the text, from the line and end line each element of the structure already has: a band behind them, scrolled into view if they are off screen, and gone as the pointer leaves. The same when a block or a socket takes the focus from the keyboard, so it is not for the mouse alone
* **And the other way**: the caret in the text marks the innermost block whose lines hold it, as the editor's form and sheet follow each other
* **The Structure view** gains the same from the same marking, as its elements have the same lines

The highlighting must keep up with typing in a fifth edition game's largest files: it is redrawn a moment after typing stops, as the structure is, and only the lines on screen if a whole file is slow.

**Risk**: low. The page alone; the overlay's keeping in line with the `textarea` (fonts, wrapping, scrolling) is the part to test.

## A block's comment in the blocks: edited

Found by the user on 2026-12-05. A comment written above a block in the text shows in the blocks as a yellow note at the block's top, under its title, but it cannot be edited: the note is drawn as plain text (`note` in `blocks.js`), with no way to change, add or take away a comment from the blocks, so a GM working in the blocks alone cannot write one. Wanted: the note edited in place, as a block's long text is, and an Add a note on a block with none; writing it needs an edit of a block's comment from the workshop's module, which keeps comments as `hcl-edit` reads them (see The text and the structure in MVP44.md).

**Risk**: low. The page and the workshop's module; a comment changes nothing a game does.

## A creature's stat block, from its block

In the workshop's blocks (see docs/STUDY_BLOCK_EDITOR.md), an encounter's creature names what it is, `definition.goblin_warrior` or `entity.marsh_kin_1`, but a designer weighing the fight cannot see what that is without leaving for the editor's catalogue or the text: its defences, its attacks, how hard it hits.

What it needs: on each creature's block, a way to see its stat block, in a window beside the blocks, or as a card under the pointer, closed by Escape:
* **Made from a definition**: the sheet the game draws it by, as the editor's preview shows one of a kind, the same for a monster, an NPC or a character, as the game decides (`GET /api/v1/designs/{id}/kinds/{kind}/entries/{key}/card` and `.../sheet`, see The editor in MVP44.md), with Explain on each value
* **One of the scenario's entities**: its sheet as it will be when the encounter starts, worked out by the server from the design, as a preview is; this needs a route for an entity of the design, beside the one for an entry of a kind
* **Several of one**: the stat block once, with how many come (see A creature of several, and points, as blocks)
* **From the keyboard**: the creature's block taking the focus opens it with a key, e.g. Enter on its ⓘ, and a screen reader is told what opened
* The encounter builder's cards (see The encounter builder in MVP44.md) show the same, so the two are one piece of the page

**Risk**: low. The page, and one route for an entity's sheet, which works out what the preview already does for a definition.

## What an entity holds, moved by hand, and across files

The workshop's blocks draw an entity inside the block of the entity it is in (see Every kind of block in docs/STUDY_BLOCK_EDITOR.md), e.g. Brannoc's block holding his class and sword, and it is moved only by changing the `location` in its block. Still to do:
* **Moved by moving it**: an entity dragged, or moved by the keyboard, into another's block, or onto a `holder` there, sets its `location` and `holder`; moved out to the canvas, takes them away, through the module's structure edits
* **Across files**: one whose holder is in another file of the design, as a fifth edition scenario's would be if its party were split, is drawn where it is written, with a mark saying whose it is, as it is now only where its holder is not drawn
* **A slot to add one**: a holder's block offering "+ thing (name)" under each of its `holder`s, made in its file with `location` and `holder` written, e.g. a potion put straight into Brannoc's pack

**Risk**: low. The page alone; the structure edits to move one exist.

## Which types an entity's `type` offers in the blocks

In the workshop's blocks, the `type` socket of an entity offers every entity type the game has (`entity_types` in Blocks in docs/API.md, `listOf` in `blocks.js`), so a goblin in a fifth edition scenario, a monster, is offered `place`, `weapon`, `class`, `species`, `mastery` and the rest: types no monster could sensibly become, and some, a map's or a sheet's, which no entity of a scenario is written as at all. Which ones it should offer is not settled.

To decide:
* **All of them, as now**: the language lets an entity be of any type, and a designer changing a monster into a place may mean it; the list is long but never wrong
* **Its own sort first**: the types of its sort (see the sort rule, `types_of` in `api/designs.rs`: the sheet it is drawn by, or the players' characters' type) at the top, e.g. for a goblin `monster`, `character` and `npc`, then the rest under "Other types", so nothing is taken away
* **Only the types a scenario may make**: those the game lets a scenario add (see Forms derived from the game system in MVP44.md), leaving out a game's own, e.g. a map's or a class's, which content makes from a definition, not by `type`
* **By the chain of types**: the types on the entity's type's chain (`extends`) and those beside it, e.g. for `monster`, what `creature` extends to; a game with flat types gets the whole list

Whichever is chosen: what is written is kept, even if it is not offered; a type not offered can still be typed, and the check says if it is not one; and the same rule serves the encounter builder and the forms, so a monster is offered the same types everywhere. The page decides nothing of a game: the order comes from the type declarations, not from names like "monster".

**`+ choices` on any entity** (a play-tester, 2026-11-28): a door's block offers "+ Choices", which no door can have. The language's `entity` shape offers its `choices` child on every entity (`crates/charming-rpg-dsl/src/shapes/scenario.rs`), as shapes know no game, while `charming-rpg check` refuses `choices` on an entity with a `type` other than what the game's `choice_process` creates, or with a `definition`, and in a game with no `choice_process` (see Characters made by choices in docs/dsl/scenarios.md). So it is offered where it can only be an error. The blocks could offer it only on an entity with neither, in a game with a choice process, from what the blocks are given, as the `type` socket's list is; and as the Party makes `choices` with the character maker, the block could say so and send the GM there, rather than offering empty steps to fill by hand

**Risk**: low. The page, and perhaps a field in what the blocks are given, once the behaviour is chosen.

## Names in the blocks without `entity.` and `definition.`

In the workshop's blocks a socket shows a name as the language writes it, `entity.marsh_kin_1` or `definition.goblin_warrior`, though the block around it already says which it is: "creature (entity.marsh_kin_1) moved there", "made from (definition.goblin_warrior)". The prefix is the language's, to tell one kind of name from another where an expression could be either; in a socket which takes only one kind, it is noise, and makes the socket wider than it needs.

Worth weighing, for each socket which takes one kind of name (`Value::Entity`, `Definition`, `EntityType`, `Status`, `Ending`, `Event` and the like):
* **Shown without it**: the socket shows `marsh_kin_1`, and writes `entity.marsh_kin_1` back, so the text is as the language and the designer would write it; its pick list is of bare names
* **Kept where it is not one name**: an expression, e.g. `trigger.target` or `entity.marsh_kin_1.location`, is shown as written, as the prefix is part of it, so only a socket whose whole value is the prefix and one name drops it
* **The text as it was written**: where content writes a bare name the language takes, e.g. `type = place`, the socket writes it back bare; one written with its prefix keeps it, so a change in the blocks never rewrites what was not changed
* **No cost to learning the language**: the Text and blocks view shows the text beside the blocks, prefix and all, so a designer learning HCL from the blocks still sees how each name is written; the socket's title can say it too, e.g. "Written `definition.goblin_warrior`"

**Risk**: low. The page alone.

## A creature of several, and points, as blocks

In the workshop's blocks (see docs/STUDY_BLOCK_EDITOR.md), a creature whose `at` is a list makes one at each point (see The `encounter` block in MVP44.md), but its block reads as one: "behind creature made from (definition.goblin_warrior) at ([point(0, 2), point(0, 6)])". That two goblin warriors come in is said only by the list, in the language's own words, `point(...)` and `[ ]`.

What it needs:
* **How many, said**: a creature of several says so in its sentence, e.g. "2 × behind, made from goblin_warrior", with the count from its points, and a mark on the block, such as a stack of cards behind it, so several are seen at a glance. The count and the points are one: adding a point adds one, taking one out takes one, and a creature with one point, or none, reads as one
* **Points as points**: each point a small socket of its own, `(0, 2)`, with its two numbers, not `point(0, 2)` written out; a list of them as those sockets side by side, each with its ×, and a + to add another, not `[` and `]`. What is written stays the language's (`point(0, 2)`, a list in `[ ]`), as every socket writes the text
* **Points on the map**: a point's socket can be picked on the place's map, as the encounter builder places them (see The encounter builder in MVP44.md), with the map shown small beside the block, its creatures' points marked
* **Said by the shape**: `at` takes a point or a list of them, which a shape cannot yet say; a value `points` beside `point` lets the blocks draw it so, and the check of an expression's type (see 3 in the study) says when what is written is not one
* An expression which works points out, e.g. `[for i in range(3): point(i, 0)]`, is shown as written, as any expression the blocks cannot draw is

This goes with points relative to an encounter's origin (see A prepared encounter placed anywhere, its creatures relative to it), which shows the same points as offsets.

**Risk**: low. The page alone, but for the value `points` in the shapes, which changes nothing the loader takes.

## Blocks ragged on the right

The user, 2027-01-01: in the workshop's blocks, a block inside another which is narrower than it leaves a ragged right-hand side. A block's labels and sockets line up on the left (see **A block's fields are in two columns** in docs/page/module.md), but each block is as wide as its own words (`width: fit-content` on `.blk`), and those in a parent's mouth are set at its left (`align-items: flex-start` on `.blk-mouth`, both in `style/17-blocks.css`), so each ends at a different place, with the canvas showing between it and its parent's edge.

What it needs:
* **One right edge in a block**: the blocks in a mouth as wide as the mouth, so they end together, a little inside their parent's edge, at every depth
* **The parent's width as now**: as wide as its widest line or block, and no wider than the canvas. Blocks at the top of the canvas keep their own widths, unless seen side by side they look ragged too
* **What is not a block keeps its width**: the slots and buttons at the foot of a mouth (+ let, the choice of an effect), and a socket, which is as wide as what it holds

**Risk**: low. The stylesheet alone, most likely; a narrow canvas, a folded block and one held by an entity are to be looked at, with a test that the blocks in a mouth end at one edge.

## A character's attributes in the blocks: numbers aligned, sections nested, lists drawn

In the workshop's blocks, an entity's attributes are one line each, in the order written, each socket where its label ends: Brannoc's block is eighteen lines of "Base Strength STR_BASE (16)", "Strength increase STR_BG (1)", "Saving throws SAVES (["STR", "CON"])", whose numbers wander left and right with the length of each label, and whose lists are the language's own text.

What it needs:
* **Numbers in a column**: the labels in one column and the values in the next, numbers right-aligned in sockets of one width, so a character's scores read down as a sheet's do; text and lists keep their own widths. Only how the free attributes of an entity, a definition and the like are laid out
* **Sections as nested blocks**: the attributes grouped by the `section` their entity type gives them (a fifth edition game's ability scores are in "Abilities"), each section a block stacked in the entity's mouth, as an encounter's creatures and what it holds are, titled by the section and folded to one line, e.g. "Abilities: STR 16, DEX 13, CON 15, INT 10, WIS 13, CHA 12"; those with no section stay in the entity's own block. The order is the entity type's, not the text's, but each stays where it is written: only the drawing groups them, and a new one is written at the end of its block. An attribute in no section of its type, e.g. a fifth edition game's `STR_BG`, could follow the section of the attribute it reads into, but only where the type says so; the page guesses nothing of a game
* **Lists drawn as lists**: a list such as `SKILLS` or `SAVES` drawn as a row of chips, one to each value, each with its ×, and a + with the choices the type declares where it does (e.g. a skill's names), as the lists of the scenario's block are (see Lists in the blocks: what is left); a long list wraps, and folds to its count, "Skills: 6"
* **What cannot be drawn so**: a value worked out by an expression is shown as written, as now

**Risk**: low. The page alone; an attribute's `section` and label are in what the blocks are given (`types` in Blocks in docs/API.md), or are a field added to it.

## Walls named

Asked for by the user, 2026-12-05: a wall should have an optional name. A map's `wall` block has no label and no `label` attribute (see Maps in docs/dsl/maps.md), so the blocks fold them as "Walls (2)" and say each only by where it goes, "6, 0 to 6, 3"; a GM with a dozen walls cannot tell which is the gatehouse's, a rule or trigger cannot point at one, and Explain says a sight line is blocked by "a wall".

What it needs:
* **An optional `label`** on `wall`, e.g. `label = "The gatehouse wall"`, in DSL.md, the loader and the shapes (the three agree, see Changing the language in docs/DEVELOPERS.md), and `charming-rpg check` saying where one is not text
* **Said by it**: the blocks' fold of walls names them by it, as regions are, "Walls (3): The gatehouse wall, 6, 5 to 6, 8, …", where they have one, and by where they go where they do not; the map tools and the GM's map say it on pointing
* **Named where they are met**: Explain and the Timeline say "blocked by The gatehouse wall", not "a wall", where it has one
* **Perhaps an id**: a wall named as a block is, `wall "gatehouse" { … }`, so a door, a rule or a later chapter could name one, is a larger change, for when something needs to; a label alone needs no id

**Risk**: low. An optional attribute, read by the page and Explain; nothing that has none changes.

## Designing house rules from New design

Asked for by the user, 2026-12-05, and corrected the same day: the trouble is not a house-rules design being asked for `player` or `players`, but that New design does not let a GM set out to design a layer: it starts from a scenario. Today its Start from list (`workshop.js`, the New design form) is "A blank scenario", chosen first, then "A copy of" each scenario of the game system, and last "House rules for the game", so a GM who wants house rules is offered a scenario, and finds the layer, if at all, at the bottom of a list of scenarios.

What it needs:
* **A choice of what to make, before where to start from**: a scenario, or house rules for the game (a Content Layer, see House rules in the workshop in PAGE.md), each said in a line, e.g. "House rules: changes to the game, for any of its worlds to play under", and only then, for a scenario, a blank one or a copy
* **Reached from where a GM thinks of house rules**: the world's House rules dialog, which says where to make some, opening New design with house rules chosen
* **Nothing asked of a layer which is a scenario's**: no party, no maps, no encounters, from the first screen to its test world, which takes its party from the scenario it is tried on (see Content Layers in docs/dsl/content-layers.md)

**Risk**: low. The page alone; a layer's design is made and played already.

## The Places and maps tab uses the workshop's width

Reported by the user, 2026-12-06: the workshop's Places and maps tab leaves about half its width empty. Each place with a map is a grid of its words and its map's picture, capped at `max-width: 48rem`, the picture at most 20rem (`.pl-places > li.pl-pictured` in `crates/charming-rpg-server/web/style/14-workshop.css`), so the picture stays near its words; at a laptop's width or wider, everything sits in the left half, and the map, the part a GM most wants to see, is small.

What it needs:
* **The width used**: the picture grows with the room there is, e.g. a column of `minmax(12rem, 1fr)` and no cap on the row, or the places in two columns on a wide screen, so a GM sees more of each map without opening it; on a narrow screen it stays under its words, as now
* **Its words kept readable**: the place's words held to a line length a GM reads easily, the room left over going to the picture, not to longer lines
* **Checked by eye** at a laptop's width and on a large monitor, as GMs use several, with one place, several, and a place with no map, which has no picture to grow; and a page test that a place's picture is wider than its words' column on a wide screen

**Risk**: low. The page's stylesheet alone.

## Hiding the help card says how to have it back

Asked for by the user, 2026-12-05: hiding help the first time should show a toast saying how to get it back. Today **Hide this** on the first screen's help card, New to Charming? (`helpCard` in `crates/charming-rpg-server/web/library.js`, see Guides in docs/page/module.md), hides it in this browser for good, and moves the focus to Help beside Sign out, which shows it again; nothing says so, so a GM who hid it by mistake, or wants a guide later, has to find Help for themselves.

What it needs:
* **A toast the first time it is hidden**, in this browser, e.g. "Help hidden. Help, beside Sign out, shows it again.", gone by itself after a few seconds or on a click, and read out (a `status` region), as the focus moving to Help says nothing to a screen reader of why
* **Only the first time**: kept in `localStorage` beside the card's own `charming.helpCard`, so hiding it again after Help brought it back does not say so again
* **One toast for the page**: the first screen has none today, where the workshop has its own (see the workshop's shell in PAGE.md); one shared, at the same place, for this and what comes after, rather than one made for it alone
* **Tested** on the page: hidden, the toast says where Help is; hidden again, it does not

**Risk**: low. The page alone.

## The cookbook among the guides

Asked for by the user, 2026-12-05. The cookbook is served as `help/cookbook` (see Guides in docs/page/module.md). Left:
* **Its examples kept true**: each recipe's code checked, as the documents' links to content are (`scripts/check-anchors.py`), so a guide served to designers does not drift from the language
* **Reached from the workshop** beyond the guide's later steps, e.g. the Editor's help pointing to a recipe for what is being written

**Risk**: low. The page's guides alone; the work is in making a document written for the repository read well on the page.

## The Endings tab on its blocks

Asked for by the user, 2026-12-05: the Endings tab should show the block editor by default, as the Encounters tab now does (see Blocks first, the builder a click away, in MVP44.md).

An ending already opens on its block, with the form a click away (see Endings in the workshop in docs/page/gm-screen.md). What is left:
* **What the form gives the blocks lack**: the rewards as the game's procedures by their labels with a field for each value, Likely when as rows of choices, and Write it from the rewards; in the blocks a reward is a `rule` effect and `likely` an expression, so until the blocks have the like (see A visual expression editor), the form is where a GM who does not know the language makes them, and the blocks could say so beside them

**Risk**: low. The page alone, as the Encounters tab does it; the one question is whether a GM finds the form first more useful for endings, whose rewards and Likely when the blocks show as text.

## A map's areas in the blocks: folded

Asked for by the user, 2026-12-02. In the workshop's Blocks view of a map, every `ground` and `terrain` block is drawn in full, though most hold nothing but where they are: `cells`, a list of `point(...)` and `rect(...)`, or an `area`, such as `circle(point(22, 29), 20)`. A fifth edition scenario's fen has eight, one of them, `dug_earth`, 22 points over several lines, and the temple and the undercroft have eight more between them; they are what the GM painted with the Land tool, read and changed on the map, not in the blocks, and they push what the GM writes by hand, its regions, doors and triggers, far down the view.

What it needs:
Grounds, terrain, regions, walls and the triggers which are ways on are folded by kind, `cells` are said by how many and picked on the map, and a wall's `points` are said and picked too (see Grounds and terrain folded, Cells in the blocks and Walls in the blocks in MVP44.md). Left:
* **Where, said and not written out**: an `area` read as how much and where, "a circle of 20 feet round (22, 29)", not as written; the cells of the block the GM is in marked on the file's picture of its map, beside the blocks (see Blocks and maps: pointing at a block marks its place on the map). A measured map's wall points are typed
* **The same in the text**: the Text and blocks view (see The text beside the blocks) may fold the same lines, as an editor folds a region

**Risk**: low. The page alone.

## The graph's side panel, wider or narrower

The graph on the first screen (`graph.js`) is the drawing beside a panel of the block chosen, its text and what it leads to (`.graph-body` in `style/13-graph.css`), at widths the page sets. A long block's text, or a large graph, wants more room for one than the other, and the GM cannot give it.

What it needs: a handle between the drawing and the panel, dragged to change how wide each is, and by the keyboard (the arrow keys while it has the focus, as a slider, `role="separator"` with its value), kept for the next time as the page's own (in local storage, as a window's layout is kept, see Where a layout is kept in docs/page/gm-screen.md), with a double click setting it back. On a phone, where the panel is below the drawing, none is needed.

**Risk**: low. The page alone.

## The GM's world list: what is left

The world list says what it is for, is one line for each thing with the chosen one's `line` under it, has **Lines** to show them all, and groups what a thing holds by its slot or container, then its kind of ability (see The GM's table on the page in docs/page/gm-screen.md). Left:


* **Ticking and choosing, said and alike**: found by the user in November 2026. In The world, a thing has a tick box, which selects it for Commands, Ask and Bring into turns, and its name, which chooses it and opens it in Chosen; a party card has its name and **Open sheet**, which both choose it; the tracker's names choose it and stay on Turns; and a token on the map chooses it to hand. The same act has three looks and two words, and ticking one is not choosing it, nor choosing it ticking it, with nothing on the page to say so. Wanted: one word and one look for opening something in Chosen, as Open sheet does, wherever it is listed, its name then a plain label; a tick box which says what it is for, "Select for commands", and the bar above saying how many are ticked and what can be done with them, as it does once one is. The purpose line already says both, and each name and tick box says what it does on pointing; what is left is the one look for opening wherever a thing is listed

**Risk**: low. The page, and a mark on holders in the language.

## The party's cards: Initiative, by the game

Found by the user in November 2026. Each card on the Party tab is the game's own, its `card` form in the `party` place, as a sheet is (see Forms in docs/dsl/sheets.md), so what it shows is the game's to say. A fifth edition game's (`sheet.charmrpg`, the character's `card`) has hit points, AC, failed death saves while down, statuses and the GM's Check and Save. Wanted, in a fifth edition game's card: **Initiative**, the bonus out of a fight, and in one the total its slot rolled and its place in the order, e.g. "Initiative 17, 2nd", for a game whose turns are rolled. The bonus is a fifth edition game's own value; the rolled total and place are the turn order's, which a form reads in the `turns` place (`place.initiative`), but not in `party`, so a card needs them offered there too, as a value a form may read of its subject wherever it is shown, while an Encounter runs.

**Risk**: low. A fifth edition game's content, and what the `party` place offers a form.

## A prepared encounter in full, on the Turns tab

Found by the user in November 2026: the Turns tab lists each prepared encounter by its label, place, creatures counted together, when it starts, its notes and Start (see Prepared encounters on the page in docs/page/gm-screen.md), but a GM preparing to run one cannot see it whole there: its read-aloud only shows in the Start dialog, its treasure only once started, and nothing shows each creature's stat block, where each stands, or how hard it is. Wanted: **Details**, beside Start, opening a pane, or a fold under it, with the whole encounter as the scenario writes it: its read-aloud and notes, each creature by its line and a way to its stat block, where each stands (with the cells shown on the map), what starts it, how hard it is against the party (as the Start dialog works it out, with nothing made) and its treasure, marked for the GM as not yet found.

**Risk**: low. The page, from `GET .../encounters` and `.../encounters/current?prepared=`, which give all of it already but each creature's stat block, which the encounter builder reads.

## Text functions in the language

Asked for by the user in November 2026: the expression language has few functions on text: `lower`, `upper`, `to_number` and `join` (see Functions in docs/dsl/procedures.md), and none to look inside text, cut it or test it. Content works round them, or cannot say what it means:

* A fifth edition game's monster `summary` names the stat block a creature was made from where its name is another, "Snarl" over "Goblin warrior · Small fey", but cannot tell "Goblin warrior 2" from a new name, so a numbered goblin repeats its stat block's name. `starts_with(subject.name, subject.definition.name)` would say it
* A fifth edition game's monster descriptions begin with the SRD's type line, "Small Fey (Goblinoid), Chaotic Neutral", which could give a creature's tag if text could be cut at a comma
* A summary joined from parts which may be empty needs a test of each, as `compact` drops `null` and not `""`

Wanted, each exact and the same everywhere (see Stable maths in AGENTS.md), `null` staying `null` as `lower` does: `length(text)`, `contains(text, part)` (as for lists), `starts_with` and `ends_with`, `split(text, separator)` giving a list, `trim`, `replace(text, from, to)`, `substring(text, start, length)` by characters, not bytes, and `capitalize`; and `compact` dropping empty text too, or `blank(text)`. No regular expressions, whose behaviour differs between libraries. Each is declared once, in DSL.md, the evaluator, the module and `charming-rpg check`'s types, with a test.

**Risk**: low. Functions added to the language, changing nothing which exists, but `compact` if it is changed.

## Colour preferences on the page

A future feature, asked for by the user in November 2026. The page follows the browser's light or dark (`prefers-color-scheme`), with its colours as tokens on `:root` in `style/00-colours-and-controls.css`, and a game's sheet has its theme (see Themes in docs/dsl/sheets.md); nobody can choose. Wanted: **Colours**, in the title bar's menu or the first screen, choosing light, dark, or as the browser says; a high-contrast set; and a palette for tokens and sides which does not lean on red against green, for players who cannot tell them apart. A choice is the viewer's own, kept for their account in the users' store where they are signed in, and in `localStorage` where not, and changes nothing anyone else sees, nor a game's sheet theme, which keeps its own colours inside the sheet.

**The blocks' palette** (the user, 2026-12-05): each kind of block in the workshop's blocks has its own colour (the `k-…` classes in `style/13-graph.css` and `style/17-blocks.css`), the same for everyone. Wanted: each colour chosen by the viewer, or one of a few sets, the page's own, one safe for colour blindness and a quieter one, kept as the other colour choices are. It meets the blocks keeping their saturated colours in the dark, and One visual language, in The workshop for a GM new to it: what is left.

**Risk**: low. The page's style, and a value more kept for each user.

## The party's cards: what matters most on each

Found by the user in November 2026: the Party tab's cards (see The GM's table on the page in docs/page/gm-screen.md) show each character's `card` form, its bars and AC, but not the statuses on them which change how they play, such as Unconscious, Poisoned, Prone or Concentrating, nor that one is down or dying. A GM running a fight should see those at a glance, on every card, without opening Chosen. A fifth edition game's card form already has a Statuses chip list (`statuses_text`), shown only when there are some, and its failed death saves while down, so for a fifth edition game the first thing is to check what it shows in a fight, and to sort the conditions first. For a game whose card has none, wanted: the statuses on a character which its game marks `condition` (see Statuses in docs/dsl/statuses.md), as the status picker already sorts them, shown as chips on its card under the game's form, those it keeps up too, e.g. "Concentrating: Bless", and the card marked when its `token`'s `down` holds, as the map draws a token which is down; with the rest of its statuses a count, "3 more", opening Chosen. A game whose card form shows statuses already would show them twice, so the card says what its form leaves out, or a game says in its `card` that it shows them.

**Risk**: low. The page, from statuses the API gives with each entity, and maybe a field more on a form.

## Notes on the GM's map: what is left

A note is not clipped by its layer's cells of sight, as its mark is not; it is drawn where the server sends it, above the walls and doors and clear of tokens (see Drawing the map in docs/page/maps.md).

* **A list of the map's notes** (the user, 2026-11-29): a Notes view, beside Layers, listing every note and mark on the map shown, each by its text and icon, with its layer and whether the players see it, so the GM reads them all at once, not by finding each on the map; choosing one goes to it on the map

**Risk**: low. The map's drawing.

## Help: what is left

The page serves guides (see Guides in docs/page/module.md): what Charming is and its words, for a player, for a GM, and for designing in the workshop, opened from Help on the first screen, in a world and in the workshop. They answer a play-tester who called out the lack of help on 2026-11-28. What is left:

* **Pictures of the page**, as the item asked: each guide's steps shown, taken by the play-test browser (`scripts/playtest/pw.mjs`) from the local stack, kept as WebP in the binary, with a script to take them again, as a change to the page leaves them out of date
* **Help beside what it explains**: a `?` on a tab, a tool or a dialog, opening the guide at its heading, e.g. the Editor tab at `help/workshop#the-editor-and-the-files-tab`
* **The guides kept true by more than their links**: a test which finds each label a guide puts in bold among the page's own words, so a renamed button is found
* **A game's own help**: a game system's rules are its content's to explain (see Prose in docs/dsl/text-templates.md, which its text would need); the guides are for Charming itself, whatever the game
* **Seats in the help, and seats a GM can add** (asked by the user, 2026-11-28: a GM should be able to invite more players to a scenario, and add, replace or remove players along the way). Checked against PAGE.md, SERVER.md and Chapters in docs/engine/worlds.md: what the help says is true of what is built, but it is less than a GM needs to know, and what it describes is less than a GM needs.
  * **The help's words**: `start.md`'s Seat says seats are the scenario's characters, taken with Play and freed by the GM, one person to a seat, which is so: a library character fills a seat and never adds one (see Bringing a library character into a seat in docs/engine/characters.md). The GM's guide, `gm.md`, under Inviting players, says nothing of replacing or removing one: Free on a seat (People), Remove beside a member (Members, for a keeper, "Someone removed needs a new invitation to come back"), and a new invitation and Bring or Play for whoever takes the seat; nor that an invitation beyond the seats gives a member with nothing to play. Wanted: Inviting players says how many can play, the scenario's seats, and a section on changing who plays, each step by the page's own words
  * **What is not built**: a GM cannot add a seat for a fifth player, or take one away, in a world: seats are the scenario's entities, fixed when it loads, and a new chapter's are its scenario's (see What carries over in docs/engine/worlds.md). Wanted: Add a seat in People, a character of the game's (made with the character maker, brought from a library, or of a type the game offers for a party) placed with the party, and Remove a seat, its character kept as one the GM plays, taken off the map, or sent back to its library; each recorded on the Timeline, and the engine's seats, turns and visibility reading the world's seats, not only the scenario's. A scenario may say how many it is for, and the page warn beyond it
* **The guides have no search** (found by the user, 2026-11-28): six guides and the cookbook, the language's alone about 4,000 lines of DSL.md, and nothing finds a word in them but the browser's own Find, which searches one guide, the one open. Wanted: a search box on every guide, and in Help on the first screen, which finds a word or a phrase in all of them and lists where, by guide and heading, with the words around it and a link to the heading. The server serves the guides already (`help.rs`), so it can index them as it makes them, as headings and the text under each, and answer a query; or the page can, once it has fetched them. The terms of the language, `effect`, `ask`, a built-in's name, are worth finding as written, code and all
* **The guides are a narrow column with space either side** (found by the user, 2026-11-28): every guide but the language's is `.help-guide`, at most 44rem (704px) and centred (`style/21-help.css`), so at 1440 or 2560 pixels wide most of the screen is empty either side. Only the language's has its Contents down the side and its text up to 64rem (`.help-with-contents`). 44rem is a comfortable line to read, so wider text alone is not the fix: the other guides' sections down the side as the language's are, beside their text, would fill the space with something of use, and their tables and pictures (see Pictures of the page) could take the width the text does not
* **More guides in the links bar than on the help card** (found by the user, 2026-12-19): the bar at the top of every guide lists all the guides its reader may open, and New to Charming?, the card on the first screen, fewer: for a GM twelve against eight, without How a World Runs, The page, Running Charming and the glossary; for a player nine against two. The card gives no sign there are more. Leaving the GM's four off was on purpose, as more lines would push New design out of sight on a GM's first screen (see Guides in docs/page/module.md), so the fix is not simply to add them. Nor do the two name a guide alike: "Designing a scenario" on the card is "Designing a scenario in the workshop" in the bar, and "The cookbook" is "Charming Cookbook". Wanted: the card saying there are more, e.g. a last line, "All the guides", which opens the list; and one name for each guide in both. To decide: whether a player's bar should list the seven guides for those who run or write games, which their card leaves out. The card's list is written by hand in `helpCard` (`library.js`), and the bar's is made from `GUIDES` (`help.rs`), so nothing holds them together; `help.spec.js` pins the bar's
* **A features guide** (asked for by the user, 2026-11-29): Help has what Charming is and its words, and a guide for each of a player, a GM, the workshop and the language, but nothing says, in one place, everything Charming does, so a GM choosing it, or wondering whether it can do something, reads every guide to find out. Wanted: a features guide among the guides, `help/features`, a tour of what Charming offers, by area (playing, the GM's screen, maps, making characters, the workshop, house rules, the GM page, pictures and sounds, Discord), each a few lines with a link to the guide and heading which explains it. Made from FEATURES.md as the language's guide is made from DSL.md, so it never falls behind, it would need FEATURES.md's design notes and what is not built yet left out, which a reader of Help should not be offered; or written for Help, held to FEATURES.md by a test which finds each of its areas there
* **A tooltip on everything a user can choose** (asked for by the user, 2026-12-06): every button, tab, link, tool, toggle, option of a list or a picker, token on the map and row which does something when chosen should say, as the pointer rests on it or as it takes focus, what it does, e.g. "Open the turns in a window of its own" for ↗, and why it cannot be chosen now where it is greyed. Today some do and many do not: the page sets `title` in some 120 places across some 240 buttons it makes, with icons such as ↗, ×, ⋯ and the map's tools among those with none, and a disabled button never says why. Wanted:
  * **One way to give it**, in `vdom.js`'s `hbutton` and the page's other makers of controls, so a control made without one is found: a page test which walks each screen (first screen, GM, player, workshop, maker) and lists every control with no name and no tooltip, failing on any new one
  * **Not `title` alone**: a `title` shows only to a mouse, late, and is read unevenly by screen readers; the page's own tooltip, shown on hover and on keyboard focus, with its words as the control's accessible description (`aria-describedby`), and on a touch screen on a long press
  * **Words in the page's voice**, short, saying what happens, not repeating the label; a game's own controls (actions, options) take their words from the content, e.g. an action's `description`, where it has one

**Risk**: low. The guides and the page.

## Intro packs for game systems and scenarios

Found by the user in November 2026. The guides above are for Charming itself; a game's own rules are its content's to explain, and today content can say only a sentence or two, a game system's or scenario's `description`, for a player choosing one. A player new to a fifth edition game, or a GM about to run a fifth edition scenario, has nowhere on the page to learn the few things that matter before they start: how a roll works here, what a turn is, what the sheet's numbers mean; and, for the GM, what the scenario is about, who matters in it, what it is building to and how it can end. Wanted: an intro pack for each game system and each scenario, a few short pages of the key points, written by the content's author and read on the page. It needs:
* **Two readers**: a player's pack and a GM's pack. A game system's player pack says what the game is, a roll, a turn and the sheet; its GM pack adds what the GM decides and the rules which come up most, e.g. a fifth edition game's Surprise and its conditions. A scenario's player pack is its premise and what the characters know, with no spoilers; its GM pack is the situation, its people and places, its encounters and endings, and what to read out first. The GM's pack is never sent to a player, as GM notes are not (see Visibility in docs/engine/visibility.md)
* **A declared form**: a block in the content, e.g. `intro "player" { page "Rolling" { text = "..." } }`, its pages in order, each with a title and prose, not an entity carrying text by convention (see Language limits 7 in docs/dsl/language-rules.md), held to it by `charming-rpg check`, with its shape for the workshop's blocks. Its text may name definitions by template, e.g. `${definition.STRENGTH.label}`, so a pack says what the sheet says, and a pack in a scenario may say only what its game system's does not
* **Marks and pictures**: a pack is prose, so it can use Prose's marks (see Prose in docs/dsl/text-templates.md: paragraphs, emphasis, lists), and a picture from the content's or the GM's library (see Assets in a world in docs/server/api-server.md), e.g. a sheet with its parts named
* **Where it is read**: Make a character's game card and New world's scenario, as **What is this game?** and **About this scenario**; a player's first look at a world they have joined, opened once, with Later; the GM's screen, by a Help link beside the scenario's name; and from the sheet, to the player's pack's page on it. Each kept to open again
* **Layers and chapters**: a Content Layer may add a page, "What these house rules change", read with the game's (see Content Layers in docs/dsl/content-layers.md); a chapter's pack may begin with what went before, read from the ending reached (see Endings in docs/dsl/scenarios.md)
* **The workshop**: a design's packs written in a tab of their own, a page at a time, with a preview as a player and as the GM would see it; the guide's last step reminds a GM whose design has none
* **The rulebook**: much of a game system's player pack is what a rulebook generates from the definitions (see Rulebook Rendering in docs/features/rulebook.md), e.g. a turn's actions or a roll's dice. A pack might place generated parts among its own words, so it cannot disagree with the rules; to decide whether a pack is the first chapter of a rulebook, or apart from it
* **Written**: packs for the content there is, Uugh!, Dicey, Lanterns, Kinetic Campus, Vigil, Whiskers, Duel, a fifth edition game, a fifth edition scenario and a fifth edition scenario, which is most of the cost; docs/TUTORIAL.md and docs/SCENARIO_DESIGN.md saying how to write one
* **In the API**, read by role, so a client draws a pack as the page does; and a page test which opens each, as a player and as the GM, and finds no GM page in the player's

**Risk**: low. A new block, which adds and changes nothing that exists; the packs written are the cost.

## A GM's favourite game system

A GM who runs one game system, say a fifth edition game, chooses it again on every form which asks: New world, New design, Upload a design, and A scenario's graph, each with its Game system list in the server's order. On a server with several game systems, that is a choice made over and over, and a wrong one is easily made.

What it needs:
* **A favourite**, set by the GM, by a star beside a game system wherever one is chosen, or on the first screen: kept for that user, in the users' store, as a GM's other own things are (their library, and saved dice pools, see Decision 13 in MVP44.md), off any world and its Timeline
* **Chosen first**: each list of game systems starts at the favourite, chosen already, with the rest after it; the scenarios offered with it, e.g. Start from and Scenario, are its own
* **Several, perhaps**: favourites, in the order the GM stars them, for a GM who runs two games, with the first chosen
* **A server's default**, for a user with none: the one game system a server has, if it has one, as now
* In the API, as a user's own setting, read and set by them alone (see Who you are in docs/API.md); a client which does not know it chooses as now

**Risk**: low. A user's own setting, and the page's lists; nothing of a world or the game.

## Removing a design from the first screen

Each design in the first screen's Workshop panel has Remove beside Open, asking as Remove design does, its test worlds offered with it (see Test worlds and publishing in docs/page/gm-screen.md). Perhaps several could be removed at once, ticked, for a GM with many (see The Workshop's designs on the first screen: loading, and many of them).

Asked for again by the user in November 2026: **check that nobody is playing it first**. A design's test worlds are worlds like any other, which players may have joined, and removing the design forgets which worlds were made from it (`design_worlds` goes with it) while the worlds play on. Wanted: before Remove, the worlds made from the design listed, each with who is in it besides the GM, "test-crypt-2: Ann and Bob are playing"; a design with none, or only the GM's own, removed after the one question; one with players in a world made from it either refused until those worlds end, or asked about plainly, "Ann and Bob are playing test-crypt-2, made from a fifth edition scenario. Remove the design and keep the world, or end the world too?". The server knows both: a design's worlds (`design_worlds`) and each world's members.

* **The worlds list keeps removed test worlds** (the user, 2026-12-09): removing a design with its test worlds, Remove its test worlds too ticked, leaves those worlds in the first screen's list of worlds until the page is reloaded. On the first screen, `remove` in `workshop.js` reads again only the Workshop panel's designs (`this.load()`), not the worlds list beside it; from inside a design, Remove design goes back to the first screen, which may also show the list as it was. Wanted: the worlds list read again once a design is removed, either way, with a page test that its test worlds are gone without a reload

**Risk**: low. The page, and a design's worlds with their members in an answer of the API.

## The Workshop's designs on the first screen: loading, and many of them

On the first screen, the Workshop panel lists the GM's designs (`panel` in `workshop.js`), most recently changed first, with Find a design once there are six or more (see The first screen in docs/page/playing.md). Every design is a line of its own, so a GM with thirty designs has a panel thirty lines long, under the worlds.

What it needs:
* **Slow or failed loading**: after a few seconds, "Still loading designs…"; and a failure said as one, with Try again, not as a line of the list
* **Many designs**: the first five shown, then "Show all 30 designs"
* **Grouped, if it helps**: by game system, for a GM making designs on several
* **Your worlds** has the same faults, a list of every world as a line, and is worth the same treatment

**Risk**: low. The page alone.

## The players' windows

A player's page is panels now, each opened in a window of its own as the GM's are, and the sheet in one (see A player's windows in docs/page/playing.md). What is left:
* **Kept**: a player's windows are not kept, as the GM's are with Keep my windows. The layout's store takes the GM's panel names, so it needs a player's too
* **Aimed across windows**: an action asking for a point is aimed on the map of the window it is taken in, so one taken from the sheet's window, with the map in another, says there is no map. The model links windows, so it could hand the aiming to the window with the map

**Risk**: low. Each is the page, and the layout's checks.

## Asking several players for a roll from their cards

The GM asks for a roll by ticking entities in the world list and choosing Ask..., or from one character's `card` in the party panel, whose `ask` entries ask that character alone (see Sheets in docs/dsl/sheets.md). Asking the whole party for a Perception check from the party panel means going back to the world list.

What it needs: selecting cards in the party panel, and asking the selection at once, as Ask... does:
* **A quick key**: a key to select a card, e.g. Shift- or Ctrl-click to add one, and one to select every card in the panel
* **A drag selector**: a box dragged round cards selects them, as the Select many tool's box does round tokens on a map (see Tools for the GM in docs/page/maps.md); both could share one way of selecting
* The selection is the page's own, as the world list's is, and Ask... and Commands... read either

**Risk**: low. It is the page alone: asks already run on a selection.

## The spotlight in a scene without turns

Found by a check of what a GM needs (see docs/REVIEW_GM_NEEDS.md). In a clocks-and-position game and graded-move games there is no turn order: the conversation passes the spotlight, and the GM keeps it fair. Charming has turns only in an Encounter. Who has acted in this scene could be counted by content, from the Timeline's actions since the scene began, and shown in each character's line in the party panel (see The GM's table on the page in docs/page/gm-screen.md). It needs a scene to count from, which may be no more than the GM saying one has begun.

**Risk**: low. Possibly content alone, with a GM command to begin a scene.

## GM moves offered after a miss

Found by a check of what a GM needs (see docs/REVIEW_GM_NEEDS.md). In a graded-move game a roll which misses gives the GM a move: separate them, take something, show a coming danger. The game's moves are commands, and the page lists all the GM's commands alike. A command could say which grades of an outcome suggest it (see Outcomes in docs/dsl/rolls.md), so the page offers those first after such a roll, beside what the rules did.

**Risk**: low. It adds a hint to commands, and changes no result.

## One limit on the work of a tick

A tick has a budget of steps, charged by size so it bounds memory too, and what is shown (views, sheets, Explain, previews and the log) has one too (see The budget of steps in docs/engine/ticks.md). What is left:

* **Keep procedures total.** Each new feature keeps to Language limits 1 to 4 in docs/dsl/language-rules.md, as a status's rule calling a procedure does: the checker follows the procedure, and does not trust it (see Rules of a status in docs/dsl/statuses.md)
* **A worst cost at load time.** The call graph has no cycles, so the checker can work out each procedure's worst cost: its effects, plus each call's cost. A `for` needs a largest list length, which nothing gives yet. `charming-rpg check` then warns of a procedure whose worst case is over the budget, before anyone plays it, e.g. 20 procedures each calling the next twice, which make 2²⁰ calls
* **A budget each game system or world sets**, as docs/features/evaluation.md asks, once a game needs more than 1,000,000 steps
* **Showing the budget used**, on the Timeline or the page, for a tick which was not halted

**Risk**: low. Each adds a warning or a setting to the budget there is.

## Kinetic Campus: what is left

Found building it (see Decks and making entities in docs/engine/decks.md). The first two are content, and the last needs the engine or the server:
* **A second bully joining a battle**, as `FOE` holds one
* **A rival played by the rules**, or by a GM, for someone alone in a two-seat scenario
* **A semester with an automatic GM**: a chapter starts with a person, so someone presses the button four times, and an empty seat in a game with turns and an automatic GM stops it
* **The pairs kept by hand**: `FOE` on a runner and `OPPONENT` on a patrol, `CAUGHT_BY` and `FLED_FROM`, as statuses with a source, as `QUARRY` is now the `chased` status (see Step 11 in MVP36.md), so ending one ends both sides

**Risk**: low. Content, but for an empty seat stopping a game with turns and an automatic GM, which is the engine's.

## Shrinking the creation module

The browser's engine is two modules, `creation.wasm` and `maps.wasm` (see Module budget in docs/page/module.md), so playing on a map fetches none of making a character. What is left is `creation.wasm`'s own size, most of it reading a game definition: serde's readers of `charming_rpg_dsl::model` are about 28% of its code (463 KB of 1.66 MB, about 91 KB gzipped, by `scripts/module-sizes.sh`, when the module was 1.66 MB; it is 1.41 MB now, see It is sent with brotli in PAGE.md, so they want measuring again), the largest those of sheets, effects, entities and creation. The module skips what the server cuts for it, field by field (see What the module leaves out in docs/page/module.md); each further cut needs its own `cfg`, so this is work in pieces, measured each time.

**Risk**: low. It changes what the module reads, and no game result: the server's answer is the one which counts.

## What Inputs left out

Found building them (see Several inputs in docs/dsl/actions.md):
* **Free numbers and free text**, and values the GM supplies. A list of numbers serves where the range is small
* **Sharing a total among the chosen**, e.g. Preserve Life's healing, each at most half a creature's maximum. `repeat` shares in whole units
* **On the page**, a map's input before one chosen from a list, and holding an action with wanted inputs. The API does both
* **Rules on actions**, `on = action.hit` (see Rules and watchers in docs/dsl/rules.md). An event the action emits serves today
* **The page keeping a half-made choice** of inputs through a reload

**Risk**: low. Each adds to what inputs can do.

## Lists, containers and messages

Left open as the language was first written:
* **`add_value` and `remove_value`**: effects which change one value of a list attribute without writing the whole list, e.g. a cave-in removing an exit, or an item gaining a "wet" tag. They are named so as `remove` takes an entity out of the world. Until then `set` does it with the list functions: `value = concat(self.TAGS, ["wet"])` adds one, and `value = [for e in self.EXITS : e if e != cave]` takes one away
* **`all_contents(e)`**: everything inside `e`, nested containers too, for totals such as carried load. `contents(e)` gives only what is directly inside, and a selector's `depth` is not built (see Selectors in docs/dsl/selectors.md)
* **Messages after an effect**: an action's `message` is written to the Event Log before its effects run, so the log reads "Uugh throw Stone at Rabbit. Rabbit LIF 2 -> -1. Rabbit is Bonked!". A message written after a particular effect would need a way to place it

**Risk**: low. Each adds to what is there.

## The map's parts, loaded alone

`map.js` is split into 27 parts (`mapstate.js` holding the state they share, and `mapdraw.js`, `mapinput.js` and the rest), but they import each other in cycles, e.g. `mapinput.js` and `map.js`, so no part can be loaded or tested without the whole map. Passing in what each calls of another, rather than importing it, would let each be tested alone.

**Risk**: low. It changes how the page is arranged, and nothing a player sees.

## An area's range reading the spell

Found moving each spell's numbers onto the spell in a fifth edition game (November 2026). An input's `area` and `point` work out their `range` and `shape` with only `self`, the point chosen and, for an area, the inputs chosen before it (`judge_area` and `judge_point` in `previews.rs`, used by routes and by the page's previews), not the action's `source` or `setting`, though `charming-rpg check` lets them read `source`: a fifth edition game's Shatter, cast with its area given, was refused, "`source` is not available here". So an area spell's range is in its pattern's row, `spell_save_areas.csv`, as well as on the spell, and a test in a test of its own repository holds the two the same. Wanted: the area's and point's expressions worked out with the action's scope, `source` and `setting` among it, wherever they are judged, in the engine and the module; then the row's column goes. Or, if that is not wanted, `charming-rpg check` refusing what the engine cannot give there, and DSL.md saying what an area's `range` may read.

**Risk**: low. It adds to a scope; previews and routes are given what the action already has.

## Sheets: what is left

Found building sheets (see Sheets in docs/dsl/sheets.md). The module's size is in Shrinking the creation module:

* **What is in the way, by cell**: an option's blockers still name labels. Cells keep what they read, so a blocker could name the attributes its `require` reads, and mark each cell which reads them
* **`detail` on a choose step**: the sheet of the option pointed at. An option is a definition, not yet an entity; making one for the draft's world to show is the work
* **Previews of commands left to chance**: a command which rolls or shuffles is not previewed, as the copy would tell what the world's dice will say. Showing its dice, "+1d6", in place of the result needs the engine to work a roll out as dice, not a number
* **The figure while buying**: what a choice would put on the figure is drawn as any other change of value, not on the figure itself
* **Paths of entities**: an entry of a list is `e<id>` in its path, which differs between worlds. A preview names each as the one alike it before (see The sheet in character creation in docs/engine/sheets.md); elsewhere, an entity with a key could use it
* **Alike items as one row, with a count**: found by the user in November 2026. A fifth edition game's inventory lists each item in the pack as a row, so a kit's eight javelins are eight rows of "Javelin, 2 lb", where "Javelin ×8, 16 lb" would do. A `list` is entities one to a row (see Sheets in docs/dsl/sheets.md), and content cannot fold them, as a `repeat` of rows can (a fifth edition game's Attacks show "Javelin ×8" by a function over the weapons carried). Worth trying: a `list`'s `stack`, the expression which makes two entries alike, e.g. `stack = each.name`, its rows folded to the first, its label with "×N", and a column which says it sums, such as weight, summed, else the first's; open on pointing or a click, to act on one of them, as dropping or giving one javelin needs. It is a field more in the language: DSL.md, the loader, the shapes and `charming-rpg check`
* **Compact which changes nothing**: found by the user in November 2026. A fifth edition game's inventory has a Compact button by Carried, from the group's `compact = true`, which seems to do nothing. Compact hides only an entry's picture and its description's row (`sheet.js`, `.sheet-group.compact`), and Carried's lists have a Weight column, so draw no description row, and their items have no picture: there is nothing for it to hide. Wanted: the button shown only where compact would change something, or compact made to mean one line an entry whatever the list holds (DSL.md says "one line an entry"), e.g. its columns but the first folded into the name's line, and alike items stacked (see Alike items as one row, with a count); and `charming-rpg check` warning of a `compact` group with nothing to compact, where it can tell
* **A cell of several numbers explained as one**: found by the user in November 2026. A fifth edition game's attack line, "Javelin +5 to hit, 1d6+3 piercing", is one cell, text made by `attack_line` from `attack_bonus` and `damage_text`, so Explain lists everything it read together, Strength, proficiency and the weapon's own, with nothing to say which goes to the hit and which to the damage. Wanted: each part explained by itself, "+5 to hit: Strength +3, proficient +2" and "1d6+3: the javelin's 1d6, Strength +3". Either the content splits the line into cells, a row with a value for each part (a `stat` with `small`, or two columns), or a cell's text names its parts, e.g. Explain following each `${...}` of a template as a term of its own, labelled by the function it calls; the second serves any game whose lines join numbers
* **A feature's short description beside its name**: asked for by the user, 2026-12-07. On a fifth edition game's sheet, Features, each name under Divine order, Traits and Feats (and the other `abilities` lists there: features, a primal order, the rest features and species traits) wants a short description after it, e.g. "**Protector**: Martial weapons and Heavy armor", so a player sees what each does without opening it. Today an `abilities` cell gives each ability's whole `description`, the SRD's text, and the page folds it under the name (`abilities` in `sheet.js`), as it is a paragraph or more. Wanted: a short line on each definition, written by content beside its `description` (most likely the same plain line as Plain words first, in Making a character: what plays of a fifth edition game showed), which the `abilities` cell sends and the page shows after the name, the whole text still opening from it; with no short line, as now. A fifth edition game then writes one for each of its features, orders, traits and feats, each checked against its SRD 5.2.1 text
* **Layouts beyond the fixed set**, e.g. a symbol-dice game skills pyramid. A `grid` layout serves until a second game wants one
* **A `repeat` over a fixed list of names expanded at load time**, as `for_each` is on `attribute` blocks, so each cell names its attribute and needs no function such as `mod_of`, once a second system wants it
* **A theme editor**, and themes a user sends to the server

**Risk**: low. Each adds to what is built.

## Edits: what is left

Found building edits of a finished character (see How an edit is worked out in docs/engine/characters.md):
* **Previews by the world's rules**: the module loads the newest version of a game system, so an edit in a world on an older version previews by other rules than it is worked out by. The module could be given the world's version for an edit
* **The player seeing a request sent back on the Timeline**: it is for the GM alone, as an entry cannot be shown to one player
* **Values checked by their type in the library**, as a GM edit checks them in a world
* **Editing in the TTY and `charming-rpg remote`**: the API is enough to build it
* **The GM editing a player's draft or edit**, or overriding the rules in one, rather than sending it back or making GM edits after applying it

**Risk**: low. Each adds to editing as it is.

## Making a character: what is left

Found building choice processes (see Creation in docs/engine/characters.md):
* **A `when` reading a later step** is not reported. A step's `when` sees only the steps before it, so such a `when` is quietly never true
* **A step which can never be finished**: `charming-rpg check` cannot tell
* **Help in play, and in the TTY**: `short` and `help` are shown only while making a character
* **What the tests leave out**: a keyboard test makes the start of a character at phone width, not a whole one; coming back on another browser is tested through the same server-held draft, in one browser; and the module has not been measured with the rules of a large game
* **`this.option` passed to a function**: it is checked as the type the step chooses from, but a parameter it is passed to may not be, so a mistake there is found in play. Check whether parameter types (see Functions in docs/dsl/procedures.md) now cover it
* **One gear step**: three gear steps feel long for three purchases. A `choose` step could take one list, with a limit for each group ("one weapon, one armour"). Not decided

Left of a design's party made with the character maker (see For a design in docs/page/making-a-character.md):
* **Take out of the party**: a character is taken out of `players`, and removed or kept as an NPC, in the text; the Party could do it, asking which
* **Choices made by another version** of the game system are neither refused nor warned of; only what no longer holds is refused. `charming-rpg check` could note the version they were made by
* **A seat with no class**, such as a fifth edition scenario's Novice, made by the choice process in play, cannot be made in the Party (see What building a fifth edition scenario with the Party found).

**Risk**: low. Each adds a check, a test or a place help is shown.

## Example characters for each game system

Asked for by the user in November 2026. Making a character goes through every step of a game's choice process (see Creation in docs/engine/characters.md), which a newcomer at their first session, or a player who wants to try a game before learning it, may not want. Wanted: **ready-made characters**, a few for each game system, e.g. for a fifth edition game a fighter, a wizard, a cleric and a rogue at 1st level, offered beside **New character** as "Start from an example", and in a world beside claiming a seat. One taken is copied into the player's library, as theirs, to play as it is or change, and never shared with whoever else takes the same one.

Each is declared in the game's content, not built by hand: a block of its own, e.g. `example "brannoc"`, with its name, a line saying what it is like to play ("Sturdy, simple, hits hard: a good first character"), and the choices its choice process makes, as a design's party records `choices` (see For a design in docs/page/making-a-character.md), so it is made by the same rules as any character, levels up the same way, and `charming-rpg check` makes each one and reports any the game's steps no longer accept, with the step. A scenario's own party, such as a fifth edition scenario's, could be offered the same way.

**Risk**: low. A block in the language (DSL.md, the loader and the shapes, as AGENTS.md asks), examples in each game system's content, and a choice on the page.

## Statuses: what is left

Found building statuses, and Overlays before them (see Statuses in docs/engine/statuses.md):
* **A status's params when the GM starts it**: Start asks who a status is from and how long it lasts, not what its `param`s are, so each is its `default`, or nothing: a Bless the GM starts is of no spell level, and Dispel Magic does not end it. Asking needs a label on a status's `param`, and the edit to carry them
* **`self.hand` in an `on_start`** for a slot the status closes reads as empty there, and `charming-rpg check` does not warn of it
* **Tests of chapters and taking back**: the page's tests do not cover the warnings in the chapter and take-back previews, and the server's take-back has no test of its own beyond the engine's
* **The GM's screen** lists statuses for the chosen entity only, not every instance on each entity in an Encounter, and does not show everyone sustaining anything in one place. Content can show statuses in a sheet's `line` in the tracker
* **No status above every status**: a selector finds the instances of one status, not of all
* **A `cap` on roll modifiers**: a `stacking` with a `cap` holds bonuses, not roll modifiers' additions
* **A negative `cap` is refused only in play**: `cap = -1` passes `charming-rpg check` (`load/statuses.rs` checks only that the stacking is `combine = "sum"`), and halts the tick when it is worked out, "a `cap` is 0 or more, and this one is -1" (`eval/mod.rs`), as Stacking in docs/dsl/statuses.md now says. Found by a review of the documents against the code, 2026-12-13. To look into before changing it: whether a number written out should be refused as the game loads, as other limits are, while one worked out stays a halt; whether halting is right in play, or a negative should count as 0 with a warning on the Timeline, so a fight does not stop on a stacking's mistake; and whether other numbers with a least value (`max`, `scale`, `at_least`, a `count`) have the same gap between what `charming-rpg check` refuses and what halts
* **A source named in a description**: a status's `description` is plain text, so a source's name written into it is shown to anyone who sees the status, even one who cannot see the source

**Risk**: low. Each adds to what is built.

## Origins: what is left

Found building origins, which say what act something was done for (see Origins in docs/engine/timeline.md):
* **Choosing which origin an effect carries.** Rule 4 says a status's effects carry the act which woke it if that is by its target or what holds it, otherwise what made it. A game may find a case it is wrong for, e.g. an act by the target which the status's maker should be credited with. A rule can read both, `trigger.origin` and `instance.origin`, but its effects carry the one rule 4 says, and saying the other would need a word on the effect
* **A recharge** rolled on an event has the origin of what woke it, as an ability keeps no origin of what gave it
* **A status a zone gives** runs its `on_start` before it has the zone's origin, so `on_start` reads the origin its causes lead to
* **Origins on the page**: the GM reads one only in the Timeline's text, and in what a rule read of it. The GM's screen does not say what started a status, e.g. who poisoned someone, and no player sees one
* **Stored state grows**: every instance, scheduled event and made thing keeps an origin. It is a few numbers, but a world file holds many instances

**Risk**: low. Each adds to what is built.

## Swap and possession: what is left

Found building swap and possession (see Swap and possession in docs/engine/seats.md):
* **Telling a player who has their character**: a player sees a swap only by what their page shows. No message says who has their character
* **The TTY plays only the first seat**, so if that seat plays nothing, the TTY has nothing to offer, and `swap_bonk` has no transcript test
* **The GM's Start on the page has no `play`**: a GM swaps or possesses only through `/edit` with `play` and `end_play`, as statuses could once be started only there

**Risk**: low. A message, and the TTY.

## Grades on the page

The page shows no roll records of its own (see Graded outcomes in docs/engine/rolls.md). Players read the Event Log and the GM the Timeline, whose text gives a roll's grade, extras and margin, but no label of a grade or extra is shown, and the API's record of a roll has `grade` as `{"outcome", "grade"}`, without its label. Labels are declared in content, waiting for a page which shows rolls: "Partial success" beside the dice, with the extras.

**Risk**: low. It adds labels to the API and draws what is declared.

## A description for each of a map's features

Asked for by the user on 2026-12-12: a door, and the map's other features, should carry a description where they have none, what the GM reads out or a player is told as they come to it ("A slab of black basalt, carved with eels"), beside the short name a feature has now.
* **Doors**: a door of a fifth edition game's is an entity, which may have a `description` as any entity may, but the Doors tool asks only for its name and the game's values (`mapdoors.js`), so a door drawn on the page has none; and where the map shows a door's description, if it does, is to check
* **Regions, zones and a map's triggers** have a `label` and no description (`RegionDef`, `ZoneDef` and the map trigger's `label` in the DSL's model), so the workshop cannot say what a place or a trap looks like before it is found, except in the scenario's prose
* **What it needs**: `description` on a `region`, a zone and a map's `trigger`, in DSL.md, the loader and the shapes, as an entity's is; a field for it in the Doors tool, Add a trigger and the Areas tool; and where it is shown, to the GM always and to a player only once the feature is seen, as a hidden region is

**Risk**: low. An optional text field in the language, and where the page shows it.

## Keys for locked doors: what is left

Asked for by the user on 2026-11-28: a door of a fifth edition game's names its keys, items, any number, as its `UNLOCKED_BY`, and a key may be named by any number of doors, so a scenario may have more than one way through (see Recipes in docs/dsl/recipes.md, and a fifth edition game's `recipes.charmrpg`). In a fight one object interaction a turn is free and another takes the Utilize action, SRD 5.2.1's Time-Limited Object Interactions. What is left:

* **A key carried by a creature of an encounter**: it is not an entity until the encounter starts, so no recipe can choose it; and the GM's Give an item makes a new item from a definition, not one a door already names. So such a key is carried by one of the scenario's own creatures, or lies on the floor. A way for an encounter's creature to start out carrying an entity the scenario names would answer it
* **An item the design has as the key**, or several: a recipe's question cannot be left unanswered, or answered with a list, so each recipe makes one new key, and more are added to `UNLOCKED_BY` in the Editor or the text
* **Object interactions not counted**: drawing a weapon (Wield), holding and putting away a magic item, and the party's treasure stay free in a fight. SRD 5.2.1 lets one weapon be drawn or stowed as part of each attack of the Attack action, which a fifth edition game's attacks do not; counting Wield as the turn's interaction would be harsher than the SRD until they do. Treasure is shared out of a fight, where nothing is counted
* **The linter** counts a locked door as passable once one of its keys can be reached (Reached, in A scenario linter: complete, and playable end to end), when it is built

**Risk**: low. Content in a game system published apart, and the page for an item drawn on a map.

## Locking a door again, and jamming one shut

Asked for by the user, 2026-12-08. A door of a fifth edition game's is locked again only by one of its keys (`lock_with_key` in `doors.charmrpg`), or by the GM's Lock or unlock command; a door with no key, or one whose lock was picked, stays unlocked for good unless the GM steps in. And nothing jams a door: a door `STUCK` is forced open at its `FORCE_DC`, but only a scenario or the GM makes one so, and a fifth edition game has no Iron Spikes to make it with. Wanted:
* **An unlocked door locked again**, by whoever may: with its key, as now; from the side a lock or bolt is worked by hand, if the door has one, with no key (a door saying which side, as a barrier has two); with thieves' tools, if SRD 5.2.1 allows it (its Thieves' Tools' Utilize names picking a lock, DC 15, to check whether locking one is the same); and by Arcane Lock, which a fifth edition game leaves to the GM now (`cast_arcane_lock`, `spell_gm.csv`), a lock no nonmagical means opens, its caster and those they name passing it
* **A door jammed shut** with an Iron Spike, as SRD 5.2.1's Spikes, Iron says: "As a Utilize action, you can use a blunt object, such as a Light Hammer, to hammer a spike into wood, earth, or a similar material. You can do so to jam a door shut". Iron Spikes added to a fifth edition game's gear (1 GP, 5 lb., a bundle of ten, each hammered in spent), and an action to jam a closed door from beside it with a blunt object held or carried, making it stuck, forced open at a DC to settle against the SRD (it gives none for a spiked door), and the spike pulled out again from the side it was driven in. Which side it was jammed from matters, as a spike holds the door against the other side, not against whoever drove it
* **Said where it is seen**: a door locked or jammed drawn so, as a locked one is now with its padlock, and its card saying how it is held

**Risk**: low. Content in a game system published apart, with a test in its own repository; a door's sides, if a bolt needs them, may want the language's barrier to say which side is which.

## Reactions on entering a cell

`engine.entered` is sent for each step of a walk and a `move` with `at`, within a map (see Maps in docs/engine/maps.md), and rules and triggers hear it, but a reaction cannot be on it. So a creature cannot be asked, as someone steps next to it, whether to strike, other than by a reaction on `engine.moved`.

**Risk**: low. Reactions part way through a walk already stop and rerun its tick.

## Advancement: what is left

Found building advancement (see Advancement in docs/engine/characters.md):
* **A scenario saying the level its characters start at.** A character can be made at a higher level, by Add a level at Review, but a scenario cannot ask for it
* **Going back from an added level** to the steps before it, other than by throwing the draft away
* **The GM starting a level for a character**, rather than its player
* **What the next level gives**: the page could say "5th level: Extra Attack" before a level is started, from the class's declared progression. A level's preview shows the character with it, once started

**Risk**: low. Each adds to advancement as it is.

## Monsters onto the map and into the turns in one step

Found by a review of the GM's side (see What is missing in docs/REVIEW_GM.md, and docs/REVIEW_GM_NEEDS.md). A prepared encounter (see The `encounter` block in MVP44.md) makes its creatures, places them at their points and starts the turns in one step, and a creature added during it joins the turns. An Encounter started without one lists who takes part by their `line`, but places nothing: the GM places each token by hand, and adding a monster is a step for the map and another for the turns. What is left: a monster added to the map and the turn order in one step outside a prepared encounter, and quick monsters and NPCs from a template (see Quick NPC Creation and Templates in docs/features/characters.md).

**Risk**: low. The page and GM edits, over what exists.

## A new world tells its GM what to do first

Asked for by the user, 2026-12-31. A GM who has just made a world is not told that the players must be invited, or what else a new world needs. **Invite a player** is in People, which the GM has to find (see People in docs/page/playing.md). Wanted, one of:

* **The invitation offered first**: a world with no players opens, for its GM, with the way to invite them, so the GM knows to do that before anything else
* **A New world wizard, or a checklist**, of everything a GM has to do in a new world, inviting the players among it

To decide: which of the two. The first is the smaller, and could be the checklist's first line later.

What a checklist might hold, to agree: the players invited, each to a seat; who plays each seat; the world's age line, and its lines and veils (MVP62.md); Discord linked, which is wanted as a step of New world already (Offered where the GM looks, in Deferred at the feature freeze); and the first session started. Each line would open the place where it is done, and tick itself from what the world has, not from what the GM says. It can be put away, and found again.

It has to fit a world which needs no players: a design's test world, one with an automatic GM, a GM playing alone, and a server with no sign-in, which has no invitations.

**Risk**: low. The page alone, as the server has the members, seats and invitations to read.

## Roles in a world: changing them, asking to join, and watching

A role in a world only goes up, from an invitation (see Who is who in a world in docs/server/roles.md). Left out:

* **Changing a member's role**, e.g. handing the GM's screen to someone else, or a GM becoming a player
* **Asking to join**, with the GM approving. The GM sends a code instead
* **Invitations sent, not only shown**: asked for again by the user in November 2026. **Invite a player** shows a code for the keeper to pass on by hand; it should also send it, by email to an address the keeper types, and to a chat the group uses, Discord or any other with a webhook, as MVP38.md posts a world's news to the group's channels. Email needs the server to send mail (an SMTP relay, its address and credentials, as the operator's settings, not a world's), and a message in Charming's words: who invites them, to which world, the code, and where to sign in. A chat message goes to the group's channel by its webhook, so it is for the group, not one person: the code works once, so a channel gets "Ask the GM for your code", or a link to ask to join, rather than the code. The email can carry the group's Discord server invite too, a link the keeper gives once for the world (as MVP38.md keeps a world's channels), so a new player joins the table and its talk in one step; it is Discord's own link, which only lets someone into that server, so it is not secret as the code is. An invitation may be tied to the email it was sent to, so only that account can use it. Links which carry the code are left out, as a code in a URL gets logged
* **Spectators and Co-GMs as roles** (see Role in docs/features/core-concepts.md). Several GMs already work, as equals

**Risk**: low. Each adds to members and invitations, which are the server's alone, and changes no world file.

## Skill improvement from easy tasks

In "Uugh!", a low skill can be trained quickly by repeating an easy task, e.g. throwing stones at a sleeping target from close by, as success uses the modified chance (see The Skill Rule in content/systems/uugh/GAME.md). It rewards practice in sensible conditions, but should be watched once there are more skills and modifiers. If it proves too generous:
* **The skill without modifiers for both parts** of the improvement test: improvement when the roll is at most min(skill, 100 - skill), whatever the task
* **No learning from trivial tasks**: no improvement when the modifier is above a limit, e.g. +20, as in several percentile games
* **Learning from challenge**: a bonus chance of improvement for hard tasks

The Timeline records every roll with every modifier, the chance and the outcome as separate values, so the effect can be measured from real games before choosing (see Game Balance Analysis in docs/features/persistence.md).

**Risk**: low. It is "Uugh!" content, in its `skill_check` procedure.

## What a review of the stores found

A review in November 2026 of the world files (SQLite, through the engine's `Storage`) and the users' store (PostgreSQL), for sanity, accuracy, efficiency and completeness. What is not so, most costly first:

Between the two stores:
* **`take_back` waits on PostgreSQL inside the world's worker** (`offers.rs`), holding up the world's queue while the database is slow. It is there by design, so nothing comes between the world ending the statuses and the library keeping the character, and it is bounded: five seconds for a connection, five for the statement, and ten of silence on the network. A world's other requests wait that long at worst
* **The `members` lock is in the process**, so two servers sharing a database are not held by it. It is left for several servers, which the MVP does not have

The world files:
* **A tick's undo copy is the whole world**, as JSON: a kept world of a fifth edition scenario is 186 KB, 265 µs of the 990 µs a tick takes to store, and differences would have to be rebuilt by every layout upgrade which changes the world (see the worlds kept for undo in ENGINE.md). A stretch of time keeps only its last 20. WAL was measured 30% faster on a disc, and not taken: its `-wal` and `-shm` files beside a world reach copying, removing and opening one, and backups, which rely on one file
* **A world's archive has no members, and is not a backup**: its tokens, members and their seats, invitations, Discord links and library placements stay behind (see Archives in docs/server/api-server.md), so a group moving to another server invites its players again. Backing up is of a whole server (see Backing up in docs/server/stack.md), and nothing makes a backup on a schedule but cron
* **Opening a world reads every Timeline entry once**, about 0.5 s a half million, which reading only the kinds the index needs would shorten; the whole Timeline as JSON, `?after=0`, reads the file, 3.5 to 4 times slower than from memory

The users' store:
* **Members of a world removed by hand are never cleared**, as a world file missing looks the same as a volume not mounted, where clearing would unseat every library character; they are forgotten when a world takes the id. Characters' `edits` are their history, and grow without end

Tests:
* A host running MicroK8s with `#MOREIPS` in `csr.conf.template` makes the page tests' own setup slower, as its `apiserver-kicker` restarts Kubernetes whenever a Docker network comes or goes

**Risk**: low. What is left is speed, tidying, and several servers. Each fix is local to the store or its caller.

## Worlds in PostgreSQL

Worlds are SQLite files; users and their libraries are already in PostgreSQL (see Signing in in docs/server/signing-in.md). A hosted server with many worlds would like them in PostgreSQL too. The hybrid design maps directly onto it: JSONB columns with GIN indexes in place of SQLite's JSON columns, and LISTEN/NOTIFY could tell servers of changes. It would be a second implementation of the storage interface, beside SQLite, which stays for single-player games and tests. Document databases (e.g. CouchDB) are not planned: atomic tick commits and the location tree fit SQL better, unless syncing between devices or offline play becomes important.

A review of the stores in November 2026 (see What a review of the stores found) weighed moving worlds now, and found it not yet worth it:
* **It would not fix what is wrong.** Only the faults between the two stores come from having two; they can be fixed in PostgreSQL alone, by one transaction and putting right what a half-done step left as a world opens. The rest were in how the engine calls its storage, which is fixed: a tick is one transaction, with undo's snapshots in it, and writes only the entities and values it changed (see Role of the Database in docs/engine/worlds.md)
* **How a world is used suits a file**: one writer, its worker; read whole once as it opens; never queried in play
* **SQLite stays anyway**, for `charming-rpg play`, `charming-rpg new` and a server without sign-in, so moving now means two implementations before the interface is right
* **It does not make several servers possible alone**: the worker for each world and the `members` lock are in one process, so a world needs an owner shared between servers first

What would make it ready, each worth doing for itself: the faults between the stores fixed; and pictures and layouts on the `Storage` interface, so the server no longer needs `SqliteStorage` itself. Revisit when many worlds across more than one server is a goal.

**Risk**: low. The engine reaches storage only through its interface, which is kept free of SQLite's own behaviour.

## A character's portrait and pictures

A character's portrait is one picture of the world's (see Assets in a world in docs/server/api-server.md), set by its player or the GM, drawn on its token, in Chosen, on its party card, and at the head of its sheet in a world. Wanted is a folio of more pictures, on an Appearance page of its sheet: how it looks, its clothes, what it carries, places and people from its past. The player adds, orders, captions and removes them; the GM can too.

* **An Appearance page** joins the pages a sheet declares (see Sheets in docs/dsl/sheets.md), with the portrait at its head and the folio below, in a new component, `gallery`, which any game system can use
* **The description moves there.** In the design, the description everyone sees is on the Notes page, in the group with the character's name (see The Notes page in docs/design/CHARACTER_SHEET.md). How a character looks belongs with its pictures, so it moves to Appearance, and Notes keeps the player's notes, the seats and the journal. The design gains a sixth page, `sheet-appearance.svg`
* **Who sees them** is `visible`, as for notes: the portrait is likely public, and a folio picture can be for the player and the GM only
* **The pictures are a character's own**, as its portrait is since batch 45 (see A character's portrait in docs/engine/characters.md), so they go with it into a library, and back out into another world (see Users and their libraries in docs/server/users.md and Library characters in seats in docs/engine/characters.md), not only into the world's assets
* **Uploads follow the rules** in What players send, above: bounded pictures, SVG with no code, and plain captions with a limit

**Risk**: low. It adds a component, a page and a kind of asset, and changes nothing which exists.

## A style for generated pictures, kept with the content

Asked by the user on 2026-11-29: a game system, a scenario and house rules should be able to hold the prompts which keep the pictures made for them in one style, so a monster's portrait, a map, a token and a handout made months apart, by different people, look as if they belong together. Today the prompts live outside the language: each tile set's `art/prompts.json` and Kinetic Campus's card art (see `content/tilesets/README.md`, and `content/systems/Kinetic Campus/art/README.md`), read by `scripts/tile-art.py` alone, so nothing a GM makes in the workshop, and nothing a design carries, knows the game's look.

What it needs:
* **A declared form**, not an attribute by convention (Language limits 7 in docs/dsl/language-rules.md): a `style` block, in a game system, a scenario or a layer, e.g. `style "painted" { prompt = "...", avoid = "...", for = [portrait, map, token, handout, card, ground] }`, with a prompt for each kind of picture where one style does not fit all, held to its form by `charming-rpg check` and declared in the shapes for the workshop's blocks
* **Layered as the content is**: a scenario's style adds to its game system's, or replaces it for a kind, and a layer's patches either, as a layer patches anything else (see Content Layers in docs/dsl/content-layers.md), so a homebrew setting can give a game a new look without copying its rules
* **Prose, not settings**: the words a model is given, a description of the look, colours and what to keep out, and perhaps a reference picture among its assets. Not a model's name, seed or sampler: those are the tool's, and the prompts keep the rule the tile sets keep, naming no artist, set or game
* **Read where pictures are made**: by the art scripts in place of their own files, and later by the page, if it asks a model for a portrait or a handout, which would put the style before the GM's own words and say which style it used
* **Carried with the content**: it is content, so a design's and a scenario's archive carry it as they carry the rest (see Archives in docs/server/api-server.md), and a picture made from it can name the style in its credit
* **Licence**: a style is text the content's licence covers; a picture made from it gets the licence and credit of how it was made, as the tile sets say (see `docs/STUDY_TILESETS.md`)

**Risk**: low. A new block, which nothing reads but the tools that make pictures; it changes no world.

## The GM shows the players a picture: what is left

The GM shows a world's picture to everyone or to some seats (see Assets in a world in docs/server/api-server.md). What is left:

* **A game system's or scenario's own art**, such as a monster's portrait in its definition, shown as a world's picture is (Assets in content, in What MVP 52 left)
* **Ready in time**: a large picture sent before it is shown, so it opens at once for everyone. The page fetches it as it is shown
* **A table display** (see The GM's table on the page in docs/page/gm-screen.md) showing it too: not yet checked

**Risk**: low. The first needs an `asset` block in the language; the rest is the page.

## What players send

A security point, and an important one: content players make (portraits, sheet variants, homebrew, notes and journals) is much of what a system like this is for. What a player writes or uploads is shown to others, so the server holds it to a safe form and a size, and refuses the rest, with a reason a player understands. The page showing text as text is not enough on its own: another client may not, and an export carries what was stored.

A security review in November 2026 found that the checks for content's themes could be got round. What is left of it: the checks are still a list of what to refuse, read with text searches, not a parser, and a theme's stylesheet may still cover the page from inside its scope, e.g. `& { position: fixed; inset: 0; z-index: 2147483647 }`, with a false message. Neither matters while only whoever runs the server writes content; both are why a player's SVG and stylesheet are rebuilt and parsed, never filtered (see The file store in docs/server/api-server.md). A player's own sheet look, when built, needs both (see Held to more than a theme is, on the server).

Left: limits a game system or the operator sets on a note (see Limits set by a game system or the operator).

**Risk**: medium. Notes have one limit for every game, and a game system's own limit, added later, may refuse notes which exist; players' pictures and sounds start with the file store's rules (see The file store in docs/server/api-server.md), which serve them from an origin of their own where the operator gives one.

## Players customising sheets

A game system lays out its sheets (see Sheets in docs/dsl/sheets.md), and a player cannot change them. A player could arrange their own sheet and views: move and fold groups, hide or pin components, reorder pages, and choose among the themes a system offers. A sheet's parts each have a path, so a player's layout is a short list of changes to those paths, kept per user and game system, and applied over the system's sheet. What a player may not see stays hidden whatever the layout, as visibility is worked out first.

A player could also upload their own variant of a sheet's look: a stylesheet and SVG pictures, such as another figure, other shapes for stats, or other colours, over the theme the system names. The variant is held to more than a system's theme, as a player sends it, not an author, and nothing checks it before it is shown:

* **Held to more than a theme is, on the server**: a theme's checks can be got round, so the SVG is rebuilt and the stylesheet read by a CSS parser, as What players send says. The SVG is only a picture (no script, `<foreignObject>`, event attributes or references outside the file), and the stylesheet has no `@import`, no `url()` outside the variant, no way to run code, and nothing which leaves the sheet, such as `position: fixed`. It is scoped under the sheet, as a theme is, so it cannot reach the rest of the page, and the page's security policy holds (see Themes in docs/dsl/sheets.md). Sizes are bounded, as in What players send
* **It cannot break the sheet.** A figure keeps every anchor its slots name, so a slot never loses its place. A variant cannot hide what the system shows, or show what the viewer may not see, as visibility is worked out before drawing. If a variant fails to load, or its checks fail after a game system changes, the sheet falls back to the system's theme, and says so
* **It is seen before it is kept**: the player previews the variant on their own sheet, and can put the system's look back in one click
* **Who sees it**: by default only its player. Whether the GM and other players see it too is the GM's choice, for each world, as a variant is shown to them without their asking

**The paper doll, chosen or drawn by the player** (asked for on 2026-11-26): a theme offers several figures for a sheet's `figure`, e.g. figures of other builds, species or shapes, each with the anchors the slots name, and a player chooses one for their character, kept with it, as a portrait is. A player may also upload a figure of their own, as a constrained SVG, held to less than a variant's pictures are, as it is only a figure:

* **Limited in space and complexity**: a few kilobytes at most, a set `viewBox` the size of the theme's figure, a small number of elements, and of points in its paths, so it draws quickly and stays a figure, not a picture
* **Only shapes**: paths, circles, ellipses, lines, polylines, polygons, rectangles and groups, with a fill, a stroke and its width; no text, images, gradients, filters, `<use>`, styles, script, `<foreignObject>`, event attributes or links, the server rebuilding it from what it allows, as What players send says
* **Every anchor the sheet's slots name**, by `id`, or it is refused, saying which are missing, so no slot loses its place; and it is previewed on the player's own sheet before it is kept, with the theme's figure one click away

**Risk**: low. It adds to the page and the user's settings, and changes no game result; a layout naming a part a new version removed is ignored, and a variant which no longer passes is not used.

## Making a character: what plays of a fifth edition game showed

Five plays of the page, making a fifth edition game character as an experienced player of a fifth edition game, and a sixth and seventh as newcomers to a fifth edition game and Charming, are in the play-test reviews of a fifth edition game. What is left, best value for effort first:

**What a fifth edition game player still misses** (a fifth edition game's content, in a game system published apart):

* **Instruments and tools as items**: a bard's kit's instrument, a monk's kit's tool and a soldier's gaming set are the proficiencies chosen, not items carried, as a fifth edition game's tools are not items.
* **Who the character is**: age and appearance. Only the Notes page holds them now, after the character is made. Alignment is a step. Personality traits, ideals, bonds and flaws were a background's tables in the 2014 rules; SRD 5.2.1 has none
* **Gender and pronouns, not only male or female**: the maker has no step for either, in a fifth edition game or any game in `content/`, and no text the engine or content writes uses "he" or "she" of a character. When one is added, check it is not a choice of male or female alone: free text, or a list with a way to write one's own, as with the name, and the sheet and any text which names the character using what was given, or the name, never a guess. SRD 5.2.1 gives no rule on either, so it is a matter for the page and content, not the engine
* **Breadth**: SRD 5.2.1's 9 species, 12 classes, 4 backgrounds and its spells are there now (see PLAN.md in a fifth edition game). What a fifth edition game player expects beyond them, such as half-elves and half-orcs, is outside the SRD and its licence
* **Encumbrance**: Inventory says what is carried of the most, but nothing stops a character carrying more (see Carrying Capacity in Example layers for a fifth edition game: no encumbrance, no material components)

**Beyond 1st level**: a fifth edition game's levels are an advancement a player goes through (see Advancement in docs/engine/characters.md). Steps which repeat, such as a lifepath, are not built

**The page** (see also docs/REVIEW_SHEET_LAYOUT.md):

* **The sheet while drafting**: an empty figure until a step fills a slot; no header line of hit points and armour class while the character is made, which the sheet's `summary` could carry; ability cards half empty on a phone, which could be packed two a row
* **What is missing is said four ways** when Next cannot be pressed
* **Throwing a draft away** asks on the page in the wizard, and with the browser's `confirm` on the first screen
* **Explain uses the author's words**, where content has not given a label a player knows, e.g. `NATURAL_AC`
* **The library**: unfinished drafts pile up with no age or way to clear them together.
* **Played again**: the page has not been played again since the fifth play's fixes, beside the page's tests. A keyboard test makes the start of a character at phone width, not a whole one (see Making a character: what is left)

Elsewhere in this file: Sheets: what is left (a sheet of the option pointed at, what is in the way marked by cell, the figure while buying), `charming-rpg check` passing arithmetic on what a draft has not given, and Shrinking the creation module.

**Found by the user in November 2026:**
* **A saving throw's breakdown lists what adds nothing.** Explain on a sum, e.g. a fifth edition game's `STR_SAVE`, lists every term the sum read, those adding 0 among them. Wanted, for any game, as Explain is the engine's: a term of a sum which is 0 folded away, "and 3 which add nothing", so what made the number comes first
* **Text laid out to be read, what is left**: (1) the play-test of its Definition of Done: a newcomer making a fifth edition game character reads each species as a card, its size, speed and creature type first and its traits each by name, and opens Breath Weapon's text; reads a spell's card, its casting time, range, components and duration as fields; and a GM gives a Staff of Healing and reads its table of spells and charges as a table (the page's tests cover the pieces on Duel, not a fifth edition game, whose content is not in the image); (2) a `text` part's template values are not escaped as a definition's are, as they pass through the sheet's value cells; (3) a `help` made by a sheet's group or component, a table column's, a budget's or a step's `help`, and a roll outcome's `description`, are not prose yet, and the workshop's previews show no prose; (4) in a fifth edition game, a trap's message no longer carries its text (the Log is plain), a bulleted list's last item may carry the sentence after it where the SRD's lines do not say, and the dice of a Nine Lives Stealer's charges are in its text alone.
* **Explain of a skill lists what was read, not what counted** (the user, 2026-12-02, on the live server). Deception's Why lists Acrobatics, Arcana and the character's other skills; and Arcana's lists the Proficiency Bonus twice. Not checked yet, but read in the content: a fifth edition game's `skill_bonus` (`functions.charmrpg`) finds whether a character is trained by `proficient`, which compares the skill with each skill entity it is trained in, `any([for p in param.who.trained : p.SKILL == param.skill])`, and `skill_ability` scans every row of `table.skills`, so each of those reads is in the explanation though it changed nothing; and `PROF` is read in more than one of its terms (proficient, expert, Jack of All Trades), which is most likely the bonus said twice, where it adds once. Explain is the engine's, so the answer is for every game: say the terms of a sum which made the number, folded from the reads which only chose a branch or compared and found nothing, and a value read twice in one term once (with A saving throw's breakdown lists what adds nothing, above, and Explain in the game's words, below). Check against SRD 5.2.1 that Arcana's number itself is right before taking it for Explain's alone
* **One origin feat, chosen for you.** Where a step has only one option it can take, such as the origin feat a background gives, a fifth edition game's Origin feat step chooses it by its `default`, as for Alert or Savage Attacker, and the step is done; Magic Initiate, one option for each ability its spells may be cast with, still asks (see Choice processes in docs/dsl/choice-processes.md). Wanted: the page passing over a step with nothing to choose, or saying it was chosen for you, "Your background gives you Alert", rather than a card ticked like any other; and perhaps Magic Initiate starting with the ability the character's class casts with, as Choose for me's advice already says
* **Options which cannot be chosen look like those which can.** In the skills step, a skill the class does not offer, or one the background has given already, is in the list like the rest, and refused only once clicked; and in the armour step, armour the character is not trained in, or cannot afford, the same. Wanted: those greyed out, in every step, and saying why on pointing or beside it, "Not a fighter's skill", "From your background", "Not trained in heavy armour" or "Costs 75 gp, you have 40", as the steps' other options say what is in the way; still reachable from the keyboard, to read why. Most options which cannot be taken are plainly so already, hatched, faded and marked ⊘, with their reason (see Making a character in docs/page/making-a-character.md); what is left is those still refused only once clicked, such as a skill the class does not offer

* **Changing a choice works two ways.** A step of one choice, such as Background kit or Class, takes another option on a click, in place of the one chosen (`nextFrom` in `creationsteps.js`, where `max` is 1); a step of several, such as Skills or Languages, once full, refuses another, "Choose 2: 2 chosen. Take one off to choose another.", so a player takes one off, then chooses. The same act does two things by a count the player may not have noticed. Wanted: one way, e.g. a click on another option of a full step swapping out the one chosen last, said so on pointing, "Takes the place of Athletics", and its preview showing both, with taking one off as now; or a full step's options saying plainly that one must go first. To decide: which goes, the last chosen or one the player picks, and what a step with `repeat` does
* **A count beside the card, not in it.** On Gear, and any step with `repeat`, an option chosen has its count, − 1 +, beside its card, in the row with its `?` (`wz-counter` in `.wz-pick-row`, `creation.js`), so it reads as apart from the item, takes width from every card in the grid, and makes the chosen ones' rows ragged. Wanted: the count inside the card, under its name and cost, "− 2 +", so a chosen item is one box; the card's own click still choosing it, and the − and + their own buttons within it, with their names ("One fewer Rope") as now

**What a newcomer missed** (the sixth play, A sixth play: a newcomer in the play-test reviews of a fifth edition game, by its numbers there):
* **A levelled spell's numbers on the Spells tab**: each spell's attack or save, range, dice, damage type and dice for a higher slot are on the spell now (see `spell_patterns.charmrpg`), so each prepared spell's line on the Spells tab could say them, "Guiding Bolt: +5 to hit, 4d6 radiant, 120 feet, a 1st level slot", where it says only its name. Levelled spells stay off Attacks, as they spend a slot
* **Spells which change a weapon's attack**, later: Shillelagh, True Strike, Hunter's Mark and Divine Smite change or add to a weapon's line, and Spiritual Weapon attacks while it lasts, so each belongs on its weapon's line, or as a line while it is up, rather than a line of its own
* **Plain words first** (2): each species, background and spell with one plain line first and the rules after, folded, as a class's card now has; a background's text with its headings on lines of their own, and its "(see “Feats”)", which points at a book the player does not have, answered beside it, as the SRD's prose stays word for word (see Rules for the work in a fifth edition game's PLAN.md). And a way for content to mark an option as good for a first game, e.g. an option's `recommended`, drawn as a badge; a fifth edition game's on Fighter, and on the choices a new player cannot judge
* **Advice where the page knows** (4): a weapon compared by what it does in this character's hands, not by price, e.g. a dagger beating a staff at Strength 7; and Mage Armor worth preparing for a caster with no armour.
* **Which ability method, and why** (asked by players, beyond the sixth play): people ask how the standard array, point buy and rolling differ, and which to take. Each method has one line of help now, which says what it is but not how they compare. The step could set them side by side: what each gives (the same six scores for everyone, 15, 14, 13, 12, 10 and 8; 27 points to shape scores of 8 to 15 yourself; or 4d6 dropping the lowest, rolled once, which may come out higher or lower than the others), what it is good for (quick and fair; a character built to a plan; luck, for a table which enjoys it), and that the table decides: many groups use one method for everyone, so "ask your GM", and a world or scenario which allows only some shows only those (see Character Creation in docs/features/characters.md, where scenarios restrict the methods). Content says it, in each method's `help` or a comparison the step shows, not the page
* **A journey which says how long** (5, 6): "step 9 of 27", Review always in sight, a step a class cannot use, such as Armour for a wizard, left out rather than shown full of what it cannot take, and Ability scores whole at 1366 by 768. And the preview of an Ability method, about 40 lines, which says "Needs Ability scores" now, rightly, but is no glance (3)
* **Explain on the library's sheet** (7), for a player reading their sheet alone (left out on purpose in the fourth look; a newcomer is who needs it). Asked for again by the user, 2026-12-02: a character's sheet opened from the first screen's Your characters has no dotted underline and no Explain on its values, where the same sheet in a world, the character maker's and a design's entries have it. The page draws none as it is given no way to ask (`ctx.ask` and `ctx.why` in `sheet.js`, "A sheet with no way to ask, as a library character's, explains nothing"), and the API has none to give: worlds, drafts and a design's entries each have an `explain` route (see Explain in docs/API.md), a library character only `GET /api/v1/characters/{id}/sheet/{page}`. Wanted: `GET /api/v1/characters/{id}/explain/{path}`, worked out as its sheet is, and the library's sheet asking it, or the module explaining it as it does a draft's, where a character kept by its choices can be; with a page test. My Players' Sheet, a GM reading a player's character, would gain it too
* **Charming's words at the end** (8): library, world, seats, "Checked against"; "Add a level" and "Gain a level" for a character never played
* **Gold before the kit is chosen** (9): the class's gold counted from the Class step, then dropping when the kit is taken
* **Gear** (10): a second click buys another, unlike every other step (see Changing a choice works two ways), and its count sits beside its card (see A count beside the card, not in it); what the kits gave is not shown
* **Inventory** (11): a pack's contents, clothes worn, alike items as one row (see Alike items as one row, with a count, in Sheets: what is left), gold, and no party's sections for a character in no party
* **A save named as its ability** (12) in the change strip: a label two boxes share is said with its box, "Saving throws: Strength"; "Strength saving throw", the attribute's own label, wants the sheet's cell to carry it
* **Content and the page's small slips** (13, 14): two staffs and two robes from two kits, right by SRD 5.2.1, whose Sage and Wizard each give a Quarterstaff and a Robe, so a matter of alike items on the sheet; the Potion of Healing's table as a sentence; the Wizard's "?" left open over the Monk's card while pointed at; the chosen cantrips' names scrolled out of sight; a fifth edition game's card never saying it is a fifth edition game-like in words a newcomer knows, with its licence in its one sentence; and the sign-in card's two typefaces

**What a second newcomer missed** (the seventh play, A seventh play: a newcomer makes a cleric in the play-test reviews of a fifth edition game, by its numbers there):
* **Spell slots and preparing, said where they are chosen** (1): Prepared spells, and the Spells line, saying what preparing gets you and what a slot is, e.g. "You can cast 1st level spells twice a day, from the four you prepare; a cantrip as often as you like". The Class card says "two spell slots" and nothing else does until the finished sheet. And Magic Initiate spell marking what is prepared already, as the cantrip step leaves out what is known
* **A spell's card saying what it is for** (3): a plain mark on each spell, "heals", "harms", "helps", which content gives, beside the SRD's text (see Plain words first, above)
* **Help unfolded where it is the point** (4): Cantrips' help, "small spells you can cast as often as you like", as the step's line, not "Choose 4."; the class card's plain line set apart from the jargon after it
* **The preview, blind and stale** (5): with the sheet on another page, "Nothing on this page changes" says nothing of what changes; it could show the page it changes, or the sheet go to it while pointing. A preview stayed up after the pointer left
* **"Step 20 of 27" for everyone** (6): it is there for a screen reader, with no size (see A journey which says how long, above)
* **Explain in the game's words** (7): "Why is Sacred Flame…?" says "Sacred Flame's Kind", "SPELL LEVEL", "Choices (empty now)", and "Spell attack" for a save, and not 8 + 2 + 3 = 13 (see also A cell of several numbers explained as one, in Sheets: what is left, and A saving throw's breakdown lists what adds nothing, above)
* **Healing worked out** (8): Cure Wounds says "2d8 plus your spellcasting ability modifier" where the sheet knows "2d8+3" (see A levelled spell's numbers on the Spells tab, above)
* **Smaller** (9): Which game?'s cards slow to come with no sign; a Mace attack added and taken away in one strip

**Risk**: low. Each changes only the page or content, except steps which repeat, which add to the choice process, and Explain in a player's words, which needs labels content does not always give.

## Licensed content: format shifting under CC-BY-4.0

A fifth edition game is moving to SRD 5.2.1, licensed under CC-BY-4.0, and keeps a record of where it has gone outside the licence (a game system published apart). The record, and Content Packs' licence metadata (see docs/features/content-management.md), should say explicitly what the licence's format shifting clause gives a game written in the DSL.

Section 2(a)(4), "Media and formats; technical modifications allowed", lets a licensee use the material "in all media and formats whether now known or hereafter created, and to make technical modifications necessary to do so", and says "simply making modifications authorized by this Section 2(a)(4) never produces Adapted Material". It is the justification for expressing the SRD's rules as HCL and CSV: turning a stat block or a spell into a definition, a table row or an action is a change of format, not an adaptation.

What it does not cover, so the record still needs:
* **Attribution** (Section 3(a)(1)), which applies to the material in any format: NOTICE.md and the head of `system.charmrpg`
* **Material from outside the SRD**, which is not licensed in any format
* **Changes beyond the format**: text in a fifth edition game's own words, and rules changed or filled in where the SRD leaves them to the GM. These are adaptation, which CC-BY-4.0 allows, but Section 3(a)(1)(B) asks that the modification be indicated
* **Trademarks**, which CC-BY-4.0 does not license (Section 2(b)(2))

A fifth edition game's record has a section on format shifting, with the clause quoted and a judgement for each kind of DSL block (see Format shifting in a game system published apart). Wanted: the same for any other licensed content a Content Pack carries, in its licence metadata. This is a record for the project, not legal advice.

**Risk**: low; it changes documents, and what NOTICE.md says.

## Cairn, another open game system to model

Cairn, by Yochai Gal, is under a Creative Commons licence, so it may be a good game system to write in the language next to a fifth edition game: a whole published game, but a small one, and played very differently. As far as is known (to check against its text):

* **Rolls**: saves of Strength, Dexterity and Willpower, rolled under on a d20, and no skills or classes
* **Fighting**: attacks always hit, and roll damage, which Hit Protection soaks first; damage beyond it comes off Strength, with a save against critical damage
* **Things carried**: ten slots, which Fatigue fills too, so a character's pack is part of the rules
* **Magic**: spellbooks, each holding one spell, whose casting costs Fatigue

Each of these tests the language where a fifth edition game does not: rolling under, damage with no roll to hit, and slots of carrying shared with conditions. It would also give the page tests and the review play-tests a second real game, quick to make a character in.

**Licence**: Cairn is believed to be CC BY-SA 4.0, not CC BY 4.0 as SRD 5.2.1 is. ShareAlike means content adapted from it must be under the same licence, so it would need a folder and a licence of its own, as the tile sets have for CC0 (see LICENSE-CC-BY, and the licences in AGENTS.md). Check the licence and its attribution on Cairn's own pages first.

**Risk**: low. Content; what it finds the language cannot say goes into the language, as a fifth edition game's gaps have.

## A game system's tests written as content, not in Rust

Agreed by the user, 2027-01-01, from a comparison with a game whose rules are in its program's own code. A game's rules are content, which any engine holding to DSL.md could run, but the proof that they are right is not: a fifth edition game's 943 tests are Rust, calling this engine's own functions. Were the engine written again in another language, the rules would move as they are and the tests would not. And someone who writes a game with no Rust has no way to test it but to play it, or to compare a transcript. docs/features/authoring-tools.md asks for this as unit tests for game systems and scenarios.

Wanted: a test as a file beside the game, which `charming-rpg` runs, and which names nothing of the engine's:
* **A setup**: a scenario, and what is changed in it before the test, as GM edits change a world: a value set, a thing given, someone moved
* **What is done**: actions and commands by their names and inputs, answers to Prompts, and time passed
* **The dice said**, not found by a seed. Many of the Rust tests try a dozen seeds until one hits and another misses; a test which says "the d20 shows 15" says what it is of, and holds whatever generator an engine has. Real dice already stop a throw for its faces (see Real dice in docs/engine/randomness.md); what no seat plays cannot yet (see Own dice: what is left)
* **What should be so after**: attributes, statuses, where someone is, what is offered or refused and why, and lines of the Log
* **The same steps over rows of a table**, as most rules are tested over several cases
* **A failure said as `check` says an error**: the file and line, what was expected, what was so, and Explain's account of the number

To settle first:
* **Its form**: blocks of the language, which the formatter, `check` and the shapes then hold to, or a plain file beside it. Blocks are likelier, as a test names definitions and attributes `check` should find wrong
* **How much it can say** before it is a programming language. Loops over the whole content ("every spell with a save names one") are better as checks over the tables, or left in Rust
* **Which tests move**: a game's rules. The engine's own tests, and those of speed and replay, stay in Rust

Start with one file of a fifth edition game's, such as its oil or its thrown gear, written both ways, and count what the form cannot say before any more are moved. A Rust test goes only once its twin has been seen to fail with the rule taken out. Written so, the tests are also what a second engine would be held to, and Coverage of game content, below, could say which rules they never reach.

**Risk**: medium. It changes nothing in play, but its form is one others would write their tests in, so it is costly to change once used.

## Coverage of game content

Rust tests have code coverage, but content has none. The DSL is where a game's rules live, and nothing says which of them a test has ever run. A rule whose `when` is never true, a modifier nothing triggers or a `%{ if }` branch never taken all pass `charming-rpg check`.

* Coverage measured by the engine as content runs, against the lines of game system and scenario files: rules, modifiers, reactions, actions, procedures, effects with `when`, and each branch of a conditional
* A report from `charming-rpg`, by file and line, in a form existing tools can read (e.g. LCOV), over transcripts and tests. Timelines already hold much of this, and every expression has a source position
* Most useful for the size of a game like a fifth edition game, where nobody can read every rule against every test

**Risk**: low. It only reads what runs, and must not change a result (see Determinism in AGENTS.md).

## Tests from generated input: what is left

Loading, formatting, play and the API are tested from generated input, from a fixed seed, in seconds, and for longer by hand with `CHARMING_FUZZ_CASES` and `CHARMING_FUZZ_SEED` (see Tests from generated input in docs/DEVELOPERS.md).

Not yet covered: a fifth edition game's walks, and the same walk twice compared as SQLite world files rather than in memory.

**Old and new engines compared**: a probe of 2026-12-20, `<records>/oldnew/oldnew.rs`, plays the same inputs on two commits and compares all the engine says, which suits a refactor meant to change nothing. It is not in the repository, and leaves out the page, the API server, the module for the browser, chapters and asks.

**Risk**: low. It adds tests.

## Additions in labels

The unaware Rabbit's -1d20 is not shown before the throw. Labels can read a roll's flags, but not its additions. A `roll.<name>.added` list, known when actions are listed, would let a label say "(60%, -1d20)".

**Risk**: low. The additions are found in the same way as the flags, as listing actions already does.

## Action numbers which stay put

Action numbers change as items move, so a number read a moment ago can choose a different action. Typing actions by name helps in the TTY; a GUI would not use numbers at all. Stable numbers would need a defined order which does not depend on where things are.

**Risk**: low. The numbers are only for display. The Timeline and replays record an action by its name and inputs, never by its number.

## `charming-rpg remote` signing in

The page can sign in (see Signing in in docs/server/signing-in.md), and `charming-rpg remote` still needs a token. A `charming-rpg remote login` could listen on a port of this computer for the provider's answer, as the page's `/auth/callback` does, with that address added to Dex's `redirectURIs`, and keep the session and refresh token in a file with mode 0600.

**Risk**: low. It only adds to a client, as the API is already there.

## What a player can still read on the page

A review of maps found this, by reading the code. It is not proved by a test yet. Each would show on the page, so each is in scope (see Maps on the page in docs/page/maps.md).

* **Roll chances in action labels** are worked out on the world, not what the viewer knows, as `roll_previews` and `preview_calls` read it directly, so a chance can change with a hidden modifier

**Risk**: low. It needs particular content.

## Undo for what has no simple opposite

**Undo** on the page leaves out removing a trigger or layer, **Reveal all**, **Reset** and a map's settings, and lasts as long as the page (see Maps in docs/engine/maps.md).

**Risk**: low. The Timeline still says what was done.

## What an attribute's section opens up

An attribute or a table's column may say its section, for the editor's form (see Forms derived from the game system in MVP44.md). The same sections could lay out more than the form:

* **The GM's edits by section**: changing a creature's values (see GM edits in docs/engine/gm.md) gives its fields in sections, not one long list, as a fifth edition game monster's 40 or so become a few short groups; and so for a character's review at the end of creation, and the GM's view of an entity's state
* **Sections in the graph**: an entity type's attributes drawn as one card for each section, e.g. "creature: Abilities ×6", which would take most of a fifth edition game's 306 attribute cards away, and the key could leave a section out as it does a kind
* **Monsters side by side**, in the encounter builder, section by section: abilities by abilities, defences by defences
* **The rulebook** (see Rulebook Rendering in docs/features/rulebook.md) laying out stat blocks and types by section, and a sheet's layout drawn as SVG from its sections, as the designs in docs/design are drawn by hand, to review before it is written

A section groups attributes; it is not a sheet, and says nothing of who may see what, so it stays a hint for presentation, as a label is.

**Risk**: low. Each reads what is declared, and changes nothing in play.

## What a review of the workshop found

A GM preparing a session in the workshop (see docs/REVIEW_WORKSHOP.md) found what is left here.

* **A stand-in party on a fifth edition game**, whose difficulty reads class levels, which a stand-in would have to carry (see Decision 5 in MVP44.md)
* **Dragging a creature from the list onto the map**: placing is by the button, then a click or a typed point

**Risk**: low. Each changes the page alone.

## What MVP 52 left

Pictures and sounds are built (see Assets in a world, and The file store, in docs/server/api-server.md, and Pictures and sounds on the page in PAGE.md). What is not, apart from What the play-test of MVP 52 found, below:

* **A player's Send to the GM** on the page: the API has it (`POST .../assets/from`, for a player the GM's alone until shown), the page does not
* **A GM's upload straight into a world is not added to their library too**, as the design said; a sound's address is added in the world only through the library. Add by address does it for a picture
* **Who has sound on in People**: it is on the GM's Pictures and sounds tab, where the sound's answer lists it
* **A library's limits are the server's own**, not settings an operator or a group changes (see Limits set by a game system or the operator)
* **An Ogg's comments are kept as written**, where the other formats lose their tags: a tag in an Ogg may hold what a player did not mean to send
* **The S3 store is tested against a real one only by `CHARMING_TEST_S3_ENDPOINT`**: it passed Zenko CloudServer and MinIO, not yet Amazon S3 or Cloudflare R2, whose differences, if any, a group on them finds first
* **Assets in content**: an `asset` block, a scenario's or game system's own handouts, sounds and monster portraits, written in the language and checked by `charming-rpg check`, and a design's own pictures in the workshop and Content Packs carrying them (a published scenario has none); a scenario's map pictures are stored as a world starts
* **A sound or a picture from a rule**, such as a trigger playing a sound, which would be on the Timeline, and a way to turn them off
* **Mixing**: several sounds at once on a channel, fades, start and end points, layered ambience, playlists, Scene Presets, a game's own channels
* **A library's tags, search and folders**, smaller copies for browsing and for phones, waveforms, sharing a library with another user, and promoting an asset to a scenario or game system
* **Kinds not offered**: SVG from users (see What players send), pictures in notes, video, documents, showing part of a picture by a crop, fetching a link again on a schedule, serving from the object store's own address, and pictures and sound in the TTY and `charming-rpg remote`

**Risk**: low. A world's files are its world file and the file store, so any of these which keeps more in a world file changes its layout (see Old worlds in docs/engine/worlds.md); the others are the page and new blocks.

## What the play-test of MVP 52 found

A play-test of MVP 52's Definition of Done on 2026-11-24: a GM and two players, one on a phone, AI agents using only the page, on a fifth edition scenario. The log and pictures are kept with the play-test's working files. What is left, most valuable first:

* **On a phone, the Shown panel is behind Panel**, about 2,640 pixels down, and the Turn sound on band covers the map's zoom buttons; an empty band is left above the map where it was
* **Hide acts at once**, from everyone, with no choice of seats and no word said, and the buttons move under the pointer as Hide goes
* **A GM cannot hear a sound before playing it** in a sound's card at a laptop's width, its player squeezed; the GM's own volume reads as the table's
* **A file's name becomes its label**, which players are sent, e.g. "creature", and the GM is not asked for one as it is uploaded to a world
* Smaller: player portraits listed "Sent by Wren"; Upload... in a world said nothing as it went; the fix, kept across redraws, is not checked by a play-test

**Risk**: low. The page alone.

## What MVP 8 left

Chapters, and library characters in seats, are built (see Chapters in docs/engine/worlds.md, and Library characters in seats in docs/engine/characters.md). Every decision the engine is built on is taken: one world for a campaign, found by key; seats going to the scenario's `location`; Game Time carrying on; a chapter started before the scenario has ended; the custom item's definition kept; a restart going back to the current chapter; the GM accepting each library character; a library character in one world at a time; items staying in the world when a character is taken back; and the chapter's rules on `engine.chapter_started`. What is not built, apart from what is in Seats in the help, and seats a GM can add (a GM cannot add a seat for a fifth player in the scenario's own seats, though a world's own seats can be, see A seat added in play in docs/engine/seats.md), and Opening worlds made by an older Charming: what is left, below:

* **Migrations written in the language**, such as an attribute renamed between chapters: today a rename looks like one attribute going and another arriving, which the check shows and the GM puts right with an edit (see Content Management in docs/features/content-management.md). It changes the language, so it is decided after chapters are used
* **A scenario filling a seat with a character it does not name**, such as a chapter written for "any party": library characters fill seats by offer, and a carried character only by its key
* **Campaigns as things in their own right**: a list of chapters, branches, or several scenarios running at once (see Game world in docs/features/core-concepts.md); and going back to an earlier chapter
* **A library holding items**: a scenario's items stay in the world when a character is taken back, and the game system's own come back with it. A custom item's definition belongs to a world or scenario, not a game system, so a library holding it is a design of its own
* **Moving a library character to a newer version of its game system by itself**, outside a world: it moves by being played
* **Chapters in the terminal**, and in `charming-rpg remote`, which have no GM's commands for this

**Risk**: low to medium. Keys carry a campaign's meaning, so two chapters by different authors can mean different things by `cave`, which `charming-rpg check --after` and docs/SCENARIO_DESIGN.md guard against and a same-named place which is a different place gets past; replacing the definitions of a world in play is new, and code may assume they match its entities, which a stopped tick relies on, so a chapter cannot start while one waits; `chapter_start` doubles what a world file holds, small now and larger for a long campaign; and a carried attribute can name something removed in an earlier chapter, as it can in one.

## What MVP 45 left

Endings are built (see Endings in docs/dsl/scenarios.md, Ending the scenario in docs/engine/worlds.md and The GM at the table in PAGE.md), on the first option of each decision but the fifth, which nothing is built on and is still to make. What is not:

* **Endings in a game system, a decision still to make** (MVP 45's decision 5): (a) the scenario's alone, as now: how a story ends is the scenario's, and a game system cannot declare one; (b) a game system may declare endings any scenario uses, such as a total party kill. **(a) is recommended**: (b) is a convenience which can come later, and a scenario can write the same ending itself. Left to the user to decide, as nothing depends on it
* **Asking for an ending as the next chapter starts**, before the scenario has ended: Next chapter ends it with none, as it does, and says so, and says that End the scenario... gives the rewards. The design had the dialog ask for an ending first
* **Endings part way**, such as a chapter's acts or milestones, each with rewards: a quest's stages are their own design
* **The players choosing an ending**, by a vote or a Prompt; and **an epilogue for each character**, written for one character's player alone
* **Rewards shared out by the players**: they land where the effects put them, and a party treasure, as a fifth edition game's (a game system published apart), is how a game lets players share them out (see One item for one character, in What a GM rebuilding a fifth edition scenario found)
* **Forms for endings in a game system's design tools**, and the graph's wires from a rule to the ending it reaches (see What MVPs 47 and 48 left)

**Risk**: low. Rewards could be given twice, by an ending's effects and a GM's hands, which the dialog guards against by saying what the ending gives before it is chosen; `previous_ending()` is text, so a renamed ending breaks a following scenario silently, which `follows` catches where it is given; and `likely` is read as a decision, which the page says it is not.

## What MVP 51 left

Content Layers are built (see Content Layers in docs/dsl/content-layers.md, House rules in the workshop in docs/page/gm-screen.md, and House rules in docs/API.md), and every decision of the design is taken as it was recommended: `patch` blocks with a target and operations, applied at load and stored in the world, under or over the scenario by the GM's choice, a scenario's own patches as a layer just under it, layers changed in play after a preview, a block made from a row patched through its row, a GM's layers kept as designs of kind layer, a library character under other layers said to differ, and provenance by the path of each value a patch sets. What was found in the play-test of the Definition of Done is in What the play-test of MVP 51 found. What is not built:

* **A layer's place among several chosen on the page** is the order they are listed in, with no way to move one
* **What it changes, a tab of its own** in the workshop's layer: the patches are in the Files tab, and a world's House rules list what each did
* **A layer for one scenario alone made in the workshop**: a layer's design leaves out a scenario's Party, Encounters and Endings tabs, Guide me, Draw the maps and the recipes, and says the Editor is where house rules are made
* **A value written as more than a plain value**, such as `self.STR + 1`, is changed as the language writes it: the pickers are for plain values
* **`charming-rpg check --after` with layers**, and changing layers in the terminal (`charming-rpg remote`)
* **A preview of a change of layers** shows no values which change by a derived value's formula, only stored ones
* **A change of blocks on a block made from a row**: such a block takes `set` and `remove` through its row only. An `optional` patch whose target is not there says nothing, where the language says it notes it
* **A patch which applies only when another layer is used**: `optional` serves the common case
* **Assets in layers**: pictures, sounds and themes (see What players send); **rulebooks with layers marked** (see Rulebook Rendering in docs/features/rulebook.md); **sharing a layer with other GMs**, and a server's catalogue of them (see Sharing a design with other GMs); **signing a layer's archive** (see Signing archives); **migrations of a world's entities** written in the language, such as an attribute renamed by a patch (see What MVP 8 left); **players making homebrew layers**, and a GM approving them; and **undo across a change of layers**, as across a chapter's start
* **The module loading a draft's layers** for a character made for a seat in a world with them is tested only through the server

**Risk**: low to medium. Patching the definitions of a world in play has the risks a chapter's start has, and shares its plan, so what that handles, this handles; a layer under the scenario can break content which loads today, which the checks say with the patch named, and nothing is applied which does not load; provenance grows the stored definitions by a record for each patched value; nested blocks with no label cannot all be named, so `replace` is the way, and the checker says so; and the module and drafts must load the same stack as the world, or a character made in the browser differs from the world's.

## What MVP 53 left

Tile sets are built (see Tile sets in docs/dsl/maps.md and docs/engine/maps.md, Files from content in docs/server/api-server.md, Tile sets in docs/API.md, and Maps on the page in docs/page/maps.md), for the ten sets in `content/tilesets/`, in a fifth edition game's maps too. What is not:

* **Variants and turning**: the first picture of a ground is drawn, unturned, and the rest of `image` and `turn` are read and kept for later (see Grounds which face a way)
* **Tile sets in a user's library**, uploaded as a `.zip`, and a world's copy of one (see docs/STUDY_TILESETS.md, A tile set as an asset, In a library), so a GM may bring a set of their own; a world names a set and keeps no copy, so a set removed leaves its grounds drawn in their colour, or not at all
* **A set or a base ground as a default** for a scenario or a game system: each map names its own
* **Transition pictures between two grounds, roads and rivers along a line, elevation**: a road is a ground and a terrain name on its cells (see What MVP 61 left), and stamps are MVP58.md's
* **A ground in the minimap**, and in a map's previews in the workshop beyond the small copies the pictures there already use
* **What is left of the play-test of 2026-12-02**, in which a GM and a player on a phone made a village with the Land tool, with no seams: no new map in the Maps dialog; the map re-fitting as Land is chosen; the Land tool's list and the sets' boxes; and stone walls' round caps. Some of these may be fixed since; look before building
* **What no ground can be**: stairs, a boardwalk and a hearth, found painting a fifth edition scenario's maps, are in Grounds which face a way (the boardwalk) and MVP58.md's stamps (stairs and a hearth)

**Risk**: low. Grounds are presentation, and no rule reads them. A blur and a noise for each ground on a map of 200 by 200 cells are drawn once for each change of ground, into the ground canvas; ten 1024 pixel pictures decoded are 40 MB, and only the grounds a map uses are fetched.

## What MVP 60 left

Sessions are built (see Sessions in docs/engine/seats.md, Session questions in docs/dsl/session-questions.md, and Sessions in docs/API.md), with the GM's and the players' page. What is not:

* **The count carried by a library character** back to the library and into another world, which needs the users' store to keep it
* **A session's own log or recap** from the Timeline between its start and end, in words a player reads, which the GM edits and shows (see Notes on entities, and a session's recap)
* **The terminal's commands for a session** (`charming-rpg play`, `charming-rpg remote`)
* **The GM setting a character's count outright**, as a value is edited, rather than by the ticks of a session's end or an undo (see GM edits in docs/engine/gm.md)

**Risk**: low. A session is a tick of its own and its count the engine's; each is a way of reading or setting what is kept.

## What MVP 61 left

Sites, going in and coming out, travelling together, a fifth edition game's Travel and the Greywater Fens of a fifth edition scenario are built (see Sites in docs/dsl/maps.md and docs/engine/maps.md, Walking together in docs/engine/maps.md, Sites in docs/page/maps.md and Sites in docs/API.md; a fifth edition game's Travel is in a game system published apart). The four decisions of the design, made by the user on 2026-12-07, stand: each character keeps its own entity and place, and a walk takes companions with `with`; the GM, and a player standing on a site, may go in; a game's own action takes the time, as a fifth edition game's Travel; and no calendar. What is not built:

* **A calendar, times of day and travel by day and night** (see Calendars and times of day)
* **Random encounters while travelling**: a table rolled each day of travel. Content can write it now, as a rule on `travelled` reading a table, and the cookbook could say how. A form for it in the workshop is later
* **Roads and rivers along hex edges**: a road is a ground and a terrain name on its cells for now, and the overland set's trails are only faintly marked, as grounds cannot draw a line; and a lake on a region, as a fifth edition game's Travel has no waterborne terrain
* **Getting lost and navigation**: Survival checks against a region's terrain, content, later
* **Mounts and vehicles on the page**: Travel's pace takes no mount, and SRD 5.2.1's doubled pace for an hour is content, later (see a game system published apart for what a fifth edition game's Travel leaves)
* **A map on a map**, drawn inside another, or zooming from the region into the town: going in opens the town's own map. **Sites to another region** work, but nothing draws a world of regions
* **The party marker for monsters**: monsters travelling together are tokens on one cell, drawn as now
* **Names drawn over a region's land, and label sizes by importance**: a region's `label` is not drawn on the map, and every site's label is drawn alike. A published example of a hex map of a fantasy land, given on 2026-12-07, has large names over the land's regions and a river's name along it, names sized by importance, landmarks no one goes into (a standing stone, a great tree), which are marks or stamps (MVP58.md) and not sites, and a date in the corner, which is a calendar's
* **A site's other forms**: right-clicking a site for Go in and Open its map; Add a site's **Leads to** making a new place, as Add... does; and an icon chosen in the workshop's Add a place, which the text or the GM's Sites tool sets. The guide does not say what a region is, which is the game's to say
* **Those of a party standing next to an entry coming out together** on a map of squares, which takes one at a time: each player clicks Come out, or the GM does for each (see The GM bringing the whole party out to the map above)
* **`charming-rpg check`'s warning of `with` on a `walk` whose map cannot be known**, as for `spends`
* **What the first play-test of the Greywater Fens, 2026-12-07, left** (its log is not kept in the repository), each as found, some perhaps fixed since:
  * **Two Timeline entries for each round of travel**, as for every unit of time passed, so a day's travel is about 10,000 entries and the page's Timeline was slow to open at 37,000: a general cost, not travel's (see A quiet stretch in Time passing in docs/engine/time.md, and what a world holds of its Timeline in docs/engine/timeline.md)
  * **A player's Long Rest rests their own character alone**, as a fifth edition game's rest is each character's, so a party's day of travel ends only for the one who rested: the GM's Party, Long rest, rests all. Whether Take a Long Rest on a region should offer the party's rest is a question for the page
  * **The `travelling` status lasts until a Long Rest**, not until the party stops, and keeps a Fast pace's Disadvantage where the terrain allows only Slow; the pace's effects should follow the pace the terrain allows
  * **Travel is listed last**, under Other, costing no part of the turn, below Dash and Search for traps, which mean little on a 3-mile hex; the region's actions could come first there
  * **Clicking the party's count lists no one**, and site labels and the count shrink as the map is zoomed out
  * **The GM's Log tab stayed empty** through hours of travel while the header's Event Log had every message, and the time passed is said only faintly in the header and by "time passed" on a player's screen
  * **Units in feet**: the header says "Hex, 15840 feet" of a 3-mile hex, as a fifth edition game's distances are all in feet
  * **The GM's Sites tool's prompts are below the fold** while a creature is chosen, and right-clicking a site opens Add a trigger

**Risk**: low to medium. Tile sets drawn for 5-foot cells read wrong on a 6-mile hex, which the overland set answers; sixteen hours of travel is 9,600 units, passing in one quiet step where nothing reads the time, as a Long Rest does, but a status on every traveller which ends after a time, or a rule on each round, makes every unit run, which a fifth edition game's `travelling` avoids by ending on `travelled`; `fog = "sight"` on a region needs a sense with a range in hexes, which a fifth edition game gives with `SIGHT_MILES`, and other games do not have; and every living creature crowds in a fifth edition game, so the walk's code must keep a companion's sharing a cell to companions alone.

## Tutorials for views, panels, sheets and choice processes

The user, 2026-12-02: views, panels and choice processes (the wizard which makes a character) are complex enough to need a tutorial of their own, referenced from DSL.md. DSL.md specifies them in some 490 lines (Choice processes about 216; Panels and views and Sheets about 272), as a reference: every block and argument, and the rules `charming-rpg check` holds them to, but not how to build one up, nor why a game would choose one form over another. docs/TUTORIAL.md builds Whiskers and stops at one `view "play"` of two panels; docs/COOKBOOK.md has a recipe each, a choice process, a scene panel and a sheet, each a page or so.

Wanted, as docs/TUTORIAL.md is written, a step at a time, each step a game that loads and plays:
* **Views and panels, then a sheet**: from Whiskers' play view, a panel shown only to its viewer, a `summary` over the map, a list drawn as cards with pictures, a second view; then a `sheet` for the mouse, its pages, columns and groups, a `figure` and its slots, and a theme; and what the page and the terminal each show of them
* **A choice process**: a character made in a few steps, with `assign`, `choose` and text steps, budgets, a `require` which says why, a step which comes and goes with an earlier choice, levels and advancement after, and the sheet shown beside the steps as the character is made; with Changing your mind (ENGINE.md) shown by going back a step
* **Where each is referenced**: DSL.md's Choice processes, Panels and views and Sheets each open with a line pointing to its tutorial, as a reader new to them meets the reference first; the page serves each as a guide, as it does the design guide, if it is written for the page
* Whether one tutorial carries on from Whiskers, or each stands alone on a small game of its own (Whiskers has no character maker), is for the writing to decide; either way its content lives in `content/` and is held by `charming-rpg check`, `charming-rpg fmt --check` and the content tests, as Whiskers is, and the tutorial's links to its lines are kept true by `scripts/check-anchors.py`

**Risk**: low. Documents and example content.

## `diagonals`, unclear in DSL.md's Maps

The user, 2026-12-02: "Diagonals" is not clear in DSL.md's section on maps. All it says is the `space` block's comment, `diagonals = [1, 2]  # the cost of each diagonal step along a line, in cells, repeating; [1] if it does not say`, and a paragraph on its limits (at most 64 numbers, each 1 to 1,000,000). A reader is left asking:
* **What the list means**: that its first number is what the first diagonal step costs, its second the second, and so on, starting again from the first when the list runs out, so `[1, 2]` counts diagonals 1, 2, 1, 2 (5, 10, 5, 10 feet on a 5-foot grid)
* **Along what**: "a line" is one measurement or one route; the count starts again at each corner of a measurement with corners, and a route keeps its place in the pattern as it goes (Distance, and Reach, in ENGINE.md)
* **Where it applies**: square maps alone; a hex map counts steps between cells, and a measured map the straight line, whatever `diagonals` says
* **Which game wants which**: ENGINE.md has the table, every diagonal one step (`[1]`, the default, as a fifth edition game), one then two (`[1, 2]`, as another d20 game), and two (`[2]`), but DSL.md neither has it nor points to it. ENGINE.md's "or forbidden in effect" for `[2]` is not so either: a diagonal at the cost of two straight steps can still be taken, and costs no more than going round by the corner

Wanted: a short paragraph after the `space` example, with the table, a worked distance (three cells right and two up is two diagonal steps and one straight: 1 + 1 + 1 = 3 cells with `[1]`, 1 + 1 + 2 = 4 with `[1, 2]`, and 1 + 2 + 2 = 5 with `[2]`), and a pointer to Distance in docs/engine/maps.md; the comment in the example kept to a few words, e.g. `# what each diagonal step costs, in cells, repeating (see below)`; and ENGINE.md's `[2]` line said as it is.

**Risk**: low. Documents only.

## DSL.md's Maps: where a map is written, said again

The user, 2026-12-02: this, in DSL.md's Maps, needs rephrasing: "A scenario writes a map in place of an `entity`, in the same list, so it can live in its own file. Files in a `maps` folder inside a scenario or game system directory are read too, and `charming-rpg fmt` lays them out." What is wrong with it:
* **"In place of an `entity`, in the same list"** names a list nothing has mentioned. It means a `map` block is one of a scenario's starting entities, written as its own top-level block where an `entity` block would be, with what only a map has
* **"So it can live in its own file"** does not follow: any block can be in any file of the directory (see Files). What it means is that a map is long, so it is usually given a file of its own, in `maps/`
* **The `maps` folder** is said only here. Files says "All files in a directory are loaded together", and nothing of subfolders: the loader reads the directory's own `.charmrpg` files, and those of a `maps` folder and a `theme` folder in it, one level down, and no other (`load/mod.rs`). Files is where it belongs, with Themes saying `theme/` as it does
* **"`charming-rpg fmt` lays them out"** means it formats them too, as it does the directory's other files
* **Where it stands**: after barriers and doors, as the lead-in to the `map` block's example, though it introduces the map itself, so it belongs at the head of the section, beside "A map is an entity of a type with `is_map = true`"

Wanted, e.g. at the head of Maps: "A scenario's map is a `map` block, one of its starting entities like an `entity` block, with what only a map has: its grid, walls, regions and the rest. A map is long, so it usually has a file of its own in the scenario's `maps` folder (see Files)." And in Files: "A directory's own `.charmrpg` files are loaded, and those in its `maps` and `theme` folders; no other folder is read. `charming-rpg fmt` formats them all."

**Risk**: low. Documents only.

## DSL.md's Turns, hard to follow

The user, 2026-12-02: the Turns section of DSL.md is hard to follow. It is some 40 lines: a sentence, one example of every argument at once, and twelve bullets in no order. What makes it hard:
* **Words before what they name**: it opens on **slots** and `fills`, "who may use each one, because who acts is not always who rolled", before saying what a turn, a round or an Encounter is; those are in ENGINE.md alone (Turns and Encounters), and the closing line sends the reader there for how a round goes
* **The example is every argument, not a game**: a placeholder `system "s"` with all eleven, so nothing shows what a usual game writes. Vigil, Kinetic Campus, Duel and a fifth edition game each have a `turns` block, and none is quoted
* **Comments which say too little, or the wrong thing**: `roll "initiative"` "rolled for each, once", beside `rolled = "each_round"` which rolls again; `fills = self` "who may fill the slot, by what it gives"; `acts` "who can take a turn now", with nothing on what happens to one who cannot; `event` "emitted for a turn the rules take", with who the rules play in ENGINE.md; ties in the roll not said
* **The bullets mix kinds**: free actions, the two modes, who takes part, joining and leaving, handing on, moving slots, the roll, groups, difficulty, held actions, events and ending a turn, in that order, each a different question. `with` is named with no word of what it is an argument of (`start_encounter`)
* **Loose ends**: "(see MVP36.md)" on handing on, an MVP pointer in the reference; `d20(this.flags)`, a function no reader has met

Wanted, in order: a short paragraph of the words, an Encounter, a round, a turn and a slot, and the two modes; a small, real example (e.g. Vigil's, or Duel's) with a comment a line; then the arguments as a table with what each defaults to, grouped as who takes part, the order (`roll`, `rolled`, `order`, `group`), what a turn allows (`actions`, `free`, `ends_turn`, `acts`, `fills`), turns the rules take (`event`), and the GM's (`difficulty`); then starting and ending an Encounter, joining and leaving, with `start_encounter`'s `with`; and the events a turn sends. How a round goes stays ENGINE.md's, with a few lines here so a reader need not leave to follow the rest. With Tutorials for views, panels, sheets and choice processes, above, turns may want a step of a tutorial too.

**Risk**: low. Documents only.

## Ragged comments in the language's examples

The user, 2026-12-02, low priority. The examples in DSL.md, which the page serves as the language guide (`help/language`), put comments after the code in ragged columns. Within one block, the `#` starts at different places (`extends = "<id>"       #` beside `version = "0.1.0"    #` in the scenario block), and one long value pushes its comment out past the rest (`content_notes`). Some 530 lines of examples have a comment after their code. The scenario design guide, docs/SCENARIO_DESIGN.md, served as `help/design`, has the same in its examples (the user, 2026-12-02), some 17 lines, though its maps drawn in text use `#` for walls and are not comments. Wanted: a line's comment starting in one column across each block, as `charming-rpg fmt` lines up `=`, with a long comment moved to its own line above. `charming-rpg fmt` could do it for content's files too, with a check that the examples in DSL.md and docs/SCENARIO_DESIGN.md are formatted, as content is.

**Risk**: low. Documents only, or the formatter.

## Content Layers' example: a homebrew item written as a block

The user, 2026-12-02. DSL.md's example of a layer (Content Layers) adds its homebrew item only as rows of a table, `table "house_items" { adds_to = table.items ... }` with `items.csv`, as Uugh!'s House Rules do. A layer may hold definitions of its own too, but nothing shows one, and a reader writing a single item, or one on a game system whose items are not made from a table, has no example to follow. Wanted, beside the table: the same kind of thing written as a block, e.g. a `definition "lucky_rock"` of `type = item` with its attributes and description, saying when to choose which (rows for many alike, a block for one, or one with rules of its own). Best made real: added to `content/layers/house_rules`, so `charming-rpg check` and the content tests hold the example to the language, and DSL.md's example quotes it.

**Risk**: low. A document and one block of content.

## Example layers for a fifth edition game: no encumbrance, no material components

The user, 2026-12-02. Two of the commonest house rules at a fifth edition table are made to save players bookkeeping: **ignore carrying capacity** (no weighing a pack), and **ignore Material components** (no tracking bat guano and a component pouch), usually keeping those with a cost in gold, such as a diamond for Revivify. Each would be a good example layer for a fifth edition game, the way Uugh!'s House Rules are for Uugh!: small, real, and what a GM looks for first in the workshop's House rules.

But a fifth edition game does not yet have either rule to take away, and SRD 5.2.1 does, so they are first gaps in a fifth edition game (Where a fifth edition game differs from SRD 5.2.1, the SRD is right, in AGENTS.md):
* **Carrying Capacity** (SRD 5.2.1, Rules Glossary): Strength × 15 lb. for a Small or Medium creature, × 7.5 for Tiny, × 30 for Large, and so on; beyond it, Speed is no more than 5 feet. A fifth edition game's items have `WEIGHT`, shown on their cards, and Inventory says the most a character carries, but nothing stops a character carrying more (Encumbrance, in Making a character: what plays of a fifth edition game showed)
* **Material components** (SRD 5.2.1, Spells, Components): a spellcaster who cannot provide a spell's components cannot cast it; a Component Pouch or a Spellcasting Focus stands in for a Material component with no cost, but not for one with a cost, nor one the spell consumes. A fifth edition game's spells have `MATERIAL`, `MATERIAL_COST` and `MATERIAL_CONSUMED`, and a `focus` slot, but casting reads none of them: only the spell's card shows the material

Wanted, in order: each rule built in a fifth edition game, as its own rule or `require`, named so one patch can turn it off (e.g. `require.carrying` on moving, `require.materials` on casting); then a layer of each beside a fifth edition game, in its own repository, e.g. `no_encumbrance` and `free_materials`, the second keeping costly and consumed materials, as most tables do. Two layers, not one, since tables take one without the other; neither needs `not_with`. A test of each that the rule bites without the layer and not with it, and that Explain names the layer.

**Risk**: low for the layers; medium for the rules, as making a fifth edition game enforce carrying capacity and materials changes what characters already made may do, so the content tests and the play-tests' characters need checking for a pack too heavy or a caster with no pouch or focus.

## An isometric view of a map

Asked for by the user on 2026-12-05, low priority, a future feature: a map drawn isometrically, as in https://www.reddit.com/r/isometric/s/45FrKczoJ4, beside the top-down view the page draws now. Not yet looked into: what the view needs of a tile set (grounds and walls drawn at the isometric angle, and walls with height), whether stamps (MVP58.md) and tokens stand up in it, how a click finds its cell when cells overlap, and whether it is for show, such as a table display, or a view a GM plays in.

**Risk**: low. It is a way of drawing alone; nothing a world plays by changes, though it is a second drawing of every map, which must say what the first says.

## A token's picture from its definition

Found by docs/REVIEW_FEATURES.md, 2026-12-06. A portrait set on an entity is drawn on its token (see Pictures and sounds on the page in docs/page/playing.md), but a definition cannot give one, so every goblin a game defines is letters until the GM sets each. What other tools show first, a map of pictures, Charming shows only for the party.

Wanted: `token`'s `image`, as Not built on maps in docs/engine/maps.md foresees, naming a picture which content carries (see What MVP 52 left, for assets in content), so a definition's creatures each have it, and a portrait set in play still wins. A creature of a type with none stays as it is.

**Risk**: low. It adds an argument and a kind of asset in content; nothing which exists changes.

## A game system's compendium

Found by docs/REVIEW_FEATURES.md, 2026-12-06. Principle 5 says the GM never leaves Charming to look something up, and docs/features/principles.md marks it "Not yet": a definition is shown by its name inside a world, but nothing lists and searches a game system's spells, monsters, items and rules outside one, as virtual tabletops' compendiums do. A GM preparing a session, or a player choosing a spell for next level, has nowhere to read them.

Wanted: a page of a game system, opened from the first screen and the workshop, listing its definitions by type, searched by name and by what they say, each drawn as its sheet or stat block is in play, with a world's own and a layer's changes marked where it is opened from a world. Its text is the content's, so it can never disagree with the rules (see Rulebook Rendering in docs/features/rulebook.md, which it is the first part of).

**Risk**: low. It reads content and draws what the page already draws.

## Notes on entities, and a session's recap

Found by docs/REVIEW_FEATURES.md, 2026-12-06, and by docs/REVIEW_GM_NEEDS.md before it. Notes on the GM's map and a player's own notes are built; notes on an entity are not (PAGE.md, The GM's table on the page), nor a recap of a session from the Timeline (Communication in docs/features/communication.md). Notes in docs/features/notes.md says how they are seen and shared, and is marked to be decided.

Wanted:
* **A note on anything**: what an NPC wants, what the party owes them, a secret of a room; the GM's alone, or shared with some seats, as Visibility says; shown with the entity's sheet and found by search
* **A recap of a session**: from the Timeline between a session's start and end (see Sessions in docs/engine/seats.md), in words a player reads, what was met, fought, found and gained, which the GM edits and shows to the table, and the next chapter can read

**Risk**: low. Notes are off the rules (docs/features/notes.md: rules cannot read them), and a recap reads what is recorded.

## The GM's notebook, the party's journal, and the party's backstories

Asked for by the user, 2026-12-06, after a look for what the backlog had of backgrounds, notes and a scenario's background text. Notes on an entity, and a session's recap, are above; a player's own backstory, asked for as a character is made, is built in a fifth edition game (`BACKSTORY`, on its sheet's Notes page); a scenario's premise for the players, and its situation for the GM, are in Intro packs for game systems and scenarios. Three things none of those covers, each in Notes in docs/features/notes.md and not built:

* **The GM's notebook**: notes about no one thing, the campaign's threads, plans for the next session, why a ruling went as it did so the next is the same (GM Notes in docs/features/notes.md), kept with the world and carried into its next chapter, the GM's alone unless revealed. Today a GM has notes on the map and nowhere else, so these go outside Charming, which the GM should never need to leave (Principles at the Table in docs/features/principles.md)
* **The party's journal**: one the players keep together, the quest log, the loot and who they have met (Player Notes in docs/features/notes.md, "Party" in its Visibility and Sharing), which any of them may write, the GM may read, and which a library character takes nothing of, as it is the party's, not one character's. Two players writing at once must not lose either's words
* **The party's backstories, seen by the table**: a backstory a player writes is the game's to show or keep private (a fifth edition game's is its player's and the GM's), but nothing shows the party to itself: who each character is, their portrait, a line about them and what their player chose to share, in one place a player opens at the start of a session, e.g. a "Who's who" beside the party's cards. What is shared is the player's choice for each part, and the GM sees it all

**Risk**: low. Notes are off the rules; the journal written by several needs one rule for two edits at once, which is the costliest part, and the notebook a place in the world kept across chapters, as Chapters in docs/engine/worlds.md keeps a world's.

## What is coming, in view of the GM

Found by docs/REVIEW_FEATURES.md, 2026-12-06. GM Combat Tools in docs/features/combat.md asks for a view of future events: a scheduled event's time, a status ending, a recharge due, an ambush at the turn of the hour. The engine keeps them (Time in docs/engine/time.md); the page shows none, so a GM learns of each as it happens.

Wanted: on the Time tab, and beside the tracker in a fight, what is due next, in the game's own time, with what set it, each a link to what it changes. Moving or cancelling one is Not built in ENGINE.md's Time, and would come with it.

**Risk**: low for the view; cancelling and moving one is medium, as it is a new edit on the Timeline.

## Dice drawn as they roll

Found by docs/REVIEW_FEATURES.md, 2026-12-06. A roll is its numbers, and its dice in words in the Log (see Dice on the page in docs/page/asks-and-rolls.md, which marks pictures of dice and symbols Not built). Other tools draw the dice rolling, and players miss it: it is how a roll feels like their own.

Wanted: each die drawn as it lands, by its kind and its faces, a game's own symbols from its dice (see Dice notation in docs/dsl/dice.md), for whoever may see the roll, and turned off by anyone who would rather not. The faces are the server's; the drawing only shows them.

**The first is a slot machine** (the user, 2026-12-10), not dice bouncing round the screen, so Charming does not copy the model other tools use. Each die is a reel: a window in a row of them, one for each die of the roll, its faces running past and slowing until it stops on the face the server rolled, one reel after another, left to right. A d20's reel runs 1 to 20, a declared die's its own faces and symbols, and a die kept or dropped, as advantage drops one, is marked as it stops. Its outcome is said once the last reel stops. Wanted with it:
* **Where it is drawn**: beside what was rolled, in the roll's own place (the ask answered, the action's result, the Log's line), never over the map or the button under the pointer (see priority 1, the screen holds still)
* **Short**: a second or so in all, however many dice, so a fight is not slowed; a click or a key stops every reel at once
* **Off for anyone**: a setting of the user's own, and off where the browser asks for reduced motion (`prefers-reduced-motion`), with the faces shown at once
* **Dice of one's own**: a throw entered by hand is not spun, as the player has rolled already
* Other ways of drawing may follow later, as a user's choice

**Risk**: low. It is a way of drawing alone.

## An input's `min` over its `max`

Found by a check of DSL.md against the code, 2026-12-08. DSL.md said `charming-rpg check` refuses an action's input whose `min` is over its `max`, where it can see both, e.g. `min = 3` and `max = 1`. Nothing compares them: the loader refuses `min` or `max` beside `count`, and `repeat` without `count` or `max` (`crates/charming-rpg-dsl/src/load/behaviour.rs`), and `check/actions.rs` holds them to whole numbers alone. Such an input loads with no error. DSL.md now marks it Not built (see Several inputs in docs/dsl/actions.md).

Wanted: `charming-rpg check` refuses a `min` over a `max` when both are numbers written as they are, "input `targets` has `min` 3 over its `max` 1, so it can never be chosen" What the engine does when worked-out values cross, in play, is to be checked with it.

**Risk**: low. One check in the loader, with a test, and DSL.md's Not built line taken out.

## Other sign-in providers

Asked about by the user on 2026-12-09, and not for the alpha or the beta, which sign in with Google or Discord alone: the providers a group of players is likely to have, beyond Google and Discord. Dex is the broker, so a provider is easy where Dex has a connector, and Charming asks of each a stable id and, for an operator, a GM or `--oidc-allowed`, a verified email.
* **Twitch**: OpenID Connect, so Dex's `oidc` connector, with a verified email if asked for
* **Microsoft** (Outlook, Xbox): Dex's `microsoft` connector
* **Apple**: OpenID Connect, but its client secret is a JWT signed with a key Apple gives, which lasts six months at most, so it must be made again on a schedule
* **GitHub**: Dex's `github` connector; fewer players than developers have it
* **Others**: Facebook and Patreon by Dex's generic `oauth` connector, as Discord is; Reddit gives no email. Nothing from closed sites and tools (see AGENTS.md)

Not Steam: decided by the user on 2026-12-09, as Steam signs in only by OpenID 2.0, which is not secure enough, and gives no email.

To decide: which, if any, after Google and Discord; each is a connector file in `deploy/dex/` and a line of setup, as Discord's is.

**Risk**: low.

## A stream for every page after signing in: what is left

The user's own stream is built: `GET /api/v1/me/events`, held once by the page's shared worker for all of a browser's tabs, tells a member of a world that a session of it started or ended, on whatever page they have open (see Your own notices in docs/API.md, and The local model in PAGE.md). What is left is its other notices:
* **More to tell**: an announcement from the operator (with The server's operators: a message of the day, and mail to everyone); an offer taken (one sent back is told now, `offer_sent_back`), a draft answered, an invitation used, a level due and an edit sent back; and a design or a library character changed in another window, which the review of the page and the server keeping in step found stale until reloaded
* **A user with no page open**: told by the browser, as a notification they allowed, is a question of its own
* **The indicator**: the stream's mark in the bar (see The stream at a glance in PAGE.md) on every page with the user's own stream, not only a world's

**Risk**: low. A kind of notice each, which clients ignore if they do not know them.

## Who is online, in the GM's People: what is left

The GM's People and the party's cards say who has the world open, "here now" or "last here 20 minutes ago", kept in memory on the server, with a `presence` notice to the GMs (see SERVER.md and PAGE.md). What is left:
* **A seat by world token**: only a signed-in member is counted, so a seat played by a world token is never "here"
* **The Turns tab**: whose turn it is, marked with whether its player is here
* **To decide**: whether players see who else is here (a seat's own player, the party); whether a page hidden in a background tab counts as away (the page knows `document.hidden`); and a member's choice not to be shown

It is the first half of Attendance taken as it starts, below.

**Risk**: low. The page, and the server's presence counting a world token's seat.

## What MVP 55 left

MVP 55 published designs as scenarios New world offers their GM, kept test worlds few, and kept world files' definitions compressed, once (see Published scenarios, and Test worlds, in docs/server/api-server.md, and Old worlds in ENGINE.md). Left:
* **A published scenario's folder is never removed**, though it is unpublished or its design removed, as nothing counts the worlds which name it, and its id stays taken while it is there. Counting them, or a world keeping its scenario's files, would let it go
* **A published scenario has no pictures**, as a design keeps none yet (see Content Packs, and What MVP 52 left)
* **Play again checks "open" by the notices' stream**, so a world open in a client which reads no stream, such as a script using the API, is replaced as if it were not

**Risk**: low. Each is local to the server.

## What MVP 56 left

MVP 56 made archives, one format with a manifest for a scenario, house rules, a library character and a world, taken in through one Import (see Archives in docs/server/api-server.md). Left:
* **A character not checked says why only as it is imported**: the reason is not kept, so the GM it is offered to sees "not checked", as for any character made by hand, without why. A character changed in play since it was made reads as not checked too, as its played values differ from what its choices make
* **A character's portrait and history** are not carried, as a library character keeps neither yet (see A character's portrait and pictures, and A character's history, kept with the character); `character.json` has the place for them
* **A design's own pictures** are not carried, as a design keeps none (see Content Packs, and What MVP 52 left); a scenario's archive has `assets/` for them
* **A world whose game system the server lacks is refused**, as a design is, though its file holds its definitions and would play; only characters made for its seats, its next chapter and a change of house rules need the game system
* **Opening a closed world to download it** adds `GameResumed` to its Timeline, once, as any request to it does, so the first download of a world opened for it is not the same bytes as the next. It is not the download's alone: any request to a closed world opens and resumes it, and a download needs the `Game` for its manifest, so avoiding it is a question of what resuming means
* **`charming-rpg pack --world`** is not built: a world's archive is made by the server's download alone

**Risk**: low. Each is local, and none changes the format.

## The page drawn by Preact: what is left

Every screen of a world is drawn by Preact, the sheet too, and keeps its reader's place by itself (see Drawing with Preact in docs/page/module.md, and docs/STUDY_PAGE_FRAMEWORK.md), so `keepingPlace`, `placeOf` and `foundAt` are gone. What is left is the rest of the page, drawn by `el` and kept in place by hand, where the two ways of drawing meet at each helper both use, each a place to break:
* **The rest of the workshop**: most of it is drawn by Preact (see Drawing with Preact in docs/page/module.md); the Editor's lists still make pickers by `Picker.picker`, the picker's component in a box of its own. The builder's maps are drawn anew at each draw and put in by `Dom`, and an ending's reward fields are the `paramField` elements, put in by `Dom`, until `entities.js` is drawn by Preact
* **The dialogs' callers**: a dialog's body is drawn by Preact, and the Event Log, Look, the Timeline, How?, a move's warning and the users' screen's removals are described to it, but about 55 calls of `show` in 17 files still give it elements, put in by `Dom`, and the library's, the GM page's and the Editor's cards show a sheet by `nodes`. The workshop's `showDialog` is gone
* Then the `data-typed` marks, which `readAgainWhenBack` reads (`typingIn`), go, with the ways of keeping focus by hand which are left

**Risk**: low. Each screen moves alone, held by the page's tests, and changes nothing a player or GM sees.

## What a review of the event stream found

A review of every notice the event stream sends, on 2026-11-14. Left:

* **What a seat saw move is worked out at the end of a request**, not at each step. A request which walks something unseen and then shows it, such as a GM's batch of edits, still tells players the walk. Recording what each seat could see with each `Moved` entry, in the engine, would close it

Left until after shipping (the user, 2026-12-11). Batch 27 weighed it: every `Moved` entry is pushed inside a `TickRun`, on a scratch world, in six places, and a GM's batch is one `Edit::Batch` tick. **A**: record, in memory only and not on the Timeline, what each seat could see at each `Moved`, for the server to read, which costs sight worked out for every seat on every step of every game, the CLI and replays too; **B**: the same, only inside `Edit::Batch`, the one case known; **C**: leave it, as it needs a GM's batch which hides something and then shows it in one request.

**Risk**: low. Each is the server's or the script's alone.

## What the performance data of a session found

A fifth edition scenario played on the live server on 2026-12-03 by a GM and two players, AI agents using only the page, with its traces, metrics and log in Grafana (see The Grafana stack in docs/server/stack.md), and each wait a player saw timed against them; checked again on 2026-12-04 by route, with Tempo's span metrics in Prometheus, and in a browser for the first screen, making a character in a fifth edition game and opening the scenario's maps. Nearly everything was quick: an action, a roll or a check is answered in 0.1 to 0.8 seconds from the click, the server's part a few milliseconds, and a sheet opens in 0.1 to 0.2. What is left, after shipping, as none of it blocks a table:
* **Making a character in a fifth edition game on the page**: a stand-in is made apart from the character, so an option's own values cannot read the character, which no content needs yet; the levels after the first are not driven through the page; and a few clicks, such as Choose for me and the spellbook, still take 150 to 500 ms
* **Making a world**: the first of a game not loaded yet takes 1.2 seconds: 0.6 loading the scenario with a fifth edition game, 0.12 building its graph and 0.4 compressing

**Risk**: low. Making a character and a world are local.

## What a GM rebuilding a fifth edition scenario reached for

What the GM of What a GM rebuilding a fifth edition scenario found (Should ship) reached for and did not find, each a new feature, so after shipping by the feature freeze:
* **A trap's find and disarm DCs** in Add a trigger's A trap, as the book's flagstone is found on a DC 12 Search; the recipe A trap… has them (see What the play-test of MVP 51 found)
* **A trigger for one named creature**: "if Ovin reaches the altar, he rings the bone bell"; Who offers any character, holder, creature, monster or door, not Ovin
* **Where the party arrives on a map**: the fen's three ways in, and where a Move them to trigger puts them in the temple
* **The table's brief in the guide's first step**: how many players, what level, how long, the tone, which the encounter builder could then measure against (see A stand-in party on a fifth edition game)
* **The situation's hooks, content notes and player-facing text**, which docs/SCENARIO_DESIGN.md's step 2 asks for; content notes matter for safety
* **Someone to meet saying more**: captive as a side, starting hit points (Sesk at 12 of 33), hidden; "several of these here" outside an encounter; and its GM's note a line, not a paragraph
* **A copy of a character**, to make the second pre-made from the first
* **A place's light and how places join**, in the guide's places step
* **Kinds of treasure** in New item…, SRD 5.2.1's art objects and gemstones; and a licence chosen from a list in Download
* **Challenge rating filling XP** in the monster form (see A monster's form, what is left in What a review of the Editor found)

**Risk**: low to medium. Most are forms over what the language holds; a trigger for one creature and an arrival point may want a declared form (Language limits 7).

## A function's `let` worked out once

A function's `let` is put into what reads it as the function is loaded, so it names a value but does not save working it out: `turn_plan` reads `let.reach` three times and works out `attacks_in_reach` each time (b41-expr, 2026-12-14). Working each `let` out once per call needs a lazy memo, worked out on its first read, so a value safe on one branch alone, such as `let.reach[0]` after a length test, still costs nothing on the other; what the Timeline records of it, as a rule's `let` is recorded; and what Explain says of it. Measure a fifth edition game's slow paths first (Prepare's `covered_spell`, the smoke tests' steps). Also left: Detect Magic's ritual from the book reads `ready_abilities(self, entity_type.spell)` twice, and the module for the browser was not measured after `%` came in.

## Options an input leaves out, said

Sacred Flame's targets out of range are left out with no "too far" (B, the session of a fifth edition scenario of 2026-12-13): the options are filtered in the DSL, so the page never sees what was left out. An input form listing what it leaves out, each with why, is after the beta (the user, 2026-12-14).

## Deferred at the feature freeze of 2026-12-10

At the feature freeze of 2026-12-10 (see Shipping the MVP), what the sections under Should ship with it found that no numbered priority names, or that nobody at the table would feel in the alpha, came here, under the section it came from, which still holds the rest. Each keeps its words as they were, so a reference to it still reads; an item goes back to Should ship only by a numbered priority naming it.

From *Asking the operator to remove an account*, built in batch 62 (see Asking the operator to remove an account in docs/server/signing-in.md):
* **Part, not all**: whether a user may ask for less than the whole account, e.g. their pictures and sounds, or a character seated in a world, which today stays there for its GM

From *What the play-test of 2026-12-09 found*, which went whole on 2026-12-11, its reminder in rounds to Calendars and times of day:
* **Nothing reminds the GM of a surrender the scenario writes**: Ovin surrenders at 10 hit points in the write-up, and went to 2 with no reminder. A scenario's reminder on a creature's hit points crossing a value, or the GM told before damage which takes a creature past it, is to decide
* **The party wandered off**: a step onto the temple door took Wren in alone, with no warning; earlier the players spent six hours on the fens by mistake

From *What a session of a fifth edition scenario found*:
* **A scenario's own treasure is no item** (26). A fifth edition game's Give an item, Give gold and party's treasure carry loot, and XP is on the sheet (7, 29), but a scenario's own treasure, such as eggs or letters, is no item of a fifth edition game's

From *What the play-tests of 2026-12-04 found*, after shipping (the user, 2026-12-12):
* **Natural Recovery's free casting of a Circle spell**: Circle of the Land's Circle Spells are built (batch 42, `circle_spells.csv`), so the free casting is small, as Magic Initiate's is (`initiate_ready`)

From *A scenario's own characters: what is left*, which went whole on 2026-12-12, its words naming a character as it is now built in batch 32:
* **Kept with the player**: batch 28 recommends an ending offering the player a library copy, the world keeping its own

From *What the play-tests of 2026-12-05 found*:
* **Divine Aid's spells in the stat block's order**: they are listed with the GM's first, Dispel Magic and Lesser Restoration before Bless and Healing Word, not in the stat block's order: actions are listed by their file and place in it (Ordering in docs/dsl/language-rules.md), and the spells the GM applies are `monster_cast` in `monster_powers.charmrpg`, those the rules play an action for each kind in `monster_spells.charmrpg`, so the stat block's order needs the language to order actions by a value, or the kinds made one action
* **Still so from 2026-12-04**: comments left heading nothing by Take its maps; the recipe found only on the new block line
* **A request for time held** has no time limit; and a round in which no one took a turn still names no one
* **A picture fetched by address keeps no licence, credit or address**, so a CC BY picture cannot be credited without leaving the world; **a layer's picture is stretched** to the map's shape, off the grid
* **Likely when's statuses of one label**: two statuses with the same label, such as a fifth edition game's two "Mummy rot" and two "Life drained", are both offered, read alike
* **A side no creature holds yet is typed**, and so is a text attribute with more than twelve values, as a game declares no sides
* **New item…** asks for the kind's labelled numbers, but not its text or choices; its picker is tested alone, not through a long list of items; and only an item given as a reward can be made there, so Sesk's eggs and Ovin's letters cannot
* **The treasure's panel**: an ending which gives an item is not tested, as none in a fifth edition scenario does
* **The blocks run 3.7 to 4.9 screens** for one map file

From *What the play-tests of 2026-12-04 found*:
* **Take its maps** does not take out whatever else the GM may take out in a world and the design keep
* **Bless offered four versions**, Cleric and Life Domain at 1st and 2nd level, right by the rules (a domain spell always prepared, and the class's copy), each saying its source; four is still many for a newcomer

From *What the session of a fifth edition scenario of 2026-12-03 found*:
* **One throw of one's own dice may wait at a time** (not to build, the user, 2026-12-10): Ask... on the whole party gives each player their own ask at once, but a throw of real dice stops the tick at a Prompt, and only one tick can be stopped at a time (`world.stopped`), so the GM's second ask is refused until the first throw is in. Several waiting at once would need each stopped tick kept with its own replay; to look at again if play-tests with own dice keep meeting it
* **Actions after a fight**: the page does not show movement left before a walk is tried
* **Arrows**: a bundle of arrows is one item, "Arrows (18)", with no pieces of its own to give or sell

From *The workshop for a GM new to it: what is left*:
* **Blocks and maps** (the view is built, see Blocks and maps in MVP44.md): the picture does not show where the block the GM is in stands, such as a creature's point or a trigger's area
* **Someone to meet offers no species** (the user, 2026-12-07): its Who they are is every monster by name (`definition(monster)` in a fifth edition game's `recipes.charmrpg`), so a human, an elf or a dwarf, likely the people a party meets most, is not there: a fifth edition game's species are a character's choices (`species.charmrpg`), not monsters, and SRD 5.2.1's people, Commoner, Guard, Noble, Priest, Bandit and the rest, are humanoids of no species, which is the SRD's way, not a bug. Wanted, at the top of the list, before the hundreds: the everyday people, a species with a stat block, e.g. a human Commoner or a dwarf Guard, most likely the recipe asking for a species (any of the game's, or none) beside the stat block, with the common humanoids first; which needs the language to say an ask's definitions are offered some first, as it offers them only by name now (see A definition of a type in DSL.md, and Tags on a scenario's own items, spells and monsters, and lists grouped and sorted by them), and the made person to carry its species, as a character's does
* **The Editor is built round the game's insides**: "monster" lists four kinds of monster power before Monster; a monster is 3,600px of read-only fields which look editable, with raw `a;b;c` lists
* **The text pane** has no colouring (see The text beside the blocks)
* **Words**: entity, kind, block, trigger and region are the language's, met in the Editor and the blocks

From *What the user found in the workshop, and on a GM's first screen*:
* **Acting for a PC in a test world** (the user, 2026-11-29): testing an encounter, it is not clear how the GM plays a character in a seat and takes its actions. The page has it: choosing the character, on the map or the Party tab, puts it in Chosen, whose Act for them lists its own actions (see The GM at the table in docs/page/gm-screen.md). But a test world, made by Play with nobody else in it, says nothing of it, and nor does an encounter as it starts; and a turn coming to a seat with no player only says whose it is. A test world, and a seat's turn with nobody in it, want to say how, or offer the character's actions where the turn is shown
* **The operator page's card cut off, once** (the user, 2026-11-29): the top third of a card on Operator functions was not drawn, and came back by itself a moment later, with nothing reloaded. Most likely the browser's painting, as `users.js` draws the card once; worth looking into if it is seen again, with which card, the window's size and the browser
* **The back button, in the GM's views, does not always do what it should**, as reported. A player's example: "I clicked on wren and it opened in chosen, but when I hit the back button it goes back to the home screen listing the worlds and characters". So choosing someone, which opens them in Chosen, is a step the user expects Back to undo, and Back left the world instead. The page suggests why: only the character maker (`#draft/{id}/{step}`), the users' screen (`#users`) and the GM page (`#gm/<tab>`) push an address, and only the character maker and the workshop hear `popstate`. A world on the GM's screen has no address of its own, so Back leaves it for whatever came before; the workshop, opened from the first screen, is one entry since 2026-12-06, so Back from it comes to the first screen (see PAGE.md), but it replaces its address for each tab and file (`#design/{id}/{tab}`, `workshop.js`), so those are not steps Back goes through; and a draft made from a design's Party tab goes back to the design by `backToDesign`, not by its address. What is wanted is the GM's views given addresses, as the character maker's are, the one in Chosen among them, so that reloading, Back and a link each land where the GM was, with a page test of each

From *What rebuilding a fifth edition scenario in the workshop found*, which went whole on 2026-12-12, its play-test setting off no trap answered by Walk by the rules (see Actions on the map in docs/page/maps.md):
* **Starting the Goblin ambush** showed XP 100 with the far hall's undead ticked and 200 without, where the builder said 200. Start ticks only the party beside the encounter's creatures now; the XP, which looks like the undead counted on the party's side, is to check

From *What building a fifth edition scenario with the Party found*:
* **A design is not a scenario on the first screen.** A scenario's graph lists the server's scenarios, not designs, a design's graph being in the workshop's Graph tab, not on the first screen. A design called a fifth edition scenario reads as the server's scenario of that name (see Removing a design from the first screen, and The Workshop's designs on the first screen, for what is left)
* **The party is not the printed party**: the printed Novice, a seat with no class made by the choice process in play, is made in the Party by Add an open seat since batch 48, but at level 1, not 0 (An open seat's level, in What a new GM building a fifth edition scenario found, and A seat with no class, in Making a character: what is left)
* **The GM's screen at a phone's width** is not for running a fight: End turn is far down the page, the Turns box overlaps what follows, and tokens are too small to tap. A GM is expected at a desktop, often with two monitors, so the screen's parts in windows of their own (see The players' windows) matter more than a phone's layout
* **Signing in again** after the browser restarts, which may be the test's own browser profile

From *What a new GM building a fifth edition scenario found*:
* **The Detect Magic** the tester saw prepared on Tamsin, a dwarf, was not reproduced

From *What MVPs 47 and 48 left*:
* **Move them to a place made in play** has no key for `entity.<key>` to name, so only a place the scenario names is offered, and the form says why. Left as it is for now (the user, 2026-12-21): giving such a place a key as it is made would change what a world stores
* **Not tested**: Help's Advantage on forcing the temple's slab, which is the `check` effect's for any door and not new

From *What a session of a fifth edition scenario found*:
* **The third session** (37 and after), what is left of it: `charming-rpg check` passing `row.X` of a table whose empty cell is `null`, where the type's attribute has a default: `use_power` read `row.REPLACES_ATTACK` and only a test of every monster found it, as the attribute's default applies to the definition and not to the row. Looked into on 2026-12-07: the checker's shapes carry a type and not whether it may be null, and a row's shape forgets its table, so a warning needs a shape which may be null, or each loop's table and its columns with empty cells and no default, through every match on `Shape`

From *What a session at the table found*:
* **Smaller** (20, 24 to 27, 29): the monster stat block starts 263px down Chosen at 1366x768, measured on a page test's ogre, not one of a fifth edition game's; the Timeline has no search or filter; the GM's mode changes in one click; the sheet covers the map; tokens are two letters at small zooms
* **A fifth edition scenario's other characters**: Brannoc, Tamsin and Wren are written by hand, with no kit or gold
* **Not yet checked**: Light asks for no object, as no spell of a fifth edition game's targets an object, nor does an item shed light. A zombie the rules played ended its move on the wrong side of a wall: not reproduced in five placements by a fifth edition scenario's wall, each going round it, at most by a diagonal step round a wall's end, which SRD 5.2.1 allows; to look at again with the map and places it happened on

From *What the play-test of MVP 50 found*, which went whole on 2026-12-12, its attunement's hour broken off built in batch 31:
* **Add…'s attributes field is as stored, in JSON**, the last of giving a character an item in play, which is Give an item… on Chosen now (see The GM at the table in docs/page/gm-screen.md)
* **No form makes an ability**: the Ring's secret Radiance had to be one of the game's own, Radiant Strikes, as the Editor has no kind for an item's power with a form
* **Explain** can cover the "(derived)" text of other rows, and some values in a very small dialog
* **An item opened from a sheet**: an ability a ring gives is listed among class features
* **Healing in a fifth edition game's Log**: nothing in a fifth edition game or `content/layers/` halves healing, so a halved roll's words are untested

From *What the play-test of MVP 51 found*:
* **A game item's value is not on its own form.** A Potion of Healing heals by its type's default, `HEAL_PLUS`, so its own form has nothing of its healing: the GM went through The game's rules > Actions > drink_potion > Kinds of thing > potion > `HEAL_PLUS` > Change… > Put it in its place, about 16 actions and three dead ends. A definition's form wants the values it takes from its type's defaults, to change for it alone, or for every one of its kind
* **The game's rules speak the language**: "Kinds of thing" lists `background`, `kit_choice`; an action is `action drink_potion`, its parts `input "potion"` and `effect "heal_dice"`; values say "as the language writes it", `input.potion.HEAL_DICE`; a patch is named `change_attribute_HEAL_PLUS_of_potion`, and the world's What they change now says `replace block attribute.HEAL_PLUS of entity_type.potion` and `table.items["stone"]`. The labels the game gives its kinds and attributes would do for most
* **`SETS_TO` shown as stored** on the GM's own item, from the tester's own house rules (not checked)
* **A GM offers a layer to a world's players**, so they can make a library character with it before a seat is theirs (a player can make a character with a GM's layer only for a seat of a world which has it, see Content Layers in docs/dsl/content-layers.md); and a GM's layer changed in the workshop reaches a world only at its next chapter or change of house rules
* **My Players: who, and to whom**: a player's characters are shown to all the GMs of their worlds, or none; showing one to one GM alone, and a GM's players kept once they leave the GM's last world, or before they join one (an invitation not yet used), as a group the GM plays with, would each need the users' store to know of a GM's players apart from worlds (see Who can reach a character in docs/server/users.md)
* **Explain of a value worked out from a patched one**, such as the hit points a changed potion healed, names the action, not the house rule; and Explain's reading of a value of an entity since removed still says `ERROR`, as no current value can reach it
* **The editor's forms for a new item or species**: a column's help still lists ten functions and files; "Sets" and "Sets to" say nothing without their help; the preview leaves out the save bonus and resistances; and the Editor marks nothing the layer changed
* **Draw the maps rewrites the map's file** as it is taken back: the author's section comments are left in a heap after the new triggers
* **Add a trigger's Who**: a game whose kinds have more than one top, such as Bonk's hero and foe, still starts at "Any character", so a trap made there in haste spares the GM's creatures, as no choice says everyone. It needs a new kind of `who`, anyone on the cell, `{"kind": "anyone"}` beside seats, an entity and a type, written with no type test and read back as made on the page: a change to the API's shape, to decide
* **Taking a part out**: nothing lists a map's triggers, doors or traps to take out: Places and maps has none, and the Editor no kind for them
* **Playing a test world** opens on the fen at 40%, tokens about 16px and labels unreadable; "Move them to" names a map, not where on it

From *What the play-tests of 2026-12-02 found*, which went whole on 2026-12-12, what was left of it built or not reproduced (the GM's page once stopping drawing while it said live is under Flaky behaviour on the page):
* **"Level 2: …" was never seen in Your characters**, as the level never applied, which it now does; to be seen again at the table
* **Add to the world's card for a monster** is a live creature's, hit points, AC, "Statuses —" and a stray "!", with no CR, size, speed or attacks, which a GM chooses a monster by
* **The Land tool** starts on Terrain, its grounds one flat list from "Slate roof", the tile sets' boxes jump as ticked; stone walls end in round caps, corners like pipe elbows, their stones like the road's cobbles
* **Still so from earlier**: the GM seeing each event twice (What the play-test before going live found), with nothing saying an offer waits; and tokens unreadable at 40%

From *What the play-test of giving found*, which went whole on 2026-12-20, its give commands found on To hand by the scenario's table:
* **Worn magic items**: the powers of the special magic weapons, armour and shields beyond a bonus, a Resistance or a status, such as Flame Tongue's fire, are the GM's, as other magic items' are; donning armour in an Encounter, minutes of rounds, is not offered; armour training is played but for Initiative, a wand's spells cast in armour untrained, and a shield worn untrained still giving its AC (a fifth edition game's PLAN.md); a pair of boots or gloves is one item, so Paired Items does not arise
* **A Resistance chosen by the GM**: the GM is not asked, at the give, whether to roll or choose the damage type of a Ring or Armor of Resistance, or the dragon of Dragon Scale Mail (see Random tables in docs/dsl/tables.md)
* **Add to the world and Move**: Add asks attributes as stored, in JSON
* **The sheet loses its place**: it goes back from Inventory to Character after a give (not found by reading the code, as the sheet remembers its page; to reproduce on a fifth edition game)
* **Smaller**: a Spell Scroll costs 30 GP, a cantrip's scroll, the least of SRD 5.2.1's, as it is one item for every spell and cannot know its spell's level, which its cost wants; an item of varying rarity, a Belt of Giant Strength or magic ammunition, costs its least costly kind, its card saying "from"

From *What a GM making and playing The Toll House found*, which went whole on 2026-12-12 (the Soldier's gaming set is the GM's, see PLAN.md in a fifth edition game):
* **Fog from the guide**: a fifth edition game design with fog, which the guide gives by default, has not been played
* **Doors on the map, by hand**: which kinds the tool offers is read from the recipes' `make` text, an entity `at` a line they ask for, as the model keeps each `make` as text, not parsed (see Tools for the GM in docs/page/maps.md)
* **What the forms cannot make**: an ending reached by a rule (Add a trigger has no "End the scenario", and the ending form no rule), so only the GM ends a scenario made with forms; a trap which only the party sets off; an encounter's treasure as items and coins the page hands out, not text; where the party starts, and its level and size, which the guide never asks
* **Treasure and rewards**: plain Bite and Slam, monsters' natural weapons, are still offered as items in the rewards' item list, which a filter on a definition parameter, or a mark on a definition, would leave out: a change to the language, as the list is every definition of a type extending `item`, and Bite and Slam are plain weapons of CATEGORY "natural" which monsters hold in a weapon slot
* **A turn on a phone**: the dock, the sheet of actions over the map and housekeeping folded out of a fight answer most of what was found here; not tried since is a creature's card tapped on the map, which opened four screens below it, and a swipe over the map zooming it, not the page
* **The party's tokens are all one blue** (who is who at the table; a creature on no side is drawn ochre, Yield is offered in a fight, and an attack on one who is no foe asks first)
* **The sheet**: no subclass named (Champion), no weapon masteries, so a fighter built with none for the greatsword he carries found out by a miss; the Journal keeps the last 20 events
* **Own dice** are off for players until the GM finds the setting in People, so the trap's save, initiative and the first attacks were rolled for them (see Own dice: what is left)
* **The home page and the workshop**: the recipe dialogs' maps have no names on them
* **Between the features**, found in a second, shorter play-test of The Miller's Cellar: a door made by recipe opens from So far in the text, not the form; other centred dialogs which grow may move under the pointer as the recipe's did; the warning is in the program's words, its advice runs on without a stop, and its Show me opens the text at the top, not at the door; the Log says nothing of moves; and the trap recipe asks for its damage as dice, "1d10"
* **Rules to check**, each found and not yet checked against the content: the spells played from the spell tables' patterns, most of them, are not held to the caster's own sight (SRD 5.2.1 says "a creature that you can see"), and `can_see` is a line of sight, blind to darkness and invisibility; Sacred Flame asks for its damage before the save, as every save spell of a fifth edition game's does, since an action's rolls are all made before its effects, the save in a rule on its target, so asking after it wants a roll put off, or a second event back to the caster, which the language has not; and the Event Log calls the captain "Something" in its earlier lines once she was out of sight (see the party sharing sight, in the priority pass under Shipping the MVP)
* **What MVP 49 left**: **Add…** on a map in a design's test world, with its point, line or area from that map (the recipe's dialog draws the map itself, and a recipe made from a test world would write into the design while the world is open); one undo across files, where an encounter wizard's Done, or a recipe, writes two (each file is a step of the workshop's history); the guide's fights step cannot say "it has none", as Skip keeps nothing, so it stays not done; **Show me** goes to the line in the text, not to the field at fault in a step's panel; Someone to meet's trigger is a circle of 10 feet round the point and does not follow the person, as a made block cannot name an entity another makes; a `make` takes only fixed values, so a choice by a yes or no is a recipe of its own, as `door` is; the scale of a new place is that of a map the design has, else 5, as a game says no usual scale for its maps

From *What a play-tester found as a UI/UX specialist*:
* **The helper and the brief**: the play-tester asked for a way to wait after signing in (waiting for the network to be quiet never ends, with a notice stream open); a command to answer the browser's own confirm boxes, such as Remove a world's; a shorter `look`, listing less of what is out of sight; and briefs which say to switch the GM to manual first. `audit` missed the header's Log button repeating the Log tab, and cannot see what moves

From *A new user's first look: what a UI review found*:
* **A tour on first signing in, and flows to launch again** (feedback passed on by the user, 2026-12-09): the first time someone signs in, after the first sign-in page (MVP62.md), a short tour of the first screen, the page greyed but for the one thing it points at, a step at a time: "here is where you choose a game system", "here is where you join your friend's game", and for a GM, New world and the workshop. Wanted:
  * **Flows anyone can launch again**, from Help and beside what they explain ("Show me how to join a game"), each a few steps of the same spotlight, so a tour is not only for the first evening; a tour can be skipped, and is never shown twice unasked
  * **Which flows are launched most**, as a sign of where the page is hardest: each launch counted by flow, on the server, with no record of who launched it, shown to the operators on Operator functions, and said in What is kept about you (`crates/charming-rpg-server/welcome/kept.md`). The flows launched most are where the design has hiccups, and what a play-test should look at next
  * **For whom**: the feedback's own caveat is that friends invited to a group's server may find most of it alone; the tour matters more as strangers sign in with Google or Discord (see Signing in with Google or Discord alone: what is left), and the counts are of use from the first evening
* **The game picker's words**: a fifth edition game's description still ends with its licence line, the SRD's attribution, as the page shows a game's licence nowhere else; a place for it, such as a game's details, is to decide
* **Which games are real**: a scenario is not marked by its game's kind (see What a game system is for in DSL.md); a fixture is not left out of every list unless the server is started to show them; and the page tests have no real game, so games first is tested on made-up systems alone
* **One style**: rounded, cut and square corners, and three styles of heading, among the first pages; the headings' typeface is whichever serif the computer has, with no web font

From *What players said of making a character*:
A player, on 2026-11-29, playing with point buy in a fifth edition game's character maker: **"I thought increases happen on even not odd."** In SRD 5.2.1 a modifier rises at each even score, (score − 10) ÷ 2 rounded down, so 8 and 9 are both −1. A fifth edition game works it out so (`floor((self.STR - 10) / 2)`, `creatures.charmrpg`), and `creation.js` has no modifier of its own, so not yet known is what the page showed: a modifier rising at an odd score, which a step showing it worked out some other way would do; point buy's costs, which rise at 14 (`point_costs`, `creation.charmrpg`), read as a modifier; or the species' or background's increases landing a score on an odd number with nothing said that the point is wasted until the next. Making a character by point buy, watching each score's modifier as it goes from 8 to 15, would say which
Play-testers also say **making a character is sometimes slow to answer**: now and then a choice takes a while to show, in a fifth edition game. Not yet measured or reproduced. Two things seen already may explain it: a draft request replays the character three to six times (see What a third pass over the code found), and a step clicked before the last choice is saved, which `creation.spec.js` once lost a raise to (see Running the page's tests automatically). Timing a draft request in a fifth edition game, at each step, would say which.
The user, on 2026-12-02, of the review before a level is applied: **"what does this mean: d8 hit dice left 4 → 5"**. It is right by SRD 5.2.1 ("Each time you gain a level, you gain 1 additional Hit Die", Character Advancement), and the value is labelled in the SRD's words, "Hit Dice (d8) left". The review does not say why a value changed, "one gained with the level", or what Hit Dice are for (spent in a Short Rest to regain Hit Points), as a newcomer meets them here first; whether that is the label's, the level's own text, or the review naming the rule as Explain does, is to decide

From *What a third pass over the code found*:
* **Six files authorise by hand** (`members.rs`, `offers.rs`, `records.rs`, `worlds.rs`, `discord.rs`, and the signed file route in `assets.rs`), each for a reason `BY_HAND` in `api/extract.rs` gives, as who may ask hangs on the query, the channel or the invitation. Every other route asks for who sends it by an extractor, and a test refuses a handler which reads its request by hand (see Adding a route to the API server in docs/DEVELOPERS.md)
* **The table's sheet detail is fetched again on every key in its search**, as a review read it; a second reading, on 2026-12-01, found `Detail` reads again only when the entity or the model changes, so a play-test should say whether it still happens
* **A step's mode is kept as four flags**: `ChooseStep`'s `learn`, `ready`, `advance` and `to` are read once, as a `StepMode`, by every reader, but the model keeps the flags, as definitions are kept in world files and a change of their fields needs a new layout. The next layout could keep the mode itself
* **Where something waits**, time, a chapter's event and leaving read `waiting()` and say "Waiting for …: …" in words of their own, where the guard before a tick is one (`prompt_refusal` and `tick_refusal` in `run.rs`). `record_sent_back` has no guard, by choice: it writes a note and starts no tick, and its caller does not read what it gives, so a guard would lose the note
* **`CommandDef` and `AskDef` share eight fields**. A struct both hold would reach the engine, the API and the checks for no change in what they do, and the world files' layout would see it as a change
* **`SheetButtonModel`** has an option, a command, an ask and a reason, of which one kind is set, beside `unavailable`, which goes with an option or a command. An enum tagged by kind would change the JSON a client reads. (`StepView.kind`, `TriggerModel.on` and `ParamOffer.kind` are enums now, giving the same JSON)
* **`game/turns.rs` and `game/edits.rs`** are some 1,400 and 1,200 lines; the GM's edits and a player's own could be apart

From *What the play-test before going live found*:
* **A blank seat looks like a character**: Level 0, 1 HP, a token on the map. Nothing in the engine or the API says a seat's character is still to be made: a seat is a scenario's entity with its defaults, so it needs a declared form, e.g. a seat to be made, in the language (Language limits 7)
* **A fifth edition scenario's maps: what is left of their loading** (the user, 2026-12-02): about 1.3 seconds busy as the fen opens, 0.6 working out its masks and 0.65 drawing its pictures through them on a canvas of 4096 by 3352, which a worker with an `OffscreenCanvas` would take off the page (drawing the map on the server instead was measured on 2026-12-05 and is slower: 1.8 seconds for the fen, and 5 to 40 MB to send, with a key for each viewer's fog, so it is not taken; see Blocks and maps in MVP44.md); and each picture is sent `no-cache`, so each opening of a map asks for its 14 again, answered `304`, where a stamp in its address, as the page's modules have, would let it be kept for good. The large PNGs in each set's `.art/` are not served
The helper: once a world's window is open, `pw.mjs` drives that window, not the page.

From *What the play-test of MVPs 55 and 56 found*:
* **Import**: Import's preview names a game system the server lacks by its id, as there is no name to give
* **Painting**: the Draw the maps banner goes once Maps is saved; Dais reads as ice, Wet stone as a pit, Reed and wattle as one pole at a small scale; the encounter builder's map draws no grounds

From *Chat and voice: integrated, never built*:
* **Offered where the GM looks**: linking a world is found by a GM setting up a world for the first time, e.g. a step of New world or the GM's first screen, not only in the world's settings
* **Any place to talk**: the voice channel is Discord's alone. A link to wherever the group meets, Zoom, Google Meet, Jitsi, Mumble or a Discord channel, kept as the voice channel's is, with nothing joined
* **A way out for the rest**: one service besides Discord is another poster (MVP38.md's poster is written for it). Matrix and Slack take a webhook much as Discord does. A plain JSON webhook, of what the players' channel is told, would let a group join anything else, with a bridge of their own, documented in docs/API.md

From *What a session at the table found* (the user, 2026-12-10):
* **Deciding a roll further back than the latest**: the GM decides the latest roll, and a secret ask's (see Deciding a roll in docs/engine/gm.md); an earlier one would take the later ticks again, which changes how ticks replay and what the Timeline holds. The GM can undo and decide the latest

**Risk**: as each section it came from says; none is high.
