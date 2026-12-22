# Working on the page's tests

Rules for `web-tests/`, the tests of the page against the whole stack, and `duel`, the game they play. They are besides the rules for every change, in the root `AGENTS.md`, and those for the page, in `crates/charming-rpg-server/web/AGENTS.md`.

* `scripts/test-web.sh` runs them. Two trees can run it at once, each with its own `CHARMING_WEB_TEST_PORT`, `CHARMING_WEB_TEST_DEX_PORT` and `CHARMING_WEB_TEST_PROJECT`, the ports at least four apart, as the whole suite runs in four shards on the four ports from each (see Tests of the page in docs/DEVELOPERS.md). A test which fails is tried once more and said as flaky if it then passes: fix it all the same
* Any change to `web-tests/content` must pass `charming-rpg check` and `charming-rpg fmt --check`
* Each new feature of the page comes with a test here
