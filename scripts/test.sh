#!/bin/bash
# Its lists, of groups, crates and test files, are words split on purpose
# shellcheck disable=SC2005,SC2046,SC2086,SC2116,SC2206
# Runs the Rust tests by group, so a change can run what it could have broken
# and a small smoke set, and the whole suite runs once before pushing (see
# "Before every commit" in AGENTS.md). Used by the hooks in
# .pre-commit-config.yaml, and fine to run by hand:
#
#   scripts/test.sh smoke              a test file for each layer, in seconds
#   scripts/test.sh engine-maps cli    one or more groups
#   scripts/test.sh changed FILE...    the groups those changed files need
#   scripts/test.sh select FILE...     says which groups `changed` would run
#   scripts/test.sh all                every group: what `cargo test` runs
#   scripts/test.sh --list             each group and its test files, and
#                                      a check that each file is in one group
#
# A group which passes on a clean tree is remembered (see Stamps below), and
# not run again on the same content, e.g. by a push after a merge which was
# tested; CHARMING_TEST_FORCE=1 runs everything.
#
# The groups, by test file (crates/*/tests/*.rs) and each crate's own tests:
#
#   dsl      charming-rpg-dsl
#   engine   charming-rpg-engine's own tests, and its test files in no list below
#   engine-rolls       rolls, dice, modifiers, outcomes, Explain
#   engine-turns       turns, time, the GM's commands, asks, undo, seats
#   engine-maps        maps, zones, sight, paths, visibility
#   engine-statuses    statuses, abilities, grants, equipment, status instances
#   engine-characters  making characters, sheets, advancement, forms
#   content  the engine's tests of the game systems in content/
#   storage  charming-rpg-storage, but for the layout test, with the users' store
#            in a throwaway PostgreSQL when Docker runs
#   layout   charming-rpg-storage's layout test, which plays all the content
#   server   charming-rpg-server, with the users' sign-in in PostgreSQL too
#   cli      charming-rpg-cli
#   wasm     charming-rpg-wasm
#   smoke    a fast test file from each, listed below
#
# A test file named in no list is in its crate's first group (engine, dsl,
# storage, server, cli), so a new one is never left out; `--list` checks that
# each file is in exactly one group.
#
# `changed` follows the dependencies, charming-rpg-dsl <- charming-rpg-engine <-
# charming-rpg-storage <- charming-rpg-server <- charming-rpg-cli, and charming-rpg-wasm <-
# charming-rpg-server (a test dependency): a change to a crate runs its groups and
# those of the crates which depend on it; a change to one test file runs its
# group alone.
set -uo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 1

# The engine's tests by area. Each file is in one list; a file in none is in
# `engine`, with the crate's own tests.
ENGINE_ROLLS="chances dice random_tables own_dice seat_dice log_rolls roll_settled rolled_values outcomes modifiers action_modifiers after_roll explain parts scaled skills points reaction_inputs"
ENGINE_TURNS="turns time acts ready sustain commanded commands undo triggers hands asks secret_asks edits seats play endings chapters"
ENGINE_MAPS="maps zones sight visibility secrets barriers placing routes route_function away previews walk free_move down speed sites"
ENGINE_STATUSES="statuses abilities grants immunity status_instances layers equipment slot_pools origins learning held_in_place carried_status"
ENGINE_CHARACTERS="advancement classless_levels rolled_in_order character_edits choices companions draft_sheets design_preview forms sheets offering rolled_choice option_cards assets inputs same_choice prepared"
# The engine's tests which play a game system from content/
CONTENT="bunny_trouble dicey kinetic_campus pipsqueak pipsqueak_bell pipsqueak_cat pipsqueak_core pipsqueak_creation pipsqueak_moving pipsqueak_world vigil"
ENGINE_LISTED="$ENGINE_ROLLS $ENGINE_TURNS $ENGINE_MAPS $ENGINE_STATUSES $ENGINE_CHARACTERS $CONTENT"
# charming-rpg-storage's test which plays all the content, alone as it takes most of the crate's time
LAYOUT="layout"
# A fast test file of each layer, as crate:file
SMOKE="charming-rpg-dsl:load charming-rpg-engine:walkthrough charming-rpg-engine:statuses
charming-rpg-engine:turns charming-rpg-engine:maps charming-rpg-engine:zones
charming-rpg-engine:kept charming-rpg-engine:create charming-rpg-server:api
charming-rpg-storage:round_trip charming-rpg-cli:transcript"

# The groups, in the order they run
ENGINE_GROUPS="engine engine-rolls engine-turns engine-maps engine-statuses engine-characters content"
RUN_GROUPS="dsl $ENGINE_GROUPS storage layout server cli wasm"
# Not GROUPS, which bash keeps as the user's own groups and will not let be set
ALL_GROUPS="smoke $RUN_GROUPS"

# The crates, as dependencies run
CRATES="charming-rpg-dsl charming-rpg-engine charming-rpg-storage charming-rpg-wasm charming-rpg-server charming-rpg-cli"

# The groups of each crate, in the order they run
groups_of_crate() {
    case "$1" in
    charming-rpg-dsl) echo "dsl" ;;
    charming-rpg-engine) echo "$ENGINE_GROUPS" ;;
    charming-rpg-storage) echo "storage layout" ;;
    charming-rpg-server) echo "server" ;;
    charming-rpg-cli) echo "cli" ;;
    charming-rpg-wasm) echo "wasm" ;;
    esac
}

# The crates which depend on a crate, as Cargo.toml says (dev-dependencies
# included: charming-rpg-server's tests use charming-rpg-wasm, and the CLI's, the server)
dependents_of() {
    case "$1" in
    charming-rpg-dsl) echo "charming-rpg-engine charming-rpg-storage charming-rpg-server charming-rpg-cli charming-rpg-wasm" ;;
    charming-rpg-engine) echo "charming-rpg-storage charming-rpg-server charming-rpg-cli charming-rpg-wasm" ;;
    charming-rpg-storage) echo "charming-rpg-server charming-rpg-cli" ;;
    charming-rpg-wasm) echo "charming-rpg-server charming-rpg-cli" ;;
    charming-rpg-server) echo "charming-rpg-cli" ;;
    esac
}

# The test files of a crate, by name, in order
files_of() {
    local dir="crates/$1/tests"
    [ -d "$dir" ] || return 0
    for f in "$dir"/*.rs; do
        [ -e "$f" ] && basename "$f" .rs
    done
}

listed() {
    case " $2 " in *" $1 "*) return 0 ;; esac
    return 1
}

# The engine's test files in no list
engine_files() {
    for f in $(files_of charming-rpg-engine); do
        listed "$f" "$ENGINE_LISTED" || echo "$f"
    done
}

# The storage's test files but for layout's
storage_files() {
    for f in $(files_of charming-rpg-storage); do
        listed "$f" "$LAYOUT" || echo "$f"
    done
}

# `--test` for each file named
as_tests() {
    for f in "$@"; do
        printf -- '--test %s ' "$f"
    done
}

# Where the test programs' output, and how long each took, are kept: beside
# the build, as a target directory belongs to one tree
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}
LOGS="$TARGET/test-logs"
TIMES="$TARGET/test-times"

# Runs one test program, as cargo test would, in its package's directory,
# keeping its output in a file, and says how it went, and how long it took in
# milliseconds, on a line of RESULTS
run_program() { # package program name
    local start=${EPOCHREALTIME/./} rc took
    (cd "$1" && CARGO_MANIFEST_DIR="$1" CARGO_PKG_NAME=$(basename "$1") "$2" -q) >"$LOGS/$3.log" 2>&1
    rc=$?
    took=$(((${EPOCHREALTIME/./} - start) / 1000))
    printf '%s %s %s %s\n' "$rc" "$took" "$2" "$3" >>"$RESULTS"
    if [ $rc -eq 0 ]; then
        printf '  ok     %4d.%ds  %s\n' $((took / 1000)) $((took % 1000 / 100)) "$3"
    else
        printf '  FAILED %4d.%ds  %s\n' $((took / 1000)) $((took % 1000 / 100)) "$3"
    fi
}
export -f run_program

# Runs a command with CHARMING_TEST_DATABASE_URL naming a database, so the
# users' store keeps its promises in PostgreSQL as in memory: a throwaway
# one, in Docker, unless one is named already. Without Docker, it says so.
with_postgres() {
    if [ -n "${CHARMING_TEST_DATABASE_URL:-}" ]; then
        "$@"
        return
    fi
    if ! docker info >/dev/null 2>&1; then
        echo "Docker is not running, so the users' store is not tested in PostgreSQL" >&2
        "$@"
        return
    fi
    local name="charming-test-postgres-$$" port status
    # Thrown away after, so it need not wait for the disc.
    if ! docker run -d --rm --name "$name" -p 127.0.0.1::5432 \
        -e POSTGRES_PASSWORD=test postgres:16 -c fsync=off -c synchronous_commit=off >/dev/null; then
        echo "PostgreSQL did not start, so the users' store is not tested in it" >&2
        "$@"
        return
    fi
    # With its volume (-v), which would else be left behind, 50 MB a run
    trap 'docker rm -f -v "$name" >/dev/null 2>&1' EXIT
    port=$(docker port "$name" 5432/tcp | head -n 1 | sed 's/.*://')
    for _ in $(seq 60); do
        docker exec "$name" pg_isready -q -U postgres -h 127.0.0.1 && break
        sleep 0.5
    done
    CHARMING_TEST_DATABASE_URL="postgres://postgres:test@127.0.0.1:$port/postgres" "$@"
    status=$?
    docker rm -f -v "$name" >/dev/null 2>&1
    trap - EXIT
    return $status
}

# Stamps. A group which passes is remembered, by a hash of what its tests can
# read, so the same content is not tested twice: a merge tested in one tree,
# and pushed from another, a commit after `all` passed, or a push whose
# changes a group cannot read. The key is the tracked files as the index has
# them (`git ls-files -s`), but for the Markdown the build and the tests do
# not read (only DSL.md, ENGINE.md, PAGE.md, SERVER.md and their sub-pages
# in docs/dsl/, docs/engine/, docs/page/ and docs/server/, docs/SCENARIO_DESIGN.md,
# docs/COOKBOOK.md and docs/GLOSSARY.md, which the server includes, and what is under crates/,
# content/ and web-tests/; .github/workflows/ci.yml's paths list the same,
# so CI skips a change to the rest), and but for what the group's tests
# cannot read (see unread_of: the crates it does not build, and but for the
# CLI's, the stack's files and the page's tests), with the compiler's and
# cargo's versions, the machine, the group, its test files, and whether the
# users' store was tested in PostgreSQL. The files ignored in crates/, but for
# pictures' sources in `.art/`, count only for the groups whose tests build
# the server, which takes in the page's .wasm modules if they are there
# (`server`, `cli`, and `smoke`, which has a test of each): so a group of the
# engine passed in a tree which built the modules is skipped in a worktree
# which has not, as for a push.
# Nothing is stamped or skipped unless the working tree is the index, with no
# new file where the tests could read it, so what a hook tests, and what is
# hashed, are the same files. Stamps are kept beside the repository's objects,
# shared by its worktrees, and those older than 14 days are removed.
STAMPS=""
TREE_KEY=""
TREE_LIST=""
MODULES_KEY=""
stamp_dir() {
    local common
    common=$(git rev-parse --git-common-dir 2>/dev/null) || return 1
    case "$common" in /*) ;; *) common="$ROOT/$common" ;; esac
    STAMPS="$common/charming-test-stamps"
}

# Reads a list of paths: those the tests can read. CI's own files are not
reads_filter() {
    awk -F'\t' '{
        p = $NF
        if (p ~ /^\.github\//) next
        if (p ~ /\.md$/ && p !~ /^(crates|content|web-tests)\// &&
            p !~ /^(DSL|ENGINE|PAGE|SERVER)\.md$/ && p !~ /^docs\/(dsl|engine|page|server)\// &&
            p != "docs/SCENARIO_DESIGN.md" && p != "docs/COOKBOOK.md" &&
            p != "docs/GLOSSARY.md") next
        print
    }'
}

# Succeeds if the tree is clean for what the tests read
tree_clean() {
    [ -z "$(git diff --name-only 2>/dev/null | reads_filter)" ] || return 1
    [ -z "$(git ls-files -o --exclude-standard -- crates content scripts web-tests \
        Cargo.toml Cargo.lock deny.toml 2>/dev/null)" ] || return 1
}

# The compiler, cargo and the machine, which a pass depends on too
versions() {
    rustc -V
    cargo -V
    uname -sm
}

# The hash of the content, on stdout
tree_hash() {
    {
        git ls-files -s | reads_filter
        versions
    } | sha256sum | cut -d' ' -f1
}

# What a group's tests cannot read, as path prefixes, a line each: the crates
# it does not build (see dependents_of), and but for the CLI's, whose tests
# set up the stack, the stack's files, the scripts and the page's tests. The
# CLI's and smoke, which has a test of it, read everything
unread_of() {
    local keep c
    case "$1" in
    dsl) keep="charming-rpg-dsl" ;;
    engine | engine-* | content) keep="charming-rpg-dsl charming-rpg-engine" ;;
    storage | layout) keep="charming-rpg-dsl charming-rpg-engine charming-rpg-storage" ;;
    wasm) keep="charming-rpg-dsl charming-rpg-engine charming-rpg-wasm" ;;
    server) keep="charming-rpg-dsl charming-rpg-engine charming-rpg-storage charming-rpg-wasm charming-rpg-server" ;;
    *) return 0 ;;
    esac
    for c in $CRATES; do
        listed "$c" "$keep" || echo "crates/$c/"
    done
    printf '%s\n' deploy/ web-tests/ scripts/ Dockerfile docker-compose .dockerignore .pre-commit-config.yaml
}

# The hash of what a group's tests can read, on stdout: TREE_LIST, but for
# what unread_of names. The test scripts, and the content of the page's tests,
# are read by every group
group_hash() {
    {
        printf '%s\n' "$TREE_LIST" | awk -F'\t' -v unread="$(unread_of "$1")" '
            BEGIN { n = split(unread, u, "\n") }
            {
                p = $NF
                if (p ~ /^web-tests\/content\// || p == "scripts/test.sh" || p == "scripts/test-programs.py") { print; next }
                for (i = 1; i <= n; i++) if (u[i] != "" && index(p, u[i]) == 1) next
                print
            }'
        versions
    } | sha256sum | cut -d' ' -f1
}

# The hash of the files ignored in crates/ which a build takes in, on stdout
modules_hash() {
    git ls-files -o -i --exclude-standard -- crates 2>/dev/null | grep -v '/\.art/' |
        while read -r f; do echo "ignored $f $(git hash-object -- "$f")"; done |
        sha256sum | cut -d' ' -f1
}

# Whether the users' store would be tested in PostgreSQL: pg, or none
pg_expected() {
    if [ -n "${CHARMING_TEST_DATABASE_URL:-}" ]; then echo pg
    elif docker info >/dev/null 2>&1; then echo pg
    else echo none; fi
}

# The stamp's file for a group; $2 is `pg` or `none`
stamp_file() {
    local pg=none modules=""
    case "$1" in storage | server) pg=$2 ;; esac
    case "$1" in server | cli | smoke) modules=$MODULES_KEY ;; esac
    printf '%s\n' "$1" "$pg" "$(group_hash "$1")" "$modules" "$(placements | awk -v g="$1" '$3 == g')" "$SMOKE" |
        sha256sum | cut -c1-40
}

# Starts stamping, if the tree allows it
stamps_begin() {
    TREE_KEY=""
    [ -z "${CHARMING_TEST_FORCE:-}" ] || return 0
    stamp_dir || return 0
    tree_clean || { echo "The tree has changes the tests read which are not in the index, so passes are not remembered" >&2; return 0; }
    TREE_KEY=$(tree_hash)
    TREE_LIST=$(git ls-files -s | reads_filter)
    MODULES_KEY=$(modules_hash)
    mkdir -p "$STAMPS"
    find "$STAMPS" -type f -mtime +14 -delete 2>/dev/null || true
}

stamped() { # group pg
    [ -n "$TREE_KEY" ] && [ -e "$STAMPS/$(stamp_file "$1" "$2")" ]
}

stamp() { # group pg: after a pass, if the content is still what was tested
    [ -n "$TREE_KEY" ] || return 0
    tree_clean && [ "$(tree_hash)" = "$TREE_KEY" ] && [ "$(modules_hash)" = "$MODULES_KEY" ] || return 0
    date -u +%FT%TZ >"$STAMPS/$(stamp_file "$1" "$2")"
}

# The arguments cargo test builds a group with, a line for each build: the
# smoke set a line for each of its files, as they are in several crates
group_args() {
    case "$1" in
    smoke)
        local entry
        for entry in $SMOKE; do
            echo "-p ${entry%%:*} --test ${entry#*:}"
        done
        ;;
    dsl) echo "-p charming-rpg-dsl" ;;
    engine) echo "-p charming-rpg-engine --lib $(as_tests $(engine_files))" ;;
    engine-rolls) echo "-p charming-rpg-engine $(as_tests $ENGINE_ROLLS)" ;;
    engine-turns) echo "-p charming-rpg-engine $(as_tests $ENGINE_TURNS)" ;;
    engine-maps) echo "-p charming-rpg-engine $(as_tests $ENGINE_MAPS)" ;;
    engine-statuses) echo "-p charming-rpg-engine $(as_tests $ENGINE_STATUSES)" ;;
    engine-characters) echo "-p charming-rpg-engine $(as_tests $ENGINE_CHARACTERS)" ;;
    content) echo "-p charming-rpg-engine $(as_tests $CONTENT)" ;;
    storage) echo "-p charming-rpg-storage --lib $(as_tests $(storage_files))" ;;
    layout) echo "-p charming-rpg-storage --test layout" ;;
    server) echo "-p charming-rpg-server" ;;
    cli) echo "-p charming-rpg-cli" ;;
    wasm) echo "-p charming-rpg-wasm" ;;
    *) return 2 ;;
    esac
}

# The crates whose doc tests a group runs: those it tests whole which have a
# library (charming-rpg-cli has none, and `cargo test --doc` asked for it alone
# fails, as `cargo test -p charming-rpg-cli` does not)
doc_crate() {
    case "$1" in
    dsl) echo charming-rpg-dsl ;;
    server) echo charming-rpg-server ;;
    wasm) echo charming-rpg-wasm ;;
    esac
}

# The groups each test file is in, one line each: `crate file group`
placements() {
    local f
    for f in $(files_of charming-rpg-dsl); do echo "charming-rpg-dsl $f dsl"; done
    for f in $(files_of charming-rpg-engine); do
        if listed "$f" "$ENGINE_ROLLS"; then echo "charming-rpg-engine $f engine-rolls"; fi
        if listed "$f" "$ENGINE_TURNS"; then echo "charming-rpg-engine $f engine-turns"; fi
        if listed "$f" "$ENGINE_MAPS"; then echo "charming-rpg-engine $f engine-maps"; fi
        if listed "$f" "$ENGINE_STATUSES"; then echo "charming-rpg-engine $f engine-statuses"; fi
        if listed "$f" "$ENGINE_CHARACTERS"; then echo "charming-rpg-engine $f engine-characters"; fi
        if listed "$f" "$CONTENT"; then echo "charming-rpg-engine $f content"; fi
        listed "$f" "$ENGINE_LISTED" || echo "charming-rpg-engine $f engine"
    done
    for f in $(files_of charming-rpg-storage); do
        if listed "$f" "$LAYOUT"; then echo "charming-rpg-storage $f layout"; else echo "charming-rpg-storage $f storage"; fi
    done
    for f in $(files_of charming-rpg-server); do echo "charming-rpg-server $f server"; done
    for f in $(files_of charming-rpg-cli); do echo "charming-rpg-cli $f cli"; done
    for f in $(files_of charming-rpg-wasm); do echo "charming-rpg-wasm $f wasm"; done
}

# Fails if a test file is in no group, in two, or a list names a file which
# is not there
check_groups() {
    local bad=0 f
    # Each file and how many groups it is in, from one list: made once for
    # each file, it took most of a minute
    while read -r n f; do
        if [ "$n" -ne 1 ]; then
            echo "test file $f is in $n groups, not one" >&2
            bad=1
        fi
    done < <(placements | awk '{n[$1 "/tests/" $2 ".rs"]++} END {for (f in n) print n[f], f}' | sort -k2)
    for f in $ENGINE_LISTED $LAYOUT; do
        if [ ! -e "crates/charming-rpg-engine/tests/$f.rs" ] && [ ! -e "crates/charming-rpg-storage/tests/$f.rs" ]; then
            echo "a group names $f, which is not a test file" >&2
            bad=1
        fi
    done
    return $bad
}

list() {
    check_groups || return 1
    echo "smoke:   $(echo $SMOKE)"
    echo "dsl:     charming-rpg-dsl, all of it: $(echo $(files_of charming-rpg-dsl))"
    echo "engine:  charming-rpg-engine's own, and $(echo $(engine_files))"
    echo "engine-rolls:      $ENGINE_ROLLS"
    echo "engine-turns:      $ENGINE_TURNS"
    echo "engine-maps:       $ENGINE_MAPS"
    echo "engine-statuses:   $ENGINE_STATUSES"
    echo "engine-characters: $ENGINE_CHARACTERS"
    echo "content: $CONTENT"
    echo "storage: charming-rpg-storage's own, and $(echo $(storage_files))"
    echo "layout:  $LAYOUT"
    echo "server:  charming-rpg-server, all of it: $(echo $(files_of charming-rpg-server))"
    echo "cli:     charming-rpg-cli, all of it: $(echo $(files_of charming-rpg-cli))"
    echo "wasm:    charming-rpg-wasm, its own"
    echo "(every test file is in exactly one group)"
}

# What a change needs: the groups for the changed files named, one per line
# in the order they run. See the head of this file.
WANT=""
want() {
    for g in "$@"; do
        listed "$g" "$WANT" || WANT="$WANT $g"
    done
}
want_crate() { # a crate's groups, and its dependents'
    local c
    for c in "$1" $(dependents_of "$1"); do
        want $(groups_of_crate "$c")
    done
}
want_all() { want $RUN_GROUPS; }

# The group of a crate's test file
group_of_test() {
    placements | awk -v c="$1" -v f="$2" '$1 == c && $2 == f {print $3}'
}

want_file() {
    local f=$1 crate name groups
    case "$f" in
    *.md) return ;;
    scripts/test.sh | scripts/test-programs.py | scripts/test-lock-crates.py | Cargo.toml) want_all ;;
    Cargo.lock)
        local crates
        crates=$(python3 -I scripts/test-lock-crates.py 2>/dev/null || echo all)
        if [ "$crates" = all ]; then want_all; return; fi
        for crate in $crates; do
            want $(groups_of_crate "$crate")
        done
        ;;
    crates/charming-*/*)
        crate=${f#crates/}
        crate=${crate%%/*}
        local rest=${f#crates/"$crate"/}
        case "$rest" in
        tests/support/* | tests/support.rs) want_crate "$crate" ;;
        tests/layout/*) want layout ;;
        # a test file, or a part of one split into several, as
        # tests/load/scenarios.rs is of load.rs: the file's group;
        # or a test's data: its crate's tests
        tests/*)
            name=${rest#tests/}
            name=${name%%/*}
            groups=$(group_of_test "$crate" "${name%.rs}")
            want ${groups:-$(groups_of_crate "$crate")}
            ;;
        *) want_crate "$crate" ;;
        esac
        ;;
    # The game systems the engine, the stores, the server and the CLI play,
    # and the loader's tests load
    content/*) want dsl $ENGINE_GROUPS storage layout server cli ;;
    scripts/check-*) ;;
    esac
}

# The groups, in the order they run, for the files named
selected() {
    WANT=""
    local f g
    for f in "$@"; do want_file "$f"; done
    for g in $RUN_GROUPS; do
        listed "$g" "$WANT" && echo "$g"
    done
}

# Runs the groups named, and any failed does not stop the rest; one which
# passes is stamped
# Runs groups: builds their test programs, a build after another, then runs
# every program at once, CHARMING_TEST_JOBS at a time (half the machine's
# cores by default), the longest first, by how long each took last. Cargo runs
# the programs of a build one after another, so most of the machine waited
# for the slowest: all the groups took 7 minutes so, and a little over 1 at
# once (see Tests by group in docs/DEVELOPERS.md). A group passes if each of
# its programs does, and its doc tests.
run_groups() {
    local g pg=none line failed=0 jobs started=$SECONDS
    [ -z "${CHARMING_TEST_DATABASE_URL:-}" ] || pg=pg
    jobs=${CHARMING_TEST_JOBS:-$(($(nproc) / 2))}
    [ "$jobs" -ge 1 ] 2>/dev/null || jobs=1
    mkdir -p "$LOGS"
    local found="$LOGS/found" failures="$LOGS/failed"
    RESULTS="$LOGS/results"
    export RESULTS LOGS
    : >"$found"
    : >"$RESULTS"
    : >"$failures"

    for g in "$@"; do
        while read -r line; do
            echo "+ build $g: cargo test --no-run $line"
            # shellcheck disable=SC2086
            if ! cargo test -q --no-run --message-format=json-render-diagnostics $line |
                python3 -I "$ROOT/scripts/test-programs.py" found "$g" >>"$found"; then
                echo "$g" >>"$failures"
            fi
        done < <(group_args "$g")
    done

    local docs=()
    for g in "$@"; do
        [ -z "$(doc_crate "$g")" ] || docs+=(-p "$(doc_crate "$g")")
    done
    if [ ${#docs[@]} -gt 0 ]; then
        echo "+ cargo test -q --doc ${docs[*]}"
        if ! cargo test -q --doc "${docs[@]}" >"$LOGS/doc.log" 2>&1; then
            cat "$LOGS/doc.log"
            for g in "$@"; do
                [ -z "$(doc_crate "$g")" ] || echo "$g" >>"$failures"
            done
        fi
    fi

    local count
    count=$(python3 -I "$ROOT/scripts/test-programs.py" order "$TIMES" <"$found" | wc -l)
    echo "+ running $count test programs, $jobs at a time"
    python3 -I "$ROOT/scripts/test-programs.py" order "$TIMES" <"$found" | tr '\t\n' '\0\0' |
        xargs -0 -r -n 3 -P "$jobs" bash -c 'run_program "$@"' _

    # The output of each program which failed, and the groups it is in
    local rc took program name
    while read -r rc took program name; do
        [ "$rc" = 0 ] && continue
        echo
        echo "---- $name failed:"
        cat "$LOGS/$name.log"
        awk -F'\t' -v p="$program" '$3 == p {print $1}' "$found" >>"$failures"
    done <"$RESULTS"
    # A program which did not say how it went, killed or never run, fails too
    while IFS=$'\t' read -r g _ program; do
        grep -qF " $program" "$RESULTS" || echo "$g" >>"$failures"
    done <"$found"

    # How long each took, for the next run's order
    {
        awk '{print $4, $2}' "$RESULTS"
        if [ -e "$TIMES" ]; then cat "$TIMES"; fi
    } | awk '!seen[$1]++' >"$TIMES.new" && mv "$TIMES.new" "$TIMES"

    for g in "$@"; do
        if grep -qxF "$g" "$failures"; then
            echo "FAILED $g"
            failed=1
        else
            stamp "$g" "$pg"
        fi
    done
    echo "$count test programs in $((SECONDS - started)) seconds, building included"
    return $failed
}

# Runs groups, with PostgreSQL for those which test the users' store, but for
# those which passed on this content already
run_with_services() {
    local g todo=() needs=0 expect
    stamps_begin
    expect=$(pg_expected)
    for g in "$@"; do
        if stamped "$g" "$expect"; then
            echo "skipped $g: it passed on this same content (CHARMING_TEST_FORCE=1 runs it again)"
            continue
        fi
        todo+=("$g")
        case "$g" in storage | server) needs=1 ;; esac
    done
    [ ${#todo[@]} -gt 0 ] || return 0
    if [ $needs -eq 1 ]; then with_postgres run_groups "${todo[@]}"; else run_groups "${todo[@]}"; fi
}

if [ $# -eq 0 ]; then
    echo "usage: scripts/test.sh GROUP... | changed FILE... | all | --list (groups: $ALL_GROUPS)" >&2
    exit 2
fi

if [ "$1" = select ]; then
    shift
    selected "$@"
    exit 0
fi

if [ "$1" = changed ]; then
    shift
    # Smoke always, which is quick, and what the files need
    mapfile -t picked < <(selected "$@")
    echo "groups for the files changed: smoke ${picked[*]:-}"
    run_with_services smoke "${picked[@]}"
    exit $?
fi

todo=()
for name in "$@"; do
    case "$name" in
    --list) list || exit 1 ;;
    # Every group but smoke, whose files are in the others
    all) check_groups || exit 1; todo+=($RUN_GROUPS) ;;
    *)
        if ! group_args "$name" >/dev/null; then
            echo "unknown group \`$name\`: use one of $ALL_GROUPS, or all" >&2
            exit 2
        fi
        todo+=("$name")
        ;;
    esac
done
if [ ${#todo[@]} -gt 0 ]; then
    run_with_services "${todo[@]}"
    exit $?
fi
