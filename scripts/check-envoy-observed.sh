#!/bin/sh
# deploy/envoy/envoy-observed.yaml is envoy.yaml with Envoy's metrics, access
# log and traces added (see Envoy's own metrics, log and traces in
# docs/server/stack.md). Each file marks what is its own between `observed:begin` and
# `observed:end`; with those cut out, the heading comments and the blank
# lines left, the two must be the same, so a change to one is made to both.
cd "$(dirname "$0")/.." || exit 1
bare() {
  awk '/observed:begin/ { skip = 1 } !skip && (started || !/^#/) { started = 1; print } /observed:end/ { skip = 0 }' "$1" | cat -s
}
if bare deploy/envoy/envoy.yaml | diff -u - /dev/fd/3 3<<EOT
$(bare deploy/envoy/envoy-observed.yaml)
EOT
then
  exit 0
fi
echo "deploy/envoy/envoy-observed.yaml has drifted from deploy/envoy/envoy.yaml: change both" >&2
exit 1
