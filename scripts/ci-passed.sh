#!/bin/bash
# Says "true" if CI has passed a commit on its pull request, with the checks,
# every test and the page tests it needed, else "false", and also where GitHub
# does not say, so the tests are run. A merge moves trunk forward to the pull
# request's own commit, so CI would test the same content on trunk again.
#
#   scripts/ci-passed.sh COMMIT      GITHUB_TOKEN is used if it is set
set -uo pipefail
# GitHub not answering is "false" and not an error, which would fail the run: so
# the last line ends in `|| true`

commit=${1:?the commit to ask about}
repo=${GITHUB_REPOSITORY:-charming-rpg/charming-rpg}
token=()
[ -n "${GITHUB_TOKEN:-}" ] && token=(-H "Authorization: Bearer $GITHUB_TOKEN")
curl -sSf --max-time 20 "${token[@]}" \
    "https://api.github.com/repos/$repo/actions/workflows/ci.yml/runs?head_sha=$commit&event=pull_request&status=success" |
    python3 -Ic '
import json, sys
try:
    runs = json.load(sys.stdin)["workflow_runs"]
    passed = any(r["head_sha"] == sys.argv[1] and r["conclusion"] == "success" for r in runs)
except (ValueError, KeyError, TypeError):
    passed = False
print("true" if passed else "false")' "$commit" || true
