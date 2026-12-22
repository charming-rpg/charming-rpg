# Working on the page

Rules for changing the page in the browser, in `crates/charming-rpg-server/web/`. They are besides the rules for every change, in the root `AGENTS.md`. PAGE.md, an index to the sub-pages in `docs/page/`, specifies the page; a change updates the sub-page which says it.

* A change to the page, or to what it relies on, must pass `scripts/test-web.sh`, as `cargo test` does not run it. It needs Docker and Node 24 (see docs/DEVELOPERS.md: under Node 26 Playwright cannot install its Chromium), and works on a copy of the tree with its own stack, on ports of its own (17878 and 15556), which it removes. The whole suite runs in four shards at once, on four ports from each (`CHARMING_WEB_TEST_SHARDS=N` chooses another number), and given spec files, in one (see Tests of the page in docs/DEVELOPERS.md)
* A new feature comes with a test in `web-tests/` (see `web-tests/AGENTS.md`)
* ESLint reads the scripts and stylelint the stylesheet's parts in `style/`, for mistakes, not a style; both need `npm ci` in `web-tests/` once (see Before every commit in docs/DEVELOPERS.md)
* Floating point is fine for what is shown alone, and never reaches a game result (see Stable maths in the root `AGENTS.md`)
* The GM's screen is held to the Principles at the Table in docs/features/principles.md
