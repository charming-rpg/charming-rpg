# Pipsqueak: the plan

Pipsqueak is a System Reference Document, version 2.3.1 (the SRD; see
NOTICE.md), as
a game system in Charming's core content: brave mice, inventory slots,
roll-under saves, attacks which always hit, spells cast with power dice,
and the GM's tables for hexcrawls and adventure sites. It is made as a large game
system is, but smaller: the SRD is 2,260
lines, and CC BY 4.0, the licence of `content/`.

* The SRD's text is kept in `<records>/srd/`, as published by its
  authors (see NOTICE.md). Line numbers below are its lines
* What the licence asks, and anything Pipsqueak takes or adds outside the
  SRD, is in `LICENCE.md`. Every stage updates it
* **Where Pipsqueak differs from the SRD, the SRD is right**, as for any game system made from an SRD,
  unless this plan records the difference as Pipsqueak's own where the SRD
  is silent (below)
* Nothing from outside the SRD: not the published book, its condition
  cards, its character sheet, the authors' generators, or a
  published adventure. Where the SRD is silent, Pipsqueak decides in its
  own words, and says so

## What fits, and what does not

A study of the SRD against the DSL (docs/dsl/) (16 December 2026) found that nearly all
of it is today's building blocks. Six things need the language to grow,
and the user chose to build them now, as general blocks, before the
content which needs them uses a workaround (G1 to G6, below).

### The SRD leaves to the GM, and Pipsqueak decides

Each is the GM's to override (the Principles at the Table in docs/features/principles.md),
and none asks a player for a value. Each is noted in a comment beside its
block, and in LICENCE.md as Pipsqueak's own.

1. **Conditions** (l.243-249). The SRD names five, and says what gives
   them, but not what they do or what clears them, which are on the book's
   cards and not licensed. Pipsqueak's, from the SRD alone: a Condition's
   weight is its slot, and none has another effect. Clears:
   * Exhausted: a long rest (and Restore, l.552)
   * Frightened: a short rest (and Restore)
   * Hungry: a meal, which marks a ration (l.376)
   * Injured: a full rest, or Heal (l.548)
   * Drained: a long rest
   * A full rest clears every Condition (l.459, "most long-term
     Conditions": all, as Pipsqueak has no others)
2. **A failed save's consequence** (l.840-850) is a param of the GM's Save
   ask: none (the GM tells it), damage (d4 to d20, to an attribute), a
   Condition, lost time (a Turn), a random item lost (d6 for the slot), or
   usage marked (1 to 3, on an item). The ask applies it, so the GM edits
   no sheet by hand
3. **Time**: 10 Rounds to a Turn; a fight ends at the next Turn. Entering a
   room, and an action marked major (searching, forcing, examining a trap),
   takes a Turn. Watches are Morning, Day, Evening and Night; a world
   starts at Morning. The season is the GM's, as a session question
4. **Encounter checks** (l.890-896) are rolled by rules on time, and shown
   to the GM: a 1 starts the area's encounter, a 2 is an omen. Making noise
   is the GM's command
5. **Impaired and enhanced** (l.433) come from statuses: in cover and
   grappled impair, vulnerable enhances; a risky gambit (l.427) which
   succeeds leaves its target vulnerable to the next attack
6. **Two attacks with a comma** ("d6 swipe, d8 bite") are both made each
   turn; "or" is one. A medium weapon does d8 when its other paw is free
7. **Long rest at full HP** (l.458): the player chooses the attribute, the
   most hurt offered first. A long rest with no ration heals nothing
   A hireling rests when the mouse it works for does, whichever rest the GM runs for the
   mouse, so its Exhausted is cleared as the mouse's is (l.249, l.455-459; l.636 says a
   warband recovers "like individuals do, with Short, Long and Full rests", and the SRD says
   no more of a hireling's); it is owed no d6 to an attribute, which has no player to choose
8. **Opposed saves which tie** (l.411): both roll again
9. **Running** (l.264): an action, a second move in place of the action;
   an encumbered mouse cannot take it
10. **XP** (l.481): counted as a mouse enters a settlement with treasure,
    each piece once, shared among the player mice there (a hireling takes no
    share: l.600-603 give it XP from the pips it is given). The GM's command awards
    more or less
11. **Fees** (l.253, 270): the bank's 1% and a repair's 10% are rounded up,
    at least 1p
12. **Morale** (l.918-924): first critical damage and an ally falling are
    rules, asked only of a creature in the fight and still standing;
    "obviously outmatched" is the GM's command
13. **A magic sword's critical damage power** (l.2004-2015) comes as well
    as the creature's own critical damage
14. **The Loyal beetle** (l.112) and the background items with no price or
    size: Pipsqueak's own numbers, in its tables, marked as its own
15. **Reach** (l.427, l.308-318): the SRD gives no range. A blow or a gambit
    reaches what is next to the mouse, one cell (an inch), and a mouse with a
    ranged weapon in a paw reaches what it can see. A creature's attack
    reaches what is next to it. Where one of two is not placed on a map, all
    in the place are within reach. Attack and Gambit are on foes (the other side of mice and
    creatures); on a friend, who says "Not a foe", they are their own
    actions, housekeeping, so a list never opens on them
16. **The action** (l.427: "move up to 12" and perform an action"): a budget
    which a new turn, the end of a fight and each Round give back, spent by an
    attack, a gambit, a spell and tending. The GM's Attack is a creature's own
    (creatures.csv, creature_attacks.csv), on its row in a fight; "Strike..."
    is the GM's die and attribute for anything else. A command's parameter
    reads `self`, so Attack offers only the creature's own attacks and the
    beings next to it, foes first, and Strike those in its place, each with
    no Target chosen where no foe is among them; a `require` still guards the
    values the API is given
17. **What a player reads in the Log**: the damage, usage, spell dice and
    critical saves show their dice (`log_rolls`), and a blow says the die, the
    armour taken off and the damage
18. **A score at zero, and when it ends** (l.449, l.451): STR 0 is Dead, DEX 0
    Unable to move, WIL 0 Insensible. The SRD says what a zero does, not when
    it is over. Pipsqueak: Unable to move and Insensible end once the score is
    above zero again (`until`, read at the end of a Pass, so by a rest, a spell
    or the GM's edit at the next); Dead never ends by itself (roll up a new
    mouse), and the GM can end any by hand. An Insensible mouse cannot act
    (`stops_acting`, which also tells the player which status stops it), but
    takes the long rest's d6 (Restore), which is the rest's and not an act

### The language, built first (G1 to G6)

Each is a general block, specified in docs/dsl/ (or docs/engine/), the loader and
the shapes in step (see `crates/charming-rpg-dsl/AGENTS.md`), with a test which
does not name Pipsqueak, and an example in docs/dsl/ from another game too.

* **G1. Items of a size, and items across slots.** A container counts
  entities, not their size, and a slot holds one entity. The SRD's items
  take one slot or two, treasure up to six (l.223, l.1965-1972), light
  armour fills an off paw and a body slot, heavy armour two body slots,
  a heavy weapon both paws (l.300-356). Wanted: a container's size of what
  it holds counted against `capacity` (e.g. `size = each.SLOTS`), with
  over capacity a state to read rather than a refusal, where a game says so
  (encumbrance, l.262); and an item which fills more than one slot, so a
  move, the page's figure and the checker know which slots it takes. The
  BACKLOG's "Capacity by weight" is half of this
* **G2. Time longer than the GM's limit at once.** A full rest is a week
  (l.459): 10,080 Rounds, over the limit of 10,000. Wanted: a long request
  over the limit passed in parts as one answer, as the API server already
  passes time in parts
* **G3. A table's row which rolls another table** (l.1933-1945, "Roll for
  Trinket"), recorded as nested rolls on the Timeline; and d66 (l.179,
  l.2090) on a random table, by a declared die or a notation. See What
  Tables left out in BACKLOG.md
* **G4. Companions made and kept with a character.** A background can give
  a hireling (l.112, 113, 122). See Hirelings for player characters in
  BACKLOG.md: a creation step which makes a commanded entity, kept with
  the character in the library
* **G5. Turn order by side and outcome.** Initiative is a DEX save
  (l.425): mice who pass act before their foes, those who fail after, the
  order kept. Wanted: an order the `turns` block works out from an
  expression, so Explain says "acts before its foes", not "+100". Built:
  the `rank` puts the mice which passed, then the foes, then the mice which
  failed. Only the mice and their side save (the roll's `when`): a foe does
  not roll, so it has no save in the Log or the order, and stands between
  them in entity order
* **G6. Smaller ones**:
  * an item no player's move can take out of where it is, a cursed sword
    bound to its holder (l.2021); the GM can still. See Activation States
    in BACKLOG.md
  * a ring for an area or a barrier, for Invisible Ring (l.556)
  * a recipe which rolls its tables before it makes, for the generators
    (l.1156-1916)
  * a status started by hand which makes the item that holds it, so a GM
    giving Frightened from the status list gives its Condition card

## How it is built

* **Conditions are cards.** A Condition is an item, `condition_card`, one
  definition a Condition, taking a slot; it gives its status by a `grant`
  while carried, stacks, and is cleared by removing the card. Grit (l.506)
  is a container which does not grant, so a card in it is held but counts
  for nothing: a mouse puts a card from its pack there while it has Grit to
  spare (`use_grit`), and it stays until a rest or a spell clears it, as the
  SRD says (l.510), so there is no action to take one out. A creature with
  no inventory takes the status alone
* **Saves** are d20 under the attribute (l.409), `2d20kl1` with advantage
  and `2d20kh1` with disadvantage (l.417-419), as "Uugh!"'s checks
* **Damage** goes to HP, then the attribute (STR, or DEX or WIL by the
  attack), then a save against it; a failed one is critical damage
  (l.435-451)
* **Time** is a Round; larger Turn (10), Watch (36), Day (4), Week (7). A
  scheduled chain of events marks the Watch and the day, burns torches
  (every 6 Turns) and rolls encounter checks. Free actions (l.236: hold in a paw, put on the body,
  swap, put away, and lighting, snuffing and taking on a hireling) take no time, `takes = 0`;
  taking from the pack, and swapping with it, is the turn's action in a fight (l.240) and takes no
  time out of one
* **Space** is in inches (12" a move, l.427; `moving.charmrpg`), said in feet and miles where a distance is whole (`larger`: a foot is 12 inches, a mile 5280 feet, so the SRD's one-mile hex, l.870, is "1 mile", not "63360 inches"; the SRD names no unit between, so there is none): a map's cell is an inch on a
  site's map. In a fight a turn's move is 12" (a creature's own `MOVE`, 36" for a crow), spent as
  it is walked and filled again each turn. Out of a fight a mouse walks as far as it likes, for no
  time, by the rules (a trap on the way goes off). The party shares what it sees (`fog_group`), as
  friends out of its own light are still known; creatures are on the other side. Running (l.264)
  has no distance in the SRD, so it moves nothing. The wilderness is a hex map
  of one-mile hexes (l.469)

### Files

The tables are CSV files in three folders, all read by `table` blocks alike, as the folders mean nothing to Charming:

* **The top folder**: what the rules are built on, each read by the file for that part of the rules: items, weapons, armour, creatures and their attacks, spells, conditions, levels, and what makes a mouse (backgrounds, birthsigns, coats, details). Weather and the season's events are here too, as `travel.charmrpg` rolls them as time passes
* **`tables/`**: the GM's tables, rolled when the GM asks: reactions, encounter checks, hexcrawls, settlements, factions, adventure sites, non-player mice and adventure seeds (`tables.charmrpg`), and treasure's (`treasure.charmrpg`)
* **`variants/`**: each creature's variants (`creatures.charmrpg`)

| File | What |
|---|---|
| `NOTICE.md`, `LICENCE.md`, `PLAN.md` | Attribution; the licence record; this plan |
| `system.charmrpg` | The attribution, `time`, `turns`, `space`, `log_rolls` |
| `types.charmrpg` | mouse, hireling, creature, warband, item kinds, places, the party's store |
| `rolls.charmrpg` | Tags, flags, edge dice, saves, opposed saves, luck rolls, and the GM's asks for them |
| `inventory.charmrpg` + `consequences.csv` | Slots, sizes, encumbrance, the purse, hold in a paw, put on the body, swap, take from the pack, swap with the pack, bank, repairs, usage |
| `moving.charmrpg` | Walking, 12" a turn in a fight and as far as it likes out of one |
| `items.charmrpg` + `items.csv`, `weapons.csv`, `armour.csv`, `ammunition.csv`, `lights.csv`, `lodging.csv`, `transport.csv`, `price_rules.csv` | Gear and prices (l.272-384, l.660-795) |
| `conditions.charmrpg` + `conditions.csv` | Cards, statuses, giving a Condition, Grit |
| `combat.charmrpg` | Initiative, attacks, damage, critical damage, tending, death, morale, scale |
| `time.charmrpg`, `rests.charmrpg` | Watches and days, light, hunger, encounter checks; rests |
| `travel.charmrpg` + `weather.csv`, `season_events.csv` | Hexes, foraging, weather, seasons |
| `creation.charmrpg` + `backgrounds.csv`, `birthsigns.csv`, `coat_colours.csv`, `coat_patterns.csv`, `details.csv` | Making a mouse (l.56-216) |
| `advancement.charmrpg` + `levels.csv` | XP, levels, Grit (l.479-510) |
| `spells.charmrpg` + `spells.csv` | The 15 spells (l.513-561) |
| `hirelings.charmrpg` + `hirelings.csv`, `constructions.csv` | Hirelings, warbands and constructions (l.564-657) |
| `creatures.charmrpg` + `creatures.csv`, `creature_attacks.csv`, `variants/*.csv` | The 11 creatures (l.927-1153) |
| `treasure.charmrpg` + `treasure.csv`, and treasure's tables in `tables/` (pips, trinkets, magic swords, curses) | l.1918-2032 |
| `tables.charmrpg` + the rest of `tables/*.csv` | Reactions, encounter checks, hexcrawl, settlements, factions, adventure sites, NPCs, seeds |
| `recipes.charmrpg` | What a GM makes: a settlement, a faction, an adventure site's room, a non-player mouse |
| `sheet.charmrpg`, `views.charmrpg`, `content/themes/pipsqueak` | Paws, body, pack and Grit on the sheet; the views; the look |

The GM's toolbox is no file of its own: each part of the rules gives its commands beside its rules, such as `warband_share` in `hirelings.charmrpg`.

## Stages

Each stage ends with `charming-rpg check` and `charming-rpg fmt --check` passing on
the system and its scenario, and its tests passing.

### Stage 0: set up

* [x] The name, Pipsqueak, and `content/systems/pipsqueak`
* [x] `NOTICE.md`, with the attribution word for word and no endorsement;
  `LICENCE.md`; this plan
* [x] `system.charmrpg` with the attribution at its head and in its
  description

### Stage 1: the language (G1 to G6), beside stage 2's data

* [x] G1 sized items and items across slots
* [x] G2 long time in parts, and G5 turn order by an expression
* [x] G3 rows which roll tables, and d66
* [x] G4 companions made with a character
* [x] G6's four smaller blocks: a ring area, a recipe's `ask` which rolls, a
  cursed sword held in its paw (`pins`), and a Condition carried as a card

### Stage 2: data and the core

* [x] Every table as CSV, the SRD's rows and words
* [x] Types, inventory (with G1), rolls and saves
* [x] Conditions as cards, and Grit
* [x] Combat: initiative (with G5), attacks, armour, impaired and enhanced,
  damage, critical damage, tending, death, morale
* [x] Time, light, hunger, rests (with G2)

### Stage 3: making a mouse, and advancing

* [x] Creation: 3d6 keep two highest for STR, DEX, WIL in order, then a
  one swap of two (a rotation is refused); d6 HP and pips; the background by HP and pips, its two
  items; torches, rations and a weapon; the extra background roll at 9 or
  less, both items at 7 or less; birthsign, coat, detail, each rolled or
  chosen; a name. A hireling from a background is made with the mouse, as its
  companion, with a typical hireling's numbers rolled
* [x] XP, levels, attribute rolls, Hit Dice and Grit: the GM's Award XP
  (shared), spending pips selflessly, and a level gained through the page's
  wizard, its rolls on the Timeline
* [x] The mouse's sheet (`sheet.charmrpg`): attributes with their most, HP,
  pips, background, birthsign, coat, detail, level, XP to the next, Grit

### Stage 4: the rest of the SRD, in parallel

* [x] Spells: power, usage, miscasts, recharging, the 15
* [x] Creatures: the 11 and their variants, special rules and critical
  damage
* [x] Hirelings and warbands, constructions
* [x] Treasure hoards (with G3), magic swords and curses (with G6)
* [x] Travel, foraging, weather, seasons, encounters, reactions
* [x] The GM's generators (with G3 and G6)

### Stage 5: the table

* [x] The sheet (two pages: the mouse, with its paws and body on a figure, and its gear as a grid
  of the pack's slots),
  its theme, `content/themes/pipsqueak`, and views: the play view with the map, the
  character sheet, and for the GM the party's HP, Conditions, light and the encounter clock
  (`views.charmrpg`). The workshop's recipes (a settlement, a faction, an NPC, a room) show on
  the new block line, with no `workshop` block yet
* [x] A scenario, `content/scenarios/pipsqueak_bell` (The Dinner Bell): three mice, one with
  every attribute 7 or less; a settlement (hiring, the bank, repairs; buying is the GM's); a short
  hex journey (weather, a poor-weather save, foraging, the morning check); an adventure site of
  six rooms on a mouse-scale map (Turns, a torch burning out, checks every three Turns, a trap,
  an obstacle); rats and a spider; a Magic Missile cast at power 3 with a miscast; a hoard with
  a magic sword; home for XP, a level and Grit; rests. A second, smaller,
  `content/scenarios/pipsqueak_cat` (The Marmalade Tax): a warband against the cat
* [x] Engine tests which play them (`crates/charming-rpg-engine/tests/pipsqueak*.rs`,
  in the `content` group)
* [x] A transcript, `crates/charming-rpg-cli/tests/transcripts/pipsqueak_bell`
* [x] A mouse-scale tile set, `undergrowth`, and two overland grounds (town,
  river)

### Stage 6: played

* [x] Play-tests on the page, a GM and players each their own agent (The Dinner Bell,
  2026-12-16, four seats, to its ending)
* [x] A review, `docs/REVIEW_PIPSQUEAK.md`, and its findings fixed or put
  in BACKLOG.md by priority (batch 49, 2026-12-17)
* [ ] `NOTES.md`: what fitted, what did not, and how many lines each part
  took

## Not yet, and why

The three lanes (the core, the creation lane and the world lane) are joined:
creatures, mice and warbands attack through `strike`, with one path for damage,
armour, critical damage and a creature's own; the Watch rolls the wilderness
check; and treasure brought home earns its XP. What is left:

* The SRD says both light and heavy armour prevent 1 damage, which may be a
  slip; the data follows the SRD.
* A fight ends at the next Turn boundary, not a Turn after it began: the Turn
  chain is on the party, which has no event for a fight starting.
* The clock needs one `party` entity in a scenario, and starts as the world
  does: a mouse made later is given its day by `begin_days` (the creation lane
  calls it).
* Ammunition is not marked as used when a ranged weapon is fired; only weapons
  in the paws and armour which was hit roll for usage after a fight.
* Two weapons in the paws roll the larger die twice; the SRD names only light
  weapons, which are both d6. Hireling morale (l.600) is the GM's.
* A pack which is not over the limit is not encumbered by what the paws and
  body hold: they cannot be overfilled, as they refuse what does not fit.
* The save after damage to a score (l.441: "After taking STR damage, the creature must make a
  STR save") is a required reaction (`critical_save`, on `attribute_damaged`): its player is
  asked to make it, and cannot say no, the dice rolled by the generator or their own; a
  creature nobody plays, and the GM's secret damage, are rolled by the rules. One save for each
  damage to a score, whoever dealt it. A Prompt commits nothing, so while it waits the hit is not
  yet in the world (STR shows what it was on the sheet and the strip): the question says it, "takes
  3 damage to STR, leaving 4: roll the STR save, 4 or less", and the Log says whether the save held.
  Showing the new score at once needs the engine to commit a tick's changes before a Prompt (not
  built; it would end replay as the way a stopped tick is kept). The long rest's d6 (`rest_restores`) is not required:
  the player may put it off, as the SRD asks nothing of when, and Restore is what is left (it
  names the score, "Restore STR by the rest's d6", and offers only scores which are down).
* Tending (l.443) is done by an ally next to the one down (`melee_reach`, one
  inch): the SRD gives no range, as for a blow (Reach, above).
* A mouse may give pips or an item to a creature nobody plays, next to it, for a
  bribe, a toll or a trade (`give_pips_to_creature`, `give_item_to_creature`).
  The pips are the creature's `PIPS` and the item is in its `gifts`; what it does
  for them is the GM's to say.
* Pips shared which do not share evenly say where the rest stays (the hoard),
  and where a thing from a hoard can go lists only the places which fit now.
* A mouse a scenario writes has no choices to replay, so it cannot be levelled
  by the wizard: its player's Gain a level action (`gain_level`, offered once
  the XP is there, and only to a mouse with no rolled scores kept) does it,
  and the GM's command of the same name, rolling as the wizard does, on the
  Timeline; each says the d20s and the Hit Dice rolled, and what each had to
  beat. A mouse made by the page, or in the library, levels through the wizard.
* A long rest with HP already full owes d6 to a score (l.458) only where a
  score is down. The rest's end asks each such mouse, as a Prompt (the
  reaction `rest_restores`), which score it goes to, the most hurt first; one
  no seat plays takes the most hurt. If the player puts it off, the action
  Restore is what is left, offered while something is down.
* A hireling found in play is a creature standing where it was found, until a
  mouse takes it on (`take_on_hireling`), when it is that mouse's companion. A
  cursed sword binds when it is first held in a paw, and to that paw. Giving
  Frightened and the others from the status list makes the card, but a second
  of one Condition, which stacks, is made by the action, not the status.
* XP for treasure brought home (`bring_treasure_home`) counts the pieces of
  treasure the player mice, and the hirelings they have hired, carry in a paw, on the body or in the pack, once each. The
  pips of a hoard go into a mouse's pips when it takes them, and are not
  counted: the GM's Award XP gives them, and the action's label says so.
* A Frog "goes first unless surprised" by the `surprised` status, which the GM
  gives with Surprised, as the Ambush command does for the ambushers.
* Fireball, Darkness, Grease and the ring of force need a map: with none, the
  GM tells what they do.
* Fear's recharge fires when a mouse takes its first Frightened Condition, not
  a later one.
* The curses which change a choice or what is felt (double Exhausted, the WIL
  save not to attack, Frightened at an ally's harm) are statuses which say so,
  and the GM applies them; the ones which change a roll are roll modifiers.
* The landmark detail's d6 rows have no names in the SRD: the words naming them
  are Pipsqueak's own.
* The terminal plays one mouse in one place with no GM, and cannot go from a map to another, so the
  transcript of The Dinner Bell starts the mice at the drain, in a copy of the scenario made by the
  test. The scenario itself is `gm = "manual"`: a map's `remind` triggers want a GM, and the
  world's clock (the Turn, the Watch and the day) starts when the GM runs the start of the world.
* Buying has no action: the GM gives the gear and takes the pips, at the SRD's prices.
* A light burns a dot in 60 Rounds (6 Turns, l.364). Put out, it keeps the part burnt
  (`BURNT`, with `LIT_AT`, the Game Time it was lit), and the sheet says the Turns left to
  the end of its last dot, to the Turn.
* A magic sword says it "takes its toll" only for a sword with a power for critical damage,
  in a paw and not cursed (`critical_sword`).
* A hoard's treasure is taken by a mouse within 2" of it (`take_treasure`), into a paw, the
  body or the pack, where the slots allow; the pips are shared out by the players
  (`share_hoard_pips`) or the GM, who shares the whole hoard in one press (`share_hoard`: the
  pips evenly, the treasure a piece to each mouse in turn, into the pack). A mouse gives an item
  or pips to one within 2" (`give_item`, `give_pips`). None of them takes the turn's action or
  asks for time: the SRD makes the pack slow in a fight (l.240), which the actions do not
  count, as it is the table settling who has what. Taking needs light to see the hoard by.
* A trap and an obstacle are the GM's: a trigger reminds, and the GM asks the Save and gives the
  Condition. The system has no trap or obstacle type.
* "Ask around for hirelings" is offered in a settlement (l.566), "Form a warband" in a town or
  city (a settlement of size 5 or 6, l.618), and "Travel a hex" and "Forage for a Watch" in a
  wilderness, out of a fight. The bank, the safebox, repairs and "Sell a spell" are offered in a
  settlement only (`when = in_settlement(self)`, as "Bring treasure home" is): the table read a
  greyed bank in a cellar as a bug.
* Travelling and foraging are asked of the GM when pressed and done as the time passes: each
  mouse which asked saves once for each Watch of poor weather as it ends (l.880), and a forager's
  rations are in its pack when the Watch ends. Asking twice for one Watch is one Watch. A request
  the GM refuses leaves the mouse owing its Watch until the next one passes.
* The weather (l.876-888, "roll each day") is rolled by the Watch at the start of the Morning Watch, where a mouse of the table is in a wilderness, as the encounter check is, and sets the place's WEATHER and POOR in its season, saying it once. The GM's Roll on the Weather table (the table's `rolled_by`) and Roll the weather run the same procedure, so a roll by hand sets it too, in the place the party is in. The Watch which starts the game at Morning rolls none: the GM rolls it the first day.
* The reaction (l.906-915) is rolled for the one mouse who speaks, whose roll modifiers count (the
  fourth curse's -1): the GM chooses that mouse, so a creature met is one roll.
