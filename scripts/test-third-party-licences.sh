#!/bin/bash
# Tests scripts/third-party-licences.sh: a release's licences have every
# crate's text, and it fails for one without, in a throwaway repository with
# stand-ins for cargo, its downloads and Rust's own list. In a second:
#
#   scripts/test-third-party-licences.sh
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
STAND=$(mktemp -d)
trap 'rm -rf "$STAND"' EXIT
export STAND CARGO_HOME=$STAND/cargo PATH=$STAND/bin:$PATH
mkdir -p "$STAND/bin" "$STAND/repo/scripts" "$STAND/sysroot/share/doc/rust/licenses"
# The command's crates are $STAND/command, and the modules' $STAND/module
cat >"$STAND/bin/cargo" <<'STUB'
#!/bin/bash
# In colour, as CI asks for by CARGO_TERM_COLOR, unless it is told not to be
colour='s/(\*)$/\x1b[2m(*)\x1b[0m/'
[[ "$*" != *"--color never"* ]] || colour=
tree() { sed "$colour" "$1"; }
case "$*" in
tree*charming-rpg-wasm*) tree "$STAND/module" ;;
tree*) tree "$STAND/command" ;;
esac
STUB
cat >"$STAND/bin/rustc" <<'STUB'
#!/bin/bash
echo "$STAND/sysroot"
STUB
chmod +x "$STAND/bin/cargo" "$STAND/bin/rustc"
rust=$STAND/sysroot/share/doc/rust
printf '%s\n' '<title>No</title>' '<p>The library&#39;s &#60;list&#62;</p>' >"$rust/COPYRIGHT-library.html"
for name in MIT Apache-2.0 BSD-2-Clause Unicode-3.0; do echo "Rust's $name" >"$rust/licenses/$name.txt"; done
cp "$ROOT/scripts/third-party-licences.sh" "$STAND/repo/scripts/"
cd "$STAND/repo"

crate() { mkdir -p "$CARGO_HOME/registry/src/index/$1"; } # name-version
text() { mkdir -p "$(dirname "$CARGO_HOME/registry/src/index/$1")"; echo "$2" >"$CARGO_HOME/registry/src/index/$1"; }
fresh() { # a repository where all is well
    rm -rf "$CARGO_HOME" licences crates
    mkdir -p licences crates/charming-rpg-server/web/vendor
    text one-1.0.0/LICENSE-MIT "One's text"
    text one-1.0.0/src/part/LICENSE "A part's text"
    text one-1.0.0/src/license.rs "not a licence"
    text two-2.0.0/COPYING "Two's text"
    crate bare-3.0.0
    echo "Bare's text" >licences/bare.txt
    printf '# A note\nbare|ISC|bare.txt\n' >licences/crates.txt
    touch crates/charming-rpg-server/web/vendor/page.js
    echo "The page's text" >crates/charming-rpg-server/web/vendor/LICENSE-page
    printf '%s\n' 'charming-rpg-cli v0.1.0 (/a/path)|MIT' 'one v1.0.0|MIT' 'one v1.0.0|MIT (*)' 'bare v3.0.0|ISC' >"$STAND/command"
    printf '%s\n' 'charming-rpg-wasm v0.1.0 (/a/path)|MIT' 'two v2.0.0 (proc-macro)|MIT OR Zlib' >"$STAND/module"
}
fail=0
has() { grep -qF -- "$1" "$STAND/out" || { echo "The file has no \"$1\""; fail=1; }; }
refused() { # what, and what it should say
    local said
    if said=$(scripts/third-party-licences.sh --check 2>&1); then
        echo "$1: it passed"; fail=1
    elif [[ "$said" != *"$2"* ]]; then
        echo "$1: it said \"$said\", not \"$2\""; fail=1
    fi
    ! scripts/third-party-licences.sh "$STAND/refused" >/dev/null 2>&1 && [ ! -e "$STAND/refused" ] ||
        { echo "$1: it wrote the file"; fail=1; }
}

fresh
scripts/third-party-licences.sh --check >/dev/null || { echo "It failed where all is well"; fail=1; }
scripts/third-party-licences.sh "$STAND/out" >/dev/null || { echo "It wrote nothing where all is well"; fail=1; }
for said in "one 1.0.0: MIT" "two 2.0.0: MIT OR Zlib" "bare 3.0.0: ISC" "One's text" "one 1.0.0 (src/part)" \
    "A part's text" "Two's text" "Bare's text" "The page's text" "The library's <list>" "Rust's Unicode-3.0"; do
    has "$said"
done
if grep -q 'a/path\|not a licence' "$STAND/out"; then echo "It lists Charming's own crates, or a source file"; fail=1; fi
[ "$(grep -c '^one 1.0.0: ' "$STAND/out")" = 1 ] || { echo "It lists a crate twice"; fail=1; }

fresh; rm "$CARGO_HOME/registry/src/index/two-2.0.0/COPYING"
refused "a module's crate with no text" "two 2.0.0 (MIT OR Zlib) has no licence text"
fresh; rm "$CARGO_HOME/registry/src/index/one-1.0.0/LICENSE-MIT"
refused "a crate with only a part's text" "one 1.0.0 (MIT) has no licence text"
fresh; sed -i 's/|ISC/|MIT/' licences/crates.txt
refused "a crate whose licence is not the one listed" "bare 3.0.0 declares ISC, where licences/crates.txt has MIT"
fresh; rm licences/bare.txt
refused "a listed text which is not there" "licences/bare.txt, for bare 3.0.0, is not there"
fresh; text bare-3.0.0/LICENSE "Its own"
refused "a listed crate with a text of its own" "bare 3.0.0 has a licence text of its own now"
fresh; echo 'gone|MIT|bare.txt' >>licences/crates.txt
refused "a listed crate which is not used" "a line for gone, which Charming does not use"
fresh; rm crates/charming-rpg-server/web/vendor/LICENSE-page
refused "a script of the page's with no text" "page.js has no licence text"
fresh; rm -r "$CARGO_HOME/registry/src/index/one-1.0.0"
refused "a crate not downloaded" "one 1.0.0 is not among Cargo's downloads"
fresh; rm "$rust/licenses/MIT.txt"
if scripts/third-party-licences.sh "$STAND/refused" >/dev/null 2>&1; then
    echo "It passed without Rust's own texts"; fail=1
fi
[ "$fail" -eq 0 ] && echo "scripts/third-party-licences.sh: all as expected"
exit "$fail"
