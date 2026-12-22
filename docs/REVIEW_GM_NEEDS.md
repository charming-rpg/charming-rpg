# What a GM needs, against what is built

A check, on 2026-11-09, of what a GM needs to know and to do while running a game, at each stage of a session and in games played differently, against what Charming has built and what MVP 34 is building. GM Combat Tools are a must-have (see GM Combat Tools in docs/features/combat.md).

docs/REVIEW_GM.md came first. It ran one fight in a fifth edition game on the page, and compared it with what GMs say of other tools, and MVP 34 came from it. That review is sound for what it looked at. But a fight in a d20 game is one stage of one kind of game, and MVP 34 is the GM's page for every game system. This check asks what that review could not: what a GM needs outside a fight, and in games with no turn order at all.

## How it was done

* **The games**, chosen to be played differently from each other:
  * **A fifth edition game** (a fifth edition game): turns by Initiative, hit points, armour class, conditions, monsters with stat blocks
  * **a card-initiative game**: cards dealt for Initiative each round, Shaken and wounds, bennies, morale for groups of extras
  * **a percentile-roll game**: d100 under a skill, Sanity, investigation, the referee rolling in secret for what the players must not know they missed
  * **a clocks-and-position game**: no turn order, the GM sets position and effect before a roll, clocks, stress and harm, the crew's heat
  * **A graded-move game**: no turns, the conversation passes the spotlight, the GM makes moves when a roll misses, 2d6 with three grades
* **What GMs need**: from how these games are played, by their published rules and as GMs run them at the table. Not a new survey of what GMs say; REVIEW_GM.md's survey of other tools stands
* **What is built**: from REVIEW_GM.md, FEATURES.md, BACKLOG.md and the MVP documents, and steps 1 to 3 of MVP 34 (forms, places, and the turn order as a tracker)
* **Each need is marked**:
  * **Built**: on the page today, or content can do it with what is built
  * **MVP 34**: in its draft, with its step
  * **Planned**: in another MVP document, FEATURES.md or BACKLOG.md
  * **Missing**: in none of them
  * **Excluded**: an MVP document left it out on purpose
* **Not looked at**: managing the people of a world (seats, invitations, approvals), which REVIEW_GM.md covers; chat and voice, which Charming integrates and does not build (see Chat and voice: integrated, never built, in BACKLOG.md)

## Verdict

MVP 34 is right for a fight with turns, in any game which has one. Forms are general: a fifth edition game's hit points, a card-initiative game's wounds and a clocks-and-position game's harm are each a game's own line, and nothing in the engine names any of them. Steps 1 to 3 built what they set out to.

Three things are wider than MVP 34, and two are gaps in it:

1. **A GM's most common act in most games is "roll for it", and it is missing.** In a percentile-roll game, a clocks-and-position game and a graded-move game, the GM asks a player for a roll many times a scene: which skill, how hard, and in a clocks-and-position game the position and effect. Charming has the parts (actions with inputs, Prompts, commands on a selection, which roll for the ticked), but no way for the GM to ask a player to make a roll, as the player's own decision. Today the player must find the action, or the GM rolls for them through a command
2. **Not every game has turns.** In a clocks-and-position game and a graded-move game the GM's hub is the scene: who is present, the clocks, and who has had the spotlight. MVP 34's tracker is for a fight. Its world list by place and its party panel can be that hub, but neither is built yet, and the party panel is not in MVP 34's suggested order at all (see Changes to MVP 34)
3. **What runs out cannot be seen.** How long a status has left, concentration, uses left, legendary actions, bennies, clocks. Content can put a count in a line, and a form can read how long a status has left, as `instance.left`; nothing showed it, and the page cannot start a status with `lasts` (see REVIEW_GM.md). (Corrected the same day: this said a form could not read it, which was wrong; `statuses(e)` in DSL.md gives `left`.)
4. **The party panel has no place.** MVP 34 says it draws the seated characters by their `card` and the scene's other creatures by their `line`, but its table of places has no `party`, so a form cannot tell it apart, and there is no step which builds it
5. **Secret rolls are excluded** (see Visibility in docs/engine/visibility.md), and a percentile-roll game is hardly playable without them. A referee rolls for what the investigators notice, so they do not know what they missed. Passive Perception in a fifth edition game is the same need, met by a number the GM reads

## Before the session

| What the GM needs | Games | Charming |
|---|---|---|
| Choose who a fight is against, and how hard it will be | a fifth edition game, a card-initiative game | **Built**: choosing who takes part, and difficulty from a function the game names (The GM in docs/engine/gm.md, Turns and Encounters in docs/engine/turns.md) |
| Monsters and NPCs ready to use | All | **Built** as content definitions. **Planned**: quick NPC creation and templates (docs/features/characters.md); onto the map and into turns in one step (the next GM MVP, The GM's table on the page in docs/page/gm-screen.md Excluded) |
| Maps with walls and light | a fifth edition game, a card-initiative game | **Built** by hand (Maps in docs/engine/maps.md). **Missing**: importing Universal VTT files (REVIEW_GM.md) |
| What will happen at a time, or when something is done | All | **Built**: scheduled events and triggers (Time in docs/engine/time.md, Maps in docs/engine/maps.md). **Planned**: a view of what is coming (GM Combat Tools in docs/features/combat.md) |
| Random tables: wandering monsters, oracles | a fifth edition game, progress-track games, a card-initiative game | **Built** as tables and rolls in content (Tables in docs/dsl/tables.md), which a command the game offers the GM can roll on |
| Notes: what each NPC wants, the secrets of the place | All | **Planned**, and to be decided (Notes in docs/features/notes.md) |

## In any scene

| What the GM needs to know | Games | Charming |
|---|---|---|
| Who is here, and where | All | **Built** on the map. **MVP 34**, step 6: the world list by place, the scene first |
| How each player character is, at a glance | All | **MVP 34**: the party panel, by cards, with no step yet (see Changes to MVP 34) |
| What the players can see and know | All | **Built**: visibility, fog, and seeing as any character (Visibility in docs/engine/visibility.md, Maps in docs/engine/maps.md) |
| Clocks and progress tracks | a clocks-and-position game, a graded-move game, a progress-track game | **Built** as attributes, drawn by a `track`. **Planned**: an attribute with a maximum (MVP36.md). A clock which is not a character's, such as the crew's heat or "the guards are alerted", has no place on the page but a sheet of its own |
| Resources the table spends: bennies, stress, fate points, hero points | a card-initiative game, a clocks-and-position game, a fate-point game | **Built** as attributes, and in a line. **Planned**: Budgets as a declared form (BACKLOG.md) |
| Who has had the spotlight | a clocks-and-position game, a graded-move game | **Missing**. Turns are only in an Encounter. Content could count it, but the page does not show it |

| What the GM needs to do | Games | Charming |
|---|---|---|
| Ask a player to roll: which skill, how hard | a percentile-roll game, a clocks-and-position game, a graded-move game, and a fifth edition game's ability checks | **Missing** (see Verdict 1) |
| Set position and effect, or a difficulty, before the roll | a clocks-and-position game, a fifth edition game | **Missing** as the GM's step. Inputs on an action are the player's to give (Several inputs in docs/dsl/actions.md) |
| Roll in secret | a percentile-roll game, a fifth edition game | **Excluded** (Visibility in docs/engine/visibility.md). A roll is seen by whoever may see it, as content says; the GM choosing to roll in secret is not built |
| Roll for an NPC, or act for one | All | **Built**: acting for any entity, with its real options (The GM's screen in docs/page/gm-screen.md) |
| Show something to the players: a clue, a handout, a hidden door | a percentile-roll game, all | **Excluded**: revealing something to players (Visibility in docs/engine/visibility.md, The GM's table on the page in docs/page/gm-screen.md). Notes and handouts are to be decided |
| Make a ruling, or put a result right | All | **Built**: edits, and undo of whole ticks with the dice (GM edits in docs/engine/gm.md, The GM in docs/engine/gm.md). **Excluded**: changing a roll or result as it is made (The GM in docs/engine/gm.md) |
| Pass time, or hold it | All | **Built** (Time in docs/engine/time.md) |
| Make a GM move when a roll misses | a graded-move game | **Built** as the GM's commands, which content offers. The page lists them all; none is suggested by what just happened |

## In a fight or a conflict

| What the GM needs to know | Games | Charming |
|---|---|---|
| Whose turn it is, and who is next | a fifth edition game, a card-initiative game | **Built**, MVP 34 step 3 |
| Who is hurt, and how badly | All with a fight | **Built**, MVP 34 step 3, by each game's line |
| Rough health for players: Bloodied, Shaken | a fifth edition game, a card-initiative game | **Built**, by `visible` in one form (MVP 34 step 3, and a fifth edition game's monster line) |
| What a monster can do | a fifth edition game, a card-initiative game | **MVP 34**, step 5: a stat block by its own sheet |
| Conditions, and how long they have left | a fifth edition game, a card-initiative game | **Built**: statuses as chips in a line. **Built** as content: how long is left, as `instance.left`. **Missing**: `lasts` on the page (REVIEW_GM.md) |
| What the rules just did | All | **MVP 34**, step 8 |
| What is left: reactions, legendary actions, ammunition, power points | a fifth edition game, a card-initiative game | **Built** as content in a line. A fifth edition game's monster line does not show legendary actions yet |
| Who is dying, and their death saves | a fifth edition game | **Built** on the character sheet. Not in a fifth edition game's line yet |
| The chance of hitting a target | a fifth edition game, a card-initiative game | **MVP 34**, step 7: a target's card |
| Initiative dealt as cards, each round | a card-initiative game | **Built**: decks, and `rolled = "each_round"` (Decks and making entities in docs/engine/decks.md, The GM in docs/engine/gm.md). The tracker shows what was rolled; a card drawn would show as its value, not as a card |

| What the GM needs to do | Games | Charming |
|---|---|---|
| Damage or heal in one step, by the game's own rules | All with a fight | **MVP 34**, step 4 |
| Start or end a condition quickly | All | **Built**, from a list of 53 in a fifth edition game. **MVP 34**, step 6: by search, conditions first |
| Run something on many at once: a save, damage to all | a fifth edition game, a card-initiative game | **Built**: commands on a selection (The GM in docs/engine/gm.md) |
| Move a turn, delay, ready, skip | a fifth edition game, a card-initiative game | **Built**, except skipping a turn (GM Combat Tools in docs/features/combat.md) |
| Bring in reinforcements, onto the map and into the turns | All with a fight | **Excluded**: the next GM MVP (The GM's table on the page in docs/page/gm-screen.md) |
| Groups of extras who act and break together | a card-initiative game | **Built**: group Initiative (Turns and Encounters in docs/engine/turns.md). Morale is content |

## Investigation and talk

| What the GM needs | Games | Charming |
|---|---|---|
| Who knows which clue | a percentile-roll game, a clocks-and-position game | **Missing**, but as content: an attribute, a status, or a container of what each has found |
| A secret check on the players' behalf | a percentile-roll game, a fifth edition game's passive Perception | **Excluded**: secret rolls (Visibility in docs/engine/visibility.md) |
| Sanity, stress and other harm to the mind | a percentile-roll game, a clocks-and-position game | **Built** as content, the same as hit points |
| What an NPC wants and how they feel about the party | All | **Planned**, to be decided: notes |

## After the session

| What the GM needs | Games | Charming |
|---|---|---|
| What happened: a log, a recap | All | **Built**: the Event Log and the Timeline. **Missing**: a recap of a session, to be decided (Notes in docs/features/notes.md, The GM's table on the page in docs/page/gm-screen.md Excluded) |
| Experience, levels and advances | All | **Built**: advancement with the GM's approval (Advancement in docs/engine/characters.md) |
| The world going on to the next adventure | All | **Built**: chapters (Chapters in docs/engine/worlds.md) |

## Changes to MVP 34

Small enough to make before step 4. All four were made the same day: the `party` place, the party panel in step 6, How long a status has left, and a fifth edition game's content.

1. **Add `party` to the places**: the party panel draws the seated characters by their `card`, so a card can read `place.name == "party"` and show a character's resources there and not on a target's card
2. **Give the party panel a step**, beside step 6's world list: it is the GM's hub where there are no turns, and the tracker's partner where there are
3. **Show how long a status has left**, with `lasts` when the GM starts one. `instance.left` was already in the language, as this check missed; it needed showing, not adding
4. **A fifth edition game's lines say more**: legendary actions left on a monster's line, and death saves on a character's at 0 hit points, as content. A test that the language is enough, not new work for the engine

## For the backlog

Riskiest first. All five were added to BACKLOG.md the same day, each in its section by risk.

1. **The GM asks for a roll** (medium to high risk, high value). The GM chooses a seat or several, an action of the game's, such as a check with a skill, and the inputs the GM sets, such as difficulty, or position and effect. Each player gets a Prompt and rolls it as their own decision, with their own reactions. Prompts with options (A choice in a reaction in docs/engine/rolls.md) and giving an action (The GM in docs/engine/gm.md) are most of it. It may change how an action says which of its inputs the GM sets, which is why it is risky
2. **Secret rolls by the GM's choice** (medium). Excluded from MVP 6.5, and needed by a percentile-roll game and by any game with perception the players must not see. Visibility of a roll is built; choosing it when the roll is made is not
3. **Clocks which belong to no character** (medium). The crew's heat, a countdown, the alarm. Today they are attributes of some entity, with a sheet of their own. With an attribute with a maximum (MVP36.md), a clock is a `track`; what is missing is where the page shows it: the scene, beside the tracker
4. **The spotlight in a scene without turns** (low). Who has acted in this scene, for a clocks-and-position game and a graded-move game. Possibly content alone, shown in each character's line
5. **GM moves offered after a miss** (low). Commands which a graded outcome suggests to the GM, in a graded-move game, from the grade the rules already know (Outcomes in docs/dsl/rolls.md)

Already in documents, and confirmed by this check: quick monsters onto the map and into turns; revealing to players and handouts; notes and a recap; a view of what is coming; Budgets as a declared form; skipping a turn.

## Since this check

By 2026-12-06 the GM asks for a roll (Ask..., see Asks in docs/dsl/asks.md), runs a command secretly (see Secret rolls in docs/engine/visibility.md), shows pictures to some seats or all (see Assets in a world in docs/server/api-server.md), and keeps the scene's clocks in the banner (see Playing in docs/page/playing.md); and MVP 34's steps are built. Still missing: revealing a secret roll later, notes on entities and a recap, the spotlight, GM moves offered after a miss, and reinforcements onto the map and into turns in one step. What is left, against FEATURES.md and other tools, is in docs/REVIEW_FEATURES.md.
