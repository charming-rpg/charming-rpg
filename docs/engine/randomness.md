# Randomness and dice

Part of [How a World Runs](../../ENGINE.md), which lists every section.

Every roll comes from the world's own seeded generator, so the same choices give the same rolls on every computer, and every roll is on the Timeline with what it was compared against. Expressions never roll: only `roll` blocks do (see Expressions are pure in docs/dsl/language-rules.md, and Dice in docs/dsl/dice.md). The one exception is a player's own dice, entered by hand (see Real dice).

## Random numbers

* **One generator for each world.** Its state is one number, stored in the world file, which changes only when dice are rolled or a container is shuffled
* **The algorithm is fixed and written out**: SplitMix64, with unbiased mapping to each die's range by rejection (a number which would make low faces slightly more likely is drawn again). It is Charming's own code (`crates/charming-rpg-engine/src/rng.rs`), not a library's, so a game gives the same rolls on every computer and every version of Charming. No floating point is used (see Stable maths in AGENTS.md)
* **The seed** is chosen when a world is created: from `--seed <number>` on `charming-rpg new`, or `CHARMING_SEED`, otherwise from the clock. It is recorded on the Timeline as the world is created
* **A rejected action or a halted tick** rolls the generator back with the rest of the world, so the rolls it would have made are made by the next action instead
* **Restart**: if the world's seed was chosen, restart starts the generator again from it, so the same choices replay the same rolls. Otherwise restart picks a new seed, mixed from the old one and the clock, so a player who restarts to try their luck gets new luck. Either way the seed is recorded on the Timeline
* **Undo** puts the generator back too (see Undo in docs/engine/gm.md), and a GM's edit never moves it
* Listing actions never rolls dice: what a label shows before a roll (its flags, and values which need no roll) is worked out without the generator (see Text Templates in docs/dsl/text-templates.md)

## How random it is

The generator is deterministic on purpose: the same seed and the same choices give the same rolls, so a world replays exactly. Within that, some of how random it is can be proved, and some is only measured.

**Proved**, from how the algorithm is built:
* **Its period is 2^64.** SplitMix64's state steps by a fixed odd number, modulo 2^64, so it passes through every one of the 2^64 states before it repeats
* **Every output comes up equally often.** Each output is the state mixed by a function which can be undone, so no two states give the same output, and over the whole period every 64-bit number comes up exactly once
* **Every face is equally likely.** The rejection described above draws again rather than give low faces an extra chance, so a die's faces are exactly equally likely, whatever its number of sides, and a shuffle's choices are too

**Measured**, as for any generator which is not cryptographic: that its outputs look random. SplitMix64 is well studied (Steele, Lea and Flood, "Fast splittable pseudorandom number generators", 2014; Java's `SplittableRandom` uses it), and passes TestU01's BigCrush, a standard battery of statistical tests. That is good evidence, not a proof.

**Where it falls short:**
* **It is not cryptographic.** One raw output gives away the state, as its mixing can be undone, and the state gives every roll after it. Nobody but the GM sees the state: it is on the whole Timeline, which is the GM's alone, and a player's draft is sent with its generator left out (see Drafts in docs/API.md). Players see only faces, which say much less; but some 64 bits of them, about fifteen d20s, are enough in principle to find the state, by a search which is long but not impossible
* **A seed taken from the clock can be guessed.** With no seed given, the seed is the time the world was made, in milliseconds. Someone who knows that time to the nearest second has a thousand seeds to try, and a few rolls they have seen tell them which is right; from then on they know every roll. A seed given with `--seed` or `CHARMING_SEED` is only as hard to guess as the number chosen
* **A large deck cannot be shuffled into every order.** The generator has 2^64 states, so there are at most 2^64 different shuffles from any one point. 21 cards have more orders than that (21! is about 2^65), so for a deck of 21 cards or more most orders never come up. Every card is still equally likely to be in each place, so no table would notice; but "every order equally likely" holds only for decks of 20 cards or fewer

Not built: a generator nobody can predict. The usual way keeps the game deterministic and replayable: a keyed cryptographic generator (e.g. ChaCha12, or a hash of the seed and a count) with a 256-bit seed from the operating system's randomness as the world is made. With it, a world can be provably fair: players are shown a hash of the seed as the game starts, and the seed itself when it ends, so anyone can check every roll. A world file would say which generator it uses, so worlds made before keep replaying with SplitMix64.

## Declared dice

A game can declare its own dice, with numbers, symbols or both on their faces (see Declared dice in docs/dsl/dice.md).

* **The engine throws a die by choosing one of its faces**, each equally likely, with the world's generator. A declared die of 8 faces is thrown as a d8 is, and gives the face in that place, so a declared die needs nothing new from the generator
* **Terms are thrown in the order written**, each die and then its explosions before the next die, so a roll's use of the generator is fixed by its notation. A roll of `NdM` with no explosions uses the generator exactly as a plain roll always has: the same seed gives the same faces, the same total, and the same Timeline
* A face with no number counts 0 towards a total. A face with no symbols shows none
* A roll must throw at least one die, or be a roll of numbers only (see Dice notation in docs/dsl/dice.md, and Dice in a roll in docs/dsl/rolls.md). One which would throw none is refused with what it would have thrown
* The engine knows dice, faces, numbers, symbols, terms and explosions. "Success", "advantage" and the Fate die are content

## Exploding

* **`!`** (new dice): each die at the threshold is thrown again, and its new face is a new die, which may explode in turn. a pool game' 10-again: `"5d10!"`, where a 10 gives another die, which may be a hit, or another 10
* **`!!`** (compounding): each die at the threshold is thrown again, and the new face is added to the same die, which may explode again. a card-initiative game's Aces: `"1d8!!"` showing 8, 8 and 2 is one die of 18
* **The threshold** is the die's highest face value, or the value after `>=`. A threshold which every face meets is refused, as the die would never stop: `1d6!>=1`
* **A roll throws at most 1000 dice**, explosions included. Explosions stop early enough that every die the notation still names is thrown. A roll which reaches the limit throws no more, and the Timeline says it stopped exploding there. A re-roll may explode until the roll has 1000 dice. Content cannot reach the limit by chance in practice: a hundred d6 would need about 900 sixes in a row
* Explosions are part of the roll's own dice: they are in `rolled`, `faces` and `natural`

## Real dice

A player answering an ask chooses how its dice are rolled: by the world's generator, the default, or with their own dice, entering the faces (see Asking and answering in docs/engine/gm.md).

* **What the question calls the roll**: its `label` where the roll has one, "Roll 1d20 for your attack", else its name, "Roll 1d20 for hit". The Prompt's key keeps the name either way, so a world asked before a label was written is answered after it (see A roll's label in DSL.md). A fifth edition game labels the rolls a player is asked for, and Dicey its chance
* **Where dice come from**: a roll's dice come from a source, the generator, drawing die by die in the order it always has, or the hands of the entity answering, which take a whole throw at once
* **A throw**: a roll's own dice are one throw, after its flags, so advantage asks for 2d20, not 1d20. Each explosion, each die thrown again, as by Lucky, and dice a modifier or `add_to_roll` adds, are each a throw of their own
* **Only the asked entity's rolls** are thrown by hand. A roll the answer makes for anyone else, such as a monster's roll against the character, is the generator's. Secret asks are never rolled by hand, as the player is not asked
* **Each throw stops the tick** at a Prompt whose `reaction` is `engine.dice`, with `dice`, the dice it wants, and no inputs: "Waiting for Ann: Roll 2d20 for check", naming the roll. It counts among the tick's Prompts, so a tick run again, by undo or replay, reaches the same throw in the same place and reads the faces from its answers, as it reads a reaction's (see How a stopped tick is kept: replay in docs/engine/rolls.md)
* **The faces are checked** against the dice: as many as thrown, each from 1 to its sides, or for a declared die a face by its place among its faces (see Declared dice in docs/dsl/dice.md). Faces which do not fit are refused, and the throw goes on waiting
* **The generator instead**: the GM or the player can have a waiting throw rolled by the generator, or the GM can say no to the Prompt, which is how the GM cancels it. Either rolls it, and every later throw of the tick, by the generator
* **On the Timeline**, `Answered` has the `faces`, or `generator`; each die entered has `entered`, who entered it; and the throw's step says "by hand". The generator is not drawn for it, so its state is the same before and after, and no draw after it moves. The Event Log says "(The GM rolled for Ann.)" or "(The GM entered Ann's dice.)" when the GM did
* **While it waits**, the world waits, as for any Prompt
* Rolls which are not asked are thrown by hand for a seat which rolls its own dice (see Own dice)

## Own dice

A seat can roll its own dice: every roll its character makes then stops for its faces, as an ask answered with own dice does (see Real dice). It is principle 6 at the table (see Principles at the Table in docs/features/principles.md).

* **A setting of the seat**, `own_dice`, off to start with. Its player or the GM turns it on or off (`Game::set_own_dice`), and the GM by the edit `OwnDice`. It is an edit, so it is on the Timeline, as `Edited` and `OwnDiceSet`, with who changed it, and it replays. Setting it to what it is already is done, and records nothing. Something which is not a seat is refused: "Goblin is not a seat, so has no player to roll"
* **A character's roll** is one whose roller it is: its action's, its reaction's, a procedure's it calls, a command's run on it, its Initiative, and its side of an opposed roll. A roll another makes against it, such as a goblin's bite, is the goblin's, and the generator's
* **The seat's, for what it plays**: a seat which plays something else (see Swap and possession in docs/engine/seats.md) rolls by hand for that, as `World::seat_playing` finds the seat of the roller
* **Not what the GM runs secretly**: a roll whose cause is secret is never thrown by hand, as being asked would say it happened (see Secret rolls in docs/engine/visibility.md)
* **The generator instead**, for a throw, rolls the rest of that character's throws in the tick by the generator, and the next tick asks again
* **The GM accepting dice**: a setting of the world, `accept_dice`, off to start with, which the GM turns on or off by the edit `AcceptDice` (`AcceptDiceSet` on the Timeline). While it is on, a throw a player entered stops the tick again, at a Prompt for the GM alone, `engine.accept_dice`, with `gm` set: "Waiting for the GM: Accept Ann's 1d20 for swing: 17?". Yes goes on with those faces; no asks for the throw again, "Roll 1d20 for swing, as the GM asked". Anyone but the GM is refused: "Only the GM can answer this." A throw the GM entered, or the generator rolled, is not asked about. Each is one of the tick's Prompts, so a rerun reads its answer
* **An ask of a seat with own dice** is thrown by hand whatever its answer chose, as the seat says how it rolls; an answer's choice still counts for a seat with it off
* **Nothing changes in a world where nobody rolls their own dice**: the same Timeline, as `crates/charming-rpg-engine/tests/replay.rs` checks, and it turns own dice and accepting on and off, enters faces and accepts them for every content game, which still rebuild exactly from their Timelines
* The API is in Seats and Prompts in docs/API.md, the page in Asks and rolls on the page in PAGE.md, and `charming-rpg remote play` has `own dice on`, `own dice off`, `gm accept on` and `gm accept off` (see `charming-rpg remote` in docs/server/command-line.md)
* Not built: the GM rolling their own dice for what no seat plays; a player entering dice for another's roll; throws in the TTY of `charming-rpg play` (see Own dice: what is left in BACKLOG.md)

## Dice on the Timeline

* A roll's entry gives each term, each die and what it showed, and how many of each symbol: "check 2d[ability] + 1d[difficulty] = 0 (2d[ability] + 1d[difficulty]: success advantage, blank, failure threat; symbols success 1, advantage 1, failure 1, threat 1)"
* A die's symbols are written by name, after its number if it has one, e.g. "1 skull", and a face with neither is "blank". A die which compounds is written as its parts: "1d8!!: 8+8+2=18". An explosion is written after its die, with `!`: "5d10!: 10, !4, 3, 7, 1, 9"
* Dice added to a roll show their faces when they say more than a number: "1d[boost]: advantage = 0"
* Every die is recorded, including those not kept and those re-thrown. The world's generator state before and after is recorded, so a replay can check it
* A roll of `NdM` with no explosions is written plainly, with no terms or symbols
