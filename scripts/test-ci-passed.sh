#!/bin/bash
# Tests scripts/ci-passed.sh: a commit counts as passed only if GitHub says a
# pull request's run of that very commit succeeded, with a stand-in for curl:
#
#   scripts/test-ci-passed.sh
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir "$WORK/bin"
export PATH=$WORK/bin:$PATH WORK
# GitHub's answer is $WORK/answer, or none at all without it; what was asked
# is kept
cat >"$WORK/bin/curl" <<'STUB'
#!/bin/bash
printf '%s\n' "$@" >"$WORK/asked"
[ -e "$WORK/answer" ] || exit 22
cat "$WORK/answer"
STUB
chmod +x "$WORK/bin/curl"

fail=0
check() { # what, expected, the answer (none: GitHub does not answer)
    local said
    rm -f "$WORK/answer"
    [ $# -lt 3 ] || printf '%s' "$3" >"$WORK/answer"
    said=$("$ROOT/scripts/ci-passed.sh" abc123)
    [ "$said" = "$2" ] || { echo "$1: said $said, not $2"; fail=1; }
}
check "a run which passed" true '{"workflow_runs": [{"head_sha": "abc123", "conclusion": "success"}]}'
grep -q 'head_sha=abc123&event=pull_request&status=success' "$WORK/asked" ||
    { echo "It did not ask for a pull request's runs of the commit which passed"; fail=1; }
check "no run" false '{"workflow_runs": []}'
check "a run which failed" false '{"workflow_runs": [{"head_sha": "abc123", "conclusion": "failure"}]}'
check "a run of another commit" false '{"workflow_runs": [{"head_sha": "def456", "conclusion": "success"}]}'
check "an error said in JSON" false '{"message": "Not Found"}'
check "an answer which is not JSON" false '<html>'
check "no answer" false
[ "$fail" -eq 0 ] && echo "scripts/ci-passed.sh: all as expected"
exit "$fail"
