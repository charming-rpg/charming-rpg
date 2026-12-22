# Explain on the page

Part of [The page](../../PAGE.md), which lists every section.

How a value was worked out, and how it came to be, on asking (see Explain in docs/engine/explain.md).

* On a sheet, a number which can be explained is a button, dotted underneath: pointing at it, or tabbing to it, says "Why?", and choosing it opens the explanation as a popover over the page, placed under what asked (over it where there is no room below), inside the window and, on a sheet in a dialog, inside the dialog, and kept in view as the page scrolls, never in the page's flow, so nothing around it moves or stretches; one is open at a time; Escape closes every explanation open, unless it leaves a field or a dialog (a sheet in a dialog closes as it did, keeping its explanation for when it opens again), and puts focus back on what asked
* It leads with the value and what it worked out, "16, adding up:", "60, the largest of:", a term to a line. The formula as written is the GM's alone, tucked away beneath them, under **Formula**, closed, as a raw formula is for an author, not a GM at the table; a player is told the parts ("+2 Proficiency bonus") and is sent no formula
* Each line has its amount first, signed past the first, "+2 Proficiency bonus". What contributes stands out; a term adding 0, or a read of what is empty now, is greyed and says so, "(adds nothing now)", "(empty now)"; of several, the one taken says "(taken)", and the rest "(gives way)"
* A value which reads one thing only is said in words, "60, from:" and "60 Stride from Red", what and whose, where it said "60 Red's Stride" under "60, from:", which went round in a circle (`web-tests/tests/explain.spec.js`)
* A read which explains is itself a button, opening its own explanation beneath its line, as a tree, and closing it again, so a bonus's own derivation shows beside the value it adds to
* A part which did not count is shown as not counting, with why, in words, not only by colour
* **A house rule** which gave the value says so, e.g. "A house rule: stronger_rabbit in Fierce Rabbit; the game says 0.", and a value of something a layer added, "Added by house rules: House Rules." (see Content Layers in docs/dsl/content-layers.md)
* The explanation follows the sheet: if the value changes while it is open, it is asked for again
* A stored value shows its latest change, and "Earlier" goes back a page at a time
* **The GM's screen** has "Why?" on each number in an entity's stored attributes, and on every value in its views, with the note when reads differ from the formula, folded away under **Reads and the formula**, closed, as it is for an author wondering why a value surprises them, not a note to read at the table: "Named, and not read: self.shield.BONUS", "Read, and not named: pack of Tamsin". Its table lists stored values as stored, so a value a status changes reads differently there than in its explanation, which follows the sheet
* **The creation page's sheet** has the same "Why?", worked out by the module when it has one, and by the server otherwise, and drawn by the same component, `Explained`, with the maker's class names (`MAKER_LOOK`) and its own reads opening beneath their lines: it says only what its explanation has, so a value with no formula, or no part, shows none, and a read of the character's own leaves out whose it is
