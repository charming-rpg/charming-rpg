#!/bin/bash
# Makes a private certificate authority and a certificate for the local stack,
# in deploy/certs, unless they are there already. The certificate names the
# services on the stack's own network, and the names browsers use on this
# computer.
#
# The authority may sign for those names only (name constraints), so a
# developer who trusts it trusts it for nothing else, and its key is removed
# once it has signed, so nothing can sign with it again. To add a name, remove
# deploy/certs and run this again: it makes a new authority, to be trusted in
# place of the old one.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
DIR="${CHARMING_CERT_DIR:-$ROOT/deploy/certs}"
DAYS="${CHARMING_CERT_DAYS:-365}"

mkdir -p "$DIR"
if [ -f "$DIR/ca.crt" ] && [ -f "$DIR/tls.crt" ] && [ -f "$DIR/tls.key" ]; then
    echo "Certificates are already in $DIR."
    exit 0
fi

(
    umask 077
    openssl req -x509 -nodes -days "$DAYS" -newkey rsa:2048 \
        -subj "/CN=Charming local CA" \
        -addext "basicConstraints=critical,CA:true" \
        -addext "keyUsage=critical,keyCertSign,cRLSign" \
        -addext "nameConstraints=critical,permitted;DNS:localhost,permitted;DNS:charming,permitted;DNS:dex,permitted;IP:127.0.0.1/255.255.255.255" \
        -keyout "$DIR/ca.key" -out "$DIR/ca.crt"
    openssl genrsa -out "$DIR/tls.key" 2048
)
chmod 0644 "$DIR/ca.crt"
extensions=$(mktemp)
trap 'rm -f "$extensions" "$DIR/tls.csr" "$DIR/ca.srl" "$DIR/ca.key"' EXIT
cat > "$extensions" <<NAMES
basicConstraints = CA:FALSE
keyUsage = digitalSignature, keyEncipherment
extendedKeyUsage = serverAuth
subjectAltName = DNS:localhost, DNS:charming, DNS:dex, DNS:dex.localhost, IP:127.0.0.1
NAMES
openssl req -new -key "$DIR/tls.key" -subj "/CN=charming" -out "$DIR/tls.csr"
openssl x509 -req -in "$DIR/tls.csr" -CA "$DIR/ca.crt" -CAkey "$DIR/ca.key" \
    -CAcreateserial -days "$DAYS" -extfile "$extensions" -out "$DIR/tls.crt"
rm -f "$DIR/ca.key"
openssl verify -CAfile "$DIR/ca.crt" "$DIR/tls.crt" >/dev/null
echo "Certificates written to $DIR."
