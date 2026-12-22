#!/bin/bash
# Where one of the browser's modules spends its size (see Module budget in
# docs/page/module.md): its code by what it is for, the game definition's largest types,
# and, with twiggy, what each export alone keeps in it. Builds the module as
# build-module.sh does, but keeping function names, in target/module-named.
# CHARMING_MODULE says which: `creation`, the default, `maps` or `workshop`.
# Needs rustfilt, and twiggy for the last part: `cargo binstall rustfilt twiggy`.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"
WHICH=${CHARMING_MODULE:-creation}
CARGO_TARGET_DIR=target/module-named \
CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=debuginfo \
CARGO_PROFILE_RELEASE_PANIC=abort \
    cargo build -q --release --locked --target wasm32-unknown-unknown -p charming-rpg-wasm --no-default-features --features "$WHICH"
MODULE=target/module-named/wasm32-unknown-unknown/release/charming_rpg_wasm.wasm

if [ "${1:-}" = "--build-only" ]; then
    echo "$MODULE"
    exit 0
fi
python3 -I scripts/module_size.py sizes "$MODULE"
if command -v twiggy >/dev/null; then
    echo
    echo "What each export alone keeps (twiggy's dominators):"
    twiggy dominators -d 1 -r 12 "$MODULE" | grep -v '"function names"'
fi
