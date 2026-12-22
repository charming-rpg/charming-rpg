# Study: Pipsqueak's SRD in Charming's language

How each rule of the SRD 2.3.1 can be written in the DSL, made
on 16 December 2026 before Pipsqueak was begun (see
`content/systems/pipsqueak/PLAN.md`). Line numbers are the SRD's
(kept in `<records>/srd/`). Sure: **H** built
and used this way in content today; **M** built, not yet seen used this
way; **L** unsure the language allows it, to be tried first.

The gaps G1 to G6 are in PLAN.md, and are built before the content which
needs them, so where a row below gives a workaround, the gap's block takes
its place.

## Creation (docs/dsl/choice-processes.md)

| Rule | DSL | Sure |
|---|---|---|
| 3d6 keep two highest, STR, DEX, WIL in order | Three `roll` steps, `dice = "3d6kh2"`, each into its own attribute, `revisit = "never"`. Not one step with `times = 3`, which sorts highest first and loses the order (a fifth edition game `creation.charmrpg`) | H |
| Swap any two | A `choose` step from a `swap` type of four definitions (none, STR-DEX, STR-WIL, DEX-WIL) into a `record` slot; `finish` sets the attributes. An `assign` step allows all six orders, which the SRD does not | M |
| d6 HP, d6 pips | `roll` steps | H |
| Background by HP and pips | `backgrounds.csv` makes a definition a row (HP, PIPS, ITEM_A, ITEM_B); a `choose` step, `all = true`, `where` on the HP and pips rolled | M |
| Two background items; torches, rations; a weapon of choice | `choose` steps with `all = true` and `where` on the background's items, or on a `STARTING` column; a weapon step, one of `weapon` into a paw | M |
| Highest attribute 9 or less: roll again, A or B; 7 or less: both | Two 1d6 `roll` steps with `when = max(self.STR, self.DEX, self.WIL) <= 9`, then a `choose` of that row's items, one or (7 or less) two | M |
| Birthsign, coat, d66 detail, "roll or choose" | A type each from CSV; a `roll` step into a hidden attribute, then a `choose` step whose `default` is the row rolled | L/M |
| Name | `text` step | H |
| A hireling from a background (l.112, 113, 122) | G4 | - |
| A spell from a background | Spell tablets are items | H |

## Inventory (Entity types and attributes, Lists and Containers)

| Rule | DSL | Sure |
|---|---|---|
| 2 paw, 2 body slots | `slot "main_paw"`, `"off_paw"`, `"body_1"`, `"body_2"` holding a base type of item and condition card (a fifth edition game's hands) | H |
| 6 pack slots, more allowed but encumbering | A `container "pack"`, `grants = true` so condition cards give their status; size and over-capacity by G1 | M |
| Items of 1, 2 or more slots; armour across off paw and body; heavy weapons in both paws | G1 | - |
| Taking from the pack costs the action in a fight | Two actions, one `free = true` with `when = !in_encounter(self)` | H |
| Worn to paw swap is free | `free = true`, `housekeeping = true` | H |
| Hirelings: 2 paw, 2 body, 2 pack | `hireling` extends `mouse` with its own pack size (Defaults of a type's own) | H |
| Encumbered: disadvantage on saves, cannot run | A derived attribute; a top-level `roll_modifier` on saves, `flag = disadvantage` (Uugh `modifiers.charmrpg`); `run` with `when` | H |
| A slot for each 250 pips past the first 250 | Derived `ceil(max(0, PIPS - 250) / 250)` counted in encumbrance | H |
| Bank, 1% on retrieval | `BANKED_PIPS` and a `bank` container, actions `when` in a settlement; fee rounded up | H |

## Conditions (l.243-249)

The SRD names five: Exhausted, Frightened, Hungry, Injured, Drained. It
also names states which are not Conditions: incapacitated, dead, unable to
move (DEX 0), insensible (WIL 0), stunned (Light), prone or knocked down
(Grease, crow's Wind), invisible, possessed (ghost), swallowed (snake),
carried away (spider), encumbered, and a warband's broken and routed.

| Rule | DSL | Sure |
|---|---|---|
| Takes a slot | A `condition_card` item, a definition each (`conditions.csv`) | M |
| Effects while held | `grant { status = ... }` on the card (What a definition gives); Explain names the card | M |
| Several copies | the status's `repeat = "separate"`; each card gives its own | M |
| Cleared by its requirement | Rests remove the cards whose clear is met; `end_status` passes over a granted instance, so the card is the handle | H |
| Given by rules | A procedure: `create` a card in the target's pack, or the status alone on a creature with no pack | M |
| Given by the GM | A command with a `definition(condition_card)` param; G6 for the status list | H |
| Grit | A container with `capacity = self.GRIT` which does not grant; an action moves a card in; nothing moves it out | M |
| The other states | Plain statuses with `condition = true` (a fifth edition game `conditions.charmrpg`) | H |

## Usage (l.251-258, 360-368)

| Rule | DSL | Sure |
|---|---|---|
| 3 dots (6 for an electric lantern) | `USAGE` with `max = self.DOTS`; a `track` with `style = "pips"`; a `becomes` rule when full | H |
| After a fight, d6 for each item used, 4-6 marks | A `USED` flag set by attacks and by armour preventing damage; a rule on `engine.encounter_ended` rolls `"${n}d6"` once and `for_each` reads `roll.x.rolled[i]`. Magic swords on a 6 only; improvised and silvered always | M |
| Torches and lanterns every 6 Turns | `schedule` with a `key` when lit, again on each burn; `unschedule` when put out; the token's `light` | H |
| Rations after a meal; other gear when the GM asks; repairs 10% a dot | Actions and a GM command | H |

## Saves and luck (l.405-419, 852-854)

| Rule | DSL | Sure |
|---|---|---|
| d20 under the attribute | A procedure, `succeeds = this.total <= param.score` (Uugh `procedures.charmrpg` `check`) | H |
| Advantage `2d20kl1`, disadvantage `2d20kh1` | Uugh's `edge_dice` | H |
| The GM asks for a save | `ask "save"` with the attribute, edge and consequence; `players_may_ask` | H |
| Opposed: lowest success wins | `opposed_by`; `succeeds` reads `this.opposed.total` and the opponent's score; ties roll again | M |
| Luck, X in 6 | A command with the chance, or the GM's own ask of 1d6 | H |

## Combat (l.421-451)

| Rule | DSL | Sure |
|---|---|---|
| Rounds, order kept | `turns { mode = "encounter", rolled = "once" }` | H |
| DEX save to act before foes | G5 (workaround: `add_to_roll` on the initiative roll's moment) | M |
| Unsuspecting foes: the aware go first | A GM command, as a fifth edition game's surprise | H |
| 12" and an action | `space` in inches; `MOVE` refilled each turn; `walk` spends it | H |
| Always hit; weapon die less armour | A damage roll `against` the target; armour a `roll_modifier` with `holder = "rolled_against"`, `add = -ARMOUR`, at least 0 | H |
| Impaired d4, enhanced d12; two light weapons `2d6kh1`; medium d8 in both paws | Flags from statuses read by a `damage_dice` function | H |
| HP, then STR (or DEX, WIL); a save after; critical damage | A `take_damage` procedure then an event; a later rule makes the save (When effect arguments are evaluated) | H |
| Injured and incapacitated until tended and a short rest; death after 6 Turns untended | A status in `acts`; Tend; `schedule` death after 60 Rounds with a key, unscheduled by Tend | H |
| STR 0 dead, DEX 0 cannot move, WIL 0 insensible | `becomes` rules | H |
| A creature's own critical damage | Its attack row names it; else Injured | M |
| Morale | Rules on first critical damage and an ally falling (`can_see`); a GM command for outmatched; `route_away` | H |

## Rests and time (l.453-467, 862-866)

| Rule | DSL | Sure |
|---|---|---|
| Short: a Turn, d6+1 HP | `request_time 10`, `schedule` its end (a fifth edition game `features.charmrpg`) | H |
| Long: a Watch, a meal, all HP, else d6 to an attribute | `request_time 360, long = true` | H |
| Full: a week | 10,080 Rounds: G2 | - |
| No Watch's rest a day: Exhausted | The day's rule | H |
| Round, Turn 10, Watch 36, Day 4 | `time` with `larger` units | H |
| Which Watch, which day | A scheduled chain of events setting `WATCH` and `DAY` on a party entity | H |
| A fight takes about a Turn | On `engine.encounter_ended`, `request_time` to the next Turn | H |

## Travel and encounters (l.469-477, 868-924)

| Rule | DSL | Sure |
|---|---|---|
| A hex a Watch, two in difficult terrain | A hex map, a travel action with a path cost in time (a fifth edition game `travel.charmrpg`) | H |
| Foraging: a Watch, d3 rations | An action, `takes = 360` | H |
| Weather by season, 2d6; poor weather: STR save or Exhausted | Random tables with a `POOR` column, rolled by the day rule | H |
| Encounter checks | Scheduled every 30 Rounds on a site; at Morning and Evening outdoors | H |
| Reactions 2d6; seasonal events | Labelled random tables | H |

## Advancement (l.479-510)

| Rule | DSL | Sure |
|---|---|---|
| XP for treasure brought to a settlement, shared | A rule on entering a settlement's site; a GM command with `share` | M |
| Levels, Hit Dice, Grit | `levels.csv` with a `5+` range; `xp_for(level)` | H |
| d20 per attribute, higher adds 1; Hit Dice, higher replaces, else +1 | A `choice_process` with `advances = mouse` and `roll` steps | M |
| Hirelings and warbands advance | A GM command with the same rolls | H |

## Spells (l.513-561)

| Rule | DSL | Sure |
|---|---|---|
| Held in a paw, read aloud | One action a spell, `when` held | H |
| Power up to the dots left; d6 each; 4-6 marks | `input "power"`, `dice = "${input.power}d6"`, `count(roll.cast.rolled, each >= 4)` | H |
| [DICE] and [SUM] | `input.power`, `roll.cast.total` | H |
| Miscast: d6 WIL a six, WIL save or Drained | A procedure called after the roll | M |
| Depleted; recharge; selling | `becomes`; a GM command; Fear's recharge a rule | H |
| The 15 | Fireball an area; Heal STR and Injured; Darkness a zone; Ghost Beetle a creature that lasts; Invisible Ring G6's ring; Knock a save at 10 + DICE x 4; Grease an area DEX save; Invisibility lessened by moving | M |

## Hirelings, warbands, creatures, treasure, generators

* **Hirelings** (l.564-608): recruiting is a day's settlement action, WIL
  save or 20p, `create` for the Number rolled; `commanded_by` the
  employer; morale an ask; wages taken by the day's rule. M
* **Warbands** (l.610-640): a type with a `SCALE`; a warband's attacks on
  smaller creatures enhanced, and damage from them scaled to 0 unless the
  GM says; broken on critical damage; routed at half STR on a failed WIL
  save. M
* **Constructions** (l.642-657): a table and a GM command. H
* **Creatures** (l.927-1153): `creatures.csv` and `creature_attacks.csv`
  (dice, attribute damaged, critical damage), with variants as labelled
  tables, and as definitions where they change numbers. A ghost harmed
  only by silver or magic: a `mundane` tag scaled to 0. Swallowed: d4 STR
  a Round by a status rule. M
* **Treasure** (l.1918-1990): a hoard of 2 to 6 d20s, by G3. Magic swords:
  "while wielded" powers granted in a paw, "critical damage" powers as
  rules, only a 6 marks usage. Curses: G6's bound item; grants `when` not
  cursed. M
* **The GM's generators** (l.1156-1916, 2035-2223): labelled random tables;
  d66 by G3; settlement size `2d6kl1`; governance `1d6 + size` by
  `lookup`; factions' goals as clocks or a faction type with progress and
  a command; a room stocked by a command; recipes which roll by G6. H/M
