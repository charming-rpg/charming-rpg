#!/bin/bash
# Tests scripts/prune-target.sh: which builds it takes and which it keeps, in
# a throwaway tree with a crate of its own, in a second:
#
#   scripts/test-prune.sh
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
unset CARGO_TARGET_DIR

mkdir -p "$WORK/scripts" "$WORK/src" "$WORK/tests"
cp "$ROOT/scripts/prune-target.sh" "$WORK/scripts/"
printf '[package]\nname = "new-name"\nversion = "0.1.0"\nedition = "2024"\n' >"$WORK/Cargo.toml"
printf 'version = 4\n\n[[package]]\nname = "a-dependency"\nversion = "1.0.0"\n\n[[package]]\nname = "new-name"\nversion = "0.1.0"\n' >"$WORK/Cargo.lock"
touch "$WORK/src/lib.rs" "$WORK/tests/plays.rs"

# A build, by its folder in target/debug, and how many days old it is
build() {
    mkdir -p "$WORK/target/debug/$1"
    touch -d "-$2 days" "$WORK/target/debug/$1/built" "$WORK/target/debug/$1"
}
# In build/, by the package's name; in incremental/, by the crate's
setup() {
    rm -rf "$WORK/target"
    build build/new-name/1111111111111111 9
    build build/new-name/2222222222222222 0
    build build/a-dependency/3333333333333333 9
    build build/old-name/4444444444444444 9
    build build/just-gone/5555555555555555 1
    build incremental/new_name-1aaaaaaaaaaaa 9
    build incremental/plays-2bbbbbbbbbbbb 9
    build incremental/old_name-3cccccccccccc 9
}

fail=0
check() { # what, "kept" or "taken", the build
    local is=taken
    [ ! -d "$WORK/target/debug/$3" ] || is=kept
    if [ "$is" = "$2" ]; then echo "ok: $1 is $2"; else
        echo "FAIL: $1 is $is, not $2"
        fail=1
    fi
}

setup
"$WORK/scripts/prune-target.sh" 3
check "a build passed over" taken build/new-name/1111111111111111
check "the newest build" kept build/new-name/2222222222222222
check "a dependency built once, long ago" kept build/a-dependency/3333333333333333
check "a crate which is gone" taken build/old-name/4444444444444444
check "one which is gone, but was written lately" kept build/just-gone/5555555555555555
check "the crate's incremental build" kept incremental/new_name-1aaaaaaaaaaaa
check "a test file's incremental build" kept incremental/plays-2bbbbbbbbbbbb
check "a gone crate's incremental build" taken incremental/old_name-3cccccccccccc

# Where the crates cannot be listed, none is gone
setup
echo 'not a manifest' >"$WORK/Cargo.toml"
"$WORK/scripts/prune-target.sh" 3 2>/dev/null
check "with no list, a build passed over" taken build/new-name/1111111111111111
check "with no list, a crate it cannot place" kept build/old-name/4444444444444444

exit $fail
