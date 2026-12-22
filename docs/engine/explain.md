# Explain

Part of [How a World Runs](../../ENGINE.md), which lists every section.

Any number on a sheet can be asked why it has its value: a derived attribute, a stored attribute with bonuses on it, or a value a status replaces. What a value was worked out from, and how a stored value came to be what it is, make up its **attribute provenance**:

```
Guard 15
  12 from 8 + Finesse + your armour's Guard + your trinket's Guard
     Finesse 2
     Scale shirt's Guard 3
     no trinket, so 0
  + 2 Braced (cover)
  + 1 Ducking (cover): not counted, only the highest counts
```

* **In the game's words**: labels, not names, and the values as the sheet shows them. What has no label, a slot or a container, is its name made readable, `main_hand` as "Main hand", and an entity's `definition` is "Kind", shown by the definition's name, "Martial Arts", never its id
* **One step at a time**: an explanation shows what the value read, and each read which can be explained in turn is a link to its own, checked for visibility as it is asked for
* **It changes nothing**: working out an explanation gives exactly the value the sheet shows, and records nothing. The value explained is the value as read, with forms, bonuses and finals, which is what an `attributes` panel's row shows
* **The engine knows no game**: what Guard means is content. The engine knows stages, reads, bonuses, stacking and visibility. A value built by convention, e.g. a budget a rule refills, explains only as far as its parts are declared: "Reactions 0, stored", not "back next round"
* Any value on a sheet, not only an attribute, is explained the same way, by its path (see Help and Explain in docs/engine/sheets.md)
* **A house rule says so**: a value which started from what a patch of a Content Layer, or of the scenario, wrote, and has not changed since, or whose formula a patch wrote, names the patch and its layer, and what the game wrote before it: "Bonk 2: set by `harder_stones` in House Rules; the game says 1". A value which started from what a layer added, such as a homebrew item's, names the layer (see Content Layers in docs/dsl/content-layers.md)

Names used in an explanation:

| Word | What it is |
| --- | --- |
| Attribute provenance | Everything which says why an attribute has its value: its explanation, and for a stored value, its history of changes |
| Explanation | How one attribute of one entity was worked out, now: its stages, and what each read |
| Stage | One of the steps the engine reads a value in (see Bonuses and final values in docs/dsl/statuses.md): what is stored or derived, then a status's form (`values`), then bonuses, then `final` |
| Read | An attribute a derived attribute's value read while it was worked out, with its value: "Finesse 2", "Scale shirt's Guard 3" |
| Part | A status's contribution at the bonus or final stage: "+ 2 Braced (cover)" |

Not built: Explain for past ticks, which needs the world as it was (see The Timeline in docs/features/persistence.md); for events and rules, which rules an event set off and why others did not; for inactive rules and Activation States; for an action which is refused, beyond its `require` reason; for a roll, which the Timeline explains, though a player does not see it (see Saying why a roll was changed in BACKLOG.md); and which layer of house rules set a value (see Content Packs in docs/features/content-management.md).

## What an explanation holds

For an attribute of an entity, in the order the engine works it out:

1. **The start**, one of
   * **stored**: the value the entity holds, with its **latest change**, and a way back through every earlier one (see Stored values)
   * **derived**: its formula, as written (the GM's alone: a player is told the parts), the value it gave, and each **read**, in the order they were first read. If the formula is a sum, its **terms** too (see A sum), and if it is a `max` or `min`, what it chose (see The largest or smallest of several)
   * **form**: a status replaced it with its own `values`, e.g. a sheep's Strength, naming the status. What it would be beneath is shown to those who may see it (see Who sees a status in docs/engine/statuses.md)
   * **kept**: what the engine keeps, e.g. a slot
2. **Bonuses**, each with the status instance it came from, and what gives it where a definition's `grant` does, with the grant's `label` (see What a definition gives in docs/dsl/abilities.md), its amount, its `stacking`, and whether it counted. One which did not says why, from how its stacking combines: "only the highest counts", "only the first counts", "at most 3 in all". A capped stacking says so on each of its bonuses when the total was capped
3. **Finals**, each with the status, what gives it as for a bonus, and the value it gave
4. **The value**, as the sheet shows it

With the attribute's label, and its `short` and `help`, as the sheet has them.

## Reads

A derived value's reads are found by **watching it being worked out**, not by reading its formula. So a read inside a function, a `for` over a container, or a `default` is found, with the entity it was read from:

* `sum([for item in self.pack : item.WEIGHT])` reads each item's Weight: "Rope's Weight 2", "Lantern's Weight 1"
* `default(self.trinket.GUARD, 0)` with no trinket reads the empty slot: "no trinket, so 0"
* A read of another derived attribute is one read, with its value, and a link to its own explanation. Its own reads are not repeated
* A read of the same attribute twice is one read
* `let` values, parameters and the results of functions are not reads: the attributes they read are

Watching changes nothing: the engine works the value out exactly as it does for the sheet, and notes what it read, at the depth of that value only, so the reads of a derived attribute it reads are not mixed in. Only an explanation asks it to.

## A sum

Most values a player asks about are sums: "14 from scale mail, +0 Dexterity, +2 shield: 16". A derived value whose formula adds and takes away is told **a term to a line**, each with what it adds and what it read:

* The terms are the formula's `+` and `-`, through the branch each `? :` takes: in `a + (shield != null ? 2 + shield.BONUS : 0)`, with a shield, `a`, `2` and `shield.BONUS`
* A term which reads nothing, such as that 2, is told by what chose its branch, "+ 2 Shield". A term which is the number 0 adds nothing, and is left out
* A slot read only on the way to what it holds is left out of a term: "Shield's Bonus 0", not "shield Shield" as well
* A call to one of the game's own functions is split through its body, with its parameters, so a fifth edition game's save DC, `spell_dc(...)`, is "8, +2 Proficiency bonus, +3 Wisdom modifier", not every value the function read
* Anything else is one term: a built-in function, `min`, a `for`, a product. A formula of one term is told by its reads
* The terms are given only if they add up to the value exactly, so the lines always add up
* **Who sees what**: a term's amount would tell a value its read gives, so a viewer who may not see any term's read is given no terms, only the reads

## The largest or smallest of several

A formula which is a `max` or `min`, through the branches taken and the game's own functions, says which it took and what gave way: `pick`, "largest" or "smallest", and `picks`, each candidate with its amount and what it read, in order, as terms are. `max(max(a, b), c)` is one choice of three. So a drow's darkvision, the largest of its own 0, an elf's 60 and a drow's 120, says it is the drow's, and that the elf's gave way. Given only when there are no terms; a `max` given a list is told by its reads.

## A note for the GM when reads differ from the formula

What the engine read can differ from what the formula names, and that is often where a value surprises its author. The GM's explanation carries a **note** listing each difference:

* **Named but not read**: the formula names it, and working it out did not read it, e.g. `self.trinket.GUARD` when there is no trinket, so `default` gave 0, or the branch of `? :` not taken: "Not read: trinket's Guard (no trinket, `default` gave 0)"
* **Read but not named**: working it out read it, and the formula does not name it, e.g. through a function or a `for` over a container: "Read through `carried_weight`: Rope's Weight, Lantern's Weight"

The formula's names are its paths, found as the Timeline's `outcome_reads` are (see Graded outcomes in docs/engine/rolls.md). A note is the GM's only, as it names what the formula reads.

## Stored values

A stored value is explained by how it came to be what it is: the changes to it on the Timeline.

* **By default, the latest change**: from what, to what, when in Game Time, and its cause, e.g. "Life 6 -> 4, round 3, from Bonk by Uugh"
* **Then every earlier one**, newest first, a page at a time, back to the value it started with, so the whole history of a value can be followed
* A value which has never changed says so: "4, as it started", or for a character from a library or a draft, "4, from character creation"
* History is read from the end of the Timeline back, as far as a page needs. The Game Time of each change is that of the last `TimePassed` before it. Changes which were undone are left out, as they did not happen (see Undo in docs/engine/gm.md)
* **Who caused it** is told as the action and who took it, "Bonk, by Uugh", "the GM", "as it started", or to a player "the game's rules" for anything else. A change a command caused is "Deal damage, by the GM", and one an answer to an ask caused is "Weather it, by Ann". A note a player wrote is "written by Ash's player". The GM is told the entry's actor, e.g. `rule become_bonked`, with a link to the entry
* Changes are found on the Timeline, which holds every change with its cause, so nothing new is recorded

## Explaining a draft

Explain works on a draft's sheet too, while a character is made (see Drafts in docs/engine/characters.md):

* A derived value is explained as in play, from the draft's world, with its reads, but with no formula, as the module's rules carry no sources, and the browser and the server must say the same. Its reads, `help` and `short` say what the formula would
* A stored value says which step set it, from the draft's log: "Finesse 2, chosen at Attributes"
* Only the character's own values explain in turn; an item's part in a value is a read of it, e.g. "Padded coat's Guard 1"
* The explanation is worked out where the sheet is: in the browser's module when it has one, and on the server otherwise, so it is the same either way, as previews are
* A player sees all of a draft's explanation, as it is their own character, except what a value's `visible` hides from them

## Who sees an explanation

An explanation is for someone who can see the value (see Visibility in docs/engine/visibility.md). The GM sees all of every one. A player:

* **Asks only about what the sheet shows them**: a value they cannot see cannot be explained to them, and asking is refused as if it were not there
* **Sees each read they may see**, with its value. One they may not see is shown as "something you cannot see", with no name and no value, so they learn that something counts, and not what. This is the same rule as for a hidden status's bonus (see Who sees a status in docs/engine/statuses.md)
* **Sees the formula** only if they may see every read in it. Otherwise it would name what is hidden: "8 + self.CURSE", where Curse is the GM's
* **Sees each bonus and final**, with its amount: a status's effect on a value shows to whoever can see the value. A status they are not told of is "something you cannot see", with its amount, and its stacking only if that names nothing hidden
* **Sees a form's beneath-value** only if they are told of the status
* **Sees an entity's name** only if they can see the entity: "something's Guard 3"
* **Sees a stored value's changes** if they can see the value, as the value it changed to is on the sheet already. A cause is told as the Event Log tells it to them: an action's label and its actor if they can see the actor, and otherwise "something you cannot see". What a secret roll changed is told as "the GM"

An honest player can still subtract: Guard 15, with 12 and +2 shown and one part hidden, tells them the hidden part is 1. That is what the sheet already tells them. Secrecy here means what the page shows an honest player, not what arithmetic or the raw API can reveal.

## How the engine explains

* `Game::explain(entity, attribute, viewer)` gives an explanation, or why there is none: no such attribute, or the viewer cannot see it. `Game::history(entity, attribute, viewer, before)` gives a page of a stored value's changes
* `draft::explain(game, draft, attribute)` gives a draft's, in the module and on the server
* Bonuses and finals come from what the engine already works out for the Timeline (`bonus_parts`, see Statuses on the Timeline in docs/engine/statuses.md), with the reason a bonus did not count added
* It is worked out on asking, from the world as it is now, and nothing is stored or recorded
* Reads are in the order first read, and parts in the order the instances started, so an explanation is the same every time (see Ordering in docs/dsl/language-rules.md)
