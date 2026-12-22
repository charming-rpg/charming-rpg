# Dice and Randomness

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* Seeded random number generation, with every roll recorded in a roll log so results can be audited and replayed
* Dice expressions in the game definition language, e.g. "4d6 drop lowest", "1d20 + STR", exploding and rerolled dice. Declared dice with numbers, symbols or both, several terms in one roll, and exploding are built (see Dice notation in docs/dsl/dice.md)
* Roll modifiers defined by the game system, e.g. advantage/disadvantage, bonus dice, rerolls
* Graded outcomes: a roll comes out as one of an ordered set of grades the game system names (e.g. miss, partial, full), with extras beside them (e.g. a glitch, or how much a skill improves) and a margin (see Outcomes in docs/dsl/rolls.md)
* Physical dice: a User may enter the result of a real roll instead of using the random number generator, optionally requiring GM approval
* Secret rolls (see Visibility and Permissions)
* Card decks support shuffle, draw, discard, return to deck and deal to hands
* Random Tables, whose entries may be text, events, Game Effects or other Random Tables, and which can be rolled on by rules (e.g. a mishap when an Ability use fails) or by the GM

## Custom Dice and Pool Results

Many game systems use dice which do not produce a single number (e.g. a symbol-dice game and its narrative dice). Dice and Pools must not assume that a roll is a number to be added up.

MVP 16 built custom dice, with faces of numbers, symbols or both, pools of several kinds of dice, and reading a pool's symbols, with cancelling, counting and side results in a game's outcomes (see Dice notation in docs/dsl/dice.md, Dice in a roll in docs/dsl/rolls.md and Outcomes in docs/dsl/rolls.md). Building pools by rules is done by functions which write the notation. Players' own pools, spending results after the roll, and showing dice as pictures are not built.

* Custom dice are defined in the game definition language, with any number of faces, where each face shows zero or more symbols or numbers (e.g. a face with two "success" symbols, a face with one "success" and one "advantage", a blank face)
* A Pool's result is the collection of everything rolled, not a total. The game system defines how to interpret it, e.g.
  - Sum the numbers (e.g. "2d6 + 3")
  - Count dice meeting a threshold (e.g. a hit on each 5 or 6)
  - Cancel opposing symbols (e.g. each "failure" cancels one "success")
  - Several independent results from one roll (e.g. whether the action succeeded, and separately whether there were side benefits or complications)
  - Special symbols which count as other symbols and also have their own effect (e.g. a symbol which counts as a success and also triggers a critical effect)
  - Results based on patterns, e.g. doubles, a majority of ones counting as a glitch
* Pool building before the roll is defined by rules, e.g. the number of dice from an attribute, upgrading a die to a stronger type, downgrading, adding or removing dice for circumstances, and opposing dice added by the GM or the target
* Players build their own sets of customised dice pools or card folios, kept and reused for their rolls (exact meaning to be worked out)
* Spending results after the roll, e.g. a player choosing what to do with surplus side-benefit symbols, using a Prompt with options defined by the game system
* Views show dice with their actual faces and symbols, both while building the Pool and in the result, along with how the result was interpreted (e.g. which symbols cancelled)
