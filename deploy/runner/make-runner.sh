#!/bin/sh
# Makes the machine which runs the page's tests for GitHub (the page job in
# .github/workflows/ci.yml): an unprivileged LXD container with Docker inside,
# registered with the repository as a self-hosted runner labelled
# charming-page. The repository is public, so the container is the wall
# between a job and its host: a job sees nothing of the host's files, keys or
# Docker. See README.md beside this script.
#
# Run it on the host, as a user in the lxd group, with gh signed in as an
# administrator of the repository. Running it again updates the container
# and registers the runner again.
#
#   deploy/runner/make-runner.sh
#
# RUNNER_CONTAINER (charming-runner), RUNNER_REPO (charming-rpg/charming-rpg),
# RUNNER_LABELS (charming-page), RUNNER_WORKFLOWS (this repository's
# .github/workflows, whose pinned actions are cached), RUNNER_CPUS (12: how
# many threads, or which, e.g. 8-15,24-31), RUNNER_MEMORY (32GiB) and
# RUNNER_BUILD_MEMORY (none: how much of that memory keeps a build between
# runs, e.g. 24G) and RUNNER_DOCKER_CACHE (20GB: how much of Docker's build
# cache is kept) choose others, e.g. for a game system published apart in a
# repository of its own (README.md).
set -eu

NAME=${RUNNER_CONTAINER:-charming-runner}
REPO=${RUNNER_REPO:-charming-rpg/charming-rpg}
LABELS=${RUNNER_LABELS:-charming-page}
WORKFLOWS=${RUNNER_WORKFLOWS:-$(cd "$(dirname "$0")/../.." && pwd)/.github/workflows}
CPUS=${RUNNER_CPUS:-12}
MEMORY=${RUNNER_MEMORY:-32GiB}
BUILD_MEMORY=${RUNNER_BUILD_MEMORY:-}
DOCKER_CACHE=${RUNNER_DOCKER_CACHE:-20GB}

if ! lxc info "$NAME" >/dev/null 2>&1; then
    lxc launch ubuntu:24.04 "$NAME" \
        -c security.nesting=true \
        -c security.syscalls.intercept.mknod=true \
        -c security.syscalls.intercept.setxattr=true \
        -c limits.cpu="$CPUS" -c limits.memory="$MEMORY"
fi
lxc exec "$NAME" -- cloud-init status --wait >/dev/null

if ! lxc exec "$NAME" -- curl -sfI --max-time 10 https://github.com >/dev/null; then
    echo "$NAME cannot reach github.com: is lxdbr0 let through Docker's firewall (README.md)?" >&2
    exit 1
fi

# Docker, the tools scripts/test-web.sh calls, what building Rust needs (a job
# installs rustup itself, as GitHub's own runners have it), the fonts a
# developer's Ubuntu has, and the user the runner runs as. The page's tests
# measure words on the screen: without these fonts, Chromium draws every
# family in the one font Playwright's dependencies bring, a Chinese one, and
# some fail. The user may use Docker and sudo inside the container, as a job
# on GitHub's own runners may: neither reaches past the container.
lxc exec "$NAME" -- sh -eu -c '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -q
    apt-get install -yq docker.io docker-compose-v2 docker-buildx git curl python3 tar ca-certificates \
        build-essential pkg-config \
        fonts-noto-core fonts-noto-mono fonts-noto-color-emoji fonts-dejavu-core fonts-dejavu-mono \
        fonts-liberation fonts-urw-base35
    id runner >/dev/null 2>&1 || useradd --create-home --shell /bin/bash runner
    usermod -aG docker runner
    echo "runner ALL=(ALL) NOPASSWD:ALL" >/etc/sudoers.d/runner
    chmod 440 /etc/sudoers.d/runner
    systemctl enable --now docker
'

# Docker's own limit on its build cache is a share of the disk, terabytes of a
# large one, so every image built was kept. It is one rule for all of it: from
# defaultMaxUsedSpace, Docker makes a rule of its own which takes the Rust
# build's cache (CHARMING_CACHE, in the Dockerfile) over 500 MB once it is two
# days unused. Docker is restarted only when the limit changes, which stops a
# job's containers: run this with no job running
# shellcheck disable=SC2016 # expanded inside the container
lxc exec "$NAME" --env CACHE="$DOCKER_CACHE" -- sh -eu -c '
    at=/etc/docker/daemon.json
    printf "%s\n" "{\"builder\": {\"gc\": {\"enabled\": true, \"policy\": [{\"all\": true, \"maxUsedSpace\": \"$CACHE\"}]}}}" >"$at.new"
    dockerd --validate --config-file "$at.new" >/dev/null
    if cmp -s "$at.new" "$at"; then rm "$at.new"; else mv "$at.new" "$at"; systemctl restart docker; fi
'

# Memory set aside for a build, which scripts/ci-target.sh puts there: a tmpfs
# of a fixed size, so a build which outgrows it fails, and does not take the
# container's other memory. It is empty after the container restarts
if [ -n "$BUILD_MEMORY" ]; then
    # shellcheck disable=SC2016 # expanded inside the container
    lxc exec "$NAME" --env SIZE="$BUILD_MEMORY" -- sh -eu -c '
        at=/home/runner/target-memory
        unit=$(systemd-escape --path --suffix=mount "$at")
        printf "%s\n" "[Unit]" "Description=A CI build kept in memory" "[Mount]" "What=tmpfs" "Where=$at" "Type=tmpfs" \
            "Options=size=$SIZE,mode=0755,uid=$(id -u runner),gid=$(id -g runner),nosuid,nodev" \
            "[Install]" "WantedBy=multi-user.target" >"/etc/systemd/system/$unit"
        systemctl daemon-reload
        systemctl enable --quiet "$unit"
        # One there already is given the size, and keeps the build in it
        if mountpoint -q "$at"; then mount -o "remount,size=$SIZE" "$at"; else systemctl start "$unit"; fi
    '
fi

# The runner itself, the latest release, checked against the checksum its
# release notes give
release=$(gh api repos/actions/runner/releases/latest)
version=$(printf '%s' "$release" | python3 -c 'import json, sys; print(json.load(sys.stdin)["tag_name"].lstrip("v"))')
sum=$(printf '%s' "$release" | python3 -c '
import json, re, sys
body = json.load(sys.stdin)["body"]
print(re.search(r"<!-- BEGIN SHA linux-x64 -->([0-9a-f]{64})<!-- END SHA linux-x64 -->", body).group(1))')
lxc exec "$NAME" -- runuser -u runner -- sh -eu -c "
    mkdir -p ~/actions-runner && cd ~/actions-runner
    if [ \"\$(cat .version 2>/dev/null)\" != $version ]; then
        curl -sfL -o runner.tar.gz https://github.com/actions/runner/releases/download/v$version/actions-runner-linux-x64-$version.tar.gz
        echo '$sum  runner.tar.gz' | sha256sum -c --quiet
        tar -xzf runner.tar.gz && rm runner.tar.gz
        echo $version >.version
    fi
"
lxc exec "$NAME" --cwd /home/runner/actions-runner -- ./bin/installdependencies.sh >/dev/null

# The actions the workflows pin, each put in the runner's archive cache once,
# from git. The runner would download them from codeload.github.com, which
# can be slow enough (tens of kilobytes a second) that its downloads time out
# and the job never starts. An action pinned since this last ran is
# downloaded as before: run this again after a change to the pins
actions=$(grep -ho 'uses: [^ ]*@[0-9a-f]\{40\}' "$WORKFLOWS"/*.yml | sed 's/uses: //' | sort -u)
for action in $actions; do
    repo=$(printf '%s' "${action%@*}" | cut -d/ -f1-2)
    sha=${action#*@}
    # shellcheck disable=SC2016 # expanded inside the container
    lxc exec "$NAME" --env REPO="$repo" --env SHA="$sha" -- runuser -u runner -- sh -eu -c '
        file=~/action-archives/$(printf "%s" "$REPO" | tr / _)/$SHA.tar.gz
        [ -f "$file" ] && exit 0
        mkdir -p "$(dirname "$file")"
        work=$(mktemp -d)
        git -C "$work" init -q
        git -C "$work" fetch -q --depth 1 "https://github.com/$REPO" "$SHA"
        git -C "$work" archive --format=tar.gz --prefix="$(printf "%s" "$REPO" | tr / -)-$SHA/" FETCH_HEAD >"$file.part"
        mv "$file.part" "$file"
        rm -rf "$work"
    '
done

# Registered with a token which lasts an hour, passed in the environment so
# it is in no command line, once any registration made before is removed
token=$(gh api -X POST "repos/$REPO/actions/runners/registration-token" --jq .token)
lxc exec "$NAME" --cwd /home/runner/actions-runner -- sh -eu -c '
    if [ -f .service ]; then ./svc.sh stop >/dev/null; ./svc.sh uninstall >/dev/null; fi
'
if lxc exec "$NAME" -- test -f /home/runner/actions-runner/.runner; then
    removal=$(gh api -X POST "repos/$REPO/actions/runners/remove-token" --jq .token)
    # shellcheck disable=SC2016 # expanded inside the container
    lxc exec "$NAME" --env RUNNER_TOKEN="$removal" -- \
        runuser -u runner -- sh -eu -c 'cd ~/actions-runner && ./config.sh remove --token "$RUNNER_TOKEN" >/dev/null'
fi
# shellcheck disable=SC2016 # expanded inside the container
lxc exec "$NAME" --env RUNNER_TOKEN="$token" --env RUNNER_URL="https://github.com/$REPO" --env RUNNER_NAME="$NAME" --env RUNNER_LABELS="$LABELS" -- \
    runuser -u runner -- sh -eu -c 'cd ~/actions-runner && ./config.sh --unattended --replace --url "$RUNNER_URL" --token "$RUNNER_TOKEN" --name "$RUNNER_NAME" --labels "$RUNNER_LABELS" --work _work >/dev/null'
# shellcheck disable=SC2016 # expanded inside the container
lxc exec "$NAME" -- runuser -u runner -- sh -eu -c '
    cd ~/actions-runner
    grep -q ^ACTIONS_RUNNER_ACTION_ARCHIVE_CACHE= .env 2>/dev/null ||
        echo "ACTIONS_RUNNER_ACTION_ARCHIVE_CACHE=$HOME/action-archives" >>.env
'
lxc exec "$NAME" --cwd /home/runner/actions-runner -- sh -eu -c './svc.sh install runner >/dev/null && ./svc.sh start >/dev/null'

gh api "repos/$REPO/actions/runners" --jq '.runners[] | "\(.name): \(.status), labels \([.labels[].name] | join(", "))"'
