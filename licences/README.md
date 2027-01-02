# Licence texts of crates which come without one

A built `charming-rpg` has other people's code in it, and most of their licences ask that their text goes with it. `scripts/third-party-licences.sh` gathers the texts from each crate as it was downloaded. A few crates are published with none, so theirs are here, and `crates.txt` says which crate each is for.

* `opentelemetry.txt`: `LICENSE` of [opentelemetry-rust](https://github.com/open-telemetry/opentelemetry-rust), at the commit 0.33.1 was published from
* `twilight.txt`: `LICENSE.md` of [twilight](https://github.com/twilight-rs/twilight), at the commit 0.18.0 was published from
* `pratt.txt`: [pratt](https://github.com/segeljakt/pratt) says "MIT" in its `Cargo.toml` and has no text anywhere, so this is the MIT licence's own text with the author its `Cargo.toml` names

Charming's own licences are `LICENSE-MIT`, `LICENSE-CC-BY` and `LICENSE-CC0`, beside this folder.

## When the check fails

`scripts/third-party-licences.sh --check` runs on a commit which changes `Cargo.lock`, and in CI.

* **A crate has no licence text**: find the text in the crate's repository, at the commit it was published from (`.cargo_vcs_info.json`, in the crate as downloaded, names it). Put it here, and add a line to `crates.txt`
* **A crate declares another licence than the line says**: read the new one, get its text again, and change the line
* **A line is for a crate which now has a text, or is no longer used**: remove it, and its file if no other line names it
