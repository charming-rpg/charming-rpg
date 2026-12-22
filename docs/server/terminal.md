# The terminal

Part of [Running Charming](../../SERVER.md), which lists every section.

`charming-rpg new` and `charming-rpg play` play in a plain TTY: lines of text on standard input and output, with no cursor control, no full-screen layout and no colour. Because it only reads and writes lines, a game can be played from a script, with the output compared with an expected transcript. `charming-rpg remote play` shows the same text, and takes the same commands, through the API server.

* After each action it prints the `play` view: the place, the numbered list of actions, and the latest Event Log entries. It relies on the game system having views named `play` and `character_sheet`
* Unavailable actions are listed with their reason, e.g. "4. Hit Rabbit (30%, advantage) (unavailable: Nothing to hit with in hand)"
* Action numbers are places in the engine's list of options, so they follow its defined order. They change as things move (see Action numbers which stay put in BACKLOG.md)
* With `gm = manual`, an outstanding request for time is shown as "Waiting for the GM: Wren asks for 1 round (Steady Aim)." by who asked, as the summary names them, and their reasons (with no one named, "1 round requested."); one the GM has held (`gm hold`, over `charming-rpg remote play`) as "Held by the GM: Wren asks for 1 round (Steady Aim). No time passes until the GM types gm approve, or gm advance <n>." A status's time left is said in the game's words, as the page says it ("10 minutes", not "100 rounds"). The local TTY has no commands to answer it, so time cannot pass there (see BACKLOG.md); `charming-rpg remote play` has them
* Once the scenario has ended, it says so once: "The scenario has ended. Type restart to play again, or quit."
* Real time on Timeline entries is shown only with `--times`. `CHARMING_FIXED_TIME` fixes the clock, so transcripts do not depend on it

Commands, as `help` lists them:

* **A number**, to take that action
* **An action typed by name**, e.g. `throw` or `pick up shell`. Typed words match a label if each word starts some word of it, in any order, ignoring case, and ignoring what the label has in brackets, its chance and warnings: `go outside` matches "Go to Outside", and `run` does not match "Throw Stone at Rabbit (60%, miss and Rabbit run)". One match is taken; several are listed with their numbers, to type one
* **Words and two numbers**, e.g. `walk 3 4`, to go there (see Maps in the terminal)
* **`yes`** and **`no`** (or `y` and `n`), to answer the question the game is waiting on (see Prompts in the terminal). With nothing waiting, they are typed actions
* **`sheet`**, to print the character's sheet (see Sheets in the terminal)
* **`look`** alone prints the play view again. **`look <name>`** prints the first view whose `subject_type` matches the entity, or just its name and description if there is none. Names match as typed actions do, against the names as the player sees them now (names can change, e.g. through text templates), and only things nearby: the player's character, what it carries, its place and what is there. Several matches are listed with numbers to choose from; none says "There is nothing called "stone" here."
* **`why <value>`**, to say how a value was worked out (see `why`)
* **`log`**, to print the whole Event Log
* **`timeline`**, to print the whole Timeline, with rule runs, values, before and after values and causes
* **`restart`**, which asks to be typed again to confirm ("Start again from the beginning? This game will be lost. Type restart again to confirm."), unless the scenario has ended
* **`help`**, and **`quit`** (or `exit`), which says goodbye: "Goodbye. The game is saved; carry on with: charming-rpg play <world file>"

`charming-rpg remote play` adds `asks`, `answer`, `faces` and `roll` (see Asks in the terminal), `own dice on` and `own dice off` for the player's seat (see Own dice in docs/engine/randomness.md), the GM's commands and `version` (see `charming-rpg remote` in docs/server/command-line.md).

## Rendering

### Control characters

Names and text come from content, from a world and from other players, so the terminal is never sent a control character from them. The TTY and `charming-rpg remote play` show each C0 control (but for the line end and the tab), DEL as a picture, e.g. the escape character as ␛, and each C1 control as its code, e.g. `\x9b`, so the text can be read and acts on nothing: a name cannot clear the screen, change its title or write to the clipboard. Bytes which are not UTF-8 show as `\ufffd`.

The exact text, so transcript tests have a fixed expected output. From Morning Bonk:

```
== Outside ==
Bright! Grass. Sky big.
Here: Stone, Rabbit
Exits: Cave

== Uugh ==
Round 3. Life 5. In hand: Shiny shell.
Inventory: none

Actions:
  1. Go to Cave
  2. Pick up Stone
  3. Drop Shiny shell
  4. Hit Rabbit (30%, advantage) (unavailable: Nothing to hit with in hand)
  5. Throw Shiny shell at Rabbit (30%, advantage) (unavailable: Shiny shell not good for throw)
  6. Sneak up on Rabbit (30%, advantage)
  7. Wait

Log:
  Uugh wake up. Dark. Smell of old fire. Light come from outside.
  Uugh pick up Shiny shell.
  Uugh go to Outside. Bright! Grass. Sky big.

>
```

* Panels are printed in the order the view lists them, each starting with its title as `== Title ==`, but for the actions and log panels, which start `Actions:` and `Log:`
* **Attribute panel**: the title is the entity's name, then its description on the next line (if not empty), then one attribute per line as `Label: value`. Derived Attributes are followed by `(derived)`. Numbers are printed as plain numbers without trailing zeros (see Numbers with decimals in docs/engine/numbers.md); booleans as `yes` or `no`; sets and lists as comma-separated values in their stored order; entities as their names; empty lists as `none`
* **Entity lists**: names separated by commas, or `none`
* **Event Log lines**: action and event messages as written; changes to `logged` attributes as `<entity>'s <label> went from <before> to <after>.`, using the attribute's `label` (or its name if it has none) in lower case, e.g. `Rabbit's life went from 2 to 0.`
* **Errors**: `Error: <message>`, on a line of its own
* **Timeline entries**: one a line, as `#<id> t<tick>.p<pass>.<sequence> <kind> <details> [<target>] (cause #<id>) @<time> by <actor>`, e.g. `#17 t5.p1.3 attribute changed LIF 2 -> 0 [Rabbit] (cause #15) by procedure bonk`
  - `[<target>]` is the entity the entry is about, left out when there is none
  - `(cause #<id>)` is the entry which led to this one, left out when there is none
  - `@<time>` is real time, in milliseconds since the Unix epoch, printed only with `--times`
  - `by <actor>` is who or what made the entry: `user`, `engine`, the GM, or the action, rule, watcher or procedure, e.g. `rule become_bonked`

The panel rendering is in `crates/charming-rpg-cli/src/render.rs`, shared by the TTY and `charming-rpg remote`.

## Prompts in the terminal

* A waiting Prompt is shown with its question, e.g. "Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite. Type yes or no.", and the TTY accepts `yes` and `no` (and `y` and `n`)
* **A choice in a Prompt**: a Prompt with inputs numbers the options of all its inputs in one run. `yes 2` chooses the second, and `yes 1 3` two of them. `yes` alone chooses nothing for an input which may be left empty, and is refused for one which may not
* The TTY has no way to answer as the GM, or to cancel; `charming-rpg remote` has `gm cancel`, which answers no
* It is the same in `charming-rpg remote play`

## Choosing an action's inputs

* An action with wanted inputs asks for each in turn, numbered, after it is chosen: one number, or several separated by spaces, with a number repeated for `repeat`
* The count is checked before the choice is sent, and asked again if it is wrong
* `cancel` gives up the action
* `charming-rpg remote play` asks the same, through the server's choices call (see Choose an action's inputs in docs/API.md)

## Visibility in the terminal

The TTY plays as a player of the first seat, so it follows `visible` too (see Visibility in docs/engine/visibility.md).

## Statuses in the terminal

An attributes panel lists each status before its rows, with its stacks and what is left, e.g. `Status: Sheep, 5 rounds left` or `Status: Bleeding 3`, and each use the entity keeps up, e.g. `Keeping up: Concentrating: Blessed (2 targets)`.

## Maps in the terminal

* The TTY of `charming-rpg play` and `charming-rpg remote play` show positions as text, through a `map` panel, so a system with none shows none. They have no map picture
* **`walk 3 4`** is any words and two numbers: the words must match one action which asks for a path, by its label, so the clients know no game, and the server is asked for a route. A path action's number in the action list says it needs a path
* A panel kind this build does not know becomes `PanelModel::Unknown`, so an old `charming-rpg remote` leaves it out

## Commanded entities in the terminal

The TTY lists commanded entities' actions under their names, numbered with the rest, in `charming-rpg play` and `charming-rpg remote play`.

## Sheets in the terminal

Each component has a plain form: a stat or row is `Label: value`, a track `7 of 7`, chips a comma list, a list a table, a figure a list of slots.

* `sheet` prints the `character_sheet` view, which for a game system with a sheet is its first page; `sheet spells` prints another page, by name
* `why <path>` explains a value by its path (see `why`)

## `why`

`why <attribute>` explains the played character's attribute, and `why <attribute> of <entity>` another's, matching names loosely as `look` does. It shows what the page shows, as text, so transcripts can show an explanation (see Explain in docs/engine/explain.md).

* It takes an attribute's name, with spaces for underscores, or the start of its label: `why hit bonk`, `why guard`. A name comes first, then a whole label, then the start of one, so `why resistances` is Resistances, even where "Resistances of its own" is declared before it
* On a sheet, it takes a value's path too
* Through `charming-rpg remote` it takes the name only, as the client has no labels
* `why` alone says what to give: "Why what? Name a value, e.g. why guard."

## Asks in the terminal

* **`charming-rpg remote play`** lists a seat's open asks when there are any. `asks` lists them again, and `answer <n> [own] <choices>` answers one, choosing each input in turn by number, with `own` for the player's own dice. `faces …` gives a waiting throw's faces, e.g. `faces 14 3`, and `roll` has it rolled by the generator. It says what a throw wants, with a declared die's faces. Each is taken only while there is something to answer, so a game's action of the same name is still taken otherwise
* **`charming-rpg play`** has no GM, so nothing asks

## What the terminal does not do

Not built:

* The GM's commands in the TTY of `charming-rpg play`, so a scenario with `gm = manual` cannot pass time there (see The GM's tools for time and turns in BACKLOG.md). `charming-rpg remote play` has them
* Switching the GM's mode, or who the rules play, in either
* Choosing a seat, in either: the TTY plays the first seat, and `charming-rpg remote play` the first free one (see Who plays which seat in docs/server/roles.md)
