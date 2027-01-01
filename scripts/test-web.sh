#!/bin/bash
# Tests the page against the whole stack, with real Dex and PostgreSQL (see
# web-tests/). It works on a copy of this tree, with its own secrets, volumes
# and ports, so it touches nothing of a stack already set up here, and removes
# it all afterwards. Needs Docker, OpenSSL and Node, and ports 17878 and 15556
# free, its Charming's and its Dex's, apart from a stack's 7878 and 5556.
# CHARMING_WEB_TEST_PORT, CHARMING_WEB_TEST_DEX_PORT and
# CHARMING_WEB_TEST_PROJECT choose others, so two trees can run it at once,
# e.g. 17879, 15557 and charming-web-test-2, and a shard's ports follow them
# (the whole suite runs in four shards, see CHARMING_WEB_TEST_SHARDS below).
# The server's, Dex's and PostgreSQL's logs of each stack, with timestamps, are
# kept in web-tests/test-results/stack-logs/ before the stack is removed, so
# a failed or flaky test can be read against what the server said.
# Anything after the script's name goes to Playwright, e.g.
# `scripts/test-web.sh --grep turns`, and runs in one.
# CHARMING_WEB_TEST_FILES=s3 keeps the server's files in MinIO, served from
# an origin of their own, https://127.0.0.1 (web-tests/s3.yml), and says
# afterwards what the bucket holds, e.g. `CHARMING_WEB_TEST_FILES=s3
# scripts/test-web.sh tests/assets.spec.js`.
# The worlds and databases are kept in memory (web-tests/memory.yml), so tests
# do not wait for a disk something else keeps busy; CHARMING_WEB_TEST_DATA=disk
# keeps them on the disk, as a real server's are, e.g. to time the page's saves.
# The stack takes no world tokens, as a server with sign-in does not unless
# started to; CHARMING_WEB_TEST_WORLD_TOKENS=on starts it with them
# (web-tests/world-tokens.yml), for the tests of the page where it offers them
# (tests/world-tokens.spec.js, which skips without it).
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
PORT=${CHARMING_WEB_TEST_PORT:-17878}
DEX_PORT=${CHARMING_WEB_TEST_DEX_PORT:-15556}
PROJECT=${CHARMING_WEB_TEST_PROJECT:-charming-web-test}
# The whole suite in four shards, as one stack took 14 minutes; files or
# options for Playwright, as an agent's own specs, one
if [ $# -eq 0 ]; then SHARDS=${CHARMING_WEB_TEST_SHARDS:-4}; else SHARDS=${CHARMING_WEB_TEST_SHARDS:-1}; fi
case "$SHARDS" in
'' | *[!0-9]* | 0) echo "CHARMING_WEB_TEST_SHARDS is a number of shards, 1 or more." >&2; exit 2 ;;
esac
RESULTS="$ROOT/web-tests/test-results"
# links.yml lets the server fetch a picture from the test's own stand-in site,
# and limits.yml turns off the limits for one user, which the tests meet
case "${CHARMING_WEB_TEST_FILES:-}" in
"") export COMPOSE_FILE="docker-compose.yml:$ROOT/web-tests/links.yml:$ROOT/web-tests/limits.yml" ;;
s3)
    export COMPOSE_FILE="docker-compose.yml:$ROOT/web-tests/links.yml:$ROOT/web-tests/limits.yml:$ROOT/web-tests/s3.yml"
    [ "$SHARDS" -eq 1 ] || { echo "CHARMING_WEB_TEST_FILES=s3 runs with one shard." >&2; exit 2; }
    ;;
*) echo "CHARMING_WEB_TEST_FILES is s3, or not set." >&2; exit 2 ;;
esac
case "${CHARMING_WEB_TEST_DATA:-memory}" in
memory) export COMPOSE_FILE="$COMPOSE_FILE:$ROOT/web-tests/memory.yml" ;;
disk) ;;
*) echo "CHARMING_WEB_TEST_DATA is memory or disk, or not set." >&2; exit 2 ;;
esac
case "${CHARMING_WEB_TEST_WORLD_TOKENS:-}" in
"") ;;
on) export COMPOSE_FILE="$COMPOSE_FILE:$ROOT/web-tests/world-tokens.yml" ;;
*) echo "CHARMING_WEB_TEST_WORLD_TOKENS is on, or not set." >&2; exit 2 ;;
esac

# Shard i's stack: its folder (a copy of the tree), project, and ports
STACKS=() PROJECTS=() PORTS=() DEX_PORTS=()
for ((i = 0; i < SHARDS; i++)); do
    STACKS+=("$(mktemp -d)")
    if [ "$SHARDS" -eq 1 ]; then PROJECTS+=("$PROJECT"); else PROJECTS+=("$PROJECT-$i"); fi
    PORTS+=($((PORT + i)))
    DEX_PORTS+=($((DEX_PORT + i)))
done
TARFILE=$(mktemp)

# Removes what a compose project has, by the labels compose gives it: its
# containers, networks and volumes, whether or not the folder it was started
# from is still there. A run which was killed (SIGKILL, or a cancelled job)
# leaves its stack behind, volumes with their own secrets included, and
# PostgreSQL then refuses the next run's passwords
remove_project() { # name
    local kind
    docker ps -aq --filter "label=com.docker.compose.project=$1" | xargs -r docker rm -f -v >/dev/null 2>&1 || true
    for kind in network volume; do
        docker "$kind" ls -q --filter "label=com.docker.compose.project=$1" | xargs -r docker "$kind" rm -f >/dev/null 2>&1 || true
    done
}

# Keeps each service's log of a stack, with the time of each line, in the
# results folder (so the CI's artifact has them beside the traces), before the
# stack is removed
# shellcheck disable=SC2329 # run by finish, which the trap below runs
keep_logs() { # i
    local service
    mkdir -p "$RESULTS/stack-logs"
    for service in $(cd "${STACKS[$1]}" && docker compose -p "${PROJECTS[$1]}" ps -a --services 2>/dev/null); do
        (cd "${STACKS[$1]}" && docker compose -p "${PROJECTS[$1]}" logs --timestamps --no-color "$service") >"$RESULTS/stack-logs/${PROJECTS[$1]}-$service.log" 2>&1 || true
    done
}

# shellcheck disable=SC2329 # run by the trap below
finish() {
    local i
    for ((i = 0; i < ${#STACKS[@]}; i++)); do
        keep_logs "$i"
        (cd "${STACKS[i]}" && docker compose -p "${PROJECTS[i]}" down -v >/dev/null 2>&1) || true
        remove_project "${PROJECTS[i]}"
        # The image was tagged for each stack but the first
        [ "$i" -eq 0 ] || docker rmi "${PROJECTS[i]}-charming" >/dev/null 2>&1 || true
        rm -rf "${STACKS[i]}"
    done
    rm -f "$TARFILE"
}
trap finish EXIT

cd "$ROOT"
git ls-files -co --exclude-standard | grep -vxFf <(git ls-files -d) | grep -v '^web-tests/' | tar -cf "$TARFILE" -T - 2>/dev/null
for stack in "${STACKS[@]}"; do
    tar -x -C "$stack" -f "$TARFILE"
    cp -r web-tests/content/systems/* "$stack/content/systems/"
    cp -r web-tests/content/scenarios/* "$stack/content/scenarios/"
    # The image's build keeps its target in a cache of its own (CHARMING_CACHE,
    # below, the same for a run in shards and one of a few tests), but the copy keeps each file's time, so cargo
    # could take an older build of a crate as fresh. Every file is newer than
    # any build in the cache.
    find "$stack" -type f -exec touch {} +
done

# Prepares a stack, and starts it: the first builds the image, the others
# are given it under their own names (the project's, which compose looks for)
# and do not build. What setup.sh says goes in deploy/, which the build does not
# see (.dockerignore): beside the source, its log was a change to it, and every
# run compiled Charming again
start_stack() { # i
    local i=$1
    cd "${STACKS[i]}"
    # The tests sign in with Dex's passwords (see scripts/setup.sh)
    export CHARMING_LOCAL_SIGN_IN=yes
    export COMPOSE_PROJECT_NAME=${PROJECTS[i]} CHARMING_PORT=${PORTS[i]} DEX_PORT=${DEX_PORTS[i]} CHARMING_CACHE=$PROJECT
    if [ "$i" -eq 0 ]; then
        scripts/setup.sh >deploy/setup.log 2>&1 || { tail -20 deploy/setup.log; return 1; }
    else
        scripts/setup.sh --no-start >deploy/setup.log 2>&1 || { tail -20 deploy/setup.log; return 1; }
        until docker image inspect "${PROJECTS[0]}-charming" >/dev/null 2>&1; do sleep 2; done
        docker tag "${PROJECTS[0]}-charming" "${PROJECTS[i]}-charming"
        { docker compose up --detach --no-build >>deploy/setup.log 2>&1; } || { tail -20 deploy/setup.log; return 1; }
    fi
}

# What an earlier run of these projects left, e.g. one killed outright, as its
# volumes hold secrets of its own
for ((i = 0; i < SHARDS; i++)); do remove_project "${PROJECTS[i]}"; done

# The first stack's image is kept from the last run (finish removes only the
# others' names), and the others start as soon as it is there: without this,
# they would start on the last run's build while the first builds this one's
docker image rm -f "${PROJECTS[0]}-charming" >/dev/null 2>&1 || true

echo "Starting $SHARDS stack(s), which takes a while the first time."
pids=()
for ((i = 0; i < SHARDS; i++)); do
    (start_stack "$i") &
    pids+=($!)
done
for ((i = 0; i < SHARDS; i++)); do
    wait "${pids[i]}" || { echo "Stack $i did not start."; exit 1; }
done

for ((i = 0; i < SHARDS; i++)); do
    for _ in $(seq 1 60); do
        curl -skf "https://localhost:${PORTS[i]}/api/v1/version" >/dev/null && break
        sleep 1
    done
    if ! curl -skf "https://localhost:${PORTS[i]}/api/v1/version" >/dev/null; then
        echo "The server did not come up (port ${PORTS[i]}). Its stack, before it is removed:"
        (cd "${STACKS[i]}" && docker compose -p "${PROJECTS[i]}" ps -a && docker compose -p "${PROJECTS[i]}" logs --tail 30) || true
        exit 1
    fi
done

cd "$ROOT/web-tests"
# Playwright refuses a newer Ubuntu than it knows, so it is given 24.04's
# build, which runs there.
if [ -z "${PLAYWRIGHT_HOST_PLATFORM_OVERRIDE:-}" ] && [ -r /etc/os-release ]; then
    # shellcheck source=/dev/null
    ubuntu=$(. /etc/os-release && [ "${ID:-}" = ubuntu ] && echo "${VERSION_ID:-}")
    if [ -n "$ubuntu" ] && [ "${ubuntu%%.*}" -gt 24 ]; then
        arch=x64
        [ "$(uname -m)" = aarch64 ] && arch=arm64
        export PLAYWRIGHT_HOST_PLATFORM_OVERRIDE="ubuntu24.04-$arch"
    fi
fi
npm ci --silent
# Its output is kept, and shown if it fails, as `set -e` would end the script
# with nothing said
if ! installed=$(npx playwright install chromium 2>&1); then
    echo "$installed" >&2
    echo "Playwright could not install Chromium (see above); the page's tests cannot run." >&2
    exit 1
fi
if [ "${CHARMING_WEB_TEST_FILES:-}" = s3 ]; then
    export CHARMING_WEB_FILES_ORIGIN="https://127.0.0.1:${PORTS[0]}"
    (cd "${STACKS[0]}" && docker compose -p "${PROJECTS[0]}" logs charming) | grep -m1 "Files are kept" || true
fi

# The whole suite's shards even by time: each file to a shard by how long it
# took last (scripts/web-shards.py, from TIMES, which each sharded run keeps),
# as Playwright's own follow the files in order and were 3 to 10 minutes.
# Given files or options, Playwright's own shards
TIMES="$ROOT/web-tests/.test-times"
SPLIT=()
if [ "$SHARDS" -gt 1 ] && [ $# -eq 0 ]; then
    mapfile -t SPLIT < <(python3 -I "$ROOT/scripts/web-shards.py" split "$SHARDS" "$TIMES")
fi

# Shard i's tests, against its stack
run_shard() { # i
    local i=$1 results=$RESULTS args=()
    shift
    export CHARMING_WEB_URL="https://localhost:${PORTS[i]}"
    export CHARMING_WEB_CREDENTIALS="${STACKS[i]}/deploy/dex/credentials.generated"
    if [ "$SHARDS" -gt 1 ]; then
        results="$RESULTS/shard-$i"
        if [ ${#SPLIT[@]} -eq "$SHARDS" ]; then
            [ -n "${SPLIT[i]}" ] || { echo "No tests found: no files for this shard"; return 0; }
            read -ra args <<<"${SPLIT[i]}"
        else
            args=("--shard=$((i + 1))/$SHARDS")
        fi
    fi
    export CHARMING_WEB_RESULTS="$results"
    npx playwright test "${args[@]}" "$@"
}

status=0
if [ "$SHARDS" -eq 1 ]; then
    run_shard 0 "$@" || status=$?
else
    mkdir -p "$RESULTS"
    pids=()
    started=$SECONDS
    for ((i = 0; i < SHARDS; i++)); do
        (run_shard "$i" "$@") >"$RESULTS/shard-$i.log" 2>&1 &
        pids+=($!)
    done
    for ((i = 0; i < SHARDS; i++)); do
        code=0
        wait "${pids[i]}" || code=$?
        # A shard given no tests, as a few files were asked for, is not a failure
        if [ "$code" -ne 0 ] && grep -q "No tests found" "$RESULTS/shard-$i.log"; then code=0; fi
        summary=$(grep -E '^\s+[0-9]+ (passed|failed|flaky|skipped|did not run)' "$RESULTS/shard-$i.log" | tr -s ' ' | tr '\n' ',' | sed 's/,$//' || true)
        echo "shard $((i + 1)) of $SHARDS (port ${PORTS[i]}): $([ "$code" -eq 0 ] && echo passed || echo FAILED)${summary:+,$summary}; log in $RESULTS/shard-$i.log"
        if [ "$code" -ne 0 ]; then
            grep -E '^\s+[0-9]+\) ' "$RESULTS/shard-$i.log" | head -20 || true
            status=1
        fi
    done
    echo "All shards: $([ "$status" -eq 0 ] && echo passed || echo FAILED), in $((SECONDS - started)) seconds of testing."
    # Not a failure, but not hidden: more than one or two says something else
    # closes connections (see sentAgain and signedIn in web-tests/tests/helpers.js)
    again=$(cat "$RESULTS"/shard-*.log | grep -E 'Sent again by|Signed in again' || true)
    [ -z "$again" ] || printf 'Requests lost, and sent again: %s\n%s\n' "$(wc -l <<<"$again")" "$again"
    python3 -I "$ROOT/scripts/web-shards.py" times "$TIMES" "$RESULTS"/shard-*.log || true
fi
if [ "${CHARMING_WEB_TEST_FILES:-}" = s3 ]; then
    echo "In MinIO's bucket:"
    (cd "${STACKS[0]}" && docker compose -p "${PROJECTS[0]}" exec -T minio ls /data/charming/files) || true
fi
exit "$status"
