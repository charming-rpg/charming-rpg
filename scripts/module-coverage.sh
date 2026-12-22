#!/bin/bash
# Which of one of the browser's modules runs when the page's tests run (see
# Module budget in docs/page/module.md): CHARMING_MODULE says which, as for
# scripts/module-sizes.sh. Marks each function of the module built with its names,
# serves that in its place to every page scripts/test-web.sh opens
# (web-tests/tests/cover.js), and then says what never ran. Code which never
# ran is not always unused: the tests do not reach all of it, and failures
# are rare. Takes what test-web.sh takes, e.g. `--grep creation`.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"
MODULE=$(scripts/module-sizes.sh --build-only)
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
COUNT=$(python3 -I scripts/module_size.py mark "$MODULE" "$OUT/marked.wasm")

export CHARMING_COVER_NAME="${CHARMING_MODULE:-creation}.wasm"
export CHARMING_COVER_WASM="$OUT/marked.wasm" CHARMING_COVER_OUT="$OUT/marks" CHARMING_COVER_COUNT="$COUNT"
touch "$OUT/marks"
scripts/test-web.sh "$@"
echo
python3 -I scripts/module_size.py coverage "$MODULE" "$OUT/marks"
