#!/bin/bash
# Restores a backup made by scripts/backup.sh into the stack of
# docker-compose.yml, in place of every world, user and sign-in it has (see
# Backing up in docs/server/stack.md). Charming and Dex are stopped while it
# does, and started again after. It asks first, unless `--yes` is given.
#
#   scripts/restore.sh backups/20261126T120000Z
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

yes=no
if [ "${1:-}" = "--yes" ]; then
    yes=yes
    shift
fi
if [ $# -ne 1 ]; then
    echo "Usage: scripts/restore.sh [--yes] <backup dir>" >&2
    exit 2
fi
from=$(cd -- "$1" && pwd)
for need in worlds charming.dump dex.dump; do
    if [ ! -e "$from/$need" ]; then
        echo "Error: $from has no $need, so it is not a backup made by scripts/backup.sh" >&2
        exit 1
    fi
done
if [ "$yes" != yes ]; then
    read -r -p "Every world, user and sign-in in the stack is replaced by those in $from. Type yes to go on: " answer
    if [ "$answer" != yes ]; then
        echo "Nothing was changed."
        exit 1
    fi
fi

docker compose stop charming dex
# Started again however this ends, so the stack is never left down.
trap 'docker compose start dex charming' EXIT

for database in charming dex; do
    docker compose exec -T postgres pg_restore -U dex --clean --if-exists \
        --single-transaction --exit-on-error -d "$database" <"$from/$database.dump"
done

# The worlds volume emptied, then filled from the backup, as the server's
# own user, who must be able to write to them.
docker compose run --rm --no-deps --user 0 --entrypoint sh \
    -v "$from/worlds:/backup:ro" charming -c \
    'find /data/worlds -mindepth 1 -delete && cp -R /backup/. /data/worlds/ && chown -R 65532:65532 /data/worlds'

echo "Restored the stack from $from"
