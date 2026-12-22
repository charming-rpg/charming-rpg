#!/bin/bash
# Prepares the local stack, then starts it (see Running the stack in docs/server/stack.md):
# certificates, random secrets in .env, and Dex's configuration: Google and
# Discord if .env has GOOGLE_CLIENT_ID or DISCORD_CLIENT_ID, which anyone with
# an account may sign in with unless CHARMING_OIDC_ALLOWED lists who may. Dex's
# own passwords, with the users in deploy/dex/users.txt, are on only when
# CHARMING_LOCAL_SIGN_IN=yes asks, when CHARMING_OIDC_SIGN_IN_WITH names
# `local`, or where neither Google nor Discord is on, so a server set up with
# passwords is not locked out (see Signing in in docs/server/signing-in.md). It says what it
# set up. Running it again keeps what is already there, and adds new users.
# `--no-start` only prepares. CHARMING_PORT and DEX_PORT, the first
# time, choose the ports on this computer, Charming's and Dex's, and they are
# kept in .env.
# CHARMING_PUBLIC_HOST in .env puts Envoy in front, with Charming under
# /charming and Dex under /charming/dex on that host (see Behind Envoy in
# docs/server/stack.md), and CHARMING_LAN_NAMES, separated by spaces, are other names of
# this computer the page may be opened at, on Charming's own port.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

HTPASSWD_IMAGE="httpd:2.4-alpine"
TEMPLATE=deploy/dex/config.yaml
USERS=deploy/dex/users.txt
CONFIG=deploy/dex/config.generated.yaml
CREDENTIALS=deploy/dex/credentials.generated

IDS=deploy/dex/ids.generated

# shellcheck source=scripts/users.sh
source scripts/users.sh

random() { openssl rand -hex 32; }

scripts/generate-certs.sh

umask 077
if [ ! -f .env ]; then
    {
        echo "CHARMING_PORT=${CHARMING_PORT:-7878}"
        echo "DEX_PORT=${DEX_PORT:-5556}"
        echo "DEX_DB_PASSWORD=$(random)"
        echo "CHARMING_OIDC_CLIENT_SECRET=$(random)"
        echo "CHARMING_SESSION_SECRET=$(random)"
        # Dex's passwords, which the page tests' stack asks for (see
        # scripts/test-web.sh)
        [ -z "${CHARMING_LOCAL_SIGN_IN:-}" ] || echo "CHARMING_LOCAL_SIGN_IN=$CHARMING_LOCAL_SIGN_IN"
    } > .env
    echo "Secrets written to .env."
fi
# Added since the first .env. Only an empty PostgreSQL volume takes it up.
grep -q '^CHARMING_DB_PASSWORD=' .env || echo "CHARMING_DB_PASSWORD=$(random)" >> .env
grep -q '^DEX_PORT=' .env || echo "DEX_PORT=${DEX_PORT:-5556}" >> .env

CHARMING_PORT=$(sed -n 's/^CHARMING_PORT=//p' .env)
DEX_PORT=$(sed -n 's/^DEX_PORT=//p' .env)
PUBLIC_HOST=$(sed -n 's/^CHARMING_PUBLIC_HOST=//p' .env)
LAN_NAMES=$(sed -n 's/^CHARMING_LAN_NAMES=//p' .env)
if [ -n "$PUBLIC_HOST" ]; then
    BASE=/charming
    CHARMING_URL="https://$PUBLIC_HOST$BASE/"
    ISSUER="https://$PUBLIC_HOST$BASE/dex"
else
    BASE=
    CHARMING_URL="https://localhost:$CHARMING_PORT/"
    ISSUER="https://dex.localhost:$DEX_PORT/dex"
fi
touch "$CREDENTIALS" "$IDS"
PASSWORDS=$(passwords_why .env)
users=$(mktemp)
effective=
trap 'rm -f "$users" "$effective"' EXIT
# Only users who are to sign in with a password have one made
[ -z "$PASSWORDS" ] || grep -Ev '^[[:space:]]*(#|$)' "$USERS" | while read -r email username; do
    password=$(password_of "$email" "$CREDENTIALS")
    if [ -z "$password" ]; then
        password=$(openssl rand -hex 16)
        echo "$email: $password" >> "$CREDENTIALS"
        echo "New user $email; the password is in $CREDENTIALS."
    fi
    # On stdin, so the password is not in the list of running processes.
    hash=$(printf '%s' "$password" |
        docker run --rm -i "$HTPASSWD_IMAGE" htpasswd -inBC 10 "$username" | cut -d: -f2)
    id=$(user_id_of "$username" "$email" "$IDS")
    {
        echo "  - email: \"$email\""
        echo "    username: \"$username\""
        echo "    userID: \"$id\""
        echo "    hash: \"$hash\""
    } >> "$users"
done

# Before anything is written, so a refusal leaves the configuration as it was.
# The ways to sign in the page offers are worked out from the providers when
# .env does not say, and kept in .env once the connectors are good.
effective=$(mktemp)
cp .env "$effective"
ways=""
if [ -z "$(env_of CHARMING_OIDC_SIGN_IN_WITH .env)" ]; then
    ways=$(default_ways .env)
    [ -z "$ways" ] || echo "CHARMING_OIDC_SIGN_IN_WITH=$ways" >> "$effective"
fi
connectors=$(connectors_of "$effective" deploy/dex)
[ -z "$ways" ] || echo "CHARMING_OIDC_SIGN_IN_WITH=$ways" >> .env

# The ports, the issuer and where Charming is in the template and the
# connectors, not in what users wrote.
ports() {
    sed -e "s/^enablePasswordDB: .*/enablePasswordDB: $([ -n "$PASSWORDS" ] && echo true || echo false)/" -e "s/CHARMING_PORT/$CHARMING_PORT/g" -e "s/DEX_PORT/$DEX_PORT/g" \
        -e "s#^issuer: .*#issuer: $ISSUER#" -e "s#^    charmingURL: .*#    charmingURL: $CHARMING_URL#" -e "s#/auth/callback\$#$BASE/auth/callback#" \
        -e "s#redirectURI: .*#redirectURI: $ISSUER/callback#"
}
{
    ports < "$TEMPLATE"
    # More of the template's last list, the addresses Charming's page is at
    for name in $LAN_NAMES; do
        echo "      - https://$name:$CHARMING_PORT$BASE/auth/callback"
    done
    [ -z "$PUBLIC_HOST" ] || echo "      - https://$PUBLIC_HOST$BASE/auth/callback"
    if [ -n "$PASSWORDS" ]; then
        echo "staticPasswords:"
        cat "$users"
    fi
    [ -z "$connectors" ] || printf '%s\n' "$connectors" | ports
} > "$CONFIG"
echo "Dex's configuration written to $CONFIG."
sign_in_report .env "$PASSWORDS" "$(grep -c . "$CREDENTIALS" || true)"

if [ "${1:-}" != "--no-start" ]; then
    # The image is built without .git, so it is told its commit.
    CHARMING_COMMIT=$(git rev-parse HEAD 2>/dev/null || true) docker compose up --build --detach
    echo "Charming is at https://localhost:$CHARMING_PORT$BASE/."
    [ -z "$PASSWORDS" ] || echo "Sign in with a user from $CREDENTIALS."
    [ -z "$PUBLIC_HOST" ] || echo "Through Envoy, it is at https://$PUBLIC_HOST$BASE/."
    echo "Browsers warn about the certificates until they trust deploy/certs/ca.crt."
fi
