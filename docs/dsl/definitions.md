# Definitions

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A `definition` sets the type and attribute values of a kind of entity. Entities created from it get those values, and may override them.

```hcl
definition "<name>" {
  type  = entity_type.<name>
  name  = "Display name"
  image = "leap.webp"         # optional; a picture in the game system's `art` folder
  image_focus = 20            # optional; how far down the picture its subject is, 0 to 100
  <attribute> = <value>

  holds {                     # optional; what every entity made from it holds, made with it
    main_hand = scimitar      # a slot: one definition
    pack      = [dagger, rope] # a container: a list
  }
}
```

* **`image`** names a picture in the game system's `art` folder, served to clients, which draw a list of entities with pictures as cards (see Panels and views). In a block made for each row of a table it may read the row, e.g. `image = "${row.key}.webp"`. A definition offered by a choice step's options is drawn with it, as the character maker's picture of each class, species or background, and a sheet's `row` or `stat` whose value is an entity made from it shows it beside the value (see Making a character in docs/page/making-a-character.md). `charming-rpg check` holds it to a file of the `art` folder, in lower case, ending `.webp`, `.png` or `.jpg`, of the game system whose folder holds the definition: one that is not there is a warning, `there is no picture \`witch.webp\` in .../art`, not an error, so a game system missing a picture still loads, and its option is drawn without one
* **`image_focus`** says how far down the `image` its subject is, a whole number from 0 (the top) to 100 (the bottom), e.g. `image_focus = 20` for a figure whose head is near the top. A client which crops the picture to a box wider than it is tall, as the character maker does, keeps that part of it in view, so a standing figure's head is not cut off, where without it the middle is kept. It is held to a whole number from 0 to 100, and to a definition which has an `image`: `charming-rpg check` refuses `image_focus = 120`, and one with no picture. In a block made for each row of a table it may read the row, e.g. `image_focus = row.image_focus`, with a number column of the table. A fifth edition game gives one to each class, species, background and feat picture but the soldier's, which has no figure
* **`holds`** gives every entity made from the definition its equipment, each a new entity in that slot or container. In a scenario they are made just after it, keyed by its key, the holder and a number, e.g. `goblin_1_main_hand_1`; a slot or container the scenario puts something in itself is left as it says. `create` in play makes them with it. In a block made for each row of a table, `main_hand = row.WEAPON` reads a column of definitions, and an empty cell holds nothing. `charming-rpg check` holds each to a slot or container of the type, a slot to one, and each definition to what its holder holds. A character made by choices gets its equipment by its steps, not by `holds`
