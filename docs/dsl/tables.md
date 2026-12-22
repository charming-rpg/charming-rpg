# Tables

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

Tables keep simple, repetitive data in files, typically exported from a spreadsheet, instead of a block for every item, monster or level. They are used in three ways
* **Making blocks**: a copy of a block for each row, e.g. a definition for each weapon, monster or spell
* **Lookups** in expressions, e.g. proficiency bonus by level, damage by strength, prices
* **Rolling on**: a random table, whose dice choose a row, by rules or the GM (see Random tables)

Table files hold data only. Everything about what the data means (types, which entity type a row becomes, how columns map to attributes) is declared in HCL, so the engine can check it and report errors with the file, line and column.

## Declaring a table

```hcl
table "<name>" {
  source     = "<file>.csv"       # beside the .charmrpg file, or in a folder inside it (see Where tables go in files.md); or, instead of source:
  rows       = [{ ... }, ...]     # rows written here, for small tables
  key        = "<column>"         # the column which names each row; values must be unique
  type       = <entity type>      # optional; columns with no `column` block are its attributes
  allow_gaps = true               # optional, for a key which is a range; see Lookups
  dice       = "1d100"            # optional; makes it a random table, its rows chosen by the dice (see Random tables)
  label      = "Trinkets"         # optional, for a random table; offers it to the GM's Roll on a table
  said       = "${row.TYPE}"      # optional, for a random table; how a row chosen is said, with `row` the row
  rolled_by  = "roll_it"          # optional, for a random table with a label; the command the GM's Roll on it runs (see Random tables)

  column "<name>" {               # one per column; the name must match the CSV file's first row
    type      = string            # number, string, bool, enum, definition, definition(<type>), status, region, encounter, set(...), list(...), or range (a key only)
    values    = ["a", "b"]        # enum, or set(string) or list(string): the only items a cell may hold (see Fixed values in docs/dsl/entity-types.md)
    default   = <value>           # optional; used when a cell is empty, and may be null. Other empty cells are errors, but an empty set or list
    separator = ";"               # set and list columns only; separates items within a cell. ";" if not given
    template  = true              # string columns only; the text may contain ${...} (see Text Templates in docs/dsl/text-templates.md). Default false
    label     = "Note"            # optional; what the editor calls it, for a column which is no attribute
    help      = "For authors."    # optional; what the editor says of it
    section   = "Notes"           # optional; the section of the editor's form it is in, before its attribute's
    folded    = true              # optional; as an attribute's `folded`: the form folds its section, if all its fields are
    not_copied = true             # optional; a copy of a row leaves it empty, for a column written from the row's others when empty
  }
}
```

* **Format:** CSV as in RFC 4180, UTF-8 (a leading byte order mark is ignored), with a first row naming the columns. Blank lines are ignored. CSV has no comments, so notes for authors belong in the HCL, or in a column declared and not used
* **Strict columns:** every column in the file is declared, and every declared column is in the file, in any order, so a renamed spreadsheet column is an error rather than silently empty data
* **A column which names its own row:** `default = key` on a `definition` or `string` column makes an empty cell the row's own key, e.g. a fifth edition game's `ATTACK` in `monster_attacks`, which the attack's action reads as its `ability`, so a row for a new attack, or a copy, names itself and needs none typed. The workshop's form does not ask it. It is read in a CSV file, not in `rows = [...]`, and is refused on a column of another type or on the key itself
* **A column a copy leaves empty:** `not_copied = true` on a column says that the editor's copy of a row leaves its cell empty, where the column is written from the row's other columns when it is empty, e.g. a fifth edition game's `description` of `monster_attacks`, the stat block line which the game writes from the attack's numbers. A copy which kept the original's words would keep them stale when its dice change. It changes nothing in play, and a row written by hand may still give its own words
* **Columns from a type:** a table with `type = <entity type>` needs no `column` block for a column which is an attribute of the type, or of a type it extends: the column has the attribute's type, and an empty cell leaves the attribute to the type's default. `name` and `description` are text, and so is a key which is no attribute. A `column` block is for a column which is no attribute (e.g. a note, or text a template uses), or to say more than the attribute does, e.g. `template = true`. A column whose attribute is a point or an entity is an error
* **Names:** a column's name is a name, e.g. `BONK`, so a row's value is `row.<name>`. Only the key can be called `key`
* **Order:** rows keep their order in the file, which is the order of everything made from them (see Ordering in docs/dsl/language-rules.md)
* **Space around a separator is ignored**: in a `set` or `list` cell, `a; b` and `a;b` are the same two items, as the editor's hint "a; b" shows them. An empty item, such as `a;;b`, is an error
* **No expressions in cells**, except in string columns marked `template = true`. A cell is a value; a definition in a cell is its name, e.g. `stone`, checked as any reference is. This keeps table files safe to share and easy to edit in a spreadsheet
* **Paths** must stay inside the game system or scenario directory (no `..`, no absolute paths, no URLs), and end in `.csv`

## Making blocks from a table

`for_each` on a block makes a copy of it for each row, in the block's place. In a copy, the row is `row`, with each column as `row.<column>` and the row's key as `row.key`

```hcl
definition "weapon" {
  for_each    = table.weapons
  type        = item
  name        = row.name
  description = row.description
  TAGS        = row.TAGS
  BONK        = row.BONK
}
```

* Each copy is named by its row's key, so the definitions are referred to as any other, e.g. `definition.tree_branch`. A key which names a block must be a name. The block's own label is only where it was written
* Keys must be unique among blocks of a kind, as names are, since a copy is named by its key and is used wherever a definition's name is, e.g. `abilities = [fire_bolt]` or `definition = stone`. So moving definitions into a table changes nothing which refers to them
* When most columns have the same names as attributes, `attributes = row` sets an attribute for each column. It skips the key, the columns in `ignore = ["<column>", ...]`, those the block sets itself, and any cell which is `null` (e.g. empty, with `default = null`); a skipped cell leaves the attribute at its type's default. So a table with twenty columns does not need twenty lines, and a sparse column is blank where the type's default will do. A column which matches no attribute is an error at its name in the file
* The key is always left out of `attributes = row`, as it names the block; it need not be in `ignore`
* A row's values in text are text: `image = "${row.key}.webp"` is `"stone.webp"`, and a description written once for every row, e.g. `"${self.TAG} stunt. ${row.FLAVOUR}"`, keeps only `self.TAG` to work out in play
* `for_each` is on any block at the top level, e.g. `definition`, `entity`, `action` and `rule` (see Procedures and Functions in docs/dsl/procedures.md), and on `attribute` and `derived` blocks in an entity type and a step's `option` blocks, where it can take a list of names instead of a table, e.g. `for_each = ["STR", "DEX", "CON", "INT", "WIS", "CHA"]` to declare six ability scores, with `row.key` as the item. Inside another block, a label may say what a block is rather than name it (e.g. `effect "change"`), so nothing else can have this `for_each`. An `effect` has a `for_each` of its own, over a list worked out in play (see Effects in docs/dsl/effects.md)
* **Some of the rows**: `for_each = filter(table.spells, each.PATTERN == "heal")` makes a block for each row its condition holds for, in the table's order, so rows of one kind, each played by an action of its own, can be one table. The blocks are made as the game loads, so the condition reads only the row's own cells, `each.<column>` and `each.key`, and what is written in it, with `==`, `!=`, `<` and the like, `&&`, `||`, `!` and `contains(list, item)`; anything else is an error, as is a condition which fits no row of a table which has some. What is only known in play goes in the block's `when`. In the block, the row is `row`, as ever
* `row` is used rather than `each`, because `each` already means a selector's candidate entity. In a block inside a copy, `row` is the outer row, unless that block has a `for_each` of its own

## Lookups

A table can be used in expressions, indexed by its key

```hcl
derived "PROFICIENCY" {
  value = table.proficiency[self.LEVEL].BONUS
}
```

* A row is its `key` and a value for each column. Template columns are left out, as a template's `self` is the entity made from the row; `charming-rpg check` says so if one is read
* Looking up a key which is not in the table is an error, unless inside `try()`. A key written in the expression, e.g. `table.proficiency[3]`, is checked at load time
* A key worked out in a template, e.g. `table.x["${...}"]`, is checked in play, not at load time
* For tables whose keys are ranges (e.g. strength 1 to 3, 4 to 5, 6 and above), the key column is declared with `type = range`, cells are written as `1-3`, `4-5`, `6+`, or `7` for one number, and `lookup(table.<name>, value)` returns the row whose range contains the value. Ranges must not overlap, and gaps between whole numbers are a load error unless the table sets `allow_gaps = true`
* `table.<name>` on its own is every row, in order, e.g. `[for r in table.weapons : r.name]`
* Table data never changes during play, so lookups add no runtime dependencies other than the value being looked up

## Random tables

A table with `dice` is a random table: a roll of its dice chooses a row, by the range its total falls in, as a printed table is read. A d10 for the damage type a Ring of Resistance resists, a d100 of trinkets, a d8 of what wanders in the fen

```hcl
# SRD 5.2.1, Ring of Resistance: the damage type, and the ring's gemstone
table "resistance_types" {
  dice  = "1d10"
  key   = "ROLL"
  label = "Damage type for Resistance"
  said  = "${row.TYPE} (${row.GEMSTONE})"

  rows = [
    { ROLL = "1", TYPE = "Acid", GEMSTONE = "Pearl" },
    { ROLL = "2", TYPE = "Cold", GEMSTONE = "Tourmaline" },
    # ...
    { ROLL = "10", TYPE = "Thunder", GEMSTONE = "Spinel" },
  ]

  column "ROLL" {
    type = range
  }
  column "TYPE" {
    type = string
  }
  column "GEMSTONE" {
    type = string
  }
}
```

* **`dice`** is dice notation (see Dice notation in docs/dsl/dice.md), e.g. `"1d100"`, `"2d6"` or `"1d6 + 1d8"`. Its key is a `range`, so a row takes a total, `7`, several, `1-4`, or all from one up, `96+`
* **Every total the dice can make finds a row**: `charming-rpg check` says which have none, e.g. "no row of table `trinkets` covers 1, which 1d100 can roll", and a random table has no `allow_gaps`. A row no total reaches is a warning, "no roll of 1d10 reaches 11 to 12", as it is likely a mistake. Dice which explode have no most total
* **A total below the lowest row takes it, and one above the highest takes that**, so a roll on a table with a bonus, e.g. from a roll modifier, always finds a row
* **`label`** offers it to the GM, who rolls on it from the Dice tab, in the open or secretly (see Dice on the GM's screen in docs/page/gm-screen.md). A random table with no label is the content's alone, rolled by its rules, e.g. what a monster does this turn
* **`rolled_by`** names the command which does what the roll is for, as text, e.g. `"roll_weather"`: the GM's Roll on the table (the Dice tab) opens that command's own dialog in place of making a bare roll, so the roll has its consequence. A table without it is rolled bare, as before. The command is an ordinary one (see Commands in docs/dsl/commands.md): `self` is the entity the GM chooses, it is one tick caused as any command is, its roll, rules and events are on the Timeline with their causes, and Secret on the Dice tab ticks the dialog's Secret, so the whole command is the GM's alone. The page offers it the entities of the command's `for` type which are, or hold, a seated character (the place the party is in), or all of the type where none is; a command `one = true` asks the GM to choose where there are several. **Roll alone** stays beside it, the bare roll, and the API's roll on the table is as ever. The game's own rules may call the same procedure the command calls (Pipsqueak's Watch rolls the weather each morning). `charming-rpg check` refuses `rolled_by` on a table with no `dice` or no `label`, a name which is no command (with the closest), a command for the whole party (`party = true`, as it would roll once for each seated character), and a command which neither rolls the table nor calls a procedure which does, as the roll would again have no consequence. Held to the Language limits: a declared form, no state in content (7), readable from the table (6)
* **`said`** is how a row it chose is said, in the Log and to the GM, with `row` the row: "Fire (Garnet)". Without it a row is said by its first column of text after the key, or else by its key
* It is a table like any other: looked up, made into blocks with `for_each`, patched by a Content Layer, and stored in the world

A roll on it names it with `table`, in place of `dice` or `term` blocks, and throws its dice. `roll.<name>.row` is the row chosen, as a lookup gives it, with `key`; the rest of `roll.<name>` is the roll's, as for any roll

```hcl
command "roll_resistance" {
  label = "Roll its damage type"
  for   = magic_item

  roll "type" {
    table = table.resistance_types
  }

  message = "${self.name} resists ${roll.type.row.TYPE}."

  effect "set" {
    attribute = self.RESISTS
    value     = [lower(roll.type.row.TYPE)]
  }
}
```

* It is a roll like any other: in an action, a procedure, a command or an ask, with `when`, `tags` and its roll modifiers, made with the roller's own dice where they throw their own, and secret where the act is. `this.row`, in its `succeeds`, is the row its total chooses then
* The Timeline records the row with the roll, the table's name, the row's key, the row, and how it is said, so Explain says "type 1d10 = 3, on Damage type for Resistance: Fire (Garnet)", and the Log, for a roll it shows, "Ann rolls 1d10 on Damage type for Resistance: Fire (Garnet): 3."
* `charming-rpg check` refuses `table` with `dice` or a `term`, a table with no `dice`, `table` which names no table, with the closest, and `roll.<name>.row.<column>` for a column the table does not have

**Wandering creatures**: a column of type `encounter` names one of the scenario's prepared encounters (see The `encounter` block in MVP44.md), `encounter.goblin_band`, or none, `null`, where nothing comes. Only a table's column holds one: an attribute or a parameter of type `encounter` is refused, as nothing else reads it.

```hcl
table "fen_wanderers" {
  dice  = "1d8"
  key   = "ROLL"
  label = "What wanders in the fen"
  said  = "${row.WHAT}"

  rows = [
    { ROLL = "1-4", WHAT = "Only the wind." },
    { ROLL = "5-7", WHAT = "Frogs, as big as dogs.", COMES = encounter.giant_frogs },
    { ROLL = "8", WHAT = "A will-o'-wisp.", COMES = encounter.wisp },
  ]

  column "ROLL" {
    type = range
  }
  column "WHAT" {
    type = string
  }
  column "COMES" {
    type    = encounter
    default = null
  }
}

action "make_camp" {
  label = "Make camp"
  actor = being

  roll "who" {
    table = table.fen_wanderers
  }
  effect "start_encounter" {
    encounter = roll.who.row.COMES
  }
}
```

* **The rules** start the one a row names with `start_encounter`'s `encounter = roll.<name>.row.<column>`. A row with none, `null`, starts none, and halts nothing
* **The GM**, rolling on it from the Dice tab, is offered **Start** beside what it chose, for each encounter its row names, which opens the encounter's Start dialog, as the Turns tab's Start does. The roll alone starts nothing, as the GM decides (see Dice on the GM's screen in docs/page/gm-screen.md)
* `charming-rpg check` refuses a cell which names no encounter, with the closest, and `start_encounter`'s `encounter` given a column of another type

**A d66**: two d6, the first the tens, makes the totals 11 to 16, 21 to 26 and so on to 66, and none between. It is a declared die (see Declared dice in docs/dsl/dice.md) with those faces, each as likely as any other, which a random table may roll as any die:

```hcl
die "d66" {
  faces = [11, 12, 13, 14, 15, 16, 21, 22, 23, 24, 25, 26, 31, 32, 33, 34, 35, 36,
           41, 42, 43, 44, 45, 46, 51, 52, 53, 54, 55, 56, 61, 62, 63, 64, 65, 66]
}

table "adventure_seeds" {
  dice  = "1d[d66]"
  key   = "ROLL"
  label = "Adventure seeds"
  rows  = [
    { ROLL = "11-13", SEED = "A missing heir" },
    { ROLL = "14-16", SEED = "A toll no one will explain" },
    # ...
    { ROLL = "66", SEED = "The dragon is the one asking" },
  ]
  column "ROLL" { type = range }
  column "SEED" { type = string }
}
```

* **Where dice can be listed, `charming-rpg check` holds a table to the totals they can make**: those of a d66 are 36, so "no row covers 17 to 20" is not asked, and "no row covers 45 to 46, which 1d[d66] can roll" is, if rows end at 44. Dice which keep (`kh`, `kl`) or explode are held to the least and the most they can make, as before. A row no total reaches, e.g. `67-70`, is a warning
* **The GM** sees it as any roll on a table: "Adventure seeds: 34. A missing heir", the dice `1d[d66]` beside its button, and the face in Explain

**A row which rolls another table** names it in a column of text which the table says by `rolls`, "roll for a trinket", "roll on the large treasure table". An empty cell rolls nothing:

```hcl
table "treasure" {
  dice  = "1d20"
  key   = "ROLL"
  label = "Treasure"
  said  = "${row.WHAT}"
  rolls = "THEN"                 # the column whose cells name the table to roll next

  rows = [
    { ROLL = "1-2",  WHAT = "Nothing" },
    { ROLL = "3",    WHAT = "A trinket", THEN = "trinkets" },
    { ROLL = "4-5",  WHAT = "A box of pips", THEN = "box_pips" },
    # ...
  ]

  column "ROLL" { type = range }
  column "WHAT" { type = string }
  column "THEN" {
    type    = string
    default = ""
  }
}

# d6 x 100 pips: a table, with a row for each
table "box_pips" {
  dice = "1d6"
  key  = "ROLL"
  said = "${row.PIPS} pips"
  rows = [
    { ROLL = "1", PIPS = 100 },
    { ROLL = "2", PIPS = 200 },
    # ...
    { ROLL = "6", PIPS = 600 },
  ]
  column "ROLL" { type = range }
  column "PIPS" { type = number }
}
```

* **`rolls`** names a column of `type = string`, of a random table: each cell is the name of a random table, written as its name, `"trinkets"`, or empty for none
* **The row it chooses rolls that table too**, at once, as the world's own roll with no one's roll modifiers, and its row may roll another in turn. Each is a roll of its own on the Timeline, caused by the one before it, with its dice, its total, its row and how it is said, so Explain says each: "type 1d6 = 4, on Trinkets: Dried bat wing". The Log of a roll the rules made says "on Treasure: A trinket, then on Trinkets: Dried bat wing"; the GM's roll says "The GM rolls on Treasure: 3. A trinket. Then on Trinkets: 4. Dried bat wing."
* **The rule which rolled reads it** as `roll.<name>.then`: the roll its row made on the next table, with `table` (its name), `key`, `row`, `said` and `total`, and its own `then`, or `null` where the row rolled nothing. So `roll.found.then.row.PIPS` is the pips in a box, and `roll.found.then.then.said` the roll after that. `roll.<name>.row` stays the first row, with its `THEN` cell
* **A number of dice** which a row says, as "d6 x 100 pips", is a table of its own with a row for each total, as above: it is rolled as a table, so the Timeline records it, and a rule multiplies nothing. Dice in a cell are not built
* **`charming-rpg check`** refuses a `rolls` which names no column, or a column which is not text, or one on a table with no `dice`; a cell which names no table, with the closest, or a table which is not a random table; and tables which roll each other round in a loop, `a` rolls `b` rolls `a`, or a table which rolls itself, as the chain would never end
* **The GM**, rolling from the Dice tab, is told each row the roll chose, and may start an encounter any of them names. A player rolling on the table, as the GM asks, rolls it all the same: Asked lately says the chain, "A trinket, then Dried bat wing"

Not built: a row's own effects (what a row does is the rule's or command's which rolled it, reading the row, and a table's `rolled_by` names the command the GM's roll runs), weights, dice written in a cell, and a random table offered to players, e.g. a trinket rolled as a character is made (see What Tables left out in BACKLOG.md).

## Example: "Uugh!" items from a table

`items.csv`

```
id,name,description,TAGS,BONK
tree_branch,Tree branch,Long stick. Good for bonk. Bonk ${self.BONK}.,weapon,2
stone,Stone,Round rock. Fit in hand. Bonk ${self.BONK}.,throwable,1
mammoth_bone,Mammoth bone,Big bone. Very good for bonk. Bonk ${self.BONK}.,weapon,3
```

`items.charmrpg`

```hcl
table "items" {
  source = "items.csv"
  key    = "id"
  type   = item

  column "description" {
    type     = string
    template = true
  }
}

definition "item" {
  for_each   = table.items
  type       = item
  attributes = row
}
```

`TAGS` and `BONK` are the item's attributes, so their columns need no block, and an empty cell is the item's default. The scenario still refers to `definition.tree_branch`.

## Load-time checks for tables

* Missing or unreadable files, malformed CSV, and paths outside the directory
* Columns of the file which are not declared and are no attribute of the table's `type`, columns whose attribute a table cannot hold, and declared columns not in the file
* Cells which do not match their column's type, or empty cells in columns without a default
* Duplicate keys, and overlapping or (unless allowed) missing ranges
* `row.<column>` with no such column, `attributes = row` columns which match no attribute, and a definition named in a cell which does not exist, with the closest name
* Lookups of a table which does not exist, keys written in the expression which are not in the table, with the closest key, and columns a row does not have
* A `for_each` which keeps some rows by what is not in them, e.g. `self`, by a column there is not, or so that none is left
* `for_each` on a block inside another which is not an `attribute` or `derived` block, or a step's `option`
* `[...]` on a table keyed by ranges, and `lookup` on a table which is not
* A random table whose key is no range, with `allow_gaps`, with a total its dice can make which no row covers, or (a warning) a row no total reaches; a `said` which reads what its row has not; and `rolls` which is no text column, names a table which is not a random table, or makes tables roll each other in a loop (see Random tables)

All errors name the file, line and column, e.g. `items.csv:3:5: error: `two` is not a number (column `BONK`)`. A value is reported at its column's name in the first row, and a template or definition at its own cell; the same error at the same place is reported once, so a mistake shared by every row is not repeated for each.

## Tables in a world

* A definition made from a row is a definition like any other, and a lookup is a value, so nothing is new to a client
* Blocks made from tables are stored in the world file like any other definitions when a world is created, and so are the tables, for lookups (see Saving and Resuming in docs/engine/worlds.md), so changing a CSV file does not affect existing worlds
* A Content Layer changes and removes a table's rows with patches, and adds rows with `adds_to`, before blocks are made from them (see Content Layers in docs/dsl/content-layers.md)
