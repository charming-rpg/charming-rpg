#!/bin/bash
# Builds the engine for the browser, as three modules which `charming-rpg-server`
# embeds if it finds them (see Previews in docs/page/making-a-character.md and Maps in ENGINE.md):
# creation.wasm, for making a character and its sheet, maps.wasm, for
# playing on a map, and workshop.wasm, a file's structure for the workshop
# (see The text and the structure in MVP44.md). The page works without
# them, with no previews, and the workshop with the text alone.
# Each has a limit gzipped (below), and this fails if one is larger.
# Docker's toolchain builds them a little larger than a recent nightly, so measure there.
# Where their size goes, and what of them runs: scripts/module-sizes.sh and
# scripts/module-coverage.sh (see Module budget in docs/page/module.md).
# Needs the wasm32-unknown-unknown target: `rustup target add wasm32-unknown-unknown`.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"
# Where Cargo builds it, which may be a target directory of its own
MODULE=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/charming_rpg_wasm.wasm

# build <feature> <file> <limit>
build() {
    CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=true \
    CARGO_PROFILE_RELEASE_PANIC=abort \
        cargo build --release --locked --target wasm32-unknown-unknown -p charming-rpg-wasm \
        --no-default-features --features "$1"
    local size
    size=$(gzip -9 -c "$MODULE" | wc -c)
    if [ "$size" -gt "$3" ]; then
        echo "$2 is $size bytes gzipped, $((size - $3)) over the limit of $3." >&2
        echo "See Module budget in docs/page/module.md." >&2
        exit 1
    fi
    cp "$MODULE" "crates/charming-rpg-server/web/$2"
    echo "$2: $size bytes gzipped, of at most $3."
}

build creation creation.wasm 434000
build maps maps.wasm 283000
build workshop workshop.wasm 183000

# The modules say what they were built from, so a `cargo build` of the server
# can tell when it embeds modules made from other sources than its own (see
# Versions in docs/page/module.md). `sources` is a digest of the files the modules are
# made of, worked out as `build.rs` does: each file of the three crates'
# `src` and `Cargo.toml`, and `Cargo.lock`, sorted by path, as its path and
# the digest of its bytes on a line, and the digest of those lines. `commit`
# is for people: CHARMING_COMMIT, else git's, else unknown.
sources=$(
    {
        find crates/charming-rpg-wasm crates/charming-rpg-engine crates/charming-rpg-dsl \
            \( -path '*/src/*' -o -name Cargo.toml \) -type f
        echo Cargo.lock
    } | LC_ALL=C sort | while read -r file; do
        printf '%s %s\n' "$file" "$(sha256sum <"$file" | cut -d' ' -f1)"
    done | sha256sum | cut -d' ' -f1
)
commit=${CHARMING_COMMIT:-$(git rev-parse HEAD 2>/dev/null || echo unknown)}
printf 'sources %s\ncommit %s\n' "$sources" "$commit" >crates/charming-rpg-server/web/modules.stamp
echo "modules.stamp: sources $sources, commit $commit"
