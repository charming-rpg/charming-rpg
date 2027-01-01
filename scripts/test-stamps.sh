#!/bin/bash
# Tests the stamps of scripts/test.sh (see Stamps in it, and Tests by group in
# docs/DEVELOPERS.md): a group which passed is skipped on the same content, and
# runs again when something it reads changes. It works in a throwaway
# repository, with stand-ins for cargo, rustc and docker, so it takes seconds.
# It also tests that the throwaway PostgreSQL leaves nothing behind:
#
#   scripts/test-stamps.sh
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export CARGO_FAILS="$WORK/cargo-fails"

mkdir -p "$WORK/bin" "$WORK/repo/scripts" "$WORK/repo/crates/charming-rpg-dsl/tests" "$WORK/repo/docs" \
    "$WORK/repo/crates/charming-rpg-cli/src" "$WORK/repo/web-tests/tests" "$WORK/repo/web-tests/content"
# cargo says what it was asked to do, and a build says it built a test
# program, which fails if told to; rustc and docker do not matter
cat >"$WORK/bin/cargo" <<'STUB'
#!/bin/bash
[ "${1:-}" = "-V" ] && { echo "cargo stub"; exit 0; }
echo "cargo ran: $*" >>"$CARGO_RAN"
case " $* " in
*" --no-run "*)
    printf '{"reason":"compiler-artifact","executable":"%s","profile":{"test":true},"manifest_path":"%s"}\n' \
        "$(dirname "$0")/test-program" "$PWD/crates/charming-rpg-dsl/Cargo.toml"
    ;;
esac
STUB
cat >"$WORK/bin/test-program" <<'STUB'
#!/bin/bash
[ ! -e "$CARGO_FAILS" ]
STUB
echo '#!/bin/bash
echo "rustc stub"' >"$WORK/bin/rustc"
echo '#!/bin/bash
exit 1' >"$WORK/bin/docker"
chmod +x "$WORK/bin/"*
export CARGO_RAN="$WORK/ran"
export PATH="$WORK/bin:$PATH"
unset CHARMING_TEST_FORCE CHARMING_TEST_DATABASE_URL GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE

cp "$ROOT/scripts/test.sh" "$ROOT/scripts/test-programs.py" "$WORK/repo/scripts/"
cd "$WORK/repo"
git init -q .
git config user.email test@example.org
git config user.name test
echo 'fn main() {}' >crates/charming-rpg-dsl/tests/load.rs
echo '# a' >BACKLOG.md
echo '# b' >DSL.md
echo '# c' >docs/SCENARIO_DESIGN.md
echo 'fn main() {}' >crates/charming-rpg-cli/src/main.rs
echo 'test' >web-tests/tests/page.spec.js
echo 'system' >web-tests/content/system.charmrpg
printf '.art/\n*.wasm\ntarget/\n' >.gitignore
git add -A
git commit -qm first

fail=0
check() { # what, 0 if every group is skipped or 1 if one runs, then test.sh's arguments
    local what=$1 want=$2
    shift 2
    : >"$CARGO_RAN"
    local out
    out=$(scripts/test.sh "$@" 2>&1) || true
    local got
    got=$(wc -l <"$CARGO_RAN")
    [ "$got" -eq 0 ] || got=1
    if [ "$got" -ne "$want" ]; then
        echo "FAIL: $what: cargo $([ "$want" = 1 ] && echo did not run || echo ran)"
        echo "$out"
        fail=1
    else
        echo "ok: $what"
    fi
}

check "the first run runs" 1 smoke
check "the second run on the same tree skips" 0 smoke
out=$(scripts/test.sh smoke 2>&1)
case "$out" in *"skipped smoke"*) ;; *) echo "FAIL: skipping is not said"; fail=1 ;; esac
CHARMING_TEST_FORCE=1 check "CHARMING_TEST_FORCE=1 runs again" 1 smoke
echo more >>BACKLOG.md
git add BACKLOG.md
check "a Markdown file nothing reads keeps the stamp" 0 smoke
mkdir -p .github/workflows
echo "name: CI" >.github/workflows/ci.yml
git add .github
check "CI's own workflow keeps the stamp" 0 smoke
echo more >>DSL.md
git add DSL.md
check "DSL.md, which the server includes, does not" 1 smoke
echo 'fn main() { }' >crates/charming-rpg-dsl/tests/load.rs
check "a change not in the index runs, and is not stamped" 1 smoke
check "and runs again" 1 smoke
git add -A
check "the same, in the index, runs" 1 smoke
check "and then skips" 0 smoke
echo x >crates/new.rs
check "an untracked file under crates/ stops skipping" 1 smoke
check "and does not stamp" 1 smoke
rm crates/new.rs
check "without it, it skips again" 0 smoke
touch notes.txt
check "an untracked file elsewhere does not matter" 0 smoke
touch "$CARGO_FAILS"
echo 'fn main() { 1; }' >crates/charming-rpg-dsl/tests/load.rs
git add -A
check "a failing group runs" 1 smoke
if scripts/test.sh smoke >/dev/null 2>&1; then
    echo "FAIL: a failing test program does not fail the run"
    fail=1
else
    echo "ok: a failing test program fails the run"
fi
check "and is not stamped" 1 smoke
rm "$CARGO_FAILS"
check "a pass stamps again" 1 smoke
check "and skips" 0 smoke
check "another group runs" 1 dsl
check "and skips" 0 dsl
mkdir -p content/.art crates/web
echo pic >content/.art/stone.png
check "an ignored picture's source does not matter" 0 dsl
echo module >crates/web/maps.wasm
check "an ignored module does not matter to a group which does not build the server" 0 dsl
check "the server's group runs with it" 1 server
check "and skips" 0 server
echo changed >crates/web/maps.wasm
check "the server's group runs when it changes" 1 server
rm crates/web/maps.wasm
check "and without it, the server's earlier pass is not the same either" 1 server
check "dsl still skips" 0 dsl

# Each group by what it reads: a change another group alone reads keeps its stamp
check "cli runs" 1 cli
check "and skips" 0 cli
echo 'fn main() { }' >crates/charming-rpg-cli/src/main.rs
git add -A
check "a change to the CLI keeps the stamp of dsl, which does not build it" 0 dsl
check "but runs cli" 1 cli
echo 'changed' >web-tests/tests/page.spec.js
git add -A
check "a page test keeps the stamp of dsl" 0 dsl
check "but runs cli, whose tests set up the stack" 1 cli
echo 'changed' >web-tests/content/system.charmrpg
git add -A
check "the page tests' content, which every group reads, runs dsl" 1 dsl
echo 'changed' >>Dockerfile
git add -A
check "the Dockerfile keeps the stamp of dsl" 0 dsl
echo '# d' >docs/GLOSSARY.md
git add -A
check "docs/GLOSSARY.md, which the server includes, runs dsl's" 1 dsl

# Not stamps, but test.sh all the same: a group it does not know is told
# with the ones it does
out=$(scripts/test.sh no-such-group 2>&1) || true
case "$out" in
*"use one of smoke dsl engine"*) echo "ok: an unknown group is told with the groups" ;;
*) echo "FAIL: an unknown group is not told with the groups: $out"; fail=1 ;;
esac

# Nor this: the throwaway PostgreSQL leaves nothing behind. The stand-in keeps
# a volume for each container, as the image asks for one, and as Docker does
# drops it with the container only when told to (`rm -v`)
export DOCKER_HAS="$WORK/docker-has"
mkdir -p "$DOCKER_HAS"
cat >"$WORK/bin/docker" <<'STUB'
#!/bin/bash
name="${*: -1}"
case "$1" in
run)
    name=$(sed 's/.*--name \([^ ]*\).*/\1/' <<<"$*")
    touch "$DOCKER_HAS/container-$name" "$DOCKER_HAS/volume-$name" "$DOCKER_HAS/../docker-ran"
    ;;
port) echo "127.0.0.1:5432" ;;
rm)
    rm -f "$DOCKER_HAS/container-$name"
    case " $* " in *" -v "*) rm -f "$DOCKER_HAS/volume-$name" ;; esac
    ;;
esac
STUB
leaves_nothing() { # what
    local left
    left=$(ls "$DOCKER_HAS")
    if [ ! -e "$WORK/docker-ran" ]; then
        echo "FAIL: $1: PostgreSQL was not started"
        fail=1
    elif [ -n "$left" ]; then
        echo "FAIL: $1 leaves in Docker: $left"
        fail=1
    else
        echo "ok: $1 leaves nothing in Docker"
    fi
    rm -f "$DOCKER_HAS"/* "$WORK/docker-ran"
}
CHARMING_TEST_FORCE=1 scripts/test.sh storage >/dev/null 2>&1 || true
leaves_nothing "a run with PostgreSQL"
# Stopped part way: cargo stops the script which ran it, by its process group
cat >"$WORK/bin/cargo" <<'STUB'
#!/bin/bash
[ "${1:-}" = "-V" ] && { echo "cargo stub"; exit 0; }
kill -TERM 0
STUB
CHARMING_TEST_FORCE=1 setsid --wait scripts/test.sh storage >/dev/null 2>&1 || true
leaves_nothing "a run stopped part way"

[ $fail -eq 0 ] && echo "The stamps work."
exit $fail
