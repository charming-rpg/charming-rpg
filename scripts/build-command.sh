#!/bin/bash
# Builds the `charming-rpg` command for a release, as the Dockerfile builds
# the server's: for Linux on x86-64, with the C library of Debian 12. It is
# tried in OLDEST, then packed with its licences, and its checksum beside it:
#
#   scripts/build-command.sh DIR    makes DIR/charming-rpg-VERSION-linux-x86_64.tar.gz
#                                   and DIR/charming-rpg-VERSION-linux-x86_64.tar.gz.sha256
#
# Needs Docker. .github/workflows/release.yml runs it for a release's tag.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
mkdir -p "${1:?the folder to put it in}"
DIR=$(cd -- "$1" && pwd)
cd "$ROOT"
# A system with the oldest C library docs/server/command-line.md says it runs
# with, glibc 2.34: AlmaLinux 9
OLDEST=almalinux@sha256:4af44be4e5e2a369bec919a213a7c372207f5532f33fff29634ea272ec85b46e

# It says which commit it is, so it must be that commit
if [ -n "$(git status --porcelain)" ]; then
    echo "There are changes not committed, so no commit says what this would be:" >&2
    git status --short >&2
    exit 1
fi
commit=$(git rev-parse HEAD)
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)
name=charming-rpg-$version-linux-x86_64
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

docker build --target command --output "type=local,dest=$WORK/$name" \
    --build-arg "CHARMING_COMMIT=$commit" --build-arg "CHARMING_CACHE=${CHARMING_CACHE:-release}" .

echo "Trying it with the oldest C library it is for"
docker run --rm --network none -v "$WORK/$name:/command:ro" -v "$ROOT/content:/content:ro" "$OLDEST" bash -ec '
    said=$(/command/charming-rpg --version)
    echo "$said"
    [[ "$said" == "charming-rpg $1 (commit ${2:0:7})"* ]] || { echo "That is not $1 at $2" >&2; exit 1; }
    /command/charming-rpg check --warnings-as-errors /content/systems/uugh /content/scenarios/morning_bonk
    /command/charming-rpg fmt --check /content/systems/uugh' - "$version" "$commit"

# The same files make the same archive, whoever packs them and when
chmod 755 "$WORK/$name" "$WORK/$name/charming-rpg"
chmod 644 "$WORK/$name"/{LICENSE-MIT,LICENSE-CC-BY,THIRD-PARTY-LICENSES}
tar -C "$WORK" --sort=name --owner=0 --group=0 --numeric-owner \
    --mtime="@$(git log -1 --format=%ct)" -cf - "$name" | gzip -9n >"$DIR/$name.tar.gz"
(cd "$DIR" && sha256sum "$name.tar.gz" | tee "$name.tar.gz.sha256")
