# Working on the language

Rules for changing `charming-rpg-dsl`, which loads and checks the game definition language. They are besides the rules for every change, in the root `AGENTS.md`.

* The language is said three times, which agree: the sub-page of `docs/dsl/` which says it specifies it (DSL.md is the index), the loader reads it, and the shapes (`charming_rpg_dsl::shapes`) declare it for the workshop's blocks. A change to what a block may hold changes all three in the same commit, and `tests/shapes.rs` holds the shapes to the loader (see Changing the language in docs/DEVELOPERS.md)
* General is not shapeless: a new concept gets a declared form the engine understands, and `charming-rpg check` holds content to it (see Language limits in docs/dsl/language-rules.md)
* `charming-rpg check` reports every error, not only the first, in game terms, with the file and line, and what to do about it
* A change here runs the tests of every crate which depends on it, and the content's checks (see Tests by group in docs/DEVELOPERS.md)
