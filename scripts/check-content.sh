#!/bin/bash
# Runs `charming-rpg check` over all the content, in content/ and web-tests/content/: each game system alone, each scenario with the game system it
# names, and each layer with its game system, and its scenario if it names
# one. `charming-rpg check` loads every DIR it is given as one game, so the
# systems and scenarios cannot go in one call.
# Used by the pre-commit hooks (see .pre-commit-config.yaml), and fine to run
# by hand. Checks every one, then fails if any had errors or warnings, or if a
# document's link to a line of content has drifted (scripts/check-anchors.py).
set -uo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 1

cargo build -q -p charming-rpg-cli || exit 1
# Where Cargo built it: CARGO_TARGET_DIR, if set, or the tree's target/,
# so a build elsewhere is not checked with an old binary here
CHARMING="${CARGO_TARGET_DIR:-$ROOT/target}/debug/charming-rpg"

failed=0

check() {
    if ! out=$("$CHARMING" check --warnings-as-errors "$@" 2>&1); then
        echo "charming-rpg check $*"
        echo "$out"
        echo
        failed=1
    fi
}

for base in content web-tests/content crates/charming-rpg-storage/tests/layout/content; do
    for system in "$base"/systems/*/; do
        check "${system%/}"
    done
    for scenario in "$base"/scenarios/*/; do
        name=$(sed -nE 's/^[[:space:]]*system[[:space:]]*=[[:space:]]*"?([A-Za-z0-9_]+)"?.*/\1/p' \
            "$scenario"scenario.charmrpg | head -n 1)
        system=$(grep -lE "^system \"$name\"" "$base"/systems/*/system.charmrpg | head -n 1)
        if [ -z "$system" ]; then
            echo "${scenario%/}: no game system named \`$name\` in $base/systems"
            failed=1
            continue
        fi
        check "$(dirname -- "$system")" "${scenario%/}"
    done
    # Each layer with its game system: over the scenario it names, if it
    # names one, else under none (see Content Layers in docs/dsl/content-layers.md)
    for layer in "$base"/layers/*/; do
        [ -d "$layer" ] || continue
        name=$(sed -nE 's/^[[:space:]]*system[[:space:]]*=[[:space:]]*"?([A-Za-z0-9_]+)"?.*/\1/p' \
            "$layer"layer.charmrpg | head -n 1)
        system=$(grep -lE "^system \"$name\"" "$base"/systems/*/system.charmrpg | head -n 1)
        if [ -z "$system" ]; then
            echo "${layer%/}: no game system named \`$name\` in $base/systems"
            failed=1
            continue
        fi
        for_one=$(sed -nE 's/^[[:space:]]*scenario[[:space:]]*=[[:space:]]*"?([A-Za-z0-9_]+)"?.*/\1/p' \
            "$layer"layer.charmrpg | head -n 1)
        if [ -n "$for_one" ]; then
            scenario=$(grep -lE "^scenario \"$for_one\"" "$base"/scenarios/*/scenario.charmrpg | head -n 1)
            check "$(dirname -- "$system")" "$(dirname -- "$scenario")" --over "${layer%/}"
        else
            check "$(dirname -- "$system")" --under "${layer%/}"
        fi
    done
done

# Documents' links to lines of this content still point at what they name
python3 scripts/check-anchors.py || failed=1

exit "$failed"
