# Charming MVP 44 - Design Tools: Making a Scenario on a Game System

**Status: in progress.** Steps 1 and 9 are being built; steps 8 and 10 are built (see Implementation Status). No other decision is taken yet. Each gives its recommended option first, and the document is written as if those were chosen.

A GM who runs a fifth edition game wants their own scenario: a crypt of their own, a wight with a trick the book does not have, a cursed sword, a trap which rolls its own dice, and three fights they can start with one press. Today that means writing HCL and CSV by hand, on the server's disk, and finding mistakes with `charming-rpg check`. This gives them tools on the page instead:

* **The workshop**: a scenario being made, kept on the server for its designer, checked as it is written, play-tested in a world of its own, and taken away as a folder
* **The editor**: a form for each kind of thing the game system lets a scenario add, e.g. a monster, a spell or a magic item, built from what the game system declares, with a preview of the result as the game will show it
* **The graph**: a picture of the content in the manner of Node-RED, each block a node and what it reads and changes wired between them, read only
* **The dice pool builder**: a pool put together from the game's own dice, with the exact chance of each result
* **The encounter builder**: monsters chosen from the game's catalogue and the scenario's own, placed on the scenario's map, with the game's own measure of how hard the fight is, kept as a prepared encounter the GM starts in one step

It starts on Authoring Tools, Encounter builder (GM Combat Tools) and Custom Dice and Pool Results in docs/features/dice.md, and on Diagrams of a game's content (now this document's graph), Chances with advantage, Monsters onto the map and into the turns in one step, and Homebrew items a player brought, once in BACKLOG.md (now What a definition gives in docs/dsl/abilities.md). It makes a game system's own content no easier to write: the first designer is a GM making a scenario on a game system which exists, and a fifth edition game is the test of it.

As ever, the engine knows no game. The page knows no monster, spell or item: every form, filter and preview comes from what the game system declares, so the same tools make a Uugh! stone and a fifth edition game wight.

Anything not listed here is out of scope (see Excluded).

# Goals

* **A GM makes a scenario without writing HCL**, and never has to leave Charming to find out what a column means or why a value is refused
* **What the tools make is the language, not a copy of it.** A design is HCL and CSV files, the same as `content/`, so a designer can open the text, a scenario made by hand can be opened in the tools, and nothing the tools make needs them to play
* **A custom thing is made the way the game's own are.** A custom monster is a row the game system makes into a monster, with its abilities, sheet and difficulty, exactly as a printed one is, so it cannot drift from the rules
* **Mistakes are found as they are made**, at the field which made them, in the words `charming-rpg check` uses
* **Exact chances**: the pool builder counts, and never estimates with floating point or samples (see Stable maths in AGENTS.md)
* **Play-tested before it is played**: a design becomes a world in one press, and a world in play is never changed by editing its design
* **A designer cannot harm the server or another user**: a design is bounded in size, and runs only within the engine's budgets

# Features

## A. The workshop

### Designs

* A **design** is a scenario being made: its files, its game system, its name and its owner. The page lists a user's designs under **Workshop**, beside their library
* **New design** asks for a game system the server offers, and a name, and writes a `scenario.charmrpg` with `system` set, and no characters. **From a scenario** copies one the server offers, on the same game system, so a designer can start from a fifth edition scenario
* A design is kept in the users' store, as its files: each a path, e.g. `monsters.csv`, and its text. Nothing of a design is in a world file until a world is made from it (see Play-testing)
* **Only its owner** can reach a design, as with a library character (see Who can reach a character in docs/server/users.md): another user gets `404`
* **Limits**: at most 64 files, each at most 256 KB, and 2 MB in all; paths as table paths are (see Declaring a table in docs/dsl/tables.md), ending `.charmrpg`, `.csv` or `.txt`. A design is text alone: no `theme` block, no `image`, no art or pictures, which are not in this MVP (see Excluded). A design holding more is refused at the file, with why
* Every change is stored as it is made (see The table in AGENTS.md). A design keeps its last 50 versions, each with when it was saved and what changed, and the designer can go back to any of them

### Checking

* Every save is checked, with the game system the server has, as `charming-rpg check` checks a scenario, and every error and warning is shown: at the field which made it in a form, and at its file and line in the text
* A check takes the design's files and the game system's, and nothing else. It runs in a worker of its own, within the loader's limits and a time limit of 5 seconds, so a design which is slow to load holds up nothing else
* A design with errors is saved, as a draft character is: a designer can stop half way through a monster. It cannot be play-tested until it has none

### The text and the structure

* Each file of the design has two views, side by side or one at a time: **Text**, the file as HCL or CSV, and **Structure**, the same file as its elements. The designer can change either, and **each follows the other as the designer types**, not when the file is saved
* **View** offers Blocks and maps, Text and blocks, Blocks, Text, Text and structure, and Structure, in that order, and a design opens on **Blocks and maps**: the blocks (see `crates/charming-rpg-server/web/blocks.js`) are a GM's words, where the text and the structure are a programmer's (a UI review found a GM new to the workshop met two panes of code first, and the user asked on 2026-12-01 for the blocks before the text). A table, a CSV file, has no blocks or maps, so it opens on Text and blocks. Going to a line from elsewhere, e.g. what a recipe made, shows its block in **Blocks** or **Blocks and maps**, unfolded and marked a moment, and the text in any other view, or where no block is there
* **Blocks and maps** puts beside the blocks a small picture of each map written in the file, as `GET /api/v1/designs/{design}/maps` gives it (see A design's maps in docs/API.md): its cells, grounds with their tile sets' pictures, terrain in its colours, walls, doors, areas named (each name whole on the picture, moved in from an edge it would be cut by, and a line up or down off a name put before it, `labelSpots`), who stands there, and sites and ways out as the map draws them (a site faint where the party has not found it, and dashed where it is hidden), read only, drawn in the browser (`mappictures.js`). The pictures stay in sight as the blocks scroll, come first on a narrow screen, and are drawn again as the design is saved; a design with errors keeps those last drawn, and says so. Clicking one, or its Open in the map tools, draws the design's maps in a test world, as Draw the maps does, opened on that map. Drawing them on the server, kept by the design's revision, was measured on 2026-12-05 and not taken: a picture by colour is 1 to 2 ms in the browser, and one with the tile sets' pictures, 190 to 250 KB from the server, was thought to show nothing a GM needs at that size. **Drawn with the pictures since 2026-12-09**, at the user's asking, after a GM took the overland set's flat colours in a picture for its pictures not loading: the pictures a design's maps use are fetched with the maps, each ground's small copy, 256 pixels a side, where that covers the size it is drawn at (see Tile sets in docs/dsl/maps.md), so a fifth edition scenario's previews fetch 0.3 MB, not 3.7, and a browser keeps each by its stamp; waited for up to 5 seconds, each shrunk once, smoothly, to the size it is drawn at and kept for the page's life, so drawing again is a copy; a ground whose picture has not come is its colour, as before. Should it prove slow on a large design, the pictures can be drawn once and kept for the GMs, by the design's revision. A file with no map says so and names the design's files which have them, each a link which opens it. A map's place in the picture of the block the GM is in, such as a creature's point, is not shown yet
* **Tabs of a long file's blocks**: All, then a tab for each sort of block, in the order they first come, named by the kind as the file has it, with how many, "Monster 3", "Rule 2", never made plural: the language gives a kind no plural, and one made by the page says "Mouses" and "Carrieds" (`web-tests/tests/blocks.spec.js`)
* **Cells in the blocks**: a ground's, terrain's or region's `cells`, which the language writes as a line of points, `[point(13, 0), point(14, 0), ...]`, is said in its block by how many cells it is, "48 cells, 0, 0 to 5, 7" for one rectangle, "9 cells" for any other, with **On the map…** and **Text** beside it (`mapcells.js`). On the map… opens the map's grid in a window, from the map block it is in, with the design's last picture of the map under it where its grid is the same: a click or a drag over cells adds them, or, begun on a cell already in, takes them out, Clear takes them all, and **Done** writes them as one edit, on a square map as rectangles, the largest first, and what is left alone as points, each in order row by row from the top, so the same cells are always written the same (an 80 by 60 map painted in scattered pairs, 4,364 cells, is written in 20 ms); on a hex map as points. Emptied, and not needed, it is taken out. **Text** shows it as written, to change there, until it is written, and a list worked out, or with anything else in it, is shown as written. The shapes say it by a value of its own, `cells` (see Blocks in docs/API.md). A wall's `points` are corners, not cells, and are said and picked their own way (below)
* **Walls in the blocks**: a wall's `points`, its corners in order, `[point(6, 0), point(6, 3)]`, is said in its block as where it goes, "6, 0 to 6, 3", "3 sides, 0, 0 to 4, 2", or "4 sides, all round from 2, 2" where it ends where it began, and on a hex map, where it is the edges it stands on, `[[3, 4, 0], ...]`, by how many, "5 edges"; with **On the map…** and **Text** beside it, as cells have (`MapCorners` in `mapcells.js`). On a square map each click adds the corner nearest it, the wall drawn from corner to corner as it is picked, with **Take back the last corner**; on a hex map a click puts the wall on the edge nearest it, or takes it off, the same edge whichever cell beside it it is written from. Done writes it as one edit. A measured map's corners, which are not on a grid, are said but not picked, and typed in the text. The shapes say it by a value of its own, `corners` (see Blocks in docs/API.md)
* **Grounds and terrain folded**: a map's `ground` and `terrain` blocks, which say where they are and little else, and which a GM paints with the Land tool rather than writes (a fifth edition scenario's fen has eight), are folded in its block into one line for each kind, closed, where the first of the kind was, "Grounds (3): cave, earth, tall grass", each by its `label`, else its name in words, the first four and then "…". A click opens it to its blocks, and it stays as left while the file is open. A ground or terrain added from the map's block opens its fold, so it is in sight; going to a line in one, from the Check or anywhere else, opens it; and a closed fold says how many problems its blocks have, "1 problem". A region which says only where it is, its `label` and `cells` or `area`, is folded the same, "Regions (4): Round the fire, The graveyard, …", though a trigger watches it, as the trigger says so itself; one which says who sees it, `visible`, stays as it is, where it is written. So are a wall which says only where it is and how it looks, its `points` and `look`, "Walls (19)", as a wall has no name, not one which stops only some things; every entry, "Entries (3): from the fen, from the undercroft, at 4, 7"; and a trigger which is a way on, as A way on makes one, "Ways on (2): into the culvert, up to the temple": its `label`, `where`, `on`, `who` and `repeat`, and effects which only move someone `to` another place, with no reminder, message or condition. A trigger which reminds the GM, starts an encounter or sends an event, which is what the GM reads at the table, stays where it is written, as do layers (asked for by the user on 2026-12-05, who chose ways on of the triggers, and every entry)
* **Structure** shows an HCL file as a tree: each block with its type and labels, the blocks inside it, and each attribute with its value, as written, e.g. `STR = 3` or `when = trigger.target == entity.rabbit`, with the comments above each. It knows no game: it is the language's shape, for any file. The designer can change a value, add or remove an attribute, add, remove, copy or move a block, and choose one to go to it in the text. A CSV file is a grid of its rows, by the columns of its first row, each cell editable, with rows added, removed and copied
* **Text to structure**: the text is read again a moment after each change. Where it cannot be read, the structure stays as it last was, greyed and not editable, with why and where, e.g. "line 12: a `}` is missing", until it can
* **Structure to text**: a change made in the structure changes only the attribute, block or cell it is for. `hcl-edit` keeps the rest of the file as written, comments and all, the change is formatted as `charming-rpg fmt` would format it, and the text's cursor and scroll stay where they were. A CSV file is written back as read, quoting and all, but for the changed row
* Both are worked out in the browser by the module (see The module in PAGE.md), from the same code `charming-rpg fmt` uses, so following needs no request to the server. The server checks a file when it is saved, as Checking says
* **One history**: undo and redo go back through the changes made in either view, as each is a change to the file
* The forms of the editor (see C) are the structure of one block or row, laid out by its kind's sections, so they follow the text as the structure does. A form changes only the block or row it is for
* A block the forms cannot show, e.g. a rule written by hand, is shown in the text alone, and the forms say it is there: "3 blocks are only in the text: rule `bones_rise`, ..."

### Play-testing

* **Play** makes a world from the design, with the designer as its GM, and opens it. It is a world like any other, marked as made from a design, and listed with its design
* A world keeps the definitions it was made with (see Tables in a world in docs/dsl/tables.md), so editing the design changes no world. **Play again** makes a new world from the design as it is now, and replaces the last, which it names, unless someone else is in it or it is open; **Play in a new world** keeps it (see Test worlds and publishing in docs/page/gm-screen.md)
* The design's characters, if it has any, are seats the designer or their players take. A design with none is played with characters from the designer's library, as any world is (see Library characters in seats in docs/engine/characters.md)

### Taking a design away

* **Download** gives the design as a `.zip` of its files, a folder which `charming-rpg check` and `charming-rpg play` read as they read `content/`, so it can be kept in version control
* **Upload** takes such a folder back as a new design, or as a new version of one, held to the same limits
* Making a design one of the scenarios the server offers to every GM is for whoever runs the server, who copies the folder into the content directory, as now (see Worlds on the server in docs/server/api-server.md)

## B. What a game system lets a scenario add

### Rows a scenario adds to a table

A game system makes its monsters, spells and items from tables (see Making blocks from a table in docs/dsl/tables.md). A scenario may add rows to them, so the game system's own blocks make the scenario's things too:

```hcl
# In the scenario: a wight of its own, made by a fifth edition game's own `definition "monster"`
table "crypt_monsters" {
  adds_to = table.monsters
  source  = "monsters.csv"
}
```

* **`adds_to`** names a table of the game system, or any other table which does not itself add rows. The scenario's table has no `key`, `type` or `column` blocks of its own: it has the other's, and its file must have the other's columns, as a table's file always must. It takes `source` or `rows`, and nothing else
* It is no table of its own: `table.crypt_monsters` names nothing. A table whose key is a range takes no rows from another, as each row's range would have to fit around the others'
* Its rows come after the game system's, in the order of its file, so everything made from the table, and every lookup, has them as if the game system had written them
* A key the game system's table already has is an error, at its cell: "`skeleton` is already a row of `monsters`, in monsters.csv. A scenario adds rows, and does not change them (see Content Layers and Patches in docs/features/content-management.md)." Changing or removing rows is Content Layers, which this does not build
* Several scenario tables may add to one table, in the order of their file paths. A scenario which `extends` another has its tables too
* Blocks made from a table with rows from a scenario are made when the scenario is loaded with its game system. A game system's checks still run on it alone, with no rows added

This is the one change to how content loads. Everything else in this MVP reads what is loaded.

### Forms derived from the game system

A game system says nothing extra for the editor: what a scenario may add, and how its form is laid out, is worked out from what the game already declares, so a form cannot drift from its table, and every game system has an editor without writing one (see Decisions, 9).

* **Kinds**: each table with a `type` whose rows a `definition` block makes is a kind, e.g. a fifth edition game's `monsters`, `spells` and `magic_items`; and so is each entity type with definitions written as blocks of their own, as Uugh!'s items are. A kind is named by its table, or its type, with the type for its label, e.g. "Magic item (magic_items)". A type with one definition, whose name begins the type's, is labelled by the definition's name: `wall_of_stone_wall` with `Wall of Stone` is "Wall of Stone", not "Wall of stone wall". A table with no `type`, e.g. a lookup of levels, is no kind
* **Fields**: a table's columns, each with its type, its `values` and its default, and the `label` and `help` of the attribute it is, or of its own `column` block, which may now have them. A kind without a table has its type's stored attributes. An enum is a choice, a set a list of ticks, `definition(weapon)` a choice of the game's weapons and the design's own, a template a text box which shows the text worked out for the preview
* **Sections**: first **Basics**, the key, `name` and `description`; then the section a field's `column` block says, or else its attribute's, with `section = "Abilities"`, which any game system can write beside an attribute's `label`, and which changes nothing in play; then, for a field which says none, from the sheets of the kind's type, or of a type it extends: the section of the first sheet group which shows it, directly or through a derived value which reads it, e.g. Natural AC under a stat block's defences, as Armour Class reads it. The rest are under **More**, so nothing is out of reach. A field may say `folded = true` (an attribute or a column, beside its `section`): a section whose fields all say it is folded until opened, and comes after the others, so riders and other rare columns are one click away, not fifty fields in a row. A column which is its row's own key by default (`default = key`) is in no section, and an entry which shares its name with others and which one row of another table lists, e.g. a monster's attack in its `ABILITIES`, says whose it is (`of`), "Bite (Allosaurus)" A section is where its first field is, and a table's fields are in the order of its file's columns, as its author knows them
* **Why `section` is written, not only derived**: a sheet shows some values through functions and lists, which no reading of it can follow, and is what players see, so it is not to be changed for the editor. A section said beside the attribute is where the author looks, is the same in every game system, and cannot drift from what it is said of. A fifth edition game's creature attributes say theirs, so a monster's form reads as a stat block: Kind and challenge, Defences, Movement and senses, Abilities, Skills, Actions, Legendary and Traits
* **Parts**: the tables whose blocks the kind's definitions offer, e.g. a fifth edition game spell's `spell_attacks`, `spell_save_targets` and the rest, the ways it is cast, each with the column which names the spell. The graph already knows them (see D)
* **Filters**: the kind's enum, set and true-or-false columns, e.g. a monster's KIND and SIZE_BASE, for the catalogue, the editor and the encounter builder
* **The preview** is the `card` of the first such sheet which has one. Without one, it is the definition's attributes as a list
* **`charming-rpg design <dir>...`** lists the kinds a game system and scenario offer, and `--kind <kind>` one kind's form, as text or JSON, for an author to see what the editor will show
* Nothing new is checked, as nothing new is written. A `column` block's `label` and `help` are text, as an attribute's are
* **How the Editor lists them**, the one thing a game says for the editor: a `workshop` block groups the kinds under headings, gives each a sentence, a better label where the one worked out reads as the program's, and marks those a GM makes most often for the Editor's first page; the rest are folded under Everything else the game has (see The workshop block in docs/dsl/workshop.md, and The Editor's first page and its kinds in PAGE.md). It was added as Decision 9 foresaw, when a review of the Editor (2026-12-10) found a fifth edition game's 65 kinds in the program's words and order, with nothing saying what each is. A fifth edition game's is `workshop.charmrpg`; a game with none lists its kinds by label, as before

### Dice in a column

* A column or attribute may be **`type = dice`**: text which is a roll's notation (see Dice notation in docs/dsl/dice.md), checked at load time against the game's declared dice, and read as text in expressions, as now
* So `AURA_DICE` and `BURST_DICE` are refused if they are not dice, and their field in a form opens the pool builder (see D)

## C. The editor

* **The catalogue** lists each kind the game system offers (see Forms derived from the game system), and in each, the game's own and the design's, with its filters: "Monsters: KIND undead, CR 1 to 5: 14 of 330, 2 of them yours". The game's own are read only
* **New** makes one, empty but for defaults. **Copy** makes one from any in the catalogue, e.g. a Ghoul as the start of a Crypt Ghoul. Each is named as it is made, and its key made from its name, e.g. `crypt_ghoul`
* **The form** shows the kind's sections, each field with its label, its help, and a "Why?" which says how the game uses the column, from what reads it (from the graph, see D)
* **The preview** beside the form is the thing as the game shows it, worked out by the server from the design as it is: the sheet's `card`, with every derived value, and Explain on each, as a sheet's values have (see Explain in docs/engine/explain.md). It shows the game's own words: "Armor Class 15 (natural armour 13, Dexterity +2)"
* **Mistakes are at their field**: "CR: `five` is not a number", "WEAPON: a fifth edition game has no weapon `longsord`. Did you mean `longsword`?"
* What a form cannot say, such as a rule which makes the wight rise again, is written in the blocks or the text. The cookbook and the tutorial say how (see docs/COOKBOOK.md)
* **Blocks, or its form** (asked for by the user, 2026-12-05; blocks first, 2026-12-11): each one the Editor shows has **Form** and **Blocks** above it, and opens on Blocks, as the Files tab does; the choice stays from one to the next. Form shows its fields, each by its label. Blocks draws its own block alone, changed there as in the Files tab, with what the form keeps as written, a status's rules and how it ends, and **Open in the blocks** goes to it in the Files tab. A row of a table is drawn as a block of its own (`rowShape` in `editor.js`): its name, its key, and each column written a line, by its label, a number's socket for a number and a text's for the rest, with the column's values to choose from; the columns not written are offered by its ⋯. Each change is written to its cell, as the form's are, text with no quotes; emptying a socket empties its cell, and its × takes the row out, asked once. What else a block can do, a block inside or a column the table lacks, is refused, saying to do it in the text. The game's own, a row or a block, is drawn the same way, to read: its sockets cannot be changed and its buttons are hidden, with **Copy** above it. In a house rules layer, the game's own keeps its form, each change a patch. Go to text, Copy, Remove and What it gives are shown with either. A dice socket in the blocks takes a number or what works one out, as a roll modifier's `add = -2` or `add = roller.PROF`, not only notation in quotes. `web-tests/tests/editor-blocks.spec.js` reads Uugh!'s Stone as a block, copies it, and changes, checks and takes out the copy's row
* **A sheet for every kind**: a type with no `sheet` of its own is shown with one made from its sections, a page grouped by them and a card of its first, so the preview, and the page in play, show more than a list of attributes. `charming-rpg sheet --draft <type>` writes such a sheet as HCL, to start one from
* **Form and sheet in step**: choosing a section of the preview's card goes to that section of the form, and the other way. A finding says where they disagree: an attribute in a section no group of its sheet shows, or a sheet group which shows three sections or more. The findings are the game system's author's, in `charming-rpg design`, not the GM's: the editor does not show them

## D. The graph

The graph draws what the checker already knows: for each block, what its expressions read, and what its effects change, emit, call or make (see Dependency analysis in docs/dsl/load-time-checks.md, and Language limits 6). It reads, and changes nothing.

It is built round the questions a designer asks, each answered from it. A picture of the whole of a fifth edition game answers none of them, so the graph is never drawn whole: it starts from a question.

### What the graph answers

Most valuable first.

1. **What does my thing hook into?** A definition, e.g. the design's Crypt Wight, with what it is wired to: the abilities it grants, what it holds, the actions those make, the procedures they call, and the rules they set off, as far as the designer asks. So definitions are nodes, with wires for what they grant and hold
2. **Why does this happen, and what breaks if I change it?** A focus has a way to look. **Upstream** is what leads to a node: "what can change HP?", "what decides AC?". **Downstream** is what follows from it: "what reads Natural AC?", "what does `hurt` set off?". Downstream is an impact list, worth reading before an edit, and the editor's "Why?" on a field opens it
3. **How does one thing reach another?** **A path** between two nodes, e.g. "how does Throw reach Life?": every way from one to the other, shortest first, each a few wires long. It explains as well as Explain does in play, without playing
4. **What is wrong that no picture shows?** **Findings**, listed beside the graph and given as warnings by `charming-rpg check`:
   - an event emitted which nothing hears, or heard which nothing emits
   - an attribute set and never read, or read and never set, with no default
   - a procedure, function or status which nothing uses
   - a flag set and never cleared, a state with no way out
5. **What can affect this roll?** For a roll: the roll modifiers whose tags match it, the reactions to its events, and each outcome and what follows from it. Drawn as one action's story, in order: chosen, rolled, changed, settled, its effects, the events they emit, and the rules which hear them. A list as much as a graph
6. **What has my play-testing reached?** Over a play-test world's Timeline, each node shows how often it ran, and one which never ran is grey: untested. "Why?" on a value in play opens the graph at that value, so Explain leads to the content behind it (see Coverage of game content in BACKLOG.md)

### What it is drawn from

* **Nodes** are blocks: attributes and derived values of entity types, definitions, actions, commands, asks, procedures, functions, rules, watchers, reactions, roll modifiers, statuses, events, tables and the design's encounters. Each has an input on its left and an output on its right, as Node-RED draws them, and links to its file and line
* **An entity type** can be drawn as one node with a port for each attribute, as Node-RED groups a node's outputs, rather than a node for each. A fifth edition game has 326 attributes
* **Wires** are reads, changes, emits, hears (an event to what hears it), calls, grants and holds, each drawn its own way. A wire carries the condition it holds under, where it has one: "changes LIF when hit succeeds"
* **Reads follow types**: `x.LIF` is wired to the `LIF` of the type `x` is, as the checker works it out, not every type's `LIF`. One false wire and a designer stops trusting it
* **Blocks made from a table** are one node, e.g. `definition "monster"` × 332, opened to show one row's
* **The design and the game**: the design's own blocks are drawn apart from the game system's, so a designer sees what their scenario touches
* **Statuses and flags as states**: a status's `becomes`, `until` and `ends_on`, and booleans which rules set and clear, are drawn as states with transitions
* **The layout is worked out in Rust**, in `charming-rpg-dsl`, as layers in a fixed order, so it is the same every time and in every place, and the page only draws it

### Where it is

* **`charming-rpg graph <dir> [--focus <block>] [--up | --down] [--steps N] [--path <from> <to>] [--roll <block>] [--hide <kinds>] [--findings] [--format json|dot|mermaid|svg]`** writes the same graph from the command line, for a game system's author working in files
* **Mermaid** is for documents: GitHub and most Markdown viewers draw it as it is, so a focused graph can be put in a pull request, a review or docs/COOKBOOK.md. Statuses and flags are written as a `stateDiagram`, the rest as a `flowchart`. Mermaid lays it out itself, so its picture is not the page's, and a large graph is better as SVG
* On the page it is **Graph** in the workshop, with the questions above as its ways in, and on a node, **Open** goes to the node's form or its text

### Not worth it yet

* Making the whole graph read well unfocused: effort there is better spent on the questions
* Editing in the graph (see Excluded)

## E. The dice pool builder

The pool builder is in the workshop, for a designer, and on the GM's screen, for a GM at the table, who wants to know how likely a roll is before asking for it, or after it.

* **Building**: the game's declared dice, each with its faces, and `d4` to `d100`, added and taken away with a press; then keep highest or lowest, exploding, and named terms with tags (see Dice notation in docs/dsl/dice.md, and Dice in a roll in docs/dsl/rolls.md). The notation is shown as it is built, and can be typed instead, each way updating the other
* **The chances**, worked out exactly by counting:
  - the least, the most and the average, the average as an exact fraction shown to two places, rounded half away from zero
  - the chance of each total, as a chart, and of at least or at most a number
  - for symbols, the chance of each count of each symbol, and of one count less another, e.g. successes less failures, as a game's outcome commonly reads them, each as a chart
  - for a roll in the game, the chance of each grade of its outcome, when the outcome reads only the roll's total, symbols and numbers the designer gives, e.g. a target of 15
* **The chart** of a pool is its distribution: a bar for each total, or each count, its height its chance, with at least and at most a total shown as the pointer passes over a bar. It is drawn by the page as SVG, with no library, from the server's numbers. A pool with more totals than the chart has room for, 120, is drawn in bins of whole totals of one width, e.g. `100d100` in bins of 84, each bar's chance the exact sum of its totals', and says so
* **Counting is exact, and limited**: it works on how many ways each result can come up, in whole numbers, never floating point:
  - dice which show 1 to M, with no symbols, are added a die at a time by a running sum over the M totals before, so `100d100` is a million steps, not 10^200 ways (the sum of uniform dice, as de Moivre counted it)
  - other dice, declared or exploding, are combined face by face, the same die's results joined by doubling, `2d`, `4d`, `8d`, so 64 dice take six joins, not 64
  - keeping highest or lowest goes through the numbers from the first kept, choosing how many dice show each, with binomial ways, and keeping as many as there is room for, as Icepool does (Liu, AIIDE 2022), so how long it takes grows with the dice and the faces, not with every way they fall
  - exploding is followed to 10 explosions a die, and what lies beyond is shown as a range: "at least 12: between 31.4% and 31.6%"
* **Beyond what can be counted one total at a time**, the totals are counted in bins: each way is still counted, in whole numbers, but by the bin its total is in, which a die can move to one of two bins, so each bin's chance is a range which holds the truth, and the chart draws the range. Symbols are always counted exactly. Beyond even that it says so, and gives no number, rather than a guess
* **Kept**: what is worked out for a pool is kept by the server, by its game system's version and its notation, so the same pool is counted once, for every GM and world on that game system, until the server stops. It is not stored, and not on the Timeline: it changes nothing in a world, and is worked out the same again
* **Try it** throws the pool ten times in the design's play-test world, by the world's own generator and on its Timeline, so a designer sees real throws, with the game's dice and symbols
* **Using it**: from a `dice` field, **Done** puts the notation in the field. On its own, the notation can be copied
* The counting is in `charming-rpg-engine`, so `charming-rpg dice "<notation>" --system <dir>` gives the same, and labels may later show a true chance with advantage (see Chances with advantage in BACKLOG.md). It is the server's: the builder asks it, 250 ms after the pool stops changing, as a pool is counted once and kept, and the module stays within its budget

### On the GM's screen

* **Dice**: a panel, `dice`, at the end of the GM's last column, as a panel new to a layout is, which the GM can open in a window of its own (see Windows in docs/page/gm-screen.md), with the pool builder on the world's game system
* **Saved pools**: the GM saves a pool by name, e.g. "Ambush: 3 goblins' arrows", and it is kept in their library, by game system, beside their characters (see Users and their libraries in SERVER.md): it is offered again in every world on that game system, and in the workshop's builder on it. It is the GM's, not the world's: not on the Timeline, not undone, and not seen by anyone else. Each has Open, Rename and Remove. A saved pool is its notation and name alone, so one whose game system no longer has its die says so when it is opened, and is kept
* **Chances of a roll made**: each roll on the GM's Timeline has **Chances**, which opens the chart of the dice it threw, with what was thrown marked on it, and the chance of at least and at most that: "17 on 1d20 + 5: at least 17, 40.00%". Dice it threw are its own and those added to it, a `-` before those which subtract, and a term which is a number moves the totals. What changed the roll after it was thrown, a reroll or a result replaced, is not in the chances: they are of the pool as thrown
* The chances of each roll made are kept as any pool's: rolls of one pool, as most of a session's are, are counted once
* A player sees none of it: the panel, saved pools and Chances are the GM's

## F. The encounter builder

### The `encounter` block

A scenario may declare **prepared encounters**, fights or conflicts set up beforehand, which the GM, or a rule, starts in one step:

```hcl
encounter "hall_of_bones" {
  label = "The Hall of Bones"
  place = entity.crypt_hall
  notes = "The wight waits behind the sarcophagus until a skeleton falls."
  read_aloud = "Bones rattle in the dark. Something behind the sarcophagus breathes."
  treasure   = "The wight's signet ring, and 40 gold in a cracked urn."

  creature "skeletons" {
    definition = definition.skeleton
    at         = [point(4, 5), point(5, 5), point(6, 5)]
    group      = true                 # one slot in the turns, as group Initiative is
  }
  creature "wight" {
    definition = definition.crypt_wight
    at         = point(5, 9)
    facing     = 180
  }
  creature "rats" {
    definition = definition.rat_swarm
    at         = point(8, 3)
    count      = "1d4"                # rolled as it starts; or a number
  }
  creature "warden" {
    entity = entity.old_warden        # one already in the scenario, moved there as it starts
    at     = point(2, 2)
  }
}
```

* **`notes`** are the GM's, **`read_aloud`** is what the GM reads out as it starts, set apart in its Start dialog as boxed text is in a printed adventure, and **`treasure`** what there is to find once it is over, shown in that dialog and, once it has started, in the list. Each is a template, read as it is shown, so a renamed character is named as it is now (see Words read as they are shown in docs/dsl/text-templates.md)
* **`rewards` and `effect` blocks** give the treasure through the game's rules, in one press (see An encounter's treasure in docs/dsl/content-layers.md)
* **`creature`** is one, or one at each point of `at`, made from a definition, or an entity of the scenario. A place with no map takes no `at`. An optional `label` is what each made from a definition is called in play, in place of the definition's name, numbered as any two alike are (see Names told apart in docs/engine/worlds.md), and so named on the Timeline as it is made and in the GM's list; an entity has a name of its own, so a `label` with an `entity` is refused
* **`count`** is how many are made, in place of one at each point: a whole number from 0 to 100, or dice in the game's notation, rolled as it starts with the world's generator, recorded as any roll is, tagged `count`, and said in the Log, "The Hall of Bones: 1d4 Rat swarm: 3.". The first stand at its points, in order, and the rest at the nearest free cell to its last. Its dice are added whole, as a count has a mean to weigh the fight by: none kept or exploding, and none which can roll over 100. "0 to 2" is a die of the game's, `die "few" { faces = [0, 1, 2] }`, as the notation adds no number. 0 makes none: the group does not come. An entity of the scenario is one, and takes no `count`. `charming-rpg check` holds it to this
* **Wandering creatures**: a random table's column of type `encounter` names the one which comes, started by a rule from the row it rolled, or by the GM from beside the roll on the Dice tab (see Random tables in docs/dsl/tables.md)
* **The GM decides**: the Start dialog has **How many** beside each creature made from a definition, its number written, or empty for its dice, rolled as it starts, which the GM may set, from 0 to 100, in place of either, and nothing is rolled. A rule's start rolls it, as the GM is not asked
* **Starting it** makes the creatures from their definitions, places them, and opens the Start Encounter dialog with them ticked, beside those in the place, as now (see Who is in an Encounter in docs/engine/turns.md). The GM changes the ticks and starts, or cancels, and nothing was made. The Timeline records the encounter's name as the cause of each entity made and placed
* **The GM's screen** lists the scenario's prepared encounters, with their place, difficulty for the party as it is, and notes, and whether each has been started. Starting one twice is allowed, and asks first. **While an Encounter runs**, the GM's Start adds one to it instead, as the dead come for the door in the middle of another fight: its creatures are made and placed, and join, each rolling for a slot as one joining part way through does, or taking its group's (see Turns in ENGINE.md). The Event Log says so, e.g. "The far hall: more creatures join the fight.", and the list offers one already started as **Add again**, not as one to add for the first time
* **The rules** start one with `start_encounter`'s `encounter = encounter.hall_of_bones`, e.g. from a map trigger, as an ambush. While an Encounter runs, it joins it, as the GM's Start does. The rules start each once: one already started is not started again, as a trigger on `"enter"` fires for each who enters. A GM's drag onto such a trigger does not set it off (see Reminders change nothing in docs/engine/maps.md), and leaves the GM a note saying so
* A point taken, or a wall there, when it starts is reported, and the creature is placed at the nearest free cell, as the GM would
* **With no creature** it loads, as the builder's Add an empty one writes it: `charming-rpg check` warns that it starts nothing, and the GM's Start, or a rule's, is refused, saying it has no creature, as there is nobody to make or place, and no fight to open
* `charming-rpg check` holds it to its form: one of `definition` and `entity`, points on the place's map, an entity in at most one creature, and a game system with Encounters (`mode = "encounter"`, see Turns and Encounters in docs/engine/turns.md)

This is what Monsters onto the map and into the turns in one step in BACKLOG.md asks for, for fights prepared beforehand. A monster added in play by hand is not changed.

### The builder

The **Encounters** view of a design, beside Files and Editor, lists its `encounter` blocks and builds one. Like the editor's forms, it is the structure of one block: each change is made to the text by the workshop's module, kept, and checked, so the builder, the Structure view and the text follow each other, and an encounter written by hand opens in it (see The text and the structure).

* **Which creatures**: the kinds of the editor's catalogue whose type is, or extends, the type which takes part in Encounters, the `from` of the game system's `turns`. Nothing new is declared: a fifth edition game's monsters and the design's own are offered, and its spells are not. Found and filtered as the catalogue is, e.g. "KIND undead, CR up to 3", the design's own first, and added with a count. A scenario's entity of such a type, e.g. the Old Warden, is added as itself
* **Each creature's card** beside it, as the editor's preview is (see The editor), so the designer sees its numbers without leaving the fight
* **Where**: the encounter's place, one of the design's places. A place with a map shows the map, drawn as in play from a world made in memory from the design, as the preview's is, with its walls and zones, and each creature is dragged onto it; a group of several is placed one point each. A place with no map is a list, with no `at`. A point which is a wall or taken is said at once, as `charming-rpg check` says it
* **How hard it is**: the game system's `difficulty` function (see How hard a fight is in docs/engine/turns.md), given the creatures, a creature whose `count` is dice at its mean, rounded half away from zero, and a party, worked out by the server in a world made in memory with both, and shown as the game gives it: "High". It is worked out again as creatures are added and removed. A game system with no `difficulty` shows none
* **The party** it is measured against, chosen once for the design, and kept with it: the design's own characters, those its scenario names as `player` or `players`; or characters from the designer's library on the same game system; or, if the game system declares one, a stand-in, with what a designer may vary, e.g. "4 characters of 3rd level". With a stand-in, a table across what it varies: "Low at 5th, Moderate at 4th, High at 2nd and 3rd", so a designer sees who the fight is for
* **Play it**: makes a play-test world from the design (see Play-testing), with the party in its seats and the designer as its GM, and starts the encounter at once, so a fight is tried without playing up to it. As any play-test world, it changes nothing in the design
* **Starting it in play**: the builder shows how the encounter is started, from the graph (see D): by the GM alone, or by a rule or map trigger, named, e.g. "Started when someone enters zone `crypt_door`". Add a trigger writes a map `trigger` on the place's map which starts it when someone enters a zone the designer chooses, as an ambush
* **Two columns** where the screen is wide, 1,500 pixels or more: what it is, its creatures and the catalogue on the left, its map, how hard it is and how it starts on the right. Below that it is one column, with the map, how hard it is and Play it before the catalogue, which is last, as hundreds of creatures are not in the way of them. Where the two columns are, each creature's row is five columns wide, its Facing, One roll and Remove on a second line under its name, so none runs under the map's caption (a play-test found them over it at 1920 wide). How hard it is is a box of its own, "Difficulty: Hard" with the rest under it, not a line of the form. On the map, the marks of one kind of creature are told apart, "1.1", "1.2", where there is more than one; one is "1". With no card open, the card's column is not kept, so the builder, in the guide too, takes its room. With no creatures, How hard it is says "Add creatures to see how hard it is.", not a difficulty **A large map's marks are read**: a cell is never drawn smaller than 24 pixels, so a map of 44 by 36 is wider than its box, which scrolls, and the numbers in the marks are 11 pixels (`en-scroll`, `encountermap.js`; `web-tests/tests/builder.spec.js`).
* **Blocks first, the builder a click away** (asked for by the user on 2026-12-05): an encounter chosen in the Encounters tab, in the guide's fights step too, is shown first as its own `encounter` block, drawn by the workshop's blocks alone (`only` in `Blocks.view`), with no other block of its file, no tabs and no new block line, each change made to its file as the builder's are; **Blocks** and **Builder** above it choose between that and the form, and the choice stays as other encounters are chosen. One made by the encounter wizard opens in the builder, as its questions made it there, and the choice is kept for the design for the session, so coming back from a test world finds the encounter as it was left. **Open in the blocks**, beside them, goes to the block in the Files tab's blocks, or Blocks and maps where only the text was shown, marked a moment, as the Endings tab's does. Play it, Copy and Remove, and the design's errors elsewhere with See them in Files, are under either; the encounter's own errors are said at its block, by the blocks. **Starting it in play**, beside the block where the screen is 1,500 pixels wide and under it below that, draws each map trigger whose `start_encounter` names it, alone from its map's block and changed there, found in the files as they are, so one just added shows though the design has errors; each with its own Open in the blocks, which shows the trigger in sight inside its map, beside the text too; then how else it starts, in words, and Add a trigger, as the builder has it
* **Give the treasure**: what the GM's one press gives as the fight ends, chosen as an ending's rewards are, and saved with its own button (see The builder's treasure in docs/page/gm-screen.md)
* **Saving** is as every change in the workshop: as it is made. The text shows the block, and the designer can change it there

```hcl
# In a game system's `turns`, beside `difficulty`, which it serves,
# optional: what a party stands in as, for the builder's table across levels
turns {
  ...
  difficulty = encounter_difficulty
  party {
    definition = definition.sample_adventurer
    vary       = ["LEVEL"]
  }
}
```

* `party`'s `definition` is of the type which takes part, and each of `vary` is one of its stored number attributes. `charming-rpg check` holds it to that. It changes nothing in play, and is not stored in a world. It is in `turns`, revised from a block of its own, as it means nothing without `difficulty`
* The graph draws an encounter as a node: wired to what it makes, by `makes`, and from what starts it, by `starts`, so "what starts the Hall of Bones?" is asked as any block is

### What a creature is worth

Many games give each creature a number for building fights, and each party a budget of it: a fifth edition game's XP against a budget by level, another d20 game's XP by level against the party's, a challenge rating, an OSR game's Hit Dice. The engine knows none of them. A game system may say which of its numbers it is, and how to work out the party's budget, and the builder shows them, whatever the game calls them:

```hcl
# In a game system's `turns`, beside `difficulty` and `party`
turns {
  ...
  worth {
    value  = "XP_VALUE"                   # a stored number attribute: what each is worth
    rating = "CR"                         # optional; a stored attribute shown beside it
    budget = xp_budget                    # optional; a function of the party
    tiers  = ["Low", "Moderate", "High"]  # optional; each of the budget's, by its label
  }
}

function "xp_budget" {
  param "with" {}
  value = [budget(param.with, 1), budget(param.with, 2), budget(param.with, 3)]
}
```

* **`value`** and **`rating`** name stored attributes of the type which takes part, or of a type which extends it, as a monster's XP is not every creature's. Each is shown by its attribute's `label`, e.g. "Challenge rating 1/2 · XP 100", and a creature without one, e.g. a character, is worth nothing
* **`budget`** names a function of one parameter, given the party. It gives a number, or a list of them, one for each of `tiers`, e.g. "XP 450, of a budget of Low 300, Moderate 600, High 900". It is optional, as some games have no budget
* **In the builder**: each creature of the catalogue and of the encounter says what it is worth, and its rating, as written in its definition or by its attribute's default; the catalogue sorts by it, most or least first; and beside How hard it is, what the encounter's creatures are worth in all, against the party's budget. Against an empty party the total is said, with no budget; with a table across a stand-in, the total once
* **In play**: the GM's Start dialog for a prepared encounter says what its creatures, but those left out, are worth, against the budget of those ticked beside them
* It is worked out as `difficulty` is, in a world in memory, so nothing is made. An error in the budget is said beside the total, and stops nothing
* `charming-rpg check` holds it to its form: `value` a number, each a stored attribute of the type which takes part or one extending it, `budget` a function of one parameter, and `tiers` only with `budget`. It changes nothing in play, and is not stored in a world. It is in `turns`, beside `difficulty`, which it serves
* `difficulty` is unchanged, and may read the same numbers: a fifth edition game's `encounter_difficulty` compares its monsters' XP with the party's budget, and says "Moderate"

# Language limits check

* **`adds_to`** adds rows, fixed at load time, so tables stay finite and fixed (1), and every lookup and block made from one is known when the scenario is loaded (6). It changes nothing a game system says, and is refused where it would
* **Forms derived** from the game system add no keyword: a keyword is added only when the engine must understand something (7), and the forms only read what is declared. A `column` block's `label` and `help` are text, as an attribute's are
* **`worth`** is a declared form with fixed arguments: attributes named and checked as `party`'s `vary` are, and a function called by name, as `difficulty` is (4, 7). It is optional, changes nothing in play, and is not stored in a world. A creature's XP is a game's own attribute, which a form only names, so no game's numbers are in the engine
* **`party`** and **`dice` columns** are declared forms with fixed arguments and typed references (7). `party` is optional, changes nothing in play, and is not stored in a world. `dice` is checked text, so no expression reads it differently
* **Which creatures** an encounter may have, and **who measures it**, add nothing: the first is `turns`' `from`, the second the scenario's characters, the library's, or `party`
* **`encounter`** is a concept with a shape the engine, the checker and the page understand (7): what it is (a prepared fight), where it came from (its scenario), what it changes (it makes and places creatures, and starts an Encounter, by the engine's effects, 3), how it ends (as an Encounter does), and whether it can be done now (its place exists, and no Encounter is running there). It is not entities carrying attributes by convention, which is how content would have to write it now
* **A function named by `difficulty`** is called by name, never stored (4)
* The graph and the pool builder read content and add nothing to the language

# Decisions

1. **Where a design is kept.** (a) In the users' store, as text files, with versions, owned by its user. (b) In a folder on the server's disk, which the operator sets, so a design is content at once. (c) In the browser alone, with the server only checking. **(a)**: a GM needs no access to the server's disk, a design survives a lost browser, and a download is a folder anyway. (b) mixes users' work into the server's content; (c) loses work and cannot play-test
2. **What the forms write.** (a) The language's own HCL and CSV, as a person would. (b) A model of the tools' own, made into HCL when downloaded. **(a)**: the documents are the source of truth, a design opens in the text and in `charming-rpg check` as it is, and there is no second format to keep in step
3. **How a custom thing is made.** (a) A row a scenario adds to the game system's table, made by the game's own block. (b) A `definition` block for each, which the tools write out in full. (c) Content Layers first, with rows added, changed and removed. **(a)**: a custom monster is then made as the book's are, with its abilities and sheet wired by the game, and the tools write one row. (b) copies how the game makes a monster into each, and drifts when the game changes; (c) is a larger piece of work, of which (a) is the first step, and is wanted for house rules, which this does not build
4. **The graph.** (a) A viewer of Charming's own, in the manner of Node-RED, drawn by the page from a layout worked out in Rust. (b) Node-RED itself, beside the server. (c) Total.js Flow, a flow runtime of the same kind. (d) DOT or Mermaid, drawn by a library in the page. **(a)**: Node-RED is a Node.js runtime for flows it runs, with an editor bound to that runtime; here the flows are the checker's analysis of the language, and read only. It would add a service to the stack, a second model of the content to keep in step, and third-party code to a page which has none. Its look, its ports and wires, and its sidebar are borrowed; its code is not. (c) has the same faults, and more: it needs the Total.js framework at whatever version is latest, loads its components from Total.js's own CDN, and its designer talks only to its own runtime, over a WebSocket. Neither (b) nor (c) lays a graph out: their nodes are placed by hand, and the graph here is drawn from the checker, so laying it out is the hard part. (d) is a few megabytes of third-party code which writes its SVG through `innerHTML`, from labels designers write; wires go node to node, not port to port; nothing folds or steps out from a focus; and it lays out large graphs poorly, and differently between versions. Mermaid is still one of `charming-rpg graph`'s formats, for documents
5. **A party for difficulty.** (a) The design's own characters, or the library's, with a stand-in the game system may declare for a table across levels. (b) A stand-in the game system declares, else the scenario's or the library's characters. (c) Numbers the designer types, e.g. a level. **(a)**, revised from (b) as the editor was built: characters are real, need nothing new of a game system, and are what the fight will meet; a fifth edition game's difficulty is worked out from characters' class levels, which a stand-in would have to fake, and a GM with a party in their library has the truest answer. A stand-in stays, optional, for the table across levels, which real characters cannot give. (c) needs the engine to know what a level is, which it does not
6. **Beyond what can be counted.** (a) Count faster first, then in bins of totals, each a range which holds the truth, and beyond that say so, giving no number. (b) Throw it many times and give an estimate. **(a)**, revised from saying so at once: a number shown is exact, or a range which is (see Chances with advantage in BACKLOG.md). An estimate would be different each time, and is what Stable maths rules out for anything a designer relies on. Counting known for dice, the sum of uniform dice and Icepool's way of keeping, makes nearly every pool a game throws exact, and bins draw the rest
7. **Who may design.** (a) Any GM (see Operators and GMs in docs/server/signing-in.md). (b) Any signed-in user. (c) Operators only. **(a)**: a design runs on the server as content does, within limits, and GMs are trusted to make worlds now. Players making homebrew is for later (see What players send in BACKLOG.md)
8. **Prepared encounters in the language.** (a) An `encounter` block, which the GM's screen offers. (b) The builder writes entities in a place, and a map trigger which starts an Encounter with them. **(a)**: (b) makes the monsters from the start, so they are in the world, seen and counted, before the fight, and the GM's screen cannot tell a prepared fight from monsters standing in a room
9. **What a form is made from.** (a) Derived from what the game system declares: its tables and their types, its attributes' labels and help, its sheets' groups, and what its definitions offer. (b) A `design` block for each kind, saying its table, its groups of columns, its parts and its filters. **(a)**: nearly everything a `design` block would say, the game says already, so (b) would repeat it, and could drift from it. A rating of a monster by its numbers, which only the game knows, is left out; and what may be designed is every kind, so one nobody would design, such as a fifth edition game's class features, is offered too, and found by search. If that proves noisy, a way to leave a kind out can follow. It did: a `workshop` block now groups the kinds, and folds those it names in no group (see The workshop block in docs/dsl/workshop.md)
10. **The structure and the text.** (a) Two views of the file's text, each following the other as the designer types, worked out in the browser. (b) The text alone in the workshop, with structure only in the editor's forms. (c) The structure as the source, with the text written from it. (d) Each view saved on its own, following the other when saved. **(a)**: the text stays the source, as Decision 2 says, so comments and layout are never lost; a designer who knows HCL and one who does not work in the same file; and a change seen at once in the other view shows what a form or a line of HCL means. (c) loses what the structure cannot say, and (d) leaves the two apart while the designer works. Working them out in the browser keeps typing quick, and the server sees only what is saved
11. **The encounter builder's place in the workshop.** (a) A view of its own, Encounters, writing `encounter` blocks through the module's structure edits, as the editor's forms do. (b) An `encounter` as one more kind in the editor's catalogue. (c) A tool on the GM's screen of a play-test world, which writes back to the design. **(a)**: an encounter is not a definition, and has what no form of a kind has, a map and a party; a view of its own still shares the forms' way of writing, so it follows the text. (c) writes a design from inside a world, which keeps nothing of a design (see Play-testing)
12. **Which creatures may be in an encounter.** (a) Those of the type the game system's `turns` takes part from. (b) A list the game system declares. (c) Any definition. **(a)**: it is declared already, and is exactly who can be in an Encounter; (b) repeats it, and (c) offers spells and items
13. **Where saved pools are kept.** (a) In the GM's library, by game system, beside their characters. (b) In the world, beside the GM's layout. (c) In the scenario, as a `pool` block. **(a)**: a pool saved once is offered in every world and design on its game system, as a GM's own dice bag; (b) loses it with the world, and (c) has the GM's screen write content, which a world never does
14. **Where pools are counted.** (a) By the server, kept by game system and notation. (b) In the module, in the browser. **(a)**, revised from (b): counting needs whole numbers of any size, which would add to the module's budget, and a pool counted once is kept for every GM, while the browser would count it again in every window. The builder asks after the pool stops changing, so a round trip is not felt

# Excluded

* Making or changing a game system in the tools. A designer adds to a game system; its author writes it in files, with `charming-rpg graph` and `charming-rpg dice` to help
* Changing or removing the game system's rows or blocks: Content Layers (see Content Layers in docs/dsl/content-layers.md)
* Art, themes, portraits, maps' pictures, and SVG or CSS of any kind in a design (see What players send in BACKLOG.md)
* Editing in the graph, by moving nodes and wires
* Forms for rules, statuses, procedures and choice processes: these are the text's. Blocks for them are prototyped in docs/STUDY_BLOCK_EDITOR.md, as a view of a file
* Completion and highlighting in the text, as a language server would give
* Sharing a design with another user, designing together, and offering a design to every GM on the server
* Players making homebrew, and a GM approving it
* Random tables, decks and cards in the pool builder
* The rulebook (see Rulebook Rendering in docs/features/rulebook.md)

# Risk

* **Rows from a scenario** change when blocks are made from a table, which every game system relies on. Medium: the risk is a game system whose blocks read rows it assumed were its own, e.g. a lookup by position. A fifth edition game's tests, with a scenario adding a row to each table it designs, find it
* **A design is content written by a user, run on the server.** Medium. The engine's step budget, the loader's limits and the design's own size limits bound it, and no file of a design is served to a browser. The check of a design is the first time content which is not the operator's is loaded; it needs fuzzing as the language does (see Tests from generated input in docs/DEVELOPERS.md)
* **Forms which keep hand-written text.** Medium: `hcl-edit` keeps comments and layout, but a CSV row changed by a form loses nothing only if the file is written back as read, quoting and all. Each form has a test which edits a file written by hand and checks that only its row or block changed
* **Following as the designer types.** Medium: reading a file again on each change must be quick for a fifth edition game's largest files, a change in the structure must touch only its own text, and the text being typed must never be replaced under the cursor. Tests type in each view and check the other, and that a hand-written file changed in the structure differs only where it was changed
* **The size of a fifth edition game.** The catalogue, the graph and the preview each work on a game system of thousands of blocks. The graph is never drawn whole, and the preview works out one definition, not a world
* **Exact counting** may be slow near its limits. Low: the limits are set from measurements, before content relies on them
* **The module's budget**: counting adds to it. Low, and measured

# Suggested order

Each step is usable on its own, and the first two need no page.

1. **`charming-rpg graph`**: the graph from the checker, laid out in Rust, written as JSON, DOT, Mermaid and SVG, with a focus and steps; then, in order, upstream, downstream and paths, definitions as nodes, findings, what can affect a roll, entity types with ports, and reads which follow types. Tests on Uugh! and a fifth edition game. The play-test overlay waits for step 8
2. **Counting dice**: exact chances in `charming-rpg-engine`, with its limits, and `charming-rpg dice`. Tests against chances worked by hand, including kh, kl, exploding and symbols
3. **Rows a scenario adds**: `adds_to`, with a Uugh! scenario adding an item and a fifth edition game one adding a monster, a spell and a magic item, each made and played as the game's own
4. **Forms derived from the game system**: kinds, fields, sections, parts, filters and the preview's sheet, with `label` and `help` on `column` blocks and `charming-rpg design` to show them, tested on a fifth edition game and Uugh!. `dice` columns wait for the pool builder, and `party` for the encounter builder
5. **Designs in the users' store**: the API to make, list, change, check, version, download and upload them (in docs/API.md), with their limits
6. **The workshop, the text and the structure** on the page: a design's files, each as Text and as Structure, following each other as the designer types, with one history, and checked when saved
7. **The editor**: catalogue, forms, previews and their mistakes, for each kind a fifth edition game and Uugh! offer, with sheets made from sections for a type with none, `charming-rpg sheet --draft`, and the finding where form and sheet disagree
8. **Play-testing**: a world from a design
9. **The pool builder**: faster exact counting, bins beyond it, dice which subtract and numbers, and a symbol-dice game's dice tested; the server's chances, kept, and saved pools in the library, with their API; then the `dice` panel on the GM's screen with its charts, saved pools and Chances on each roll made; then the workshop's builder, Try it, and Done
10. **`encounter`**: the block, starting it on the GM's screen and from rules, its node in the graph, and a fifth edition scenario given two prepared encounters
11. **The encounter builder** in the workshop: its creatures from the catalogue, with their cards; its place, and the map from a world made in memory; difficulty against the design's, the library's or a stand-in party; Play it, from step 8's play-test worlds; and how it is started, with Add a trigger
12. **The graph on the page**, opening forms and text from its nodes
13. **Into the reference**: DSL.md, ENGINE.md, PAGE.md, SERVER.md and docs/API.md, a chapter of docs/TUTORIAL.md making a scenario in the workshop, and the gaps into BACKLOG.md

# Definition of Done

* A GM makes a scenario on a fifth edition game in the page, with a custom monster, spell and magic item, a trap whose dice were built in the pool builder, and two prepared encounters, without typing HCL, play-tests it, starts each encounter in one step, and downloads it as a folder which `charming-rpg check` passes and `charming-rpg play` plays
* The same is done on Uugh! with an item, showing that nothing in the tools is a fifth edition game's
* The page's tests cover each tool (see web-tests), and every rule above which refuses something has a test which is refused
* The documents say what is built, and BACKLOG.md what is not

# Implementation Status

**Step 7, the editor: built.** In `crates/charming-rpg-server/web/editor.js`, with `entries` in `crates/charming-rpg-dsl/src/design.rs` and the routes in `crates/charming-rpg-server/src/api/designs.rs` (see Designs in docs/API.md):

* **Editor**, beside Files in a design: the kinds the game system offers, found by name, each with how many there are and how many are the design's; a kind's entries, the design's own first, under it in the tree, and found by name or key with the kinds (see The Editor's first page and its kinds in docs/page/gm-screen.md); a hundred drawn at a time. The catalogue of the encounter builder is filtered by kind and by each kind's filters. A kind says it is loading while it is asked for
* **The game's own** is shown read only, by the kind's sections, as its row is written, or as its block's text, with **Copy**
* **Copy** and **New** of a kind made from a table add a row to the design's own table which adds to the game's: one found in the design's `.charmrpg` files, by its `adds_to`, or else `table "<table>_added"` written in `added.charmrpg`, reading a new `<table>.csv` whose columns are the game's file's, in its order. Each is named as it is made, in a form beside what asked for it, and its key made from the name, e.g. "Cave goblin" is `cave_goblin`, made unique; a copy has the game's cells, and the name given. Of a kind written as blocks, they add a `definition` block to `definitions.charmrpg`: a copy of the game's block with its new label, or one with its `type`; with the name given, set or added. The form's heading is its name
* **The form** of the design's own: the kind's sections, each field with its label, its help, its default as a placeholder, a choice for an enum or true or false, more room for a description or text worked out, and "Several, each after a semicolon" for a set or list. A set or list of text with fixed `values` (see Fixed values in docs/dsl/entity-types.md), in a row, is chips chosen from them, as a list of definitions is, typed with completion and refused if not among them, "\"Percepton\" is not one of the values of Skills; did you mean \"Perception\"?"; one already in the row which is not among them is a chip marked wrong, with the check's words, and can be removed. A field which names definitions offers those it may name, the game's and the design's, by key with their names: of its type's, e.g. `definition(weapon)`, or, for `definition` alone, of the types the game's own rows name, as a fifth edition game's monsters' attacks and powers. A list of them is chips, each with its name and ×, and one added by its name or key, refused if the game has none such. A field whose attribute has a `max` or `min`, a number or another field such as `self.HP_MAX`, warns where its value is beyond it, e.g. "More than its most, Hit point maximum (22): play holds it to that." A row's key can be changed in its form; a block's label is changed in the text. A change is made to the row's cell or the block's attribute by the workshop's module, as the Structure view's are, so it is in the text, in the one history, and kept; an empty field of a block takes its attribute out, so its default is used. A field which is no column of the design's file says so
* **Mistakes at their field**: each error of the last check in the row, by the column it is at, or in the block, by its attribute's line, is shown under that field, which is marked; one which is no field's is shown above the form
* The form follows the text: it is drawn again from the files as they change in either view, keeping the field being typed in and what is in it. The design's own are found in its files, so a form is drawn from what is written, whether the design loads or not. A design with errors is the game system alone to the server, so it lists the design's own rows of each table kind as they are written, without loading them: the kind is the game system's, the rows are those of each CSV file a `table` block of the design names with `adds_to` and `source` (`charming_rpg_dsl::design::written_entries`). The kind's list says "The design has errors, so its rows are listed as they are written, and its blocks are not listed until it loads", and, plainly, any file it could not read (a CSV which cannot be parsed, a table with no `source`, a source not in the design, a file whose blocks cannot be read), as `unread`. A row the check found a mistake in, by its file and line, is marked "has a mistake" in the tree and in Yours, and its form shows each mistake on its field, as the check's file, line and column say, until the check passes. Not built: the rows of a table written in `rows = [...]`, and a kind made of blocks, are not listed while the design has errors
* A row's values are given as its cells are written, a list as its items between `;`, not as the source they were read from, which for a table read with `attributes = row` is the column's name; and a table's fields are in the order of its file's first row, which `description` of Uugh!'s items, a column of text worked out, was not
* `web-tests/tests/workshop.spec.js` chooses Uugh!'s Stone in the tree, copies its Stone as "Big stone", changes its Bonk in its form, finds it by its key, sees `five` refused at Bonk and the mistake go when it is fixed, and finds the row in `items.csv` and the table in `added.charmrpg`; copies Whiskers' Cheese and makes a new food, both named as they are made and written as blocks; and on Duel, whose monsters' Fury is held to 0 to 3 for it, sees a Fury beyond either said, a monster's kin offered from the game's monsters and the design's, its Tricks added and taken out as chips, and its whole sheet

* **The preview**, beside the form (and for the game's own of a kind with a card, in the form itself, its values a press away: see the Editor in docs/page/gm-screen.md), as its **Whole sheet**, first, every page, or its **Card**, as a stat block (`charming_rpg_engine::draft::definition_sheet`), kept as chosen: the one chosen as its sheet's card shows it, made alone in an empty world with what it grants, every value worked out, by `charming_rpg_engine::draft::definition_card`, with Why on each value, by `explain_definition`, drawn as the page draws a card. It is the design as last kept, so it follows each change a moment after it is kept
* **A sheet made from sections**, by `charming_rpg_dsl::design::draft_sheet`, for a kind whose type has no sheet with a card: a page with a group for each section, a row for each of its attributes or chips for a set or a list, and a card of the first section after Basics, laid out as `charming-rpg fmt` lays it out. The preview loads the design with it, kept apart from the design alone, and says so, naming **`charming-rpg sheet --draft <type>`**, which writes it as HCL (see The command line in docs/server/command-line.md). Every kind without a card of every game system in `content/` has one which loads
* A design's check, and the editor's loading of it, read the game system's themes' stylesheets and drawings, and the shared themes beside it, as on disk: a design on Kinetic Campus or Dicey failed its check whatever it held

* **Why?** on each field but the key: the blocks which read its attribute, and those which change it in play, from the graph's wires to it, at most 12 each, said in words with where each is written, e.g. "The action Throw (systems/uugh/actions.charmrpg:12) reads it." for Uugh!'s Throw modifier; or that nothing reads it by name
* **Labels**: a field nothing labels is labelled from its name, its words, short words of a name in capitals kept so, e.g. "XP value" for `XP_VALUE`, and a table's key is "Key". A fifth edition game labels each of its monsters' fields. Two kinds of one type are told apart by their table's words, e.g. "Monster power (monster area recharges)"
* **Where form and sheet disagree**, as each kind's `findings`, in `charming-rpg design` and the API, not shown in the editor, as a GM making a scenario cannot change the game system's sheets: a section of the form, other than Basics and More, of whose attributes no group of the type's sheets shows any, itself or through a derived value; and a group which shows fields of three sections or more itself. A derived value is not counted for the second, as one reads what it likes: a fifth edition game's Armour Class, in Defences, reads Dexterity. Nothing in `content/` is found. A fifth edition game's monsters are found three times: their two sheets show none of their Skills, their Actions (Multiattack and a burst's save, size and dice) or their Legendary actions
* The findings are tested in `crates/charming-rpg-dsl/tests/design.rs`, not on the page, as no game system in `content/` has one

Not built yet:
* **The page in play** shows a type with no sheet as it did, with its panels: the sheet made from sections is the preview's alone, and written into a game system by hand
* A table's `separator`, other than `;`, is not said in the form
* A block's fields are only its type's stored attributes, with its name and description: what else a `definition` block may say, such as `abilities` or `holds`, is written in the text
* The whole sheet is the game's own: a stat block laid out as a book's is its sheet's to draw, in its content, as a fifth edition game's is, with `layout = "prose"`
* Why? names where each block is written, but does not open it: the graph on the page (step 12) will

**Step 6, the workshop, the text and the structure: built.** In `crates/charming-rpg-dsl/src/structure.rs`, `crates/charming-rpg-wasm/src/workshop.rs` and `crates/charming-rpg-server/web/workshop.js`:

* **Workshop** on the first screen, for a GM, after their worlds: their designs, each opened by name; **New design**, with a name, a game system and Start from, a blank scenario or a copy of one the server offers on it, the game system and the scenario each said under its select in its own `description` (a UI review found the system chosen blind, by its name); and **Import a folder**, a zipped folder
* A design opens with its files down the side, and the file chosen as **Text** and **Structure**, side by side, or either alone. It opens on the file with its `scenario` block, not the first by name. Its address names the design, its tab and, in Files, its file, `#design/{id}/files/people.charmrpg` or `#design/{id}/party`, so a reload comes back to them; leaving the workshop, or a test world opened from it, takes the address off (a UI review found a reload going to the first screen, and a copy of a fifth edition scenario opening on a comment). Structure shows an HCL file as its blocks, each folding, with its labels, the comment above it and its line, and each attribute with its value as written, in a field; and a CSV file as a grid, its first 100 rows, then Show all
* **Text to structure**: the text is read again 250 ms after typing stops. Text which cannot be read leaves the structure as it was, greyed and not editable, with the line, column and why, until it can
* **Structure to text**: a value changed (on Enter or leaving the field), an attribute or block added, a block copied with `_copy` after its first label, an element moved up or down or removed, a cell set, and a row added, copied or removed, each changes only its own text, and the text's selection and scroll stay. Go to text selects an element's line
* **One history** for each file: Undo and Redo, and Ctrl+Z and Ctrl+Y or Ctrl+Shift+Z in the text or the structure, go back through changes made in either. The text's own undo is not used, as setting its text from the structure would clear it
* **Kept as it is changed**: 800 ms after a change, each changed file is saved at the revision last kept, and its check shown beside the files, each error and warning with its file and line, a design's own going to that line. A stale revision says so, keeping the change on the page, with Take the newer version and Keep mine as a copy beside it, and whatever acts on the design (Leave, Play, Publish and the rest) stops until all is kept (see Test worlds and publishing in docs/page/gm-screen.md)
* **Leave the workshop** first, not "Back", as the guide's steps and the encounter wizard have their own, then Guide me (see The scenario guide in docs/page/gm-screen.md), Check, **Versions** (each with when and what changed, by name, or by each file's lines added and taken out (see Versions in docs/page/gm-screen.md), each on one line, its words cut short with an ellipsis and not its buttons, Go back to this, and **Name it** beside it: a version with a name is kept however many saves come after, at most 20), **Download**, and under **More** Upload a new version and Remove design, apart from the rest, which asks in the page's dialog, "Remove for good" or Cancel, with **Remove its test worlds too**, ticked (see Test worlds and publishing in docs/page/gm-screen.md); then, set apart again under "Test worlds:", Play and Draw the maps, which make worlds, each saying so when pointed at; Add file and Remove file by the files. Check says what it found, "Checked: no errors.", as its panel may look as it did. What the workshop says is shown at the foot of the screen, over the work, never moving it, and gone after ten seconds unless it is a failure. Kept says the design is saved, its revision when pointed at. Make it, Play and Check say they are busy while they are. On a phone, the header's buttons are in one row, smaller
* Leave, from a test world opened from its design, is **Back to the design**
* Both are worked out in the browser by **workshop.wasm**, a module of its own (see Module budget in docs/page/module.md), 166 KB gzipped, which only the workshop fetches. Without it, the workshop shows the text alone, and says why
* `crates/charming-rpg-dsl/tests/structure.rs` makes each edit on a hand-written file, and sets every value in `content/` to itself, which changes no file; `web-tests/tests/workshop.spec.js` makes a design, types in the text and sees the structure follow, changes the structure and sees the text follow, breaks the text and undoes it, makes a file of characters in the structure alone until the check passes, goes back to a version, downloads it, and removes it, and checks a player is neither offered it nor answered

Not built yet:
* A form-like layout of a block, by its kind's sections: that is the editor's (step 7), on this structure
* Expressions are edited as their text, in one field: no builder of them
* A file renamed: it is added anew, and the other removed
* Undo after leaving a file and coming back keeps that file's history, but not after the design is opened again

**A fifth edition game's monster sheet as a stat block: built.** From the workshop review's backlog. A group's `layout` may be `prose`, each row and text a paragraph with its label run in, as a book's (see Sheets in docs/dsl/sheets.md), read in `crates/charming-rpg-dsl/src/load/sheets.rs`, tested in `crates/charming-rpg-dsl/tests/sheets.rs`, and drawn by `style/10-sheet.css`, tested in `web-tests/tests/gm-screen.spec.js` on Duel's brute. A fifth edition game's `stat_block` sheet is set out as SRD 5.2.1's: its defences and abilities; its saves, skills, damage, gear, senses and challenge ("1/4 (XP 50; PB +2)"); its traits written out; then its Actions, Bonus actions, Reactions and Legendary actions, each attack and power written out as the book's, with its Multiattack, a recharge or uses a day, and the legendary actions left. Tested in a test of its own repository on a goblin, an adult red dragon and an aboleth. The preview in the workshop is the sheet, so it reads as a stat block too.

**What a creature is worth: built.** From the workshop review's backlog, as What a creature is worth says:

* **`worth`**, in a game system's `turns`, read in `crates/charming-rpg-dsl/src/load/system.rs` and held to its form in `check/time.rs`, tested in `crates/charming-rpg-dsl/tests/encounters.rs`. Its `budget` counts as a use of its function, for `charming-rpg check`'s finding of functions never used. A world does not store it
* **The catalogue** (`design::entries`) gives each definition's `worth` and `rating`, as written or by its attribute's default, for those of the type which takes part
* **`Game::worth_of`** and **`prepared_worth`**, in `crates/charming-rpg-engine/src/game/prepared.rs`, beside `difficulty_of`, on the same world in memory, tested in `crates/charming-rpg-engine/tests/prepared.rs`
* **The server** gives the builder `worth`, with each attribute's label, and each weighing's `worth`; and the GM's `GET .../encounters/current?prepared=` its `worth` (see docs/API.md, 1.100.0), tested in `crates/charming-rpg-server/tests/signin.rs` and `api.rs`
* **The page** shows each creature's, sorts the catalogue by it, and says the total against the budget, in the builder and the GM's Start dialog, tested in `web-tests/tests/builder.spec.js` and `encounters.spec.js`
* **Content**: a fifth edition game's monsters, by `XP_VALUE` and `CR`, against `xp_budget`, its low, moderate and high budgets; Duel's, in `web-tests/content`, by `BOUNTY` and `DREAD`, against `purse`

Not built: what each creature is worth on the GM's screen outside the Start dialog, e.g. on a monster's card in play; a budget for the plain Start Encounter dialog, as it does not know which side is the party.

**Versions' names and lines: built.** From the workshop review's backlog: each version keeps the lines each of its files gained and lost (`design_versions.lines`) and a name (`design_versions.name`), migration 12, by `charming_rpg_storage::lines_changed` and `UserStore::name_design_version`, tested in both stores in `crates/charming-rpg-storage/tests/users.rs`, on the server in `crates/charming-rpg-server/tests/signin.rs`, and on the page in `web-tests/tests/workshop.spec.js`.

**Step 5, designs in the users' store: built.** In `crates/charming-rpg-storage` (the `designs` and `design_versions` tables, and `MemoryUsers`), `crates/charming-rpg-server/src/api/designs.rs`, and `check_design` in `crates/charming-rpg-server/src/worlds/content.rs` (see Designs in docs/API.md):

* A GM makes a design on a game system, as a `scenario.charmrpg` with its id made from the name, or copied from a scenario the server offers on the same game system; lists, reads and removes their own; saves and removes one file at a time, at the revision they read, a stale one refused with `409`; and goes back to any of the last 50 versions, which is itself saved as a version. Each save answers with its check
* The limits are held at each save and at making one, and a design refused is not changed
* A check reads the game system's `.charmrpg`, `.csv` and `.txt` files from the content directory, and the design's from the store, and loads them together from memory, with `load_sources`, so nothing of a design is written to disk. It gives `charming-rpg check`'s warnings too, but not the graph's findings, which are the game system's as much as the design's
* A new design has no characters, and fails its check until it has, as a scenario needs its `player` or `players`. Its file says so in a comment
* **Download and upload** as a `.zip`, in `crates/charming-rpg-server/src/zip.rs`, with no new dependency: the parts of the format a folder of text needs, deflated by `flate2`, which the server had. A download is in a folder named for its scenario, the same for the same files every time, and Python's `zipfile`, `unzip` and `charming-rpg check` read it. An upload is held to the limits before a file is unpacked and as it is, so a file which unpacks to more than it says is refused; a folder all its files are in is taken off, and what computers add, such as `__MACOSX` and `.DS_Store`, passed over. A test uploads a folder zipped by Python

Not built yet:
* A check is given up after 5 seconds, but its thread runs on to the end: the loader's limits bound it, and nothing stops it sooner
* Checking in a worker of its own: a check runs on the server's blocking threads, as loading content does

**Step 4, forms derived from the game system: built, with `section`.** An attribute and a `column` block may say their section (see DSL.md), which comes before what the sheets say; a table's fields are in its file's order. A fifth edition game's creature attributes say theirs, and a monster's form has no field left under More.

**Step 4, as first built:** In `crates/charming-rpg-dsl/src/design.rs`, with `charming-rpg design`: kinds, fields, sections, filters, parts and the preview's sheet, as Forms derived from the game system says. The key, `name` and `description` come first, as Basics, whatever shows them. A part is found by a column naming the kind's definitions in any of its table's rows, as one table may hold several kinds' rows, e.g. a fifth edition game's cantrips and spells. A `column` block may have `label` and `help` (see Declaring a table in docs/dsl/tables.md). Each block made from a table's row now keeps the table, for the kinds. A fifth edition game offers about 50 kinds, from monsters and spells to its class features; a monster's form has Basics, then Defences and Details from its stat block, and the rest under More; a spell is cast as a row of one of nine tables, each naming it in `SPELL`. Uugh! offers its items.

**Step 3, rows a scenario adds to a table: built.** In `crates/charming-rpg-dsl/src/load/tables.rs`: tables which add rows are read after every other table, each with the other's `column` blocks, key and type, and their rows go after the other's, before any block is made from it, so the game system's own blocks make them. A key the other has, an argument other than `adds_to`, `source` and `rows`, a column the other has not, and a table which is unknown or keyed by ranges are each refused, saying so of a table which adds rows. a test of its own repository adds a monster, a magic item and a spell, with the row of how it is cast, to a fifth edition game from a scenario of their own: the Crypt Ghoul, a Ghoul's row with 30 Hit Points, is offered the Ghoul's bite and claw, as a Ghoul is.

**Step 11, the encounter builder: built.** On the page in `crates/charming-rpg-server/web/encounters.js`; on the server In `crates/charming-rpg-server/src/api/builder.rs`, with `Game::difficulty_of` in `crates/charming-rpg-engine/src/game/prepared.rs` (see Designs in docs/API.md, 1.96.0):

* **`party`**, in a game system's `turns`, as The builder says, held to its form by `charming-rpg check` and tested in `crates/charming-rpg-dsl/tests/encounters.rs`. A world does not store it. Duel, in `web-tests/content`, stands in with a Sellsword, varying `BULK`
* **What the builder reads** of a design, worked out in a world made in memory from it: the type which takes part, the editor's kinds of it, the scenario's entities of it which no seat plays, its characters, the designer's library on its game system, the stand-in, its places, each with its map as the GM is sent it and its regions, and its encounters, each with what starts it: the graph's `starts` wires, and the map triggers whose effects start it, with the region each watches
* **How hard it is** (`Game::difficulty_of`): creatures made from definitions, with how many, and the scenario's entities, beside a party, on a copy of the world, as `prepared_difficulty` now is too. The party is the design's characters, those the seats play; library characters, each seated in the design's seats in order, as a world seats one, in the world in memory; or the stand-in, `count` made from its definition with what it varies set, and a table across one of them, at most 30 values
* **The party is kept** with the design in the users' store (`designs.party`, migration 11), and measured against when none is given
* **Play it**: `play` takes an encounter, and starts it in the new world with the party in it: each seat's character is brought to the encounter's map, as the GM's Bring everyone here does, and takes part, as Start's Also taking part ticks them (`Game::start_prepared_with_party`)
* Tested in `crates/charming-rpg-server/tests/signin.rs` (`a_gm_weighs_a_designs_fight_and_plays_it`), on a copy of Duel Night, and the store in `crates/charming-rpg-storage/tests/users.rs`

* **Encounters**, beside Files and Editor in a design: its `encounter` blocks, found in its `.charmrpg` files by the workshop's module, each by its label, and **New encounter**, by its label, written in the file which has the others, or `encounters.charmrpg`, with its name made from the label and the first place. Each change is a structure edit of the block, as the editor's forms make (see The text and the structure), so it is in the text, in the one history, and kept; a change made in the text is in the builder as it is read again
* **Its fields**: label, place, one of the design's places, and notes; and its creatures, each by its definition's name or its entity's, how many it makes, **One roll** for several (`group`), **Remove**, and each point it stands at, which can be taken away
* **Add creatures**: the kinds which take part, or any kind, found by key or name, the design's own first, with How many; and the scenario's entities which no seat plays. On a place with a map, one creature block stands at that many free cells, from the map's middle row; on a place without, each is a block of its own, as `at` is not given there. An entity is in at most one creature, and the builder says so
* **The card** of a creature, by its name in either list, as the editor's preview shows it
* **The map** of a place which has one, drawn from the GM's map of a world made in memory, by the grid the map panel draws (`MapPanel.shapeOf`): its cells, regions, zones and walls, what stands on it, and each creature's points, numbered by creature. **Add one on the map**, for a made creature, or **Place**, for an entity, then a click on the map: a made creature gains one at that point, an entity stands there. A point is dragged to move it. A point on something standing there, on another creature's, or off the map is said at once, as the engine moves it to the nearest free cell as it starts
* **How hard it is**, worked out again a moment after each change, against the party kept with the design: the design's characters, characters ticked from the designer's library, or stand-ins, how many and what they vary, with a table across one of them, each run of the same said once, e.g. "4 against 4 at BULK 1 to 3". With errors, it says it is worked out when it has none
* **Starting it in play**: by the GM alone, or by each rule or map trigger the server finds, e.g. "When someone enters The far wall, by trigger `far_hall_wakes` on map `crypt`". **Add a trigger**, on a place with regions, writes a trigger on its map, in the design's own map block, which starts it when someone enters the region chosen
* **Play it** keeps the design, makes a play-test world with the encounter started, replacing the last as Play again does, and opens it
* **After a GM's review** (see docs/REVIEW_WORKSHOP.md):
  * A fight against an empty party is not rated.
  * A made creature is added to the map one click at a time (**Add one on the map**), and Escape leaves off.
  * A dragged mark follows the pointer.
  * One roll keeps its place.
  * The map has a caption and its regions' names, and a creature added stands away from whoever is there.
  * The encounter's own errors are shown in it.
  * A game system without Encounters offers no new one.
  * A new encounter is named as a GM would, e.g. "The Hall of Bones", its name in the text made from it.  Since MVP 49, **New encounter** opens the encounter wizard (see The encounter wizard in docs/page/gm-screen.md), and the bare block is **Add an empty one**.
  * **Remove encounter**.
  * What starts it is said in plain words.
  * Only maps, and what holds those who take part and is not one of them, are places.
* **After the review's backlog**:
  * **By the keyboard**: while placing, a point is typed as "x, y" and Enter; a point focused on the map moves a cell at a time by the arrow keys, from its centre to the cell that far beside it, whatever the grid, and Delete removes it.
  * **Read aloud** and **Treasure** fields, beside Notes.
  * **Copy encounter**: a copy beside it, `<name>_copy`, labelled "<label> (copy)" and chosen. What starts the original does not start the copy.
* `web-tests/tests/builder.spec.js` builds Duel Night's goblin rush, opened as written by hand, with goblins and the ogre added, a card, the troll removed, weighed against the design's characters and stand-ins with a table, changed in the text, and played; copies the goblin rush and removes both; and on a copy of Duel Square, a new encounter with goblins placed on the pit's map by the builder, by a click and by a typed point, one moved by the arrow keys and removed by Delete, one on Red said at once, and a trigger on a region added in the text

Not built yet:
* Play it with a library party: the test world's seats are the design's characters, which the designer fills from their library as in any world
* Walls at a point, as for prepared encounters: walls are lines between cells
* Dragging a creature from the list onto the map: it is added, then placed
* On a measured map, which has no cells, a creature added stands nowhere until it is placed by a click

**Step 10, `encounter`: built.**

* **The block**, in `crates/charming-rpg-dsl/src/load/scenario.rs`, as the spec writes it: `label`, `place`, `notes`, `read_aloud`, `treasure`, and `creature` blocks, each with one of `definition` and `entity`, and `at`, `facing` and `group`. `encounter.<name>` names one in an expression, and `start_encounter` takes `encounter`, which `with` may not be given beside
* **`charming-rpg check`** holds it to its form: a game system with `mode = "encounter"`; `place` an entity; a creature made from a definition of, or an entity which is, the type which takes part; an entity in at most one creature; `at` a point or a list of points, none for a place written as an entity with no map, and each on that map's grid; `facing` a number. Tested in `crates/charming-rpg-dsl/tests/encounters.rs`
* **The graph** draws it as a node, `encounter`, wired by `makes` to each definition its creatures are made from, and by `starts` from each block whose `start_encounter` names it
* **Starting it**, in `crates/charming-rpg-engine/src/game/prepared.rs`, is one tick: each creature made from its definition, or the entity moved, into its place, at its point, or the nearest free cell to it where a token stands, facing as it says, each entry by `encounter <name>`; a `group` of several sharing one Initiative roll; then turns started with them and those the GM ticked, or, from a rule, those of `from` on the same map as them. The GM's start (`Game::start_prepared`) leaves out the creatures the GM untick; nothing is made if the GM cancels, as nothing is asked until they start. While an Encounter runs, the GM's start and a rule's both join it, and the Event Log says "<label> joins the fight."; a rule's does nothing for one already started. The world remembers which have been started, and undoing the tick takes back all it made
* **How hard it is** (`Game::prepared_difficulty`): the game's `difficulty` of its creatures, but those left out, beside those ticked, worked out on a copy of the world with the creatures made in it, so nothing is made
* Tested in `crates/charming-rpg-engine/tests/prepared.rs`

* **The API** lists a scenario's prepared encounters, gives one's difficulty with creatures left out, and starts one (see Turns and Encounters in docs/API.md, 1.95.0), tested in `crates/charming-rpg-server/tests/api.rs` on Duel Night, in `web-tests/content`, which has a goblin rush
* **The GM's screen** lists them in the turns panel while no Encounter runs, and starts one from a dialog of its creatures and who else takes part, with its difficulty (see Prepared encounters on the page in docs/page/gm-screen.md), tested in `web-tests/tests/encounters.spec.js`
* **A fifth edition game's Crypt** has two: the goblin ambush, its two goblins at the door and two more made at the west wall, behind the party, which the GM starts; and the far hall, the skeleton and the zombie and two skeletons risen from the floor facing west, sharing one roll, started by a map trigger along the far wall, `far_hall_wakes`, as someone walks there. They are in `scenario.charmrpg`, as a fifth edition game's tests copy it alone. Tested in a test of its own repository
* **The module** starts and lists none (`PREPARED`). Its budget rose from 440,000 to 444,000 bytes gzipped for the 556 bytes its types now carry (see Module budget in docs/page/module.md)

Not built yet:
* A wall at a point: a point is moved only from a token standing there, as `walk`'s nearest free cell is; walls are lines between cells
* Which way a creature which moves faces when it has no `facing`: as it was

**Step 8, play-testing: built.** In `designs::play` in `crates/charming-rpg-server/src/api/designs.rs`, `Worlds::create_with` and `design_worlds` in the users' store (see Designs in docs/API.md):

* **Play** loads the design beside its game system, as its check does, from memory, and makes a world of what it loads with `create_with`, which `create_for` now uses after loading content from disk: the designer is its GM, whatever the scenario's `gm` says. A world stores its definitions as it is made, so it never reads the design again, and editing the design changes no world. A design with errors is refused, with what `charming-rpg check` says
* **Named** for the design's scenario and the first number free, e.g. `the-old-mill-test-1`
* **Listed with its design**: the users' store keeps which design each world came from, `design_worlds`, with a migration, and forgets it when the world or the design is removed. A design's `worlds` are those still there, and `/me` marks each of the designer's worlds made from a design
* **On the page**: Play in the workshop, which is Play again once there is a test world, naming the one it replaces, then opens the new one, with Play in a new world beside it (see Test worlds and publishing in docs/page/gm-screen.md); **Draw the maps** (see Drawing a design's maps, below); and Test worlds, each with Open, **Take its maps**, which takes the walls, terrain, regions, light and doors drawn there back into the design's maps (see Exporting a map in docs/engine/maps.md; `web-tests/tests/workshop.spec.js`), and Remove, under the files. The designer's worlds on the first screen say "testing" and the design's name

#### Drawing a design's maps

A design's maps are drawn with the page's own map tools, which work in a world:

* **Draw the maps**, beside Play, makes a world from the design for drawing in, and opens it, saying how: "Draw the maps with the map's tools: Walls, Doors, Land, Areas and Light. Overlay switches on what only you see, each area's name, as Regions is here, walls, terrain, triggers and light. Back to the design takes them into it.", with the Overlay's Regions on, so each area's name shows as it is drawn
* **Back to the design** from it asks whether to take the maps drawn there into the design, as Take its maps does (see Exporting a map in docs/engine/maps.md): OK takes them, then removes the world; Cancel takes nothing and keeps it among the test worlds, marked "drawing", and offered back above them, "Maps drawn in the-old-mill-test-2 were not taken", with Take them and Remove it, as it is whenever the design opens with one left (see Test worlds and publishing in docs/page/gm-screen.md). The workshop's status line says which: "The maps drawn in the-old-mill-test-2 were not taken: the design is as it was. ...", "Took yard from ...", or, where nothing was drawn, "Nothing was drawn in ...: its maps are as the design has them, so the design is as it was", with no version saved
* **Reminders** made there with the Triggers tool, on an area, are taken as `trigger` blocks. One which cannot be, e.g. around a token, is named in the confirm's words and on the status line afterwards, "Not taken, so put in by hand: ...", and the world is kept, so nothing is lost (`web-tests/tests/workshop.spec.js`)
* **Back to the design** shows again the tab Draw the maps was started from, such as the guide. A trigger on cells is taken on a hidden area made of them, one of the design's changed there is written again, and where the party stands is taken as `location` and `at`, said on the status line (`web-tests/tests/workshop.spec.js`)
* A map made in the world which the design has no `map` block for is added, in `maps/{key}.charmrpg`, its key from its name, e.g. `the_far_hall`
* `web-tests/tests/workshop.spec.js` draws a wall on Bonk Field's map this way

**Drawing in the workshop, built in part.** The map tools on a map with no world behind them, in the Places and maps tab (see Drawing a design's maps in docs/page/gm-screen.md), as the backlog's way (b): each stroke is a GM's edit made in a world in memory made from the design, needing no party (`POST /designs/{design}/maps/edit`, see docs/API.md), whose answer is the files it changes, set in the design as any change of its text is, so Undo, Files, the blocks and the graph have it. Built: Walls (square and hex), Doors (put along a side, taken up by a click), Land (terrain, brush and box), Areas (brush and box, GM only, remove) and Light (ambient). Draw the maps and Take its maps stay, for a test world to walk the map in

Not built yet:
* Fog, Sites and Layers in the tab, a door's asks and dragging its circle, the Land tool's Fill and Ground paint, and Select many: drawn in a test world
* A creature of an encounter, or a trigger's cells, shown on that map beside the walls, read only (see Drawing a design's maps before its party in BACKLOG.md)
* The Files tab's and the guide's pictures open the test world, not the tab
* The design's characters are the world's seats, as any scenario's. A design with none cannot be played, as a scenario needs its `player` or `players`. Play and Draw the maps on a design with errors make no world, and the status line says why in a GM's words, not the check's: "Draw the maps makes a world from the design, so the design must have no errors first. It has 1, listed under Check. A world needs its party first: ..."
* A design with no map with a grid opens a world with nothing to draw on, which says how to make one: "The design has no map with a grid yet ... Add a map..., under The world, makes a place with its grid, columns, rows and scale" (see Adding a place in docs/page/gm-screen.md). Back to the design takes it, in `maps/{key}.charmrpg`. `web-tests/tests/workshop.spec.js` tries both
* Tests: `crates/charming-rpg-server/tests/signin.rs` refuses a design with errors, plays one, sees editing it change no world made from it, plays it again as it is now, finds both with the design and in `/me`, removes one, and refuses another user; `crates/charming-rpg-storage/tests/users.rs` keeps and forgets which design a world came from; `web-tests/tests/workshop.spec.js` plays a design and plays it again from the page

Not built yet:
* A design with no characters played with characters from the designer's library: a scenario needs its own now (see Library characters in seats in docs/engine/characters.md)
* Draw the maps for a design with no party: it makes a world, which needs a party. A design with none draws its maps in the Places and maps tab (see Drawing in the workshop, below)
* A world marked as a test in its own summary: it is marked in the designer's list, from the users' store
* Pictures: a design has none

**Step 9, the pool builder: in progress.** Counting is faster, and wider, in `crates/charming-rpg-engine/src/chances.rs`:

* **Each term by the quickest exact way**: dice showing 1 to M with no symbols by a running sum, a die at a time; other dice with no symbols, exploding ones among them, by the recurrence for a power of a polynomial, over the numbers a die shows; dice with symbols one at a time when a die has 64 results or fewer, else by doubling. Each is tested against the others and against every way listed. `100d100` is exact in 0.03 s, `100d1000` in 0.4 s and `60d20!` in a fraction of a second, in a release build
* **Keeping** has no limit of its own: it is held to the steps, as the rest is. `21d6kh1`, `40d10kh3` and `100d20kh50` are counted
* **Beyond the steps**, an exploding pool is counted following fewer explosions, 2, then 1, then none, so more ways are beyond, which ranges hold: `100d1000!` follows none, and 9.52% of its ways go further. Then the totals are counted in bins of 2, 4, 8 and so on: each face as the bin below its number and then the bin above, so every chance of a total is a range which holds the truth, and symbols are still counted exactly. Then it says so. `100d[wide]`, a die of 400 uneven faces, is counted in bins; 100 dice of three symbols are not counted
* **The least and most** are worked out from the faces, so they are exact in bins too, and so are the chances at and beyond them
* **Dice which subtract**, `Chances::of_parts`, as a roll modifier's `-1d[setback]`: their numbers subtract and their symbols still count, as the engine counts them
* **Each total's chance, at least and at most**, in one pass, `rows`, and in bins of any width, `bins`, each a sum, for a chart
* **a symbol-dice game's dice**, written face by face with a triumph also a success and a despair a failure, are tested: an ability die against a difficulty die by hand, 22 ways in 64 of a net success, a triumph in two proficiency dice 23 in 144, a pool of all six against every way it falls, and 16 dice exactly
* A chance which rounds to none and is not is "under 0.01%"

The server's chances and saved pools, in `crates/charming-rpg-server/src/api/chances.rs` and `pools.rs` (see Dice and their chances and Saved pools in docs/API.md):

* **A world's dice**, **a pool's chances** and **a roll's chances**, for the GM: `Report` gives the summary, a chart of at most 120 bars, binned by whole totals beyond that, each symbol's counts, and one less another, each chance with its ways as text and its ends in hundredths of a percent. `charming-rpg dice --format json` gives the same, with every total
* **A roll made** is counted from its record, `pool_of`: each part which threw dice, by the notation it records, a `-` before those which subtract, and the numbers, which move the totals shown. Its total is marked, with at least and at most it. A Timeline entry of a roll which threw dice says `"chances": true`
* **Kept**: counting is on a blocking thread, away from the world, with `DiceTable`, the dice and symbols alone, so a fifth edition game's definition is not copied. The last 256 pools counted are kept, by their notation and the faces of each die they name, so two worlds of one game system share them, and a die changed is counted again
* **Saved pools**: in the users' store, `pools`, by owner, game system and name, with a migration; checked against the game system when saved; renamed and removed. At most 500 a user
* Tests: `crates/charming-rpg-server/tests/api.rs` asks for a world's dice and chances, is refused for bad notation, a pool which cannot be counted and a player, and counts Uugh!'s throw of a stone from the Timeline; `signin.rs` saves, lists, renames and removes pools, and another user sees none; `crates/charming-rpg-storage/tests/users.rs` keeps them in memory and in PostgreSQL

The page's, in `crates/charming-rpg-server/web/dice.js` (see Dice on the GM's screen in docs/page/gm-screen.md):

* **The `dice` panel** on the GM's screen: a button adding and one taking away each of the game's dice and `d4` to `d100`, changing the count of a term the notation has and keeping what follows it, e.g. `kh1`; the notation, typed, counted 250 ms after it stops changing, a later answer never replaced by an earlier one; the summary; and SVG charts, drawn element by element with no library, of the totals and of each symbol's counts, and one symbol less another, chosen from the game's symbols. A bar's part surely so is solid and what a range may add lighter, and pointing at it or reaching it by the keyboard says its chances. It is kept through the screen being drawn again, so what is typed is not lost
* **Saved pools**, for a signed-in GM, with Open, Rename in the page's dialog, Remove, and Save pool with a name
* **Chances** on each roll of the Timeline which threw dice, its chart with the bar thrown marked, and Back to the Timeline
* `web-tests/tests/chances.spec.js`

Not built yet:
* The workshop's builder, Try it in a play-test world, and Done into a `dice` field: they wait for step 8's play-test worlds and step 4's `dice` columns
* The chance of each grade of a roll's outcome
* A builder's own control for keeping and exploding: they are typed in the notation
* A pool counted in the module, which Decision 14 replaced with the server's

**Step 2, counting dice: built.** In `crates/charming-rpg-engine/src/chances.rs`, with `charming-rpg dice` (see The command line in docs/server/command-line.md):

* **Counting** works on how many ways each result can come up, in whole numbers, by `num-bigint`, which the server had through `jsonwebtoken`. A result is a total and how many of each symbol the kept dice show, so the chance of a total, of at least or at most a number, of each count of a symbol and of at least it, and of one symbol's count less another's, are each a sum of its ways
* **Keeping** the highest or lowest goes through the numbers from the first kept, choosing how many dice show each and keeping as many as there is room for. Dice are alike, so which of two showing the same number is kept changes no chance, and a symbol is counted only on a kept die, as the engine counts it
* **Exploding**, by `!` or `!!`, which give the same totals and symbols when nothing is kept, is followed to 10 explosions a die, or fewer when the roll has more than 90 dice, so it never throws more than the engine's 1000. The ways which go further are counted apart: a chance which they may count in is a range, the low end rounded down and the high up, e.g. at least 70 on `1d6!` is "between 0.00% and 0.01%"; one they cannot is exact, as a die which goes further has shown its lowest exploding number 11 times, e.g. at least 10 on `1d6!` is 8.33%. There is no most. The average is exact, as the rules say, with explosions without end: a die's faces' sum over the faces which stop it, e.g. 4.20 for `1d6!`
* **The limit** is 10 million steps, set from measurements
* `crates/charming-rpg-engine/tests/chances.rs` checks chances worked by hand, `2d6`, `2d20kh1`, `2d100kl1` at most 40 (64%), `4d6kh3`, `1d6!`, `1d6!>=5`, `4d[fate]` and symbols, and counts ten pools, keeping, with declared dice and symbols, and numbers which tie with different symbols, against every way they can fall, listed one by one; `crates/charming-rpg-cli/tests/dice.rs` runs `charming-rpg dice`

Not built yet:
* The chance of each grade of a roll's outcome, from its total, symbols and numbers the designer gives
* Keeping and exploding in one term, e.g. `6d10kh3!`, where an explosion adds a die which may be kept
* Labels showing a true chance with advantage (see Chances with advantage in BACKLOG.md)

**Step 1, `charming-rpg graph`: in progress.** Built, in `crates/charming-rpg-dsl/src/graph/`:

* Nodes for entity types' attributes and derived values, definitions, events, actions, commands, asks, rules, watchers, reactions, procedures, functions, statuses, roll modifiers (a status's own among them), roll tags and outcomes, each with where it was written
* Wires: reads (from every expression a block works out, its inputs' selectors, requirements, rolls and `let`s included, and from a function to what uses its value), changes (`set`, `change` and `reset`), emits (`emit`, `schedule`, and a `create`'s `then`), hears (an event to its rules and reactions), calls (procedures), grants (a definition's `abilities` and `grants`), holds (its `holds`), offers (an ability's definition, or each of an Ability Kind's, to an action with that `ability`), makes (a `create`'s definition), starts and ends (a status, named), has (a status to its own rules and roll modifiers), modifies (a roll modifier to the roll tags it changes, and a rule or reaction which rerolls, adds to, replaces or sets the outcome of a roll to the tags its `rolls` names, or to every block which rolls if it names none), rolls (a roll tag to what makes a roll with it, or names it) and grades (an outcome to what rolls with it; what reads `outcome.<name>` reads it). A status's bonuses and finals change their attributes, its `on_start` and `on_end` are its effects, and its `ends_on` hears its events. A walk's `then` emits, as a `create`'s does
* **What does my thing hook into?** (question 1): `--focus definition:ghoul --down` shows a fifth edition game Ghoul, its two attacks, the actions they offer, and the procedures and events those lead to
* **Up and down** (question 2): `--up` keeps only what leads to the focus, and `--down` only what follows from it, each with the wires that way alone. Without either, both
* **What can affect this roll?** (question 5): `--roll <block>` gives the block and the procedures it calls, where its rolls are made, or for a definition the actions its abilities offer; their roll tags and outcomes; every roll modifier, rule and reaction which changes them; and the statuses whose own modifiers are among them. Throw in Uugh! is made in `check`, graded by `skill`, and changed by four roll modifiers, Off Balance's among them, by `lucky_reroll` and by the reaction `duck`. A Ghoul's attacks in a fifth edition game can be changed by the conditions' modifiers, Shield, Cutting Words and a dozen more
* **Findings** (question 4): `--findings` gives, as warnings with their file and line, an event sent which nothing hears and which has no message; one heard which nothing sends, but the engine's own, actions' and the time and turn events; a procedure or function nothing names; and an attribute an effect changes which nothing reads, saying whether it is hidden or only shown. Each is found from the whole loaded game, every name counted wherever it is written, so what the graph does not draw yet still counts as a use: a finding may be missed, but one given is so. `charming-rpg check` gives them as warnings with a scenario, and not for a game system alone, whose scenarios may hear, send, use or read what it declares (see Load-time Checks in docs/dsl/load-time-checks.md). They found one thing in all the content: Lanterns' `HURT` was changed and shown, and no rule read it, though its help said "At your Harm, you are out." Lanterns now has that rule, `taken_out`, which starts the status `out`, taking away the crew's moves until they are mended below their Harm (`content/systems/lanterns/harm.charmrpg`)
* **A path** (question 3): `--path <from> <to>` keeps every way along the wires as long as the shortest or one wire longer, or says "nothing leads from `<from>` to `<to>`"
* **Reads follow types**: `x.LIF` is wired to the `LIF` of the type `x` is, where that can be known: `self`, `under` and `source`, an input chosen from a type, a typed parameter, and `each` in a selector, then through slots, containers and attributes holding an entity or a definition. It is the one the type inherits, or else those of types extending it. Where the type cannot be known, it is every type's, so no read is missed. In a fifth edition game, where 50 of 272 attribute names are on more than one type, this took away 144 wires which were not so, and Kinetic Campus 29
* **States**: `--states` draws each flag (an attribute which is true or false) and choice (one of a list of values) which something moves, and each status, as its states, with what moves it from one to another: a `set`, written as it is or worked out in play, which can then reach any of them; a `reset` or a refill on an event, back to its default; a recovery's `refill`, such as a long rest; and for a status, what starts and ends it, its `until`, its `ends_on` events, its charges spent, its time up when something starts it with `lasts`, and another of its `group` starting. A state which can be reached and never left is shown as having no way out, and not warned of, as it is often meant: in Uugh!, Bonked, Wary and Awake, and a creature brought near never goes far again. In a fifth edition game, an item once attuned is attuned for good, though SRD 5.2.1 lets a character end attunement. `--focus` picks one. JSON, a Mermaid `stateDiagram`, or DOT
* `--focus` by a node's id, or a name one node alone has, or the block blocks were made from by a table, which starts at every copy; and `--steps`
* Blocks made from a table folded into one node after the question is answered, with how many there are, e.g. a fifth edition game's `action "monster_attack"` ×417, so a question can start at one row's, e.g. one monster. What was asked about stays itself
* `--format json`, `dot` and `mermaid`
* The layout, in `graph/layout.rs`: layered, left to right, in whole pixels. Wires which close a loop are turned round for laying out: reads of attributes first, as a loop in a game nearly always goes through one, then any other found by a search in the order of the nodes' ids; each node goes in a column after what is wired into it, and one with nothing wired in just before the first it is wired to; a long wire passes through a point in each column it crosses; each column is sorted 8 times by where its neighbours are; and each node is moved 4 times towards its neighbours, keeping apart. JSON gives it as `layout`, for the page
* `--format svg`, in `graph/svg.rs`: each node a box coloured by its kind, with an input on its left and an output on its right where it has wires, and its id and file and line as its title; wires curved as Node-RED's are, dashed for reads, red for changes, blue for events and dotted purple for what definitions grant, hold, offer and make, and a wire which closes a loop looping out of its output and back into its input. It follows the reader's dark mode
* A fifth edition game and its scenario draw whole, folded, as 1,165 nodes and 2,233 wires, laid out and drawn in about a second and a half

**The Graph view on the page: built.** In `crates/charming-rpg-server/web/graph.js`, with the routes in `crates/charming-rpg-server/src/api/graph.rs` (see A scenario's graph in docs/API.md), before the workshop it will belong to:

* **A scenario's graph** on the first screen, beside New world, for a signed-in GM, with a scenario to choose. On a server without sign-in, it is folded under "Have the server's token?", and needs the token. The server's routes are for its GMs and its token alone, as a scenario's content holds its secrets: unlike making worlds, a server with no token and no sign-in shows it to no one
* The server loads each game system and scenario once, with its graph, and again only when one of their files changes, keeping at most 8
* **Graph**: the question, as Around a block (looking up, down or both, 1 to 8 steps), What can affect its rolls, From one block to another, or Everything; with every block's id offered as it is typed. A game of 120 blocks or fewer is drawn whole at first; a larger one asks for a block to start from, but a design's, which also has **The design's own, one step out** (`own=true`, see A design's graph in docs/API.md), opens on it: every block written in the design's files with the wires between them, and the game system's only those one wire from them. A question the GM chooses or asks while the game is still being read is kept: the first picture is not drawn over it, and the blocks' ids are offered for it once they are read; and a block chosen while a question is worked out stays chosen when the answer comes, if it is in it (`web-tests/tests/editor-graph.spec.js`)
* The drawing is the server's layout, made of SVG elements one at a time, moved by dragging, zoomed by the wheel or Zoom in, Zoom out and Fit. A block is chosen by a click, or by Enter from the keyboard, and says what it is, its id, where it is written within the content, how many blocks it stands for, and its HCL as it is written, with the comments just above it and what its file holds, from the file's header comment, highlighted (comments, text in quotes and what is worked out in it, heredocs, numbers, keywords, block names and argument names), and Open in a window, which shows the whole block wide in the page's dialog; a block made from a table's row, such as a fifth edition game monster, shows its row column by column, and the block it was made from on request, and a node of blocks made from a table shows the block they were made from; with What leads to it, What follows from it, Around it, What can affect its rolls, and As states
* **A wire says where it comes from**: hovered, its two ends and up to five places in the content which make it; chosen, by a click or the keyboard, the details panel gives each place, the block it is in and its line, and shows the first as written, with that line marked. The server gives each wire's `made_by`, carried through folding and stacking
* **Leaving kinds out**: each card and wire in the key is a button which leaves its kind out of the answer, and puts it back. The server leaves them out before folding, stacking and laying out (`hide`), so the picture closes up; what is then no longer joined to what was asked about goes too, and what was asked about never does. Kinds left out stay in the key, struck through, with Show everything, and are kept from one question to the next. `charming-rpg graph --hide attribute,reads` does the same
* **A key** under the drawing, of each kind of card and wire the answer holds and only those: each card's colour and what it is, each wire's line and its two ends, as a wire leaves one card's right side and comes into another's left, the way things flow, even where it loops back, e.g. "Reads: from what is read, to what reads it", and a stack and ×N when there are any
* **Stacks**: blocks of one kind with the same wires in and out in the answer, more than three, are drawn as one, with cards behind it, e.g. the 43 actions a fifth edition game's `spell_from` reads alike, or the 10 of Uugh!'s which read Awake. Alike is in what the answer holds, so blocks which differ only beyond its edge stack there, and come apart a step further out. Chosen, a stack lists its members, each opening as a question of its own. What was asked about is never in one. `charming-rpg graph` stacks too, and its SVG draws the cards
* **Findings**: each with its help, where it is written, and Show it. **States**: each flag, choice and status, filtered by name, with its states, where it starts, what moves it, and which have no way out
* Laying out was improved for it: a point a long wire passes through takes 2 pixels, not a node's 16, and each column is kept apart from the top and from the bottom and placed between the two, so it drifts neither way. Uugh!'s whole picture went from 6,190 pixels tall to 1,618
* `web-tests/tests/graph.spec.js` asks each question as a GM, and checks a player is neither offered it nor answered

Not built yet:
* Wires which go round nodes: a long wire passes through its columns' points, and can cross a node between them
* Statuses (their bonuses, finals, hooks and rules), roll modifiers, action modifiers, map triggers, zones, views, sheets and choice processes as nodes
* States drawn as SVG by the page's own layout. The Mermaid is checked as text, and not yet drawn by Mermaid in a test
* A status started or ended by an expression (a `StatusRef::Given`) has no move for it: its states say so in a note
* Reads through what only the checker's shapes know: a function's value, a `for`'s item, `trigger.*`, a `let` and an untyped parameter are wired to every type declaring the name

**Step 12, the graph of a design: in progress.** The workshop's **Graph** tab, after Party, is the Graph view of the design with its game system (`crates/charming-rpg-server/web/workshop.js` and `graph.js`), from the design's own routes, `GET /api/v1/designs/{id}/graph`, `findings`, `states` and `block` (see A design's graph in docs/API.md), its owner's alone. It is read again when shown, if the design has changed since:

* **The design's own drawn apart**: each node written in the design's files has `own`, and is drawn with a heavy edge, said in the key and to a screen reader
* **Its own as ways in**: before a block is chosen, the side panel lists the design's own blocks by kind, e.g. its rules and encounters, each opening Around it, so what starts an encounter and what a rule does are a click away, however large the game system; the list of blocks to type offers them first
* **Open in the Editor, Why? and the local graph**: a node of a monster, an item, a spell or a status opens its form in the Editor; the Editor's Why? opens the graph at its field; and a form has the graph around it beside it (see The graph and the Editor in docs/page/gm-screen.md)
* **Open in the blocks**: a block, or a place a wire comes from, in the design's own files goes to it in the Files tab's blocks, marked, as every tab's Open in the blocks does (Blocks and maps where only the text was shown); the game system's are read in the panel, as on the first screen, and not offered
* **Findings** are the design's own files' alone, as the game system's are its author's; with errors other than a party still to come, the graph is the game system's, and says so
* `crates/charming-rpg-server/tests/signin.rs` (`a_design_has_a_graph_of_its_own`) and `web-tests/tests/design-graph.spec.js`

* **A stack's own blocks are ways in too**: the whole graph stacks blocks wired alike, so the design's own inside a stack are read by a question of their own (`own=true&steps=0`) and listed as the rest are; a table's fold is listed as the one block it is drawn as. Around it's count says "1 block, 1 wire", not "1 wires" (`web-tests/tests/workshop-new-gm.spec.js`)
* Findings for a flag set and never cleared
* A status given by an expression (a `StatusRef::Given`), as a fifth edition game's conditions mostly are, is wired to nothing: it is only known in play
* Question 5 drawn as one action's story, in order: chosen, rolled, changed, settled, its effects and what hears them. `--roll` gives what is in it, not its order. Entity types drawn with ports, conditions on wires, and the play-test overlay (question 6)
* A definition's `values` which name another definition, e.g. a monster's `WEAPON`, are read as values, not wired as holds
