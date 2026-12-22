# The workshop block

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

The workshop's Editor lists each kind of thing a scenario may add to its game system: each table whose rows make definitions, and each entity type with definitions of its own, worked out from what the game declares (see Forms derived from the game system in MVP44.md). A big game has many, a fifth edition game 65, from monsters and magic items to a class's kit choices, which a GM rarely makes. A `workshop` block says how the Editor lists them: in groups, under their headings, each kind with a sentence on what one is, and those a GM makes most often on the Editor's first page. Play never reads it.

```hcl
# A fifth edition game: what a GM makes most often first, the rest by what they are
workshop "mysystem" {
  group "creatures" {
    kind "monsters" {
      label = "Monster"
      help  = "A creature the party may meet, fight or talk to, with its stat block."
      often = true

      # A kind within a kind: the monsters whose KIND is dragon
      kind "dragon" {
        label = "Dragon"
        where = { KIND = "dragon" }
      }
    }

    kind "monster_attacks" {
      label = "Monster attack"
      help  = "One attack a monster makes, such as a bite or a longbow shot."
    }
  }

  group "characters" {
    label = "Making a character"

    kind "species" {
      help = "A character's species, such as Elf or Dwarf, with its traits."
    }
  }
}
```

* **`group`**: a heading of the Editor's list of kinds, in the order written, with `label`, else its name in words, "Creatures" for `creatures`
* **`kind`**: a kind in the group, in the order written, named as the Editor names it: by its table, e.g. `monsters`, or by its entity type if it has none, e.g. `species`, as `charming-rpg design` lists them (see The command line in docs/server/command-line.md). `label` is what the Editor calls it, everywhere it names the kind, in place of the label worked out, e.g. "Monster attack" for "Monster power (monster attacks)"; `help` is a sentence on what one is, for a GM new to the game, said under the kind's heading and when its name is pointed at; and `often = true` puts it on the Editor's first page, with its sentence and New
* **A kind within a kind**: a `kind` inside a `kind`, named as its author likes, e.g. `dragon`, is some of its parent's entries, those with the values its `where` gives, by field, e.g. Dragon within Monster, `where = { KIND = "dragon" }`; a set or list field holds the value, e.g. `{ TAGS = "fire" }`. One may hold kinds within it in turn, each narrowing further, its entries having its parents' values too. It takes `label`, else its name in words, `help` and `often`, as a kind does. The Editor lists it under its parent, by label, as a kind of its own, with its id its parent's and its name, `monsters.dragon`; New in it gives the new one its values, and its parents'. It is in no group of its own, and the encounter builder, Your things and a field naming a definition list its entries under its parent alone
* **The rest**: a kind no group names is under Everything else the game has, folded, by its label. A game with no `workshop` block lists all its kinds by label, as before, with no first page of its own
* **Several**: a game system, a layer or a scenario may each have one, their groups read in the order of the stack (see Content Layers in docs/dsl/content-layers.md), so a scenario's own types can be given a group. A layer changes a game's with a patch, e.g. `add_block "group" "homebrew"` with `target = workshop.mysystem`

**`charming-rpg check` holds it to the kinds the game has**: a `kind` which is no kind the Editor lists is an error, with the closest, "kind `monstr` of group `creatures` is no kind the Editor lists"; so is a kind in two groups, and a group's name given twice, in one `workshop` block or two. A kind within a kind needs `where`, of fields its parent has, each with a value written out which the field can hold: one of an enum's values, `true` or `false`, or a number, "kind `fish` within `wild` narrows by `KIND` = "fish", which `KIND` cannot be: it is one of dragon, beast"; and two kinds within one kind have names of their own. `often` is `true` or `false`.
