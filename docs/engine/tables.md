# Tables

Part of [How a World Runs](../../ENGINE.md), which lists every section.

Tables are the language's: data in CSV files or HCL, a block made for each row, and lookups in expressions (see Tables in docs/dsl/tables.md). The engine's part is small:

* **A table is read when a world is created**, with the blocks made from its rows. Both are stored in the world file with the other definitions, so a world never reads its CSV files again, and changing one does not affect existing worlds (see Saving and Resuming in docs/engine/worlds.md)
* **A block made from a row** is a definition like any other, named by its row's key, e.g. `definition.tree_branch`
* **A lookup** reads the stored table. Table data never changes in play, so a lookup depends only on the value looked up. A key not in the table is an error while running, unless inside `try()` (see Errors while running in docs/engine/ticks.md)
* A draft reads tables as a world does, so a point-buy cost table or proficiency by level works while a character is made (see Working out a draft in docs/engine/characters.md)
