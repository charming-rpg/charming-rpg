#!/bin/bash
# The Rust tests a push needs, as prek runs it on `git push`: to a branch,
# none, as CI runs every group on its pull request before it is merged; to
# trunk, a tag, or where it cannot tell, every group.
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
refs/heads/*) echo "none: CI runs every group on the pull request" ;;
*) every "this is pushed to $to, which is not a branch" ;;
esac
