#!/bin/bash
# Runs stylelint over the page's stylesheet, its parts in
# crates/charming-rpg-server/web/style/, with the rules in stylelint.json there:
# mistakes only, not a style, such as a rule left open, an unknown property
# or value, or a property said twice in one rule. A browser says nothing of
# them, and skips what it cannot read; a rule left open takes every rule
# after it inside itself, where they match nothing.
# Used by the pre-commit hooks (see .pre-commit-config.yaml), and fine to run
# by hand. Checks the files it is given, or every part.
# stylelint is one of web-tests' packages: `npm ci` in web-tests/ once.
set -uo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 1

STYLE=crates/charming-rpg-server/web/style
STYLELINT=web-tests/node_modules/.bin/stylelint
if [ ! -x "$STYLELINT" ]; then
    echo "stylelint is not installed: run \`npm ci\` in web-tests/ once" >&2
    exit 1
fi

if [ "$#" -eq 0 ]; then
    set -- "$STYLE"/*.css
fi
exec "$STYLELINT" --config "$STYLE/stylelint.json" --allow-empty-input "$@"
