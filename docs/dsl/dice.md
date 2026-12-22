# Dice notation

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A roll's `dice` is notation: text which says which dice to throw, e.g. `"1d20"`, `"2d20kh1"` or `"2d[ability] + 1d[difficulty]"`. It may be written out, or worked out by an expression, e.g. `"${self.CHARM + 2}d6"`. What a roll does with its dice, reading their symbols and naming its terms, is in Dice in a roll (under Roll Modifiers, Reactions and Held Actions).

```
notation = term { "+" term }
term     = count "d" sides [ keep ] [ explode ]
count    = 0 to 100
sides    = 2 to 1000, or "[" a declared die's name "]"
keep     = "kh" K, or "kl" K, where K is 1 to count
explode  = "!", or "!!", then optionally ">=" N
```

| Notation | Means | Example |
|---|---|---|
| `NdM` | N dice with the faces 1 to M | `2d6`, `1d100` |
| `Nd[name]` | N of a die the game declares (see Declared dice, below) | `4d[fate]` |
| `khK` | Keep the highest K dice, dropping the rest | `2d20kh1`, advantage in a d20 game |
| `klK` | Keep the lowest K dice | `2d100kl1`, advantage in a roll-under game such as "Uugh!" |
| `!` | Explode: each die at its highest face is thrown again, as a new die, which may explode in turn | `5d10!`, a pool game' 10-again |
| `!!` | Compound: each die at its highest face is thrown again, and added to the same die | `1d8!!`, a card-initiative game's aces |
| `!>=N`, `!!>=N` | Explode, or compound, on N or more, not only the highest face | `6d10!>=8` |
| `+` | Joins terms, each thrown in turn and added | `2d[ability] + 1d[difficulty]` |

* **Keeping**: `kh` and `kl` keep by number, after explosions, so a die which compounds is kept or not as one die. Every die is recorded; those not kept are marked as dropped. When dice tie, the earlier die is kept
* **Exploding**: a threshold which every face meets is refused, as the die would never stop. Keeping and exploding are refused on a die whose faces have no numbers. A term keeps, then explodes, in that order: `1d6!kh1` is refused
* **How many**: a roll's notation throws from 1 to 100 dice, and a term may throw none, e.g. `0d[proficiency]`, so a function can write every kind of die a pool may have. A roll throws at most 1000 dice, explosions included; it stops exploding there, leaving room for the dice its notation still names, and the Timeline says so
* **No numbers**: numbers are not dice, so `1d8 + 3` is refused, saying to add the number in an expression, e.g. `this.total + 3`. A roll's `term` may be a number instead (see Dice in a roll)
* **No `-`**: a `-` term is refused in a roll's own dice. A roll modifier's `add`, and `add_to_roll`, take any notation with a `-` before it all, e.g. `-1d[setback]`, which subtracts its numbers and not its symbols: a game which wants a die which removes successes declares one which shows failures
* **Case**: upper and lower case mean the same for `d`, `kh` and `kl`, so `2D20KH1` is `2d20kh1`; a declared die's name is written as declared
* **`d6` alone** is refused: the count is always written, `1d6`
* **Keeps and explosions are not roll modifiers.** A `roll_modifier` block is a lasting change to rolls before they are made, such as advantage from a status (see Roll Modifiers, Reactions and Held Actions); it may give a flag which a roll's notation then reads, e.g. `2d20kh1` for advantage

## Declared dice

A game declares a die whose faces are not 1 to M, and the symbols a face may show:

```hcl
symbol "threat" {
  label = "Threat"          # optional, as is `description`
}
symbol "failure" {}
symbol "skull" {}

die "difficulty" {
  label = "Difficulty"      # optional, as is `description`
  faces = [[], [failure], [failure, failure], [threat], [threat], [threat], [threat, threat], [failure, threat]]
}
die "fate" {
  faces = [-1, -1, 0, 0, 1, 1]
}
die "omen" {
  faces = [{ value = 1, symbols = [skull] }, 2, 3, 4, 5, 6]
}
```

* A face is a whole number from -1000 to 1000, a list of declared symbols, `[]` for a blank, or both as `{ value, symbols }`. A symbol shown twice is written twice
* A symbol is a name a face can show. It has no value of its own: what a symbol means, and which cancel which, is in the outcome which reads it
* A face's symbols are written as a list, even one: `faces = [1, skull]` is refused, saying to write `[skull]`
* Faces may repeat, as a fate-dice game's do. Their order is the order written, which is what the Timeline and the page show
* **`tray = false`** keeps a die out of the GM's dice tray and the pool builder, for a die only the rules throw, such as a fifth edition game's Great Weapon Fighting dice, a d6 whose 1 and 2 count as 3. It is `true` if left out, and changes nothing about how the die rolls, nor where its notation may be written
* A die's faces are fixed when the game is loaded. `NdM` needs no declaration: it is a die with the faces 1 to M, and no symbols
* A declared die is thrown by choosing one of its faces, each equally likely, with the world's generator, as `NdM` is thrown. Terms are thrown in the order written, each die and then its explosions before the next die, so a roll of `NdM` uses the generator as it always has
* A face with no number counts 0

`charming-rpg check` checks notation written as text, with every die it names. Notation worked out in play is checked as it is rolled: one which is wrong refuses the roll, saying what is wrong and where the notation came from.
