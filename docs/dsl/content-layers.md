# Content Layers

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A Content Layer is house rules or homebrew, written over a game system, or over one scenario, without copying either: a folder of **patches**, each a small change to one block or one table row beneath it, and blocks of its own. Uugh!'s House Rules make a stone hit as hard as a branch, let a shiny shell be thrown, and add a big bone (`content/layers/house_rules`):

```hcl
layer "house_rules" {
  name               = "House Rules"
  version            = "0.1.0"
  description        = "Stones hit harder, and a big bone to bonk with."
  system             = uugh
  min_system_version = "0.1.0"    # optional, as a scenario's is
  scenario           = morning_bonk  # optional; a layer for one scenario, which goes only over it
  after              = ["basics"]    # optional; layers it must come after, if both are used
  not_with           = ["gentle"]    # optional; layers it cannot be used with
}

# A stone bonks as hard as a branch
patch "harder_stones" {
  target = table.items["stone"]

  set {
    BONK = 2
  }
}

# Homebrew: the table's own item, made by Uugh!'s own definition of an item
table "house_items" {
  adds_to = table.items
  source  = "items.csv"
}
```

* **A layer's folder** has one `layer` block, by convention in `layer.charmrpg`, and its files are read as a scenario's are. Beside its patches it may hold what a scenario may: definitions, entity types, statuses, actions, rules, and rows added to a table with `adds_to` (see Rows a scenario adds to a table in MVP44.md)
* **`system`** is the game system it is written over, by id, and `min_system_version` the least version it needs, compared as a scenario's is
* **`scenario`** makes it a layer for that scenario alone, which goes over it. Without one, it may go under or over any scenario on its game system
* **`after`** and **`not_with`** name other layers by id: one it must come after, if both are used, and one it cannot be used with


## An encounter's treasure

A prepared encounter (see The `encounter` block in MVP44.md) keeps `treasure` as the prose the GM reads, and may give it through the game's own rules too, as an ending gives its rewards, so the GM gives a fight's whole treasure in one press. A fifth edition scenario's graveyard has it (a game system published apart):

```hcl
encounter "the_dead_rise" {
  place    = entity.fen
  treasure = "Grave goods: 30 gold in old coins, and a jade fish."   # the GM reads it
  rewards  = "30 gold, a jade fish"                                  # optional; text; what its effects give, in words: the button says it

  effect "give_gold" {                                               # what the press gives, as an ending's effects
    to     = entity.treasure
    amount = 30
  }
  effect "give_item" {
    to   = entity.treasure
    item = definition.jade_fish
  }
  # creature blocks ...
}
```

* **`effect` blocks** are an ending's: a rule's effects, with no `self`, reading the world as `entity.<key>` and `seated()`, each a call to one of the game's procedures or any effect, so nothing says gold or items but the game's own content. `charming-rpg check` refuses what it refuses for an ending's effects, one reading `self` among them. Each change is on the Timeline, caused by the gift, and an effect which fails halts the tick, so nothing is half given
* **`rewards`** is text, with no `self`, which the Log says as "Treasure: 30 gold, a jade fish." and the GM's button says, "Give the treasure: 30 gold, a jade fish". With none the button says "Give the treasure"
* **On the GM's press only**: whether the treasure was found is the GM's to say, as the temple's "if not taken on the first night" shows, so no rule gives it, and nothing gives it before the encounter has started. An encounter with no effects offers no button, and the GM gives its treasure as before, by the game's own commands
* **A second press is refused**, saying "The treasure of The dead rise has been given already", so a double click gives nothing twice; each thing may still be given by its own command. Starting the encounter again lets it be given again
* **Rewards chosen** (see Endings in docs/dsl/scenarios.md) are for an encounter as for an ending: the workshop's encounter builder and wizard make its effects and `rewards` by the Endings tab's form for rewards (see The builder's treasure in docs/page/gm-screen.md), and its blocks keep them as they were. Effects the form could not have made are written in the text and the blocks
* **On the Timeline**: the GM's press is a `treasure asked` entry, "the treasure of The dead rise", caused by nothing, and the changes are caused by it, by `encounter the_dead_rise`

## The stack

A game is loaded as a stack: the game system; the layers under the scenario; the scenario; the layers over it. Within each, the layers are in the order given, e.g. `charming-rpg check <system> <scenario> --under content/layers/house_rules --over content/layers/fierce_rabbit`, each a layer's folder (see `charming-rpg check` in SERVER.md).

* **A patch changes only what is beneath it.** A layer under the scenario changes the game system and the layers under it before it, so the scenario is loaded over the system as patched, as if it were written that way. A layer over the scenario may change the scenario too, e.g. a fiercer rabbit for Morning Bonk (`content/layers/fierce_rabbit`)
* **A scenario may patch its game system**, as if its patches were a layer of its own just under it: "no resurrection in this scenario" needs no layer. A game system cannot patch itself A character made for one of its seats is made under those patches too (see Characters fitting a scenario in docs/dsl/scenarios.md)
* **Two layers setting one value** is allowed, the later winning, and `charming-rpg check` warns of it: "patch `club_second` in layer `second` sets `BONK` of `definition.club`, which patch `club_first` in layer `first` set already; the later one wins"

## Patches

```hcl
# A list or set: items added and taken, the rest kept in order
patch "wet_stones" {
  target = definition.stone
  add {
    TAGS = ["wet"]
  }
  take {
    TAGS = ["dry"]
  }
}

# Blocks inside: one added, one taken away, one replaced
patch "angry_creatures" {
  target = entity_type.creature

  add_block "attribute" "ANGER" {
    type    = number
    default = 0
  }
}

patch "longer_throws" {
  target       = action.throw
  remove_block = ["require.too_far"]

  replace_block "effect" "bonk" {
    target = input.target
  }
}

# A whole block gone
patch "no_rabbit" {
  target = entity.rabbit
  remove = true
}
```

* **`target`**: a block at the top of a file, as an expression names one, `definition.stone`, `entity_type.being`, `action.throw`, `status.blessed`, `entity.rabbit` (a `map` too); a block no expression names, by its kind and name the same way, e.g. `rule.dawn`, `function.save_bonus`, which only `target` reads; or a table's row, by its key, `table.items["stone"]`
* **`set`**: values of the block's arguments and attributes, lower case for arguments, e.g. `label`, capitals for attributes, each replacing what is written, or added if nothing is; or a row's cells, by column
* **`add`** and **`take`**: items added to a list or set written as `[...]`, or taken from it, the rest kept in order. An item it holds already is not added twice; taking one it does not hold is an error
* **`add_block`**, **`replace_block`** and **`remove_block`**: blocks inside the target, by their kind and name, the name being the block's last label, e.g. `"require.too_far"`, `"effect.bonk"`, or `"effect.throw"` for `effect "skill_check" "throw"`. A block with no name is named by its kind alone where the target has one of that kind; where it has several, `replace` the whole block
* **`replace`**: all the block holds, in place of what it held. **`remove = true`**: the block, or the row, gone
* **`optional = true`**: a patch whose target is not there does nothing, e.g. one for a block another, optional layer adds; nor does taking what is not held. Otherwise a missing target is an error, with "did you mean...?"
* A patch does one thing or several which go together: `remove` and `replace` stand alone
* **A row** takes `set` and `remove`. Its key is not set: remove the row and add another
* **A block made from a row is patched through its row**, so everything made from the row agrees: "`definition.stone` is made from a row of table `items`, so a patch changes it through its row"
* **Patches apply in order**: by the stack, then by file path, then by place in the file. Rows are patched once their tables are read, before blocks are made from them, and other blocks before anything is read

## What is checked

* **Everything, after every patch**, with the checks of any content, so a patch which breaks a reference is an error like any other. An error in a value a patch wrote points to where the patch wrote it, and one in the rest of a patched block to where that was written: "layers/house_rules/layer.charmrpg:8:12: error: ..."
* **What `charming-rpg check` refuses**: a `layer` block in a folder not given as a layer, or a layer's folder with none, or two; a layer for another game system, too new a one, or another scenario, or for a scenario and under it; a layer used twice, before one it must come after, or with one it cannot be used with; a patch in a game system; a patch of what is not beneath it; a target which is not there, unless `optional`; a `set` of a made block's column; a row's key set; `add` or `take` of a value not written as a list; and a patch which changes nothing
* **What it warns of**: two layers setting one value
* **In a world**: the patched definitions are what a world stores, with each layer's id, name, version, folder and a SHA-256 of its files, and what each patch did; play never reads a layer again. The world's Timeline records its layers as it is made (`LayersChanged`), and Explain names the patch which gave a value, or the layer which added it, such as a homebrew item's (see Explain in docs/engine/explain.md). `charming-rpg new` takes `--under` and `--over`, as `charming-rpg check` does
* **On a server**, layers are in its `layers` folder beside `systems` and `scenarios`, chosen by id as a world is made (see Create a world in docs/API.md, and The first screen in PAGE.md)
* **A GM's layers** are their designs of kind layer, offered to them beside the server's. When one is used, for a world, its house rules or a character, the server keeps it as it is then, in a folder named by its id beside the world files. So the world, its next chapter and its players' characters load it by its id, as they load the server's own. A new one's id ends with the start of its design's, e.g. `house_rules_3fa2c1`, so two GMs' House Rules are not one; one changed by hand to an id which another GM's layer, or the server's, already has is refused, saying to give it another
* **Changed in play**: the GM changes a world's layers, after a preview, as one step: its definitions are worked out again from the game system, the scenario and the new layers, and replace the old as a chapter's do, but the scenario stays, nothing moves, and time and turns go on. A value still as the definitions gave it follows the new ones; one play has changed stays. The chapter's start, which a restart goes back to, is changed in the same way (see House rules in docs/API.md, and PAGE.md). **Characters already made keep their choices**: a language, species, feat or spell a layer adds is offered to a seated character, which the preview says, with a step it never answered and a choice the layer no longer allows, and its player takes it up by changing the step (see Characters made before the rules changed in docs/engine/characters.md). A value its finish worked out, such as hit points from a class's Hit Die, follows, as a value still as the definitions gave it does
* **Into a chapter**: the layers under the scenario go on into the next chapter, loaded over the new scenario; those over it go on only as the GM keeps them, and one for the old scenario alone cannot
* **Characters**: a character is made with layers under any scenario, which its player ticks in Make a character, or a world's, for one of its seats; its draft, and the library character it makes, keep them by id, and the game it is worked out by is the game system with them. Offered to a world whose layers under its scenario differ, the offer says what differs, and the GM decides; in a world with an automatic GM it is seated at once, and its player is told what differs when they bring it (see People in docs/page/playing.md)
* **In the workshop**, a design may be a layer, made with forms by changing and removing the game's own, and tried under a scenario (see House rules in the workshop in PAGE.md)
* Not built: see What MVP 51 left in BACKLOG.md
