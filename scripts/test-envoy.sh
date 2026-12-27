#!/bin/bash
# Tests Envoy in front of the server as players reach it, with each
# configuration it is run with (deploy/envoy/envoy.yaml and
# envoy-observed.yaml, or those named): that Envoy, not the server, closes the
# connections kept between the two once nothing is on them. A request sent on
# one just as the server closes it is answered 503 (see Limits in
# docs/server/api-server.md). Requests aimed at that moment meet it only now
# and then, so Envoy is asked which end closed each connection, which is the
# same every time. A server and the Envoys are started on a network of their
# own, and removed after. It takes some 15 seconds, and needs Docker, curl,
# OpenSSL and an image of the server, by default the one scripts/test-web.sh
# leaves: `scripts/test-envoy.sh [ENVOY_CONFIG...]`, CHARMING_IMAGE naming
# another image.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
[ $# -gt 0 ] || set -- "$ROOT/deploy/envoy/envoy.yaml" "$ROOT/deploy/envoy/envoy-observed.yaml"
PROJECT=${CHARMING_WEB_TEST_PROJECT:-charming-web-test}
IMAGE=${CHARMING_IMAGE:-}
if [ -z "$IMAGE" ]; then
    for IMAGE in "$PROJECT-0-charming" "$PROJECT-charming"; do
        ! docker image inspect "$IMAGE" >/dev/null 2>&1 || break
    done
fi
docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "There is no image $IMAGE: run scripts/test-web.sh first, or name one with CHARMING_IMAGE." >&2; exit 2; }
ENVOY=$(grep -m1 -oE 'envoyproxy/envoy:[^ ]+' "$ROOT/docker-compose.envoy.yml")
NAME=charming-envoy-test-$$
SECRETS=$(mktemp -d)

# shellcheck disable=SC2329 # run by the trap below
finish() {
    docker ps -aq --filter "label=$NAME" | xargs -r docker rm -f -v >/dev/null 2>&1 || true
    docker network rm "$NAME" >/dev/null 2>&1 || true
    rm -rf "$SECRETS"
}
trap finish EXIT

# One certificate is the server's, Envoy's and the authority of both
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=charming -addext subjectAltName=DNS:charming \
    -keyout "$SECRETS/tls.key" -out "$SECRETS/tls.crt" 2>/dev/null
cp "$SECRETS/tls.crt" "$SECRETS/stack-ca.crt"
chmod 755 "$SECRETS"
chmod 644 "$SECRETS"/*

docker network create "$NAME" >/dev/null
docker run -d --label "$NAME" --network "$NAME" --network-alias charming \
    -v "$SECRETS:/secrets:ro" -e CHARMING_BASE_PATH=/charming \
    -e CHARMING_TLS_CERT=/secrets/tls.crt -e CHARMING_TLS_KEY=/secrets/tls.key \
    --name "$NAME-server" "$IMAGE" >/dev/null

# A count of Envoy's own, of its connections to Charming
count() { # admin port, name
    curl -sf "http://127.0.0.1:$1/stats?filter=^cluster.charming.$2\$" | sed 's/.*: //'
}

# Asks through one Envoy, leaves its connections with nothing on them until
# they are closed, and says which end closed them
check() { # number, configuration
    local name="$NAME-$1" config port admin closed_here closed_there
    config=$(realpath -- "$2")
    # Its administration, which says what it counts, on this computer alone
    docker run -d --label "$NAME" --network "$NAME" -p 127.0.0.1::443 -p 127.0.0.1::9901 \
        --sysctl net.ipv4.ip_unprivileged_port_start=0 \
        -v "$SECRETS:/etc/envoy/secrets:ro" -v "$config:/etc/envoy/envoy.yaml:ro" \
        --name "$name" "$ENVOY" envoy -c /etc/envoy/envoy.yaml -l error \
        --config-yaml 'admin: { address: { socket_address: { address: 0.0.0.0, port_value: 9901 } } }' >/dev/null
    port=$(docker port "$name" 443/tcp | sed 's/.*://')
    admin=$(docker port "$name" 9901/tcp | sed 's/.*://')
    local url="https://127.0.0.1:$port/charming/api/v1/version"
    for _ in $(seq 1 60); do
        ! curl -skf "$url" >/dev/null || break
        sleep 0.5
    done
    # Twenty at once, each on a connection of its own to Envoy
    local asked=()
    for _ in $(seq 1 20); do asked+=("$url" -o /dev/null); done
    curl -skf --http1.1 --parallel --parallel-immediate "${asked[@]}" || { echo "$2: Envoy did not answer." >&2; docker logs --tail 10 "$name" >&2; return 1; }
    for _ in $(seq 1 60); do
        [ "$(count "$admin" upstream_cx_active)" != 0 ] || break
        sleep 0.5
    done
    closed_here=$(count "$admin" upstream_cx_destroy_local)
    closed_there=$(count "$admin" upstream_cx_destroy_remote)
    echo "$2: of its idle connections to Charming, Envoy closed $closed_here and Charming $closed_there."
    if [ "$closed_there" != 0 ] || [ "$closed_here" = 0 ]; then
        echo "Envoy must close them all, sooner than Charming does (HEADER_TIME in serve.rs), or a request sent just then is lost." >&2
        return 1
    fi
}

status=0 pids=()
for config in "$@"; do
    check "${#pids[@]}" "$config" &
    pids+=($!)
done
for pid in "${pids[@]}"; do wait "$pid" || status=1; done
exit "$status"
