#!/bin/bash
# Says "true" if CI has passed a commit on its pull request, with the checks,
# every test and the page tests it needed, else "false", and also where GitHub
# does not say, so the tests are run. A merge moves trunk forward to the pull
# request's own commit, so CI would test the same content on trunk again.
#
#   scripts/ci-passed.sh COMMIT      GITHUB_TOKEN is used if it is set
#
# A release asks for more, with every page test, whatever the change needed:
#
#   scripts/ci-passed.sh --in-full COMMIT
#
# is "true" for a run which passed, on a pull request, by night or by hand, and
# whose step ALL_PAGE_TESTS, by its name in ci.yml, was run and passed. A push
# to trunk is not asked about, as it skips the tests of what passed before.
set -uo pipefail
# GitHub not answering is "false" and not an error, which would fail the run: so
# the last line ends in `|| true`

ALL_PAGE_TESTS="scripts/test-web.sh, every test"
in_full=false
[ "${1:-}" != --in-full ] || { in_full=true; shift; }
commit=${1:?the commit to ask about}
repo=${GITHUB_REPOSITORY:-charming-rpg/charming-rpg}
token=()
[ -n "${GITHUB_TOKEN:-}" ] && token=(-H "Authorization: Bearer $GITHUB_TOKEN")
ask() { curl -sSf --max-time 20 "${token[@]}" "https://api.github.com/repos/$repo/actions/$1"; }

if [ "$in_full" = true ]; then
    runs=$(ask "workflows/ci.yml/runs?head_sha=$commit&status=success" | python3 -Ic '
import json, sys
try:
    for r in json.load(sys.stdin)["workflow_runs"]:
        if r["head_sha"] == sys.argv[1] and r["conclusion"] == "success" and r["event"] != "push":
            print(int(r["id"]))
except (ValueError, KeyError, TypeError):
    pass' "$commit") || true
    for run in $runs; do
        ask "runs/$run/jobs?per_page=100" | python3 -Ic '
import json, sys
try:
    steps = [s for j in json.load(sys.stdin)["jobs"] for s in j["steps"]]
    passed = any(s["name"] == sys.argv[1] and s["conclusion"] == "success" for s in steps)
except (ValueError, KeyError, TypeError):
    passed = False
sys.exit(0 if passed else 1)' "$ALL_PAGE_TESTS" && { echo true; exit; }
    done
    echo false
    exit
fi

ask "workflows/ci.yml/runs?head_sha=$commit&event=pull_request&status=success" |
    python3 -Ic '
import json, sys
try:
    runs = json.load(sys.stdin)["workflow_runs"]
    passed = any(r["head_sha"] == sys.argv[1] and r["conclusion"] == "success" for r in runs)
except (ValueError, KeyError, TypeError):
    passed = False
print("true" if passed else "false")' "$commit" || true
