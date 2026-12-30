#!/bin/bash
# Says where a CI job keeps its build between runs: in the runner's memory, so
# its disk is not written to, or on its disk when it has no room there. It
# prints the target directory, for CARGO_TARGET_DIR:
#
#   scripts/ci-target.sh NAME GB
#
# NAME is the build's folder, and GB what a run may add to it. The memory is
# ~/target-memory, a tmpfs of a fixed size which deploy/runner/make-runner.sh
# makes; without one, the build is in ~/target. A build there which leaves
# less than GB free loses this workspace's own crates, which are most of it,
# and then, if that is not enough, all of it: a run which filled the tmpfs
# would fail. CI_TARGET_MEMORY and CI_TARGET_DISK name other folders.
set -euo pipefail

if [ $# -ne 2 ] || [[ ! $1 =~ ^[a-z0-9-]+$ ]] || [[ ! $2 =~ ^[0-9]+$ ]]; then
    echo "Usage: scripts/ci-target.sh NAME GB" >&2
    exit 2
fi
NAME=$1
NEED=$2
MEMORY=${CI_TARGET_MEMORY:-$HOME/target-memory}
DISK=${CI_TARGET_DISK:-$HOME/target}
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)

# Whether the memory has room for a run, in whole megabytes
room() { [ "$(df --output=avail -BM "$MEMORY" | tail -1 | tr -dc 0-9)" -ge $((NEED * 1024)) ]; }

if ! mountpoint -q "$MEMORY"; then
    echo "This runner has no $MEMORY: the build is on its disk." >&2
    echo "$DISK/$NAME"
    exit 0
fi
if ! room && [ -d "$MEMORY/$NAME" ]; then
    echo "Less than $NEED GB is free in $MEMORY: the workspace's own crates are built again." >&2
    cargo clean -q --workspace --manifest-path "$ROOT/Cargo.toml" --target-dir "$MEMORY/$NAME" >&2 || true
    if ! room; then
        echo "That was not enough: everything is built again." >&2
        rm -rf -- "${MEMORY:?}/$NAME"
    fi
fi
if ! room; then
    echo "$MEMORY has less than $NEED GB free with no build in it: the build is on the disk." >&2
    echo "$DISK/$NAME"
    exit 0
fi
echo "$MEMORY/$NAME"
