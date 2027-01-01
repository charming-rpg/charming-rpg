# Contributing to Charming

Thank you for helping. Charming gets better through bug reports from groups who play on it, fixes, new tests, clearer documents, and games and scenarios written in its language. This guide says how to take part. [AGENTS.md](AGENTS.md) holds the full rules for a change, and applies to people and AI tools alike. [docs/DEVELOPERS.md](docs/DEVELOPERS.md) says how to make the changes those rules ask for.

## Ground rules

* **Be kind and patient.** Discuss the work, not the person. Maintainers may remove comments, issues or pull requests that are rude or off topic
* **The engine knows no game.** Nothing about a particular game system goes into the engine, the server or the command. If a game needs something the language can't say, the language gains a general building block, with a declared form that `charming-rpg check` holds content to
* **The same result everywhere.** Game results are exactly the same on every computer, every run and every replay: no floating point in game values, no unordered collections where order matters, and randomness only from the world's seeded generator
* **No trademarks.** No publisher's or product's name or mark of a game, in content, documents, code, tests or commit messages. Write "a fifth edition game", "a virtual tabletop" or "the SRD". `scripts/check-marks.sh` checks for the common ones
* **Nothing from closed sites or tools.** Don't copy from, link to, or build tools around a publisher's closed site or app, such as an online character builder

## Reporting a bug

Open an issue, and include:

* what happened, and what you expected
* the game system and scenario, and what you did, step by step
* the browser and screen size, if it is about the page
* the version: the first line of `charming-rpg --version`, or what the server answers at `/api/v1/version`

A rule played wrongly may be the game system's, not Charming's. A wrong number in an Explain usually says which: if Charming did what the game's files say, report it in the game system's own repository, such as that of [Fifth](https://github.com/charming-rpg/charming-rpg-system-fifth).

Please don't report a security problem in a public issue. Use **Report a vulnerability** on the repository's Security tab, so it can be fixed before it is known.

## Suggesting a change

For anything larger than a small fix, open an issue first and say what you have in mind. Charming is an alpha: fixes, tests, documents and building blocks for the language come first, and new features may wait.

The documents are the source of truth. A change in behaviour updates the document that specifies it, in the same pull request: `DSL.md`, `ENGINE.md`, `PAGE.md`, `SERVER.md` and `FEATURES.md` are indexes of their sections in `docs/`.

## Setting up

You need:

* Rust 1.96 or later, through [rustup](https://rustup.rs)
* Python 3, for some of the checks
* Node 24 and Docker, for the page's tests and the full stack (under Node 26, Playwright cannot install its Chromium: it hangs once the download ends)
* [prek](https://github.com/j178/prek), which runs the checks for you on every commit, and the tests your branch needs before a push

```
git clone https://github.com/charming-rpg/charming-rpg.git
cd charming-rpg
prek install
prek install --hook-type pre-push
scripts/test.sh smoke
```

`scripts/setup.sh` runs the whole stack, with the page, sign-in and a database (see [Running the stack](docs/server/stack.md)). The tests are in groups, as some take minutes: `scripts/test.sh changed` runs those your change could have broken, and `scripts/test.sh all` runs every one. A change to the page also passes `scripts/test-web.sh`. [Before every commit](docs/DEVELOPERS.md#before-every-commit) lists every check, and what each needs.

## Making your own game or scenario

A game system, a scenario or a table's house rules doesn't need to come here: you can share it yourself, as an archive or in a repository of your own, and any group with Charming can play it. [Publishing content in a repository](docs/dsl/files.md#publishing-content-in-a-repository) says how to name and lay out such a repository, and what keeps it free to share: your own text, maps and pictures, an SRD's material with its attribution word for word, and nothing from a published adventure, book or app.

## Making a pull request

1. Fork the repository, and make a branch for your change
2. Make the change, with a test that fails without it. Check what else reads the code or content you changed, not only the path you were fixing
3. Before you change a line, a value or a test's assertion, read its history (`git log -L`, `git log -S`). A change that undoes an earlier decision says so in its message, with "Reverses:" and the commit it undoes
4. Let prek's checks pass on every commit. Never weaken or remove a test to let a change pass
5. Open the pull request, saying what changed and why

Keep each pull request to one change. Small pull requests are reviewed sooner.

GitHub runs the same checks and every group of tests on each pull request, and on a push to `trunk` of a commit which has not passed on one, and the page's tests which the change could break on each pull request, and all of them once a night, on a maintainer's machine (see `.github/workflows/ci.yml` and `deploy/runner/README.md`). A change to Markdown alone which nothing reads, such as `BACKLOG.md`, runs none of them; prek's checks of documents still run on your commits. A pull request is merged only when they pass. An outside contributor's pull request runs them once a maintainer has approved it.

### Style

* Code reads like the code around it: the same naming, comment density and structure
* No `unwrap` outside tests: errors are returned, and explained in game terms where possible, with the file and line, and what to do about it
* Documents and messages are in plain British English, in short sentences, with examples
* Game content is formatted with `charming-rpg fmt`
* Commit messages say what changed and why, in the same plain style

### Pictures

New pictures must be your own work, or made with a tool whose licence puts no conditions on what it makes. A picture's prompt or brief names no artist, game, franchise or trademarked creature. The tile sets in `content/tilesets/` are released under [CC0 1.0](LICENSE-CC0); their [README](content/tilesets/README.md) says how they were made.

## Licence

Charming's code and documents are under the [MIT licence](LICENSE-MIT). Its game content (`content/` and `web-tests/content/`) and the language's specification, DSL.md, are under [Creative Commons Attribution 4.0](LICENSE-CC-BY), but for the tile sets in `content/tilesets/`, which are under [CC0 1.0](LICENSE-CC0). Code by others in `crates/charming-rpg-server/web/vendor/` keeps its own licence.

Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in Charming is licensed in the same way, according to the part of the repository it is in, without any additional terms or conditions. You confirm that you have the right to submit it, and that it contains nothing under another licence and no other game's material beyond what an SRD's licence allows.
