# Versions

Part of [Running Charming](../../SERVER.md), which lists every section.

What a client reads is in Versions in docs/API.md.

* `charming-rpg --version`, or `charming-rpg version`, gives Charming's version (from `Cargo.toml`), the commit and the API's version, e.g. `charming-rpg 0.2.0 (commit ad06937), API 1.75.0`. `charming-rpg remote version` gives this client's and the server's
* The commit is recorded at build time by `crates/charming-rpg-server/build.rs`, from `git rev-parse HEAD`, and is rebuilt when HEAD or its branch moves. `CHARMING_COMMIT` gives it instead, e.g. for a build from a source archive; without either it is `unknown`, and the build tries again every time until git answers
* The image's build keeps cargo's registry and its target in BuildKit caches named by `CHARMING_CACHE` (`main` if not given), so trees do not take each other's builds of a crate as fresh. `scripts/test-web.sh` gives its own project's name, so each tree's page tests have a cache of their own, at the cost of a full build the first time; the live stack uses `main`. `docker builder prune` clears them
* `dirty` says the build had changes not yet committed in `crates/`, `Cargo.toml` or `Cargo.lock`, new files included. Documents and content are not built in, so they do not count
