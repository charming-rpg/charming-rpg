#!/bin/bash
# Tests what a change is given to run: the page's tests by
# scripts/page-tests.sh, and the Rust tests of a push by scripts/test-push.sh,
# in a throwaway repository with a stand-in for scripts/test.sh. In a second:
#
#   scripts/test-picks.sh
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE PRE_COMMIT_REMOTE_BRANCH

fail=0
is() { # what, what it should be, what it is
    if [ "$2" = "$3" ]; then echo "ok: $1"; else
        echo "FAIL: $1: \"$3\", not \"$2\""
        fail=1
    fi
}
page() { # what it should be, then the files
    local want=$1
    shift
    is "page tests for ${*:-no file}" "$want" "$("$ROOT/scripts/page-tests.sh" "$@")"
}
quick="tests/gm-asks.spec.js tests/play.spec.js tests/safety.spec.js tests/turn-still.spec.js"

page none .github/ISSUE_TEMPLATE/bug.yml .github/pull_request_template.md
page none scripts/prune-target.sh BACKLOG.md docs/DEVELOPERS.md
page none crates/charming-rpg-engine/tests/maps.rs
page none web-tests/tests/no-such-test.spec.js
page "$quick" web-tests/tests/play.spec.js
page "tests/chances.spec.js $quick" web-tests/tests/chances.spec.js crates/charming-rpg-dsl/tests/load.rs
page all web-tests/tests/chances.spec.js crates/charming-rpg-server/web/play.js
page all
for file in crates/charming-rpg-server/web/play.js crates/charming-rpg-engine/src/lib.rs \
    crates/charming-rpg-engine/src/tests/a.rs \
    crates/charming-rpg-dsl/tests/prose_cases.json crates/charming-rpg-server/help/gm.md \
    content/systems/pipsqueak/pipsqueak.charmrpg web-tests/content/systems/duel.charmrpg \
    web-tests/tests/helpers.js web-tests/playwright.config.js web-tests/package-lock.json \
    docs/page/playing.md docs/GLOSSARY.md PAGE.md Dockerfile docker-compose.yml deploy/dex/login.html \
    scripts/test-web.sh scripts/setup.sh scripts/page-tests.sh .github/workflows/ci.yml Cargo.lock \
    scripts/a-new-one.sh; do
    page all "$file"
done
mapfile -t many < <(cd "$ROOT" && git ls-files 'web-tests/tests/*.spec.js' | head -21)
is "page tests for 21 test files" all "$("$ROOT/scripts/page-tests.sh" "${many[@]}")"
# Its quick tests are there, or Playwright would run none in silence
for spec in $quick; do is "$spec is there" yes "$([ -e "$ROOT/web-tests/$spec" ] && echo yes)"; done

# A push, from a branch two commits past trunk, one of which moves a file
mkdir -p "$WORK/repo/scripts"
cp "$ROOT/scripts/test-push.sh" "$WORK/repo/scripts/"
cd "$WORK/repo"
echo '#!/bin/bash
echo "$*"' >scripts/test.sh
chmod +x scripts/test.sh
git init -q .
git config user.email test@example.org
git config user.name test
echo one >one
echo two >two
git add -A
git commit -qm first
push() { # where to, what it should run
    is "a push to ${1:-nowhere said}" "$2" "$(PRE_COMMIT_REMOTE_BRANCH=$1 scripts/test-push.sh | tail -1)"
}
push refs/heads/mine all
git update-ref refs/remotes/origin/trunk HEAD
push refs/heads/mine all
echo more >>one
git commit -qam second
git mv two three
git commit -qm third
push refs/heads/mine "changed one three two"
push refs/heads/trunk all
push refs/tags/v1 all
push "" all

exit $fail
