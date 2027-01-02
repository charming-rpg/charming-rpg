#!/bin/bash
# Gathers the licences of everyone else's code in a built `charming-rpg` into
# one file, which goes with the command in a release: each crate in the
# command and in the page's modules, the page's own (web/vendor/), and Rust's
# standard library.
#
#   scripts/third-party-licences.sh FILE      writes it
#   scripts/third-party-licences.sh --check   writes nothing, and only says if
#                                             a crate has no text, without the
#                                             standard library's, which not
#                                             every toolchain carries
#
# It fails, naming each, if a crate has no licence text, in the crate as it
# was downloaded or in licences/ (see its README.md): a release goes out with
# every text, or not at all.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"
out=${1:?the file to write, or --check}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
LISTED=licences/crates.txt
VENDOR=crates/charming-rpg-server/web/vendor

# The crates whose code is in the command, each once: `name version|licence`.
# Those which only build or test it are not in it. The modules are built by
# scripts/build-module.sh, each with one feature
crates() {
    local tree=(cargo tree --color never --locked -e normal --prefix none --format '{p}|{l}')
    "${tree[@]}" -p charming-rpg-cli --target x86_64-unknown-linux-gnu
    local module
    for module in creation maps workshop; do
        "${tree[@]}" -p charming-rpg-wasm --target wasm32-unknown-unknown \
            --no-default-features --features "$module"
    done
}
# A crate of this repository says its path, and is Charming's own
crates >"$WORK/tree"
sed -E 's/ \(\*\)$//; s/ \(proc-macro\)//; /^$/d; /\(\//d; s/^([^ ]+) v/\1 /' "$WORK/tree" |
    LC_ALL=C sort -u >"$WORK/crates"
[ -s "$WORK/crates" ] || { echo "cargo tree named no crates" >&2; exit 1; }
# `cargo tree` needs no more than Cargo.lock for some crates: have them all
cargo fetch -q --locked

failed=0
wrong() { echo "$*" >&2; failed=1; }

# add FILE WHOSE: a text, kept once for all who have the same
mkdir "$WORK/texts" "$WORK/whose"
add() {
    local digest
    digest=$(tr -d '\r' <"$1" | sha256sum | cut -d' ' -f1)
    [ -e "$WORK/texts/$digest" ] || { tr -d '\r' <"$1" >"$WORK/texts/$digest"; echo "$digest" >>"$WORK/order"; }
    echo "$2" >>"$WORK/whose/$digest"
}

named=(-iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'unlicen[cs]e*')
while IFS='|' read -r crate licence; do
    name=${crate% *}
    dir=
    for found in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$name-${crate#* }"; do
        [ ! -d "$found" ] || dir=$found
    done
    [ -n "$dir" ] || { wrong "$crate is not among Cargo's downloads"; continue; }
    listed=$(grep -F "$name|" "$LISTED" | grep "^$name|" || true)
    # Its own text is at its top. One deeper is for a part of it from others,
    # and goes in too, but does not stand for the whole
    if [ -n "$(find "$dir" -maxdepth 1 -type f \( "${named[@]}" \) -print -quit)" ]; then
        [ -z "$listed" ] || wrong "$crate has a licence text of its own now: remove its line from $LISTED"
    elif [ -z "$listed" ]; then
        wrong "$crate ($licence) has no licence text: see licences/README.md"
    else
        IFS='|' read -r _ declared file <<<"$listed"
        [ "$declared" = "$licence" ] ||
            wrong "$crate declares $licence, where $LISTED has $declared: see licences/README.md"
        if [ -f "licences/$file" ]; then add "licences/$file" "$crate"
        else wrong "licences/$file, for $crate, is not there"; fi
    fi
    while IFS= read -r -d '' file; do
        part=$(dirname -- "${file#"$dir/"}")
        [ "$part" = . ] && part='' || part=" ($part)"
        add "$file" "$crate$part"
    done < <(find "$dir" -type f ! -name '*.rs' \( "${named[@]}" -o -iname 'notice*' -o -iname 'copyright*' \) -print0 | LC_ALL=C sort -z)
done <"$WORK/crates"
while IFS='|' read -r name _; do
    grep -q "^$name " "$WORK/crates" || wrong "$LISTED has a line for $name, which Charming does not use"
done < <(grep -v '^#' "$LISTED")
# The page's: each script there has its licence beside it
for script in "$VENDOR"/*.js; do
    name=$(basename "$script" .js)
    if [ -f "$VENDOR/LICENSE-$name" ]; then add "$VENDOR/LICENSE-$name" "$name, in the page"
    else wrong "$script has no licence text: $VENDOR/LICENSE-$name"; fi
done
[ "$failed" -eq 0 ] || exit 1
count=$(wc -l <"$WORK/crates")
if [ "$out" = --check ]; then
    echo "Each of $count crates has its licence's text"
    exit
fi

# Rust's own list for its standard library, which is part of every program,
# a web page here made plain text, with the texts it names and does not give
rust=$(rustc --print sysroot)/share/doc/rust
for file in COPYRIGHT-library.html licenses/{MIT,Apache-2.0,BSD-2-Clause,Unicode-3.0}.txt; do
    [ -f "$rust/$file" ] || { echo "This Rust has no $file in $rust: build with the Dockerfile's" >&2; exit 1; }
done
line() { printf '=%.0s' {1..78}; echo; }
{
    cat <<HEAD
Other people's code in charming-rpg, and its licences

Charming itself is under the MIT licence (LICENSE-MIT). The guide to its game
language, DSL.md, which the command carries, is under the Creative Commons
Attribution 4.0 International licence (LICENSE-CC-BY).

The command also has in it the code below, each under its own licence. Where
one gives a choice, every text is here. SQLite, which libsqlite3-sys carries,
is in the public domain.

HEAD
    sed -E 's/^([^|]*)\|(.*)$/\1: \2/' "$WORK/crates"
    for script in "$VENDOR"/*.js; do echo "$(basename "$script" .js), in the page"; done
    echo "Rust's standard library: MIT OR Apache-2.0, and as said at the end"
    while read -r digest; do
        echo; line
        LC_ALL=C sort -u "$WORK/whose/$digest"
        line; echo
        cat "$WORK/texts/$digest"
    done <"$WORK/order"
    echo; line; echo "Rust's standard library"; line; echo
    sed -E '/<title>/d; s/<[^>]*>//g; s/^ +$//; s/&#34;/"/g; s/&#39;/'"'"'/g; s/&#60;/</g; s/&#62;/>/g; s/&amp;/\&/g' \
        "$rust/COPYRIGHT-library.html" | cat -s
    for licence in MIT Apache-2.0 BSD-2-Clause Unicode-3.0; do
        echo; line; echo "$licence, as Rust's standard library names it"; line; echo
        cat "$rust/licenses/$licence.txt"
    done
} >"$out"
echo "$out: the licences of $count crates, the page's scripts and Rust's standard library"
