#!/bin/bash
# Removes the builds a target directory no longer uses, which cargo never
# does: each change to a crate's dependencies, features or compiler builds it
# again beside the last, so a tree's target grew to 370 GB, most of it the
# engine's and the server's test programs, a version for each of hundreds of
# builds (see Building in docs/DEVELOPERS.md).
#
#   scripts/prune-target.sh [DAYS] [TARGET...]
#
# A build of a crate (a folder under build/ or incremental/, of a profile) is
# removed when nothing in it was written in DAYS days (3 by default) and a
# newer build of the same crate was, so it was passed over, or this tree has no
# crate of that name any more, as one renamed or no longer depended on is never
# built again. A crate built once and still used, e.g. a dependency, keeps its
# build however old it is. At worst a build which is still wanted is built
# again. TARGET is the target
# directory, $CARGO_TARGET_DIR or target/ by default. It says how much it freed.
set -euo pipefail

DAYS=${1:-3}
case "$DAYS" in '' | *[!0-9]*) echo "DAYS is a whole number of days" >&2; exit 2 ;; esac
shift || true
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
[ $# -gt 0 ] || set -- "${CARGO_TARGET_DIR:-$ROOT/target}"

# Succeeds if something in the folder was written in the last DAYS days. The
# time as a date, which every find takes
SINCE=$(date -d "-$DAYS days" +%FT%T)
recent() {
    [ -n "$(find "$1" -newermt "$SINCE" -print -quit 2>/dev/null)" ]
}

# The crates this tree has: every package in Cargo.lock, and what the
# workspace's own packages build (their programs and test files), which is what
# incremental/ is named by. A `-` is a `_`, as rustc has it. Without them all,
# none is said to be gone
KNOWN=$(
    set -e
    sed -n 's/^name = "\(.*\)"$/\1/p' "$ROOT/Cargo.lock" | tr - _
    cargo metadata --no-deps --offline --format-version 1 --manifest-path "$ROOT/Cargo.toml" |
        python3 -c 'import json, sys
for p in json.load(sys.stdin)["packages"]:
    for t in p["targets"]:
        print(t["name"].replace("-", "_"))'
) || { echo "cargo does not say which crates this tree has, so none is taken as gone" >&2; KNOWN=; }
declare -A HAS=()
while read -r name; do [ -z "$name" ] || HAS[$name]=1; done <<<"$KNOWN"

# Succeeds if this tree has no crate of the name, a path's last part
gone() {
    local name=${1##*/}
    [ ${#HAS[@]} -gt 0 ] && [ -z "${HAS[${name//-/_}]:-}" ]
}

# Prints, from folders a line each on stdin, those passed over: grouped by
# the crate's name (the folder's name without a trailing -HASH, or its parent
# folder's name in build/CRATE/HASH), those not recent of a group with one
# which is, or of a crate which is gone
passed_over() {
    local dir crate
    declare -A fresh=() old=()
    while read -r dir; do
        case "$dir" in
        */build/*/????????????????) crate=${dir%/*} ;;
        *) crate=${dir%-*} ;;
        esac
        if recent "$dir"; then
            fresh[$crate]=1
        else
            old[$crate]+="$dir"$'\n'
        fi
    done
    for crate in "${!old[@]}"; do
        if [ -n "${fresh[$crate]:-}" ] || gone "$crate"; then printf "%s" "${old[$crate]}"; fi
    done
}

for target in "$@"; do
    target=$(readlink -f -- "$target")
    [ -d "$target" ] || { echo "no target directory at $target" >&2; continue; }
    before=$(du -s --block-size=1M -- "$target" | cut -f1)
    # A profile's builds: build/CRATE/HASH (cargo's newer layout) or
    # build/CRATE-HASH, and incremental/CRATE-HASH, in debug, release, a
    # target's own profiles and a second compiler's directory
    find "$target" -maxdepth 4 -type d \( -name build -o -name incremental \) -print 2>/dev/null |
        while read -r kind; do
            if [ -n "$(find "$kind" -mindepth 2 -maxdepth 2 -type d -name '????????????????' -print -quit)" ]; then
                find "$kind" -mindepth 2 -maxdepth 2 -type d -name '????????????????'
            else
                find "$kind" -mindepth 1 -maxdepth 1 -type d
            fi | passed_over
        done |
        while read -r dir; do
            rm -rf -- "$dir"
        done
    # What tests left in their own temporary folder (CARGO_TARGET_TMPDIR), not
    # written in DAYS days
    if [ -d "$target/tmp" ]; then
        find "$target/tmp" -mindepth 1 -maxdepth 1 -print |
            while read -r left; do
                recent "$left" || rm -rf -- "$left"
            done
    fi
    after=$(du -s --block-size=1M -- "$target" | cut -f1)
    echo "$target: $((before / 1024)) GB, now $((after / 1024)) GB"
done
