# Numbers

Part of [How a World Runs](../../ENGINE.md), which lists every section.

Numbers in the game are exact, so results are the same on every computer, every run and every replay (see Stable maths in AGENTS.md). The language's side is Numbers in docs/dsl/language-rules.md.

## Numbers with decimals

* `number` is an exact decimal number with up to 3 decimal places, e.g. `0.1`, `35.1`, `-2`. It is stored as a whole number of thousandths, so arithmetic is exact and the same on every computer. Floating point is never used, in numbers, dice or the generator
* Addition, subtraction and comparison are exact. Multiplication rounds to 3 decimal places, half away from zero, as division does (see Division and rounding). Arithmetic which overflows is an error
* There is one kind of number, not a separate decimal type: whole numbers behave exactly as they would as integers
* Numbers are shown without trailing zeros: `40`, `40.1`, `0.5`, e.g. "Throw: 40.1" on a sheet, and "Uugh's throw went from 40 to 40.1" in the Event Log

## Division and rounding

* `a / b` gives the quotient, rounded to 3 decimal places, half away from zero, the same rule as multiplication, e.g. `self.THROW_BONK / 2` gives 1.5. Dividing by 0 is an error, which rolls the tick back like any other error while running
* `floor(x)`, `ceil(x)` and `round(x)` give whole numbers: towards minus infinity, towards plus infinity, and to the nearest with halves away from zero. A game system chooses how its results are rounded
* **Exact rounding of a division**: `floor`, `ceil` and `round` of a division written directly inside them, e.g. `floor((self.STR - 10) / 2)`, round the exact quotient, not the quotient rounded to 3 places. So `floor(9999 / 10000)` is 0, not 1, as 0.9999 would first round to 1.000. Whether a division is written directly inside is decided from the expression's form, at load time
* `a % b` is the remainder, exact, with the sign of `b` (`-1 % 4` is 3, `7 % -4` is -1), so it cycles through a list as `n % length(xs)`. A decimal operand is allowed (`7.5 % 2` is 1.5). `% 0` is an error, as dividing by 0 is. It binds as `*` and `/` do
