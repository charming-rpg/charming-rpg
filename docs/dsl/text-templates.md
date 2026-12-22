# Text Templates

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

Text can include expressions, using HCL's template syntax
* `${expression}` inserts a value, e.g. `"Sword +${self.BONUS}"`, `"${self.name} hit ${input.target.name}."`
* A conditional inside `${}` chooses between two pieces of text, e.g. `"Small. Fluffy. ${self.BONKED ? "Not move." : "Nose twitch."}"`. This is the easiest form to read for short choices
* `%{ if condition }...%{ else }...%{ endif }` chooses between longer passages of text, e.g. in heredocs
* `%{ for x in list }...%{ endfor }` repeats text for each item in a list
* `$${` and `%%{` write a literal `${` or `%{`
* Long text can use HCL heredocs (`<<-EOT ... EOT`), which also allow templates
* **Text in quotes ends on its own line**, as HCL says: one left open, or running on to the next line, is refused where it opens, e.g. `name = "Mouse` then `hole"` below it, saying "this text has no closing `\"`". Longer text goes in a heredoc. An expression inside `${...}` may run over several lines
* **Text in a file of its own**: a game system's or scenario's `text` folder holds templates, one a file, e.g. `text/throw_result.txt`, named `text.throw_result` wherever an expression is, e.g. `message = text.throw_result`. The file is written as the text inside the quotes would be, `${...}` and `%{ if }` and all, with no quotes and no escapes, and the end of its last line is not part of it. It is worked out where it is named, with the names available in that place, as if written there, so `charming-rpg check` checks it there, and an error points into the file. A name with no file is refused, with a suggestion. `charming-rpg fmt` leaves the files as written (see MVP36.md)

Where templates are allowed, and when they are evaluated

| Where | Evaluated | Notes |
|---|---|---|
| `name` and `description` of entities and definitions | Every time they are read | They stay up to date, like Derived Attributes, so "Sword +${self.BONUS}" changes when `BONUS` changes. `self` is the entity being named or described |
| Action `label` and `reason` | Every time actions are listed | `let` values which need no roll, `roll.<name>.flags`, and the results of calls which need no roll (e.g. `call.throw.chance`), can be used (see Let values before and after rolls, and Results) |
| Action `message` and event `message` | Once, when written to the Event Log | Values are fixed at the time, and so are names written `${x.name}`; a viewer who cannot see an entity reads "Something" (see Log messages) |
| `end_scenario` `message` | Once, when the scenario ends | |
| An ending's `read_aloud`, `notes` and `rewards`, and an encounter's `read_aloud`, `notes` and `treasure` | Every time they are shown to the GM, and once, when written to the Event Log or left as a note | They name a character as it is now: see Words read as they are shown, below. There is no `self` |
| Panel `title` and `text` | Every time the view is built | |
| Values of other `string` attributes in definitions and entities | Once, when the entity is created | The result is stored. For game-defined text which must stay up to date, use a `derived` attribute with a template as its `value` |

* Templates in `name` and `description` are part of the dependency graph: the engine tracks which attributes they read, and a name which depends on itself (directly or through other templates and Derived Attributes) is a load error, e.g. "the name of `hero` depends on itself: hero.name -> home.name -> hero.name". The checker follows reads through `self` and `entity.<name>`; a read which depends on where things are, such as `self.hand.name`, is only known in play, and stops with an error at the engine's depth limit
* Following the Null rule, `null` in a template is written as `nothing`. An error while evaluating a `name` or `description` shows as `ERROR`, and is recorded on the Timeline, like a Derived Attribute error
* An error in a part of a message, a label or a reason is handled the same way: that part shows as `ERROR`, the rest of the text is written, and the tick goes on. A message, label or reason on the Timeline, such as a skipped command's reason or a Prompt's question, is followed by an error entry for each such part, caused by the entry which holds it, saying what went wrong and where (e.g. `"Reach ${self.STR + self.hand.STR}."` with an empty hand is "Reach ERROR."). A template's value elsewhere, e.g. the `value` of a `set`, is a game calculation, and an error in it halts the tick
* `%{ for x in ... }` in a template needs a list, as `for` does elsewhere: `null` writes nothing, and anything else is an error
* Text is plain, but for prose, which has a few marks of its own (see Prose, below). A name, a label, a message and a reason are shown as written

## Words read as they are shown

An entity's `name` and `description` are read live, so they follow a rename: a player may rename the character in their seat, and the GM may rename anything (see Rename in PAGE.md). The scenario's own words which a GM reads out or a table sees follow it too, as these are templates, read with no `self`, on the world as it is **when they are shown**:

| Words | Shown | Read as |
|---|---|---|
| An ending's `read_aloud`, `notes`, `rewards` | In the GM's list of endings, and the table's note of the one it ended with; and once as it ends, as the Event Log's lines | Prose for `read_aloud` and `notes`, text for `rewards` (see Prose) |
| An encounter's `read_aloud`, `notes`, `treasure` | In the GM's list and Start dialog; `read_aloud` once more, as the note a rule leaves the GM when it starts the encounter | Prose |
| An encounter's `rewards` | In the GM's list and the fight's end, and once, in the Log, as the GM gives its treasure | Text (see An encounter's treasure in docs/dsl/content-layers.md) |
| A map trigger's `message` and `remind` | Once, as it fires (see Triggers in docs/dsl/maps.md) | As any message and note are |
| A definition's and an entity's `description` | Every time (see Text Templates) | Prose |

* **Write the name as a template**, e.g. `read_aloud = "The village thanks ${entity.wren.name}."`, and a Wren renamed Wrenna is "Wrenna" wherever it is read after. In the Event Log, as in any message, `${x.name}` is the entity's name, named when the log is shown
* **A part which fails** reads `ERROR`, the rest of the words are as written, and the error is said where the GM will see it: an error entry on the Timeline after the line of the Log, caused by it, and `problems` in the offer of an ending or an encounter, which the GM's dialog says. The words are never blank, and nothing halts
* **Not the others**: a scenario's `description`, a `label` and the other plain text are read where no world is yet, or are names of their own, so they stay text as written. A note a GM writes in play is theirs, as written
* **`charming-rpg check`** holds each to text as it holds any template, with no `self`, and **warns** where one of them, or a trigger's `message` or `remind`, writes out the name of a character in a seat: "ending `sesk_freed` writes `Wren` in its `read_aloud`, the name of the character in seat `wren`, which its player may rename", saying what to write instead, `${entity.wren.name}`. It reads the literal text of the words, as a whole word, case as written, with the seat's name as the scenario writes it (its `name`, or the `name` step of its `choices`, or its definition's). It is a warning, as the words may mean the name the scenario gave
* **The workshop's forms** keep writing the words they are given as typed, with a `${` as a literal `${`, as the trigger form does. An ending whose words are a template is shown with them as written, and the form writes them back as they were (`templated` in the API's endings, see docs/API.md); the encounter builder shows a field which is a template as it is in the blocks and does not change it

## Prose

Prose is text which is read, not a name or a message. It may carry **a few marks**, and no others, the same for every game system. The language reads them once (`charming_rpg_dsl::prose`), and every client draws them or shows the text plainly (see Prose in docs/page/module.md).

**Where prose is read**: a definition's and an entity's `description` and `help`, an attribute's and a derived attribute's `help`, a status's `description`, a game system's, a scenario's and a layer's `description`, an encounter's `read_aloud`, `notes` and `treasure`, an ending's `read_aloud` and `notes`, and a sheet's `text` part. In the workshop's shapes each is a `prose` field. Nothing else is: an entity's or definition's `name`, an action's `label` and `reason`, a message to the Log, a `short`, a Prompt's question and a `rewards` line are text as written, and a `*` in one is a `*`.

| Mark | Written | Read as |
|---|---|---|
| Paragraph | A blank line between | Paragraphs apart. A single line break inside a paragraph is a space, so long text can be wrapped, e.g. in a heredoc, and each line's ends are trimmed |
| Strong | `**Darkvision.**` | Bold, e.g. a trait's or a rule's name run in |
| Emphasis | `*one creature*` | Italic. It may be inside strong, and strong inside it |
| List | Lines starting `- ` | A bulleted list, one item a line. A line which does not start `- `, or a blank line, ends it |
| Table | Lines starting `\|`: a header row, a row of `---` cells (`:--`, `--:` and `:-:` align the column left, right and centre), then the rows | A table, with its header. A bar is not needed at a line's end. A short row is filled with empty cells, and a longer one loses its extra. Cells hold strong and emphasis, and no other marks |
| Escape | `\*`, `\|`, `\-`, `\\` | The character itself. A `\` before anything else is a `\` |

* **A mark is closed in its paragraph.** A `**` or `*` with nothing after it but a space, or with no closing mark in its paragraph, or whose closer follows a space, is the text `**` or `*`: `Roll 2d6 * 3` is text. A `**` is no closer of a `*`
* **A list or a table may follow a line of a paragraph** with no blank line between. A table is lines starting `|` where the second is a row of `---`; bars with no such row are a paragraph
* **Nothing else is a mark.** A heading, a link, a picture, raw HTML, a numbered list, underscores and backticks are text as written, so a game's text cannot reach outside its box
* **Plain** is the one reading of prose with the marks taken out: paragraphs a blank line apart, a list's items each on a line with `- `, a table's rows each on a line, cells apart by ` | `. The TTY, `charming-rpg play`, a tooltip and a search read prose so
* **A template is worked out first**, and each value it writes into prose is written as text, its marks escaped (`prose::escape`: `*`, `|` and `\` get a `\`, and a `-` which would start a list item), so `description = "**${self.name}.** It burns."` is strong round the name whatever the name is. The same value written into a message or a name is as it is. What is not a template, e.g. a function's result, is as written
* **A sheet's `text` part** is prose only where its `value` is text written in the part; what it reads of an attribute is that attribute's own. A `row` of a group laid out as `prose` is a value, not prose
* `charming-rpg fmt` leaves prose as written

`charming-rpg check` warns of these, where they are written (file and line), and each stops nothing, as the text still reads:

* a `**` left open: "a `**` is left open in `description`". A single `*` is not warned of, as it is often arithmetic
* a table with no row of `---` under its header, or a table's row with more cells than its header
* a `**`, or a line starting `- ` or `|`, in a `name` or a `label`, which is shown as written

Only literal text can be checked: a string, and the literal parts of a template, which is read with a word in place of each thing it works out. What a template works out is escaped in play, so it cannot make a mark.

## Log messages

A viewer may not be allowed to see an entity a message names. If log messages were stored as finished text, its name would reach players who should not know of it, and the same entry could not be shown differently to the GM and to each player.

So a log message is stored as a list of segments, not as a single string
* Literal text, from the template
* Values (numbers, text, booleans), fixed when the message is written, so the log records what was true at the time (e.g. `LIF 2 -> -1`)
* **A name**, from `${x.name}`: the entity's id beside its name as it was written. The Timeline reads the same for ever, even if the entity is renamed or gone
* **An entity**, from `${x}` with an entity as its value, and in the engine's own messages, such as a Prompt's question: the entity's id alone, named when the log is shown
* **Words for the GM alone**, from `${for_gm("...")}`: the segments of its text, which only the GM's Event Log shows. What a message says to the table and what it says to the GM alone stay one entry, e.g. `"${self.name} casts ${source.name}.${for_gm(" What it does is for the GM to say.")}"` reads "Wren casts Bane." to players, and the whole to the GM. Put the space which parts them inside, so a player's line has no space at its end

For example, `"${self.name} pick up ${input.target.name}."` is stored as `[name uugh "Uugh"] " pick up " [name branch "Tree branch"] "."`. Whoever can see an entity reads its name; a viewer who cannot see it reads "Something" (see Visibility in docs/engine/visibility.md). Plain text would keep no entity, so the entry could not show "Something" to a viewer. The name of an entity since gone, such as a potion drunk, is read by the GM, and by a player who sees what held it, such as the pack it was in: "Tamsin drinks Potion of healing." Something nothing held, such as a creature on a map, stays "Something" to players, as nobody can now tell whether they saw it.

Not built: names which differ by viewer, e.g. an item which is "Unidentified sword" to the players and "Flame Tongue" to the GM, or a disguised character (see Modified names and descriptions). A name is kept as it was written, the one everyone who can see the entity reads.

The same applies to `end_scenario` messages, to the text of rejection reasons recorded on the Timeline, and to the labels and reasons of actions, Prompts and requests for time.
