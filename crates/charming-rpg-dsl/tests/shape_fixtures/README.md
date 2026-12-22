# Fixtures for the shapes' test

Blocks no game system or scenario in the repository has, so the test in
`../shapes.rs` meets every shape (see `charming_rpg_dsl::shapes`). Each `.charmrpg`
file here is loaded alone, errors and all: only what the loader asks of each
block counts, so a fixture need not be a game which loads. A file to each part
of the language, e.g. `maps.charmrpg`, with a comment above each block saying which
shape it is for.

Each field with `options`, or which is a name, is written here too, so the
test can write each of its names as the workshop's blocks would, and see the
loader take its form. The block must get as far as reading that value, so it
declares what it names when the loader stops at an unknown name first, e.g.
the entity type a status `applies_to`.
