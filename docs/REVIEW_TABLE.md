# A review of a session at the table

A session of a fifth edition scenario, played on 2026-11-13 through the page by a GM and two players, from making the world to levelling up afterwards. It looks at what each of them meets, in order: how easy it is to use, how play flows, whether the rules are right, and what options are missing.

## How it was run

* **The stack** from `docker-compose.yml`, with a fifth edition game and a fifth edition scenario mounted by `docker-compose.override.yml`
* **Three people, each an AI agent** with a browser of its own, signed in through Dex:
  * **The GM**: an experienced fifth edition GM, used to virtual tabletops, at 1440 by 900. Read the scenario once before play, as a GM reads an adventure
  * **Player A**: an experienced fifth edition player, at 1440 by 900, playing Ilse, a fifth edition scenario's wizard
  * **Player B**: someone who has never played a tabletop game, on a phone at 390 by 844, making a character for the `novice` seat
* **What they used**: only the page. A shared text file stood in for the group's voice chat. The players read no code, content or documents
* **Four parts**: session zero, exploration, a fight and the aftermath. Each agent kept a log of findings as it played, and the organiser checked every serious finding against the code or content before it went in here. Each finding says how it was checked
* **The world**: `crypt-session-1`. Brannoc, Wren and Tamsin were the GM's companions

**The organiser's mistake.** A fifth edition scenario then had an automatic GM (no `gm` in its scenario; it now has a manual one), so whoever created a world from it was a player (see A world with an automatic GM in docs/server/roles.md). The GM spent session zero as a player, without the GM's screen. From exploration onwards the GM opened the world with its GM token, through People, "New tokens, keep members", and "Have a world token?" on the first screen. Findings made from the player's seat were checked again from the GM's screen.

## Verdict

**The engine plays the game. The page does not yet explain it, and the work around the dice is hard.**

The rules ran correctly almost everywhere. The GM listed Sneak Attack, Bless, criticals, Undead Fortitude stopped by radiant damage, Tactical Mind offered at the right moment, weapon masteries, and a pit trap which made its own save, damage and Prone. Group checks, secret checks and a player's own die all worked. A newcomer on a phone made a correct 3rd-level wizard alone, and played him through a fight.

None of the three would play a campaign on it as it is:

* **The GM**: "Not yet, but closer than I expected after the first hour." What stops them is the work around the dice: explaining results, correcting sheets, levelling up, and finding the GM's screen at all
* **Player A**: "Not yet." There are too many wrong or missing things a fifth edition player notices: the wizard's spells and background, no ritual casting, spells which choose their own slot, monsters which can't be told apart, and rolls with no breakdown
* **Player B**: "I would come back next week, but only because my friends and a patient GM were at the table." They were stuck three times until a person told them what to press

What all three asked for first:

1. **Tell identical monsters apart**, in the action list, the Log, the Timeline and the GM's buttons
2. **Show each roll's working**, as the die and its modifiers against the DC or AC, on every line of the Log
3. **A way in for each person**: the GM to the GM's screen, a newcomer to making their character, and anyone to levelling up

## The path

| Part | What happened | What stood out |
|---|---|---|
| Session zero | The GM made the world, and posted two invitation codes. Player A took Ilse. Player B found no way to make a character in the world, asked twice, made Pip, a halfling Evoker, from the first screen, freed their seat, and brought Pip in | The creator was a player and not told why. The empty seat had no "Make a character". Ilse's sheet is short of cantrips, a background and gear |
| Exploration | The GM switched to a manual GM and ran the companions with Act for them. Ilse made an Arcana check, and Wren a secret Perception check. A group Stealth check failed 2 of 5, with Player B typing in their own die. Brannoc walked onto the pit and fell | Asking for rolls was quick, and the trap ran itself. Roll lines hide the die and modifier. Chain mail gave no disadvantage on Stealth |
| The fight | Three rounds. Ilse cast Sleep and Scorching Ray, and Pip Fire Bolt and Mage Armor. Tamsin cast Bless, Healing Word and Sacred Flame. The skeleton and zombie were brought in mid-fight, the zombie played by the rules. The GM undid an attack and ruled on hit points | The Turns tracker worked well. Pip's Fire Bolt hit the wrong goblin. Damage did not end Sleep. The dead looked alive |
| Aftermath | A short rest from the GM's Commands, then Arcane Recovery for both wizards. The GM gave Pip 2,700 XP. Gaining a level failed. The GM handed out a scimitar | Levelling failed with an author's error. Rests passed no time, and nothing told the players a rest had started |

## Findings

Each says where it lies (the page, the server, the engine, a fifth edition game's content, or by design) and how it was checked: **confirmed** (reproduced, or found in the code or content), or **reported** (seen by an agent, not yet reproduced). Within each severity, they are in order of how much they hurt.

### Blocker

1. **Levelling a seated character fails.** Pip, a library character in a seat, had 2,700 XP and "A level is due". "Gain a level" gave no sign anything happened. On the first screen the draft showed "Editing Pip, a fifth edition game, at Class", and Carry on gave "The game's rules for making a character have a mistake, which its author must put right: `class` is not available here". The server logged the same seven times. A fifth edition game's `levels.charmrpg` reads `this.class` from its first steps. The message is the evaluator's for a field missing from an object (`Eval::get`, in the engine's `eval/mod.rs`), where an empty field would read as `null`. Levelling works in the library, where the game system's own tests cover it, so the draft of an edit in a world seems to lack `class` where the library's has it. *Engine or server, confirmed.* Needs a failing test first. The GM was never told a level was waiting, or that it had failed

### Serious

2. **Two monsters of one name can't be told apart.** The page makes one button of actions with the same label (`sameActions` in `play.js`), and the button takes the first. Two goblins give "Fire Bolt at Goblin warrior ×2", which never asks which. Pip meant the waking goblin and hit the sleeping one. The Log, the Timeline and the GM's own Act for them buttons all say "Goblin warrior". *Page and content, confirmed.* The review of the GM's side found the same (see A review of the GM's side, item 5)
3. **Nothing tells a world's creator that they are a player, or how to reach the GM's screen.** With an automatic GM, the creator is a player by design. Nothing at New world, or after, says so. Before taking a seat, Look, Log and Sheet gave the API's error ("claim a free one from `seats`"). The way in, the GM token, is shown only at creation or by replacing the tokens. *Page, confirmed.* New world could say which kind of GM a scenario has, and offer to open the GM's screen there
4. **An empty seat gives no way to make its character.** The novice seat showed a level 0 sheet of dashes, with no button. Making a character is on the first screen, and bringing one in needs "Free" on your own seat, then "Bring Pip". "Bring Pip" was also offered on the companions' seats, with no confirmation. *Page, reported by Player B and the GM*
5. **Roll lines hide the working.** The Log says "Ilse tries Arcana: 14 against 12, a success", with no die, modifier or Why?. Player A could not check it, and asked the GM. The Timeline has the parts, but its roll line ("roll check 1d20 = 9 succeeded") reads as if 9 beat 12. Miss lines have no numbers ("Zombie attacks Brannoc: a miss."). *By design (PAGE.md: the page shows no roll records of its own), and a fifth edition game's messages; confirmed.* Each game's messages could name the die and the total, or the page could offer a roll's parts
6. **The dead look alive.** Dead goblins and the skeleton stayed as ordinary tokens. A dead goblin was drawn over Ilse and hid her. An area's "covers" counted a corpse, and a dead goblin's Help was offered to the skeleton. *Page and a fifth edition game, confirmed* (nothing in `map.js` draws the dead differently, and a fifth edition game leaves them on the map)
7. **The Actions list is long, flat and renumbers itself.** 33 to 35 numbered buttons: moves, preparing spells, casting and attacks, with Prepare and Unprepare ahead of combat. Numbers shift as actions come and go, so "press 8" in chat is unreliable. On a phone it is behind Panel, below the map. Player B was afraid of starting a fight by accident. *Page and a fifth edition game, reported by all three*
8. **The roll request is unclear.** A yellow banner, "Asked: Arcana check [Roll for me] [I'll roll]", says neither why nor what it must beat. It pushes the map down. In a group check it showed every seat's prompt, with buttons, to Player B. Pressing "I'll roll" too early gave the engine's "A Prompt is waiting, and part of a tick is in hand. Answer or cancel it first." *Page, reported by both players*
9. **The GM can't correct a sheet.** Edit values lists internal attributes (ACTIONS, AFFINITY_CAST), lets HP be set to Text, and shows spell slots as JSON with no Change. There was no way to give Ilse a background or a cantrip, or a 2nd-level slot back, and no way to change a roll's outcome. *Page, reported by the GM*
10. **A new character joins without the GM.** Pip came into a seat with no review and no notice, and the GM learnt of it from the chat. *By design, confirmed*: with an automatic GM, an offer takes the seat at once, and with a human GM it waits for them (see Seats in docs/API.md). The world was on an automatic GM when Pip came in. What stays is that nothing told the GM
11. **No turn order for players, and no "your turn".** The header says "turn: Pip" and the token has a ring, which Player B found. But there is no Initiative list, so the GM read it out. "End turn" shows on others' turns, and nothing sums up what is left of a turn (action, bonus action, movement, reaction). *Page, reported by both players*
12. **The GM's Move puts a creature in a container.** On a character chosen in the world list, Move offers about 80 targets, including a goblin, "Standard array" and "Arcana". Walking is under Act for them, Move. To hand out loot, the GM typed the slot name "pack" from memory. *Page, reported by the GM*
13. **A short rest passes no time, and players aren't told.** Commands, Short rest said "rests a while" for each, but the clock didn't move, and no player was offered Hit Dice. Pass time takes bare rounds: "1 hour" was ignored without a word, and "600" worked. *a fifth edition game and page, reported by the GM*

### Rules errors in a fifth edition game

All are in a game system published apart, and all are **confirmed** in the content.

14. **Damage does not end Sleep's first stage.** a fifth edition game's `drowsy` has no `ends_on` for `hurt`, though its `asleep` does. SRD 5.2.1 ends the spell on a target that takes damage. The GM ended it by hand (#483 to #484). Both players believed the Fire Bolt had woken it, as the page showed nothing either way
15. **Armour's Stealth disadvantage is never applied.** `STEALTH_DISADVANTAGE` is declared in `items.charmrpg` and set in `armour.csv`, but nothing reads it. Brannoc and Tamsin, in chain mail, rolled one d20 for Stealth
16. **Arcane Recovery gives back only 1st-level slots, and gives no choice.** SRD 5.2.1 lets a 3rd-level wizard choose slots totalling 2 levels, so Ilse could have had her 2nd-level slot. Its comment leaves the choice to the GM because "an action has one input", which is no longer so (see Several inputs in docs/dsl/actions.md). It also asks the GM for a round of time
17. **Ilse is not a whole wizard.** A fifth edition scenario gives her one class cantrip where a 3rd-level wizard has three, 11 spells in her book where there are 10, no background, and only a quarterstaff and a wand: no spellbook, pack or gold
18. **Hit Dice and preparing spells are offered in a fight.** `spend_hit_die` asks only that a character is hurt. `prepare_spell`'s comment says "out of combat", but nothing keeps it out of an Encounter
19. **Reported, not yet checked**: Wren's sheet shows Initiative +3, though the roll adds Alert (#367); Light asks for no object and lit Pip's staff; a rules-played zombie ended its move on the wrong side of a wall, and Wren's rules-taken turn did nothing, with no word why; Ritual Adept gives no ritual casting; Scorching Ray spends a 2nd-level slot without asking, with no way to cast it higher or split the rays

### Annoying

20. **The monster stat block is cramped** in a column about 250 pixels wide, with the six abilities stacked. Shortbow and Nimble Escape have no numbers or text. About 60 "Start" buttons, one for each status, sit above it, in no order. *Page, reported by the GM.* A player's Look on a monster is an 80-line list of attributes, with its exact HP and AC
21. **Why? speaks the language, not the game**: "+1 from skill_bonus(subject, each.SKILL)", "Intelligence (Ilse's origin_casting)", "Key 12 Ask how it was worked out", "Levels: null", "(GM answered no for Brannoc: tactical_mind)". *Page and a fifth edition game, reported*
22. **Making a character shows the rulebook.** The species, spells and feats steps are long passages of SRD text, unsorted, with the Gnome's cut off mid-sentence and one feat's text shown three times. The class step's one-line hints and "Choose for me" were the parts Player B praised. In level-up, the hit point help says "6 for a d10" for a wizard, and the header reads "a fifth edition game: Unnamed". *a fifth edition game and page, reported by Player B*
23. **Unexplained words**: "Drowsy", "Sapped", "Vexed", "round", "Nothing to choose for darts" (Magic Missile with no foe in sight), the "×2" on a button, and the banners "Meanwhile: an action." and "Meanwhile: the GM's command.". *Page and a fifth edition game, reported*
24. **Inviting is clumsy.** Each person gets a 64-character code, with no link and no copy button. A world's id must be a slug, which the page says only after Create fails. The scenario list shows no game system or description. *Page, reported by the GM*
25. **The Timeline is a wall.** About 2,700 lines after three rounds, with no search, filter or jump to the end, and it doesn't follow play while open. *Page, confirmed*
26. **Small things at a fight**: Initiative is rolled by the page for players too. A manual GM must approve every round. End encounter and the GM's mode change in one click, with no confirmation. Undo gives the same dice again, by design, which a GM may not expect. Loot is under "1 more" in the world list. *Page, reported by the GM*
27. **The sheet is a modal over the map and actions.** On a phone it opens on an empty equipment doll, with hit points and attacks far down. Quarterstaff and Dagger each appear twice under Attacks. *Page, reported*
28. **A player cannot level a ready-made character, and isn't told why.** Ilse has no advancement, as only the novice seat was made by the choice process. *By design in the scenario, confirmed*

### Polish

29. Map tokens are two-letter labels at 47% zoom, a prone dot has no legend, and a drag shows its cost only afterwards
30. On desktop, dragging Ilse's own token panned the map and opened a popup, while on the phone dragging Pip worked. *Reported, not reproduced; it may be the agent's way of dragging*

## What worked, and how well

Strongest first. The engine is ahead of the page: "the rules run" is in all three verdicts. What the three complained of is mostly a matter of showing what the engine already holds, such as a roll's parts on the Timeline and an id for each creature.

### Very well: the rules

The GM found the rules "did their arithmetic correctly almost every time", through exploring and three rounds of a fight. The rules errors above are things a fifth edition game's content leaves out, such as an `ends_on` or an attribute nothing reads, not wrong arithmetic.

* **What ran by itself**: attacks and criticals, damage by type, saves, spell slots, Bless, Sneak Attack with Steady Aim, and weapon masteries, with Sapped and Vexed given unasked
* **At the right moment**: Undead Fortitude was beaten by radiant damage, as the rule says, and Tactical Mind was offered as Brannoc's save failed
* **The sheets were right**: Player A checked Ilse's scores, saves, skills, AC, hit points, spell DC, attack bonus, slots and features, all right for a 3rd-level wizard. Player B checked Pip's 20 hit points, Arcana +7 with Scholar, and Mage Armor taking his AC from 11 to 14
* **The trap ran first time**: Brannoc stepped on the loose flagstones, and the trigger made his Dexterity save, dealt 5 bludgeoning and left him Prone, with nobody doing anything
* The GM rated it above virtual tabletops without modules: "On a virtual tabletop, much of this is manual or needs an automation module"

### Very well: asking for rolls

* **For the GM**: skill, DC and a Secret box in one dialog
* **A group check**: a prompt for everyone, the companions answered by the GM, and one line at the end, "The group fails at Stealth (2 of 5)", by the 2024 rule that half must succeed
* **A secret check**: Wren's hidden Perception, which the players saw nothing of
* **A player's own die**: the newcomer typed a 14 on the phone and read "15 against 10, a success", with the right modifier. Both players liked the choice of "Roll for me" or "I'll roll"

### Well: running a fight, for the GM

* **The Turns tracker**: the order, Up and On deck, reordering, and HP, AC and conditions on each row. The skeleton and zombie were brought in mid-fight
* **Damage and healing in one step**, with a damage type and a critical. A review of the GM's side, a week before, found this missing (see docs/REVIEW_GM.md)
* **Act for them** made three companions quick to run: reachable squares shaded, the chance to hit on each attack, and Bless asking for its three. Answer for them and Let the rules play them worked too
* **Undo** worked, and the Log told everyone. It gives the same dice again, by design, which surprised the GM

### Well: the map

* **Fog by sight** cleared as the party moved, with nothing for the GM to paint
* **Move** shades what is in reach, then says "20 feet left"
* **Everyone's moves** appeared live on the others' maps
* **An area's preview** names whom it covers, allies and yourself included: "covers Brannoc, Ilse, Goblin warrior. Click to confirm". Player A rated it above a closed character builder and a virtual tabletop
* **Dragging a token** worked on the phone (see 30 for the desktop)

### Well enough: making a character

* A first-time player on a phone made a correct 3rd-level wizard alone, once they had found where to start
* Steps, a live sheet and saving as you go all worked. The class step's one-line hints and "Choose for me" for ability scores were what the newcomer singled out
* Where it falls short is the rulebook text of the species, spells and feats steps (22)

### In part: following what happened

* **The Log** was easy to follow for monsters and companions, e.g. "Skeleton attacks Brannoc: 25 against AC 19. A critical hit!", and hit points before and after, "10 -> 4"
* **Refusals with a reason**, e.g. "Needs 1 Actions, has 0", which both players found useful
* **What a player cannot see stays hidden**: the zombie was "Something" until they could see it
* It stops at the total: the Log says what happened, not why (5)

### Throughout: what it all runs on

* **Three browsers, one a phone, kept in step** through about 1,400 Timeline entries, with no update lost and no crash of the page or the server. The level-up failure (1) is an error reported, not a crash
* **Signing in through Dex** was quick for all three. Invitations worked first time, though they are awkward to pass on (24)
* **The Timeline was whole**: every roll, rule run and edit, with its cause
* **The look on a phone**: warm, readable, with large buttons

## Withdrawn

* **"The Timeline stops at #495."** It runs to the GM's last edit, #1383. The GM's own tool cut its output at about 30,000 characters, and its screenshot shows #496 onwards below
* **"The GM has no GM role, no tools to prepare a scene, no stat blocks, and can't run companions."** All were seen from a player's seat. The GM's screen has fog, light, walls, triggers, "See as", Start encounter, Undo, a stat block, and Act for them. What stays is item 3
* **"No way to know when an invitation is ready."** Invitations reach players through the group's own chat, by design

## What to do next

Most valuable first:

1. **Levelling a seated character** (1): a failing test, then the fix
2. **Monsters of one name** (2): the page should not merge actions on different targets, and each creature needs a name the table can tell apart, e.g. "Goblin warrior 2", in buttons, the Log and the Timeline
3. **A fifth edition game's rules errors** (14 to 18), each with its test
4. **A way in** (3, 4): New world says which kind of GM a scenario has and offers the GM's screen; an empty seat offers to make or bring a character
5. **Rolls explained** (5, 21): a roll's parts on the page for players, in plain words
6. **Turns for players** (11), **the dead** (6), **the Actions list** (7) and **the roll request** (8)

All of them are in What a session at the table found, in BACKLOG.md.
