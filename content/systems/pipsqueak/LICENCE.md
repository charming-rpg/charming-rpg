# Pipsqueak: the licence, and where Pipsqueak has gone outside it

Pipsqueak is meant to use only material from the Mausritter System
Reference Document 2.3.1 (the Mausritter SRD). This file records what its
licence asks, and every place where Pipsqueak has not kept to it.

Checked against `mausritter-srd-2.3.1.md`, from
https://mausritter.com/srd/mausritter-srd-2.3.1.md ("SRD Last Updated
2026/02/21", "Copyright 2025 Isaac Williams"). This is a record for the
project, not legal advice.

## What the licence asks

The text of the Mausritter SRD is licensed under Creative Commons
Attribution 4.0 International (CC BY 4.0), the licence of Charming's game
content (see `LICENSE-CC-BY`). Its Terms of use ask:

1. **The attribution statement**, word for word, "in a prominent
   location, such as the credits or introduction of your work". It is in
   `NOTICE.md`, at the head of `system.charmrpg`, in the system's
   `description`, which the page shows when a game is chosen, and in
   Charming's `README.md`, which says what Pipsqueak implements
2. **No endorsement**: a work "must not state or imply that [it] is an
   official Mausritter product, or that it is endorsed by Losing Games or
   Games Omnivorous". So Pipsqueak has a name of its own, and says
   Mausritter only in its attribution, and in saying what it implements.
   `NOTICE.md` says it is not official
3. **Only the SRD**: "The Mausritter book, illustrations and other
   materials that are not part of the SRD are not covered by this
   licence." Pipsqueak takes nothing from the book, the character sheets,
   the generators on mausritter.com (the instant mouse, the adventure
   site generator) or any published adventure. Its pictures, if it has
   any, are its own

The Mausritter Third Party Licence, for content "compatible with
Mausritter", and its logo, are not used: Pipsqueak uses the SRD under CC
BY 4.0 alone, which the SRD says is distinct.

CC BY 4.0 grants no trademark rights (Section 2(b)(2)). Its conditions
bind when the material is shared; Pipsqueak is in `content/`, which the
Docker image copies, so it is shared whenever Charming is.

## Format shifting

Writing the SRD's text, tables and rules in HCL and CSV is a change of
format, which Section 2(a)(4) allows. Where Pipsqueak fills in what the SRD
leaves to the GM, or plays a rule differently, it is Adapted Material,
which Section 3(a)(1)(B) asks to be indicated: `NOTICE.md` says so, the
content's comments note each beside its block, and the larger ones are in
"Not yet, and why" in `PLAN.md`.

## The record

Status: **open** (still in Pipsqueak), **fixed** (with the change that
fixed it), or **accepted** (kept on purpose, with why).

| # | What | Where it came from | Where | Status |
|---|---|---|---|---|
| P-1 | What each Condition does and what clears it. The SRD names Exhausted, Frightened, Hungry, Injured and Drained, and what gives them, but not their effects or clears, which are on the book's condition cards, not licensed | Pipsqueak's own, from the SRD alone (see The SRD leaves to the GM in PLAN.md) | conditions.charmrpg, conditions.csv | **accepted**: no effect but the slot; clears from what the SRD says of rests, Heal, Restore and meals. Nothing taken from the cards |
| P-2 | Prices and slot sizes of the 20 background items, and the numbers of the Loyal beetle and the Pack rat, which the SRD does not give: each rolls a typical hireling's (l.577), and the two have no wage | Pipsqueak's own, marked `OWN` in items.csv and in hirelings.charmrpg | items.csv, hirelings.charmrpg | **accepted**: set by comparison with the SRD's priced gear; nothing taken from the book |
| P-3 | Where the SRD is silent in the core rules: a mouse with no weapon does d4; where an attack is both impaired and enhanced, the weapon's die; a gambit which holds leaves its target open to the next attack; the day's Hungry and Exhausted; a fee rounded up to at least 1p; a week's board taken as what the mouse has up to 20p; a warband's attacks on a creature of its own scale left alone; Unable to move and Insensible ending once the score is above zero again | Pipsqueak's own, from the SRD's rules alone (see The SRD leaves to the GM in PLAN.md) | combat.charmrpg, inventory.charmrpg, time.charmrpg, rests.charmrpg | **accepted**: each is noted beside its block, and is the GM's to override |
| P-4 | Reading "current HP" at a level (l.504) as the most HP, and a level adding what is added to the most to HP too (the most first, so a hurt mouse is not healed, and one at 0 is not raised from the dead by it); a cursed sword read as bound once it is first held in a paw, and to that paw (l.2020), so it does not pass to the other paw either | Pipsqueak's own, where the SRD is silent (see The SRD leaves to the GM in PLAN.md) | advancement.charmrpg, treasure.charmrpg | **accepted**: nothing taken from the book |
| P-5 | The words naming the d6 rows of the landmark details, a spell's duration where the SRD gives none (Light's stun lasts a Turn), how a spell's "[DICE] x 6\"" area is measured (across), the creature attack command, and the extra tables for a hoard (d6 packs, d6 pips) | Pipsqueak's own, in comments beside each | tables.charmrpg, spells.charmrpg, creatures.charmrpg, treasure.charmrpg | **accepted**: from the SRD's own words; nothing taken from the book |
| P-6 | The two scenarios, their stories, names (Thimble Green, Old Weft, Marmalade), maps and notes, and the theme's look and mouse figure | Pipsqueak's own, written and drawn for it; each room's trap, obstacle, lair and treasure are rows of the SRD's own tables (a trap of glue, a puddle of mud, rats, a spider, a hoard), used as the SRD's tools say | content/scenarios/pipsqueak_bell, content/scenarios/pipsqueak_cat, content/themes/pipsqueak | **accepted**: no adventure of the book is used; the theme's pictures are CC0 (its README), the scenarios CC BY with the rest of `content/` |

Nothing from outside the Mausritter SRD has been added. What Pipsqueak
adds of its own is mechanics the SRD leaves to the GM, the sheet,
creation's steps and words, the scenario and its creatures' tactics,
written in Pipsqueak's words, and not licensed material.
