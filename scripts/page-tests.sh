#!/bin/bash
# Says which of the page's tests a change needs, given the files it changes
# (one which is gone, or was renamed, by its old name too), on one line:
#
#   scripts/page-tests.sh FILE...
#
#   all                      the whole suite: anything not listed below
#   none                     none: no file can reach the page or its stack
#   tests/a.spec.js ...      these alone: only page tests changed, so they
#                            run, with a few quick ones (QUICK)
#
# CI asks it on a pull request (.github/workflows/ci.yml); each night, and
# when run by hand, it runs them all. A file is on a list only if it can reach
# neither the server's image, nor what starts the stack, nor a test. One on no
# list, such as a new script, needs them all. scripts/test-picks.sh tests it.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
# Playing, asking the GM, a turn, and the safety tools: half a minute in all
QUICK="play gm-asks turn-still safety"
# With more test files than this, the shards of the whole suite are as quick
MOST=20

[ $# -gt 0 ] || { echo all; exit 0; }
specs=()
for file in "$@"; do
    case "$file" in
    # What the server includes, or gives as a guide (as in ci.yml's paths)
    crates/*/src/*) echo all; exit 0 ;;
    crates/*/tests/*.rs) ;;
    crates/* | content/* | web-tests/content/*) echo all; exit 0 ;;
    DSL.md | ENGINE.md | PAGE.md | SERVER.md) echo all; exit 0 ;;
    docs/dsl/* | docs/engine/* | docs/page/* | docs/server/*) echo all; exit 0 ;;
    docs/SCENARIO_DESIGN.md | docs/COOKBOOK.md | docs/GLOSSARY.md) echo all; exit 0 ;;
    *.md | LICENSE-* | licences/*) ;;
    web-tests/tests/*.spec.js)
        # One which was removed has nothing to run
        [ ! -e "$ROOT/$file" ] || specs+=("${file#web-tests/}")
        ;;
    .github/ISSUE_TEMPLATE/* | .github/workflows/release.yml) ;;
    .pre-commit-config.yaml | deny.toml | clippy.toml | web-tests/eslint.config.mjs) ;;
    docker-compose.grafana.yml | deploy/grafana/* | deploy/runner/*) ;;
    scripts/check-*) ;;
    scripts/test.sh | scripts/test-programs.py | scripts/test-lock-crates.py | scripts/test-push.sh) ;;
    scripts/test-stamps.sh | scripts/test-picks.sh | scripts/test-prune.sh | scripts/prune-target.sh) ;;
    scripts/ci-target.sh | scripts/test-ci-target.sh) ;;
    scripts/ci-passed.sh | scripts/test-ci-passed.sh) ;;
    scripts/build-command.sh | scripts/third-party-licences.sh | scripts/test-third-party-licences.sh) ;;
    scripts/backup.sh | scripts/restore.sh | scripts/make-icons.mjs) ;;
    scripts/card-art.py | scripts/tile-art.py | scripts/comfyui/* | scripts/playtest/*) ;;
    *) echo all; exit 0 ;;
    esac
done
if [ ${#specs[@]} -eq 0 ]; then echo none; exit 0; fi
if [ ${#specs[@]} -gt $MOST ]; then echo all; exit 0; fi
for quick in $QUICK; do specs+=("tests/$quick.spec.js"); done
printf '%s\n' "${specs[@]}" | sort -u | paste -sd' '
