#!/bin/bash
# Backs up the stack of docker-compose.yml while it runs (see Backing up in
# docs/server/stack.md): every world, with its tokens, its links to Discord and
# the file store, by `charming-rpg backup`; the users' store and Dex's, each a
# database of the stack's PostgreSQL, by `pg_dump`; and what setup.sh made
# which a new computer needs to give each user the same id. Into
# backups/<time>, or the folder given, which must be new. It is read by its
# owner alone, as it holds the stack's secrets.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

stamp=$(date -u +%Y%m%dT%H%M%SZ)
out=${1:-backups/$stamp}
if [ -e "$out" ]; then
    echo "Error: $out already exists: back up into a new folder" >&2
    exit 1
fi
umask 077
mkdir -p "$out"

status=0
# The worlds, copied inside the server's container, where it can read them,
# then out of it.
inside=/tmp/charming-backup-$stamp
# shellcheck disable=SC2329 # run by the trap below
clear_inside() { docker compose exec -T charming rm -rf "$inside" >/dev/null 2>&1 || true; }
trap clear_inside EXIT
if docker compose exec -T charming charming-rpg backup --worlds /data/worlds "$inside"; then
    :
else
    echo "Error: not every world was backed up; the rest go on" >&2
    status=1
fi
docker compose cp "charming:$inside" "$out/worlds"

# PostgreSQL, a database at a time, so a restore keeps the roles and the
# passwords of the stack it goes into.
for database in charming dex; do
    docker compose exec -T postgres pg_dump -U dex --format=custom "$database" \
        >"$out/$database.dump"
done

# What setup.sh made, which only a new computer needs.
mkdir -p "$out/stack"
for file in .env deploy/dex/users.txt deploy/dex/ids.generated deploy/dex/credentials.generated; do
    if [ -f "$file" ]; then
        cp "$file" "$out/stack/$(basename "$file")"
    fi
done

echo "Backed up the stack into $out"
exit "$status"
