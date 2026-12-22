# Abilities

Part of [How a World Runs](../../ENGINE.md), which lists every section.

Spells, psychic powers, combat techniques, prayers, hacking programs and monster traits are abilities, of kinds each game names (see Abilities in docs/dsl/abilities.md). The engine knows none of the kinds: a "spell", a "discipline" and a "stunt" each have attributes of their own, such as rank, school or tradition, which rules, statuses and labels read and the engine does not interpret.

| Word | What it is |
| --- | --- |
| Ability Kind | An entity type with an `ability` block, e.g. `spell`: what its abilities have, and who can have them. A type which extends a kind is a kind too |
| Ability Definition | A `definition` of an Ability Kind, e.g. `fire_bolt` |
| Ability | One a character has: an entity made from its definition, on its holder, as a status's instance is. It records where it came from |
| Ready | An ability which can be used now, if its kind has `ready`. Otherwise every ability is ready |
| Uses | How many times an ability can be used before a recovery gives them back |
| Recovery | A `recovery` block, e.g. a long rest: what it refills, and which abilities' uses it gives back |

* **An ability is an entity** on its holder, so actions, inputs, selectors and Explain read it as any entity. It is in no place, and goes where its holder goes
* **At the start**, an entity's abilities are learnt in the order listed, and as many as the kind's `limit` allows are ready, in that order. Something made in play from a definition has its abilities the same way, each on the Timeline as gained
* **A learnt ability is not ready** if its kind has `ready`: readying is the game's own choice, an action with a `when`, or a rule on a recovery. A granted one, and one of a kind without `ready`, is always ready, and `prepare` refuses it
* **Granting is checked** at the end of each Pass, and after a GM's edit too, as part of the world as it is, so the GM putting the lantern down takes Flare away at once. It gives or takes, and sets nothing off. Only what is held in a slot grants: something in a backpack is not to hand. What a slot grants is granted once (see Abilities chosen as a character is made in docs/engine/characters.md)
* **The same ability from two sources** is two abilities, as two grants are. `learn` of one already had from another source gives a second; from the same source, it halts the tick
* **An ability's roll modifiers** count for its holder while it is ready, as an item's do for whoever carries it
* **Listing**: abilities are listed in the order gained, and an action's options in that order, then by input
* **The Timeline** records learning, losing, readying, using and recovering (`AbilityGained`, `AbilityLost`, `AbilityReadied`, `AbilityUsed` and `Recovered`), and what an action's costs paid
* Characters made by choices, and what they bring to a seat, are in Abilities chosen as a character is made
* Not built: budgets as a declared form, with tiers and which pays which (see MVP36.md); changing ready abilities through a Choice Process; options with costs of their own, and a cost preview in the use dialog beyond an action's label; Extended and Cooperative Use, interrupting, and alternative modes (see docs/features/abilities.md); a recovery's prerequisites and interruption, and the GM's approval of a rest; the TTY's own list of abilities, where actions show as ever

## Recovery

* `recover` does each target in turn: it sets each `refill` value, gives back every use of the target's abilities whose kind `recovers` by it, then sends `engine.recovered` to the target, with `recovery` as an argument, so a game's rules can do more, e.g. let spells be prepared again
* The Timeline records it as one entry for each target
* Who rests, and when, is the game's: an action, a rule, or a GM's command
