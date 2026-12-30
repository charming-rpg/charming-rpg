#!/bin/bash
# Tests scripts/ci-target.sh: where it puts a build, and what it takes away to
# make room, with stand-ins for the memory, df and cargo, in a second:
#
#   scripts/test-ci-target.sh
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/bin" "$WORK/memory"
export CI_TARGET_MEMORY=$WORK/memory CI_TARGET_DISK=$WORK/disk PATH=$WORK/bin:$PATH WORK

# A mount if $WORK/mounted is there; 20 GB, of which other files take
# $WORK/others, the workspace's crates 9 and the rest of the build 4
cat >"$WORK/bin/mountpoint" <<'STUB'
#!/bin/bash
[ -e "$WORK/mounted" ]
STUB
cat >"$WORK/bin/df" <<'STUB'
#!/bin/bash
free=$((20 - $(cat "$WORK/others")))
[ ! -e "$WORK/memory/charming/own" ] || free=$((free - 9))
[ ! -e "$WORK/memory/charming/rest" ] || free=$((free - 4))
[ "$free" -ge 0 ] || free=0
printf 'Avail\n%dM\n' $((free * 1024))
STUB
cat >"$WORK/bin/cargo" <<'STUB'
#!/bin/bash
rm -f "$WORK/memory/charming/own"
STUB
chmod +x "$WORK"/bin/*

fail=0
check() { # what, others in GB, needed in GB, the folder, what is left of a build
    local at left
    rm -rf "$WORK/memory/charming"
    mkdir -p "$WORK/memory/charming"
    touch "$WORK/memory/charming/own" "$WORK/memory/charming/rest"
    echo "$2" >"$WORK/others"
    at=$("$ROOT/scripts/ci-target.sh" charming "$3" 2>/dev/null)
    left=$(find "$WORK/memory/charming" -type f -printf '%f\n' 2>/dev/null | sort | paste -sd' ') || true
    if [ "$at" = "$WORK/$4/charming" ] && [ "$left" = "$5" ]; then echo "ok: $1"; else
        echo "FAIL: $1: in $at, not $WORK/$4/charming, with '$left' left, not '$5'"
        fail=1
    fi
}

check "a runner with no memory set aside builds on its disk" 0 7 disk "own rest"
touch "$WORK/mounted"
check "a build with room for a run is kept whole" 0 7 memory "own rest"
check "without room, the workspace's own crates go" 0 12 memory "rest"
check "and all of it, if that is not enough" 0 18 memory ""
check "with no room even so, the build is on the disk" 15 7 disk ""
if "$ROOT/scripts/ci-target.sh" ../elsewhere 7 >/dev/null 2>&1; then
    echo "FAIL: a name which is a path is taken"
    fail=1
else echo "ok: a name which is a path is refused"; fi
exit $fail
