# Recipes

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A recipe is a feature a game system offers a GM, as a `command` is an action it offers: a few questions, then the blocks they make, written with the answers (see Recipes in the workshop in docs/page/gm-screen.md). The game says in its rules what a trap or a locked door is, so a recipe belongs to the game, not the language. A game with no recipes offers none, and the guide's challenges step then offers Add a trigger alone. The page asks the questions and writes the blocks, and knows nothing of the game.

```hcl
# A trap, on a hidden area of a map, sprung on whoever enters it: a shorter form of
# A fifth edition game's, whose recipe makes a `trap` entity, found and disarmed, rather than a trigger
recipe "trap" {
  label = "A trap"
  help  = "Hidden flagstones, a tripwire or a pit: a save against harm, on whoever steps there."

  ask "name" {
    type  = string
    label = "What it is"
  }
  ask "where" {
    type  = area
    label = "Where it is"
  }
  ask "ability" {
    type    = string
    label   = "Save"
    options = ["STR", "DEX", "CON"]
    default = "DEX"
  }
  ask "dc" {
    type    = number
    label   = "DC"
    default = 15
  }

  make "trigger" {
    in    = ask.where.map
    label = ask.name
    where = ask.where
    on    = "enter"
    who   = is_a(each, entity_type.creature)

    effect "emit" {
      event  = trap_sprung
      target = trigger.entity
      args {
        name    = ask.name
        ability = ask.ability
        dc      = ask.dc
      }
    }
  }
}
```

| Argument or block | Meaning |
|---|---|
| `label` | What the GM sees it called. Needed |
| `help` | What it makes, in a line |
| `ask "<name>"` | A question, in order. At least one `make` follows them |
| `make "<kind>"` | A block it writes. Any number |

**An `ask`** is typed as a command's parameter is:

| `type` | The GM is asked | Written as |
|---|---|---|
| `number`, `string`, `bool` | A number, text, or true or false. `label`, `options` (a list written out) and `default` (written out, one of the `options` if there are any) | `13`, `"2d6"`, `true` |
| `definition(<type>)` | One of the game's and the design's definitions of that entity type, or of one extending it | `definition.<key>` |
| an entity type, e.g. `creature` | One of the scenario's own entities of that type | `entity.<key>` |
| `place` | One of the scenario's places: an entity which holds a map | `entity.<key>` |
| `point` | A cell of a map, which the page takes from a click | `point(3, 4)` |
| `line` | Cells along a wall, as the Doors tool takes them: corners, or on a hex map the edges of cells | `[point(3, 6), point(3, 7)]` |
| `area` | Cells painted, as the Areas tool paints them. If a `region` of that map has just those cells, it is used and none is made; else a `region` of that map is made of them, named from the recipe's `name` question, or else its `label`, and `visible = false` unless the ask says `visible = true` | `region.<key>` |

**A question the dice answer** is an `ask` with `dice`, or with a `table`, which is answered by a roll if the GM gives no answer: a settlement's size, its governance, and what lives there, each a roll as the SRD's tables give them. The GM sees what was rolled and may answer in its place, before the roll by answering the question, or after it by answering again, as the rest of the blocks are the GM's to change once they are made.

```hcl
recipe "settlement" {
  label = "A settlement"

  ask "name" {
    type  = string
    label = "Name"
  }
  ask "size" {
    type  = number
    label = "Size"
    dice  = "2d6kl1"            # rolled if the GM does not say
  }
  ask "governance" {
    type   = string
    label  = "Governance"
    table  = table.governance   # a random table: its dice are thrown
    column = "KIND"             # the cell of the row which answers; how the row is said if left out
    add    = ask.size           # d6 + size: added to the dice's total, before the row is chosen
  }
  ask "folk" {
    type  = string
    label = "Folk"
    table = table.settlement_folk
  }

  make "entity" {
    type       = place
    name       = ask.name
    SIZE       = ask.size
    GOVERNANCE = ask.governance
    FOLK       = ask.folk
  }
}
```

| Argument | Meaning |
|---|---|
| `dice` | Dice notation, e.g. `"2d6kl1"`: the ask is answered by their total. A `number` or `string` ask |
| `table` | A random table, e.g. `table.governance` (see Random tables in docs/dsl/tables.md): its dice are thrown, and the row chosen answers. Not with `dice` |
| `column` | With `table`, the column of the row which answers, a number for a `number` ask, text for a `string`. Without it, a `string` ask is answered by how the row is said (its `said`) |
| `add` | With `dice` or `table`, a number added to the dice's total before a row is chosen, an expression over `ask`, the questions before it, e.g. `ask.size` or `ask.size + 1` |

* **It is a question like any other**: a recipe's `make` reads it as `ask.<name>`, written in as the answer, and the GM may answer it. A question the GM answers is not rolled, whatever its `dice` say, and the ones after it which `add` it add the GM's answer
* **The roll is the engine's**: from a seed the API takes, or chooses and says, with the world's generator and its fixed algorithm, so the same seed rolls the same, dice which keep (`kh`, `kl`) and declared dice included. The API says each roll made (see The guide and recipes in docs/API.md): the dice, what they showed, what was added, the row it chose and how it is said. A recipe is made in a design, which has no Timeline, so the roll is told to the GM and then written into the blocks as the answer, where the scenario keeps it. Rolling it again, with another seed, is a new roll
* **`charming-rpg check`** holds a rolled ask to a `number` or `string`, to `dice` or `table`, not both, with `column`, `add` and a table which are there, a table which is a random table, a `column` of the type the ask is, dice the game can throw, and `add` to read only the questions before it, as numbers. The stand-ins it answers a recipe with are its answers, so a rolled ask is checked as the answer it would give
* A row which rolls another table (see Random tables in docs/dsl/tables.md) is rolled on its own: a rolled ask reads the row it chooses, and not the rows after

An ask's name is letters, digits and `_`, once in the recipe. `options`, `default` and `visible` are only where they make sense: `options` and `default` for a number, text, or true or false, and `visible` for an `area`.

**A `make`** is a block of its kind, with its attributes and inner blocks written as a scenario would write them, and the answers as `ask.<name>`. It is a `trigger`, a `region`, an `entity`, a `map`, an `encounter` or an `ending`. Its attributes and blocks are those its kind's shape allows (see Maps in docs/dsl/maps.md and Scenarios in docs/dsl/scenarios.md), and what it holds is checked as any block's is.

* **Where it is written**: a `trigger` or a `region` is a map's, so its `make` says which with `in = ask.<name>.map`, the map of a `point`, `line` or `area` question, and is written inside that block. Any other kind is written at the top, in the file the page names. `in` is not written into the block it makes
* **A `make` takes only fixed values, the answers, and what the recipe makes**: it cannot choose one by a yes or no, so a door which is not locked is a recipe of its own, `door`, beside `locked_door`
* **Its key** is made from the answer to a `name` question of type `string`, or else the recipe's `label`: lower case, with `_` between words, e.g. "Spiked pit" is `spiked_pit`. It is made unique among blocks of its kind, as `spiked_pit_2`. A region is unique among every map's, as `region.<key>` names one wherever it is
* **One `make` names another** by a second label, `make "entity" "key" { ... }`, read in the others as `make.key`, as a call's second label is read as `call.<name>`. A named one's key is the first's with its name after, e.g. `cell_door_key` beside `cell_door`, made unique as any key is, and `make.key` is written as that key's reference, `entity.cell_door_key`. So a door names its key, which the same recipe makes (see a fifth edition game's `door_and_key`). An `entity` or a `map` is named, as `entity.<key>`, and a `region`, as `region.<key>`; nothing refers to a `trigger`, an `encounter` or an `ending` by its key, so naming one is an error, as is a name used twice in a recipe, a `make` naming itself, `make.<name>` with more after it, and a name no `make` has
* **Answers are written in as expressions, never as pasted text**: each `ask.<name>` is replaced by the answer as the language writes it, as the table above says, and `ask.<name>.map`, for a point, line or area, by `entity.<map>`. Inside text, `"Here is ${ask.name}."` is `"Here is ${"Bram"}."`, which the language reads as it reads any template. What is made is an ordinary block, which reads as if typed, and the loader holds it to its shape and its expressions to their types
* **An area's first cell**, `ask.<name>.at`, is where something standing on the area is placed: its upper left cell, by row and then by column, so the same cells give the same one however they were painted, e.g. a trap's `at`, on the pit it is. Only an `area` question has one
* **Only `ask.<name>`, `ask.<name>.map`, `ask.<name>.at` and `make.<name>`**, are written: `ask.<name>.length` is an error, as is a name the recipe does not ask. A recipe is a game system's, and a design uses its game system's: `charming-rpg check` refuses one in a scenario, "recipe `pit` is in a scenario, and only a game system declares one", saying to move it to the game system, or to write the blocks it would make in the scenario

**`charming-rpg check` holds a recipe to its form**, where it is declared (a game system). It reads each recipe as above, and then answers it, with a stand-in for each ask of its type: a number, text or true or false as its `default` or first option says (else `1`, `"Check <recipe>"` or `false`), the game's first definition of the type asked, a stand-in entity of the type asked (or, for an abstract type, made from the game's first definition of it, and an error if it has none), and a stand-in map, with a cell, a line and an area on it, for what is asked of a map. It loads what the recipe makes with the rest of the game, as a scenario's blocks are loaded. So a `make` with an attribute its kind's shape does not have, a value of the wrong type, an event the game does not have, or a name it does not know is an error in the game system, at the `make`, and not in a GM's design: "what recipe `trap` makes, answered with stand-ins to check it, does not load: ...". Every error is reported. The stand-ins are checked and then left out: no stand-in is ever in a scenario, a world or a graph. A recipe which asks for a definition of a type the game has none of, or for something on a map when the game has no type with `is_map`, cannot be checked, and is an error.

A game with no recipes offers none. The API offers each recipe's questions, and answers one with the blocks it writes (see The guide and recipes in docs/API.md).
