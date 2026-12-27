#!/bin/bash
# The Rust tests a push needs, as prek runs it on `git push`: to a branch,
# the groups its change since trunk could have broken, and the smoke set, as
# CI runs every group before it is merged; to trunk, a tag, or where it cannot
# tell, every group.
#
#   scripts/test-push.sh
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
every() {
    echo "every group: $1"
    exec scripts/test.sh all
}
# As prek and pre-commit say where a push goes
to=${PRE_COMMIT_REMOTE_BRANCH:-}
case "$to" in
"") every "it is not said where this is pushed" ;;
refs/heads/trunk | trunk) every "this is pushed to trunk" ;;
refs/heads/*) ;;
*) every "this is pushed to $to, which is not a branch" ;;
esac
# From where the branch left trunk: all it changes, not this push's part alone.
# Without renames, so a file which moved is known by its old name too
from=$(git merge-base origin/trunk HEAD 2>/dev/null) || every "there is no origin/trunk to compare with"
mapfile -d '' -t files < <(git diff --name-only --no-renames -z "$from" HEAD)
[ ${#files[@]} -gt 0 ] || every "the branch changes nothing since trunk"
exec scripts/test.sh changed "${files[@]}"
