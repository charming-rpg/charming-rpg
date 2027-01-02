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
# is kept. A run's jobs are $WORK/jobs-ID
cat >"$WORK/bin/curl" <<'STUB'
#!/bin/bash
printf '%s\n' "$@" >"$WORK/asked"
if [[ "${!#}" =~ /runs/([0-9]+)/jobs ]]; then cat "$WORK/jobs-${BASH_REMATCH[1]}"; exit; fi
[ -e "$WORK/answer" ] || exit 22
cat "$WORK/answer"
STUB
chmod +x "$WORK/bin/curl"

fail=0
MODE=()
check() { # what, expected, the answer (none: GitHub does not answer)
    local said
    rm -f "$WORK/answer"
    [ $# -lt 3 ] || printf '%s' "$3" >"$WORK/answer"
    said=$("$ROOT/scripts/ci-passed.sh" "${MODE[@]}" abc123)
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

# In full, for a release: a run but a push's, whose every page test was run
step=$(sed -n 's/^ALL_PAGE_TESTS="\(.*\)"$/\1/p' "$ROOT/scripts/ci-passed.sh")
grep -qxF "      - name: $step" "$ROOT/.github/workflows/ci.yml" ||
    { echo "ci.yml has no step \"$step\", which a release looks for"; fail=1; }
echo "{\"jobs\": [{\"steps\": []}, {\"steps\": [{\"name\": \"$step\", \"conclusion\": \"success\"}]}]}" >"$WORK/jobs-1"
echo "{\"jobs\": [{\"steps\": [{\"name\": \"$step\", \"conclusion\": \"skipped\"}]}]}" >"$WORK/jobs-2"
run() { # its number, its event, and how it ended
    echo "{\"id\": $1, \"event\": \"$2\", \"head_sha\": \"abc123\", \"conclusion\": \"${3:-success}\"}"
}
MODE=(--in-full)
check "in full, every page test on a pull request" true "{\"workflow_runs\": [$(run 1 pull_request)]}"
check "in full, every page test by hand" true "{\"workflow_runs\": [$(run 1 workflow_dispatch)]}"
check "in full, only some page tests" false "{\"workflow_runs\": [$(run 2 pull_request)]}"
check "in full, some, and then all by night" true "{\"workflow_runs\": [$(run 2 pull_request), $(run 1 schedule)]}"
check "in full, a push" false "{\"workflow_runs\": [$(run 1 push)]}"
check "in full, a run which failed" false "{\"workflow_runs\": [$(run 1 schedule failure)]}"
check "in full, a run whose jobs are not said" false "{\"workflow_runs\": [$(run 3 schedule)]}" 2>/dev/null
check "in full, no run" false '{"workflow_runs": []}'
check "in full, no answer" false
[ "$fail" -eq 0 ] && echo "scripts/ci-passed.sh: all as expected"
exit "$fail"
