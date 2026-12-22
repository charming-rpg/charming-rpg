# Errors in game terms

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

The DSL is read and written by game authors, not only programmers, so errors are in the game's own words, and point to the line:
* An error says what went wrong in game terms, e.g. "`self.STR + self.hand.WEAPON_BONK`: Uugh's hand can be empty, so `self.hand.WEAPON_BONK` can be nothing. Use `default(self.hand.WEAPON_BONK, 0)`", rather than an internal message about null values
* In play, an error about nothing quotes the expression, says why it is nothing (e.g. "because Uugh's hand is empty"), and gives the DSL line. Whether a slot is empty is only known in play, so it is reported then; `charming-rpg check` warns of it beforehand (see Load-time Checks in docs/dsl/load-time-checks.md). Values of the wrong kind which can be seen before play (e.g. text in arithmetic, a number as a condition, `set` with the wrong type) are load errors
* `charming-rpg check` reports every error, up to 200. Of more, it shows the first 200, says how many there were in all, and tells the author to fix these and check again, so a file of tens of thousands of mistakes neither fills the screen nor takes long to report
* Examples in error messages and help use no game's names, e.g. `input.target.<ATTRIBUTE>`
* `docs/GLOSSARY.md` explains the words authors meet, and `docs/COOKBOOK.md` has short recipes to copy
