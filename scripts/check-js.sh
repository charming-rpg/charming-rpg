#!/bin/bash
# Runs ESLint over the page's scripts (crates/charming-rpg-server/web/), the
# page's tests (web-tests/) and the play-testers' helpers (scripts/playtest/),
# with the rules in web-tests/eslint.config.mjs: mistakes only, not a style,
# such as a name never defined, an import or a variable never used, code
# which cannot be reached, or a key said twice. A browser finds the first of
# them only when the line runs.
# Used by the pre-commit hooks (see .pre-commit-config.yaml), and fine to run
# by hand. Checks them all, as an import left unused in one file may be what
# another stopped using.
# ESLint is one of web-tests' packages: `npm ci` in web-tests/ once.
set -uo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 1

ESLINT=web-tests/node_modules/.bin/eslint
if [ ! -x "$ESLINT" ]; then
    echo "ESLint is not installed: run \`npm ci\` in web-tests/ once" >&2
    exit 1
fi

exec "$ESLINT" --config web-tests/eslint.config.mjs --max-warnings 0 \
    crates/charming-rpg-server/web web-tests/tests web-tests/playwright.config.js \
    web-tests/eslint.config.mjs scripts/playtest
