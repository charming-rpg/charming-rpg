# Study: Charming on Windows, without Docker

Date: 2026-11-23. A branch was read. Nothing was built or run on Windows; everything here comes from reading the tree. Where a claim was not checked, it says so.

The question: how feasible is a Windows installer which runs Charming without Docker, with PostgreSQL, Dex and the data files? And, for a small local install, would one self-contained executable, using SQLite for both databases, make sense?

## Summary

* Charming itself is easy to package. It is already one binary with the page built in, and very little in it is specific to Unix.
* The full stack (Charming, PostgreSQL, Dex) is feasible, in roughly 1-3 weeks. Most of the work is replacing what Docker and `scripts/setup.sh` do, and Dex is the main unknown.
* PostgreSQL is used in one place only: the users' store, `crates/charming-rpg-storage/src/users.rs`, behind the `UserStore` trait. A SQLite store is 2-4 days' work, and the existing test suite would check it.
* Dex can use SQLite instead of PostgreSQL. That removes PostgreSQL, but leaves two executables.
* One executable means taking Dex out, and building sign-in into Charming: about 1-2 weeks. It reverses "Charming never sees a password" (SERVER.md), so it is a design decision, not a port.
* The real limit is not packaging but who connects. OpenID Connect, and passwords in general, need HTTPS on a real address once players are on other computers.

Recommendation: for a small local Windows install, one `charming.exe` with a SQLite users' store and local accounts, as one Windows service. Keep OIDC, Dex and PostgreSQL as the hosted path. Build `SqliteUsers` first: it is cheap, tested by the existing suite, and useful whatever is decided next.

## 1. What Charming already has in its favour

* **One binary.** The page is built into `charming-rpg serve` (`include_str!` and `include_bytes!` in `crates/charming-rpg-server/src/web.rs`), `engine.wasm` included. The only data to ship is `content/`, and a game system published apart for a fifth edition game, with a game system published apart.
* **No system libraries.** rusqlite uses `bundled`, rustls uses ring (no OpenSSL), PostgreSQL is reached through the `postgres` crate, and the provider through `ureq`.
* **Little that is Unix-only.** The only `cfg(unix)` is SIGTERM in `crates/charming-rpg-server/src/serve.rs:47`, which falls back to Ctrl+C.
* **Files are portable.** Worlds are `<id>.db` and `<id>.members.json` (`crates/charming-rpg-server/src/worlds/mod.rs:229`, `members.rs:35`). The token write's `fs::rename` (`worlds/tokens.rs:69`) replaces the target on Windows too. No file in `content/`, a game system published apart or `web-tests/content/` has a name Windows refuses; the space in `Kinetic Campus` is fine.
* **Sign-in is optional.** Without `--oidc-issuer` the server needs no database and no Dex, and players join with world tokens (SERVER.md, Signing in).

## 2. Two shapes of installer, with the current design

### A: Charming alone, no sign-in

`charming.exe` and `content\` in Program Files, worlds in `%ProgramData%\Charming\worlds`, run as a service. A few days. Players join by world token. There are no users, character libraries, members, invitations or seat claims.

### B: The full stack

| Piece | On Windows | Effort |
|---|---|---|
| PostgreSQL | EDB publishes Windows zip binaries (PostgreSQL licence). Ship `postgres.exe`, `initdb`, `pg_ctl` and their DLLs, without pgAdmin. At install: `initdb`, `pg_ctl register` as a service, then what `deploy/postgres/init.sh` does. PostgreSQL will not run as an administrator, so the service needs its own account, e.g. NetworkService or a virtual account | Moderate, well trodden |
| Dex | As far as I know, Dex publishes container images only, not Windows binaries (not checked). With PostgreSQL storage it is pure Go, so `GOOS=windows go build ./cmd/dex` should work, but upstream does not test Windows (not checked). It is not a Windows service, so it needs a wrapper (WinSW, shawl). The theme and `deploy/dex/password.html` go in its `frontend.dir` | Moderate; the main unknown |
| Charming | A service wrapper, or a small service mode with the `windows-service` crate. Without one, a stop is a kill, and skips the 20-second graceful stop. SQLite survives that; requests under way are lost | Small |
| `scripts/setup.sh` | Uses bash, `openssl`, and Docker to run `htpasswd`. Its work (random secrets, bcrypt hashes for `deploy/dex/users.txt`, filling in Dex's configuration, certificates) moves into the installer, or better into a `charming setup` command in Rust, shared with Linux | Moderate |
| Installer | Inno Setup or WiX: three services, their order, firewall rules, upgrades, and an uninstall which keeps the data | Moderate |
| Build | Easiest on a Windows runner. Cross-compiling from Linux needs a C toolchain for rusqlite and ring (cargo-xwin or mingw). There is no CI in the repository yet | Small to moderate |

## 3. Who connects

This matters more than the packaging.

* **Only the person at that computer.** TLS can go. The server allows an issuer on plain HTTP on localhost (SERVER.md, Certificates), and browsers allow the PKCE hashing on localhost. Use `http://localhost:5556/dex`, not `dex.localhost`. In Docker the services find `dex.localhost` by a network alias. Browsers resolve `*.localhost` themselves, but whether Windows resolves `dex.localhost` for Charming's own lookups is not checked.
* **Players on other computers,** the usual case for a GM. The issuer must be an address their browsers can reach, over HTTPS, with a certificate they trust: a domain name, port forwarding and a real certificate, or a tunnel. An installer cannot provide that. Shipping a private CA would mean asking every player to install a root certificate, which they should not be asked to do.
* **On a home network over plain HTTP** (`http://192.168.x.x`), browsers treat the page as insecure. `crypto.subtle`, which PKCE needs, is not available there. Whether anything else on the page needs a secure context is not checked.

So the full stack makes sense on a machine with a public address. For a GM at home, shape A with a tunnel is far simpler. Section 6 covers a middle way.

## 4. Where PostgreSQL is used

Checked across the tree. Nothing has spread beyond the users' store:

* All the SQL is in `crates/charming-rpg-storage/src/users.rs` (`PostgresUsers`, 1312 lines).
* The server reaches it only through the `UserStore` trait (`users.rs:298`), as `Arc<dyn UserStore>` (`crates/charming-rpg-server/src/signin.rs:60`, `worlds/mod.rs:224`, `api/drafts.rs:109`, `api/offers.rs`, `api/edits.rs`).
* It is made in one place: `crates/charming-rpg-cli/src/main.rs:314`.
* The tests already cover more than one store. `crates/charming-rpg-storage/tests/users.rs` ("What every `UserStore` must do") runs the same checks on `MemoryUsers` and on `PostgresUsers`. A `SqliteUsers` drops straight in.
* The schema is seven migrations (`users.rs:24`), creating `users`, `characters`, `members`, `invites`, `placements` and `drafts`.
* `crates/charming-rpg-server/src/api/library.rs:26` refuses the NUL character because PostgreSQL cannot hold it. SQLite can, so that check could stay as it is.
* Dex has its own database, also in PostgreSQL, which Charming never touches.

## 5. Charming's users in SQLite

### What needs rewriting

| In `users.rs` | In SQLite |
|---|---|
| `JSONB` columns, read and written as `postgres::types::Json` | `TEXT` holding serde_json |
| `edits \|\| $9` and `jsonb_array_length(edits \|\| $9)` (taking a character back, around line 1277) | Append in Rust inside the transaction, or use `json_insert` |
| Statements which delete inside a `WITH`, e.g. `WITH released AS (DELETE FROM placements ...) DELETE FROM members ...`, in about five places, one with `UPDATE members ... FROM released` | SQLite cannot modify data inside a `WITH`, so each becomes two or three statements in one transaction |
| `SELECT 1 FROM characters ... FOR UPDATE` (around line 492), so a character cannot be placed while it is edited | Not needed: under `BEGIN IMMEDIATE`, write transactions run one at a time |
| `pg_advisory_xact_lock` and the `schema_version` table for migrations | `BEGIN IMMEDIATE`, and `PRAGMA user_version`, as the world files already use (`crates/charming-rpg-storage/src/lib.rs:283`) |
| `COLLATE "C"` | Drop it. SQLite's default comparison orders by bytes too, so the order stays the same (Ordering in docs/dsl/language-rules.md) |
| `SqlState::UNIQUE_VIOLATION` (claiming a seat, seating a character) | rusqlite's constraint violation error code |
| `statement_timeout`, `tcp_user_timeout`, the r2d2 pool of 8 | `busy_timeout`, and one connection or a small pool |
| `ON CONFLICT ... DO UPDATE`, `RETURNING`, the partial unique index `WHERE seated`, `CHECK` | Supported as written by the SQLite rusqlite bundles |
| `REFERENCES ... ON DELETE CASCADE` | Works, but only with `PRAGMA foreign_keys = ON` on every connection |

### Shape

* A `SqliteUsers` beside `PostgresUsers`, e.g. a `users.db` in the worlds folder, chosen by a `sqlite:` value of `--database-url`. Use WAL mode.
* Pre-alpha, so nothing needs migrating.
* Estimate: 2-4 days, with the shared test suite and the documents (SERVER.md, Users and their libraries).

### Costs

* A third store to keep in step: every new `UserStore` method is written three times.
* One writer at a time. That is fine for one table of players, and the reason to keep PostgreSQL for hosting.

## 6. Dex without PostgreSQL

Dex can keep its data in `sqlite3`. I believe that storage needs cgo (mattn/go-sqlite3), so building it for Windows needs mingw; not checked for v2.41.1. Its `memory` storage needs no cgo, but loses its signing keys and refresh tokens on a restart, so everyone signs in again.

Either way: two executables and no PostgreSQL. The issuer and HTTPS limits in section 3 still apply.

## 7. One executable: sign-in inside Charming

### What is already independent of Dex

After the provider's exchange, Charming makes its own session token (`SessionClaims` in `signin.rs`, signed with `--session-secret`). Everything after sign-in uses only that.

### What depends on Dex

The sign-in redirect with PKCE, the user's id and email from the provider's ID token, and refresh, which spends the provider's refresh token (SERVER.md, Signing in).

### A local accounts mode would add

* An `accounts` table in the same SQLite file, with password hashes: a new dependency such as argon2, which `cargo deny` must pass.
* A sign-in form on the page, and Charming's own refresh tokens.
* A way for the GM to add players and reset passwords on the page (Principles at the Table: never leave Charming).
* Tests on the page (`scripts/test-web.sh`) for the new sign-in.

Estimate: about 1-2 weeks, with the page and its tests.

### Against

* SERVER.md says "Charming never sees a password". This mode reverses that for local installs.
* Over plain HTTP on a home network, passwords cross the network in clear, whether Charming or Dex checks them. A local form needs no PKCE, so the `crypto.subtle` limit in section 3 does not apply to it, but the rest of the page's needs for a secure context are not checked.

### Then

The installer is trivial: one executable, `content\`, one service, one port, and its data in `%ProgramData%\Charming`.

## 8. Smaller things to check

* `check_image` in `crates/charming-rpg-dsl/src/load/maps.rs:572` splits on `/` only. On Windows a picture path like `..\x` or `C:\x` passes it. How the picture is read afterwards is not traced, so whether this lets a scenario read a file outside itself is unknown.
* `<id>.members.json` and the token files rely on the folder's permissions. On Windows that means an ACL on `%ProgramData%\Charming` at install.
* TLS to PostgreSQL is not built (SERVER.md). That is fine only while it listens on 127.0.0.1.

## 9. Suggested order

1. `SqliteUsers`, run by `crates/charming-rpg-storage/tests/users.rs` with the others.
2. A Windows build, ideally in CI, and the `check_image` path question.
3. Move `scripts/setup.sh`'s work into `charming setup`.
4. Decide whether Charming may hold passwords. If yes, local accounts, then the single-executable installer. If no, Dex with `sqlite3` storage, and a two-service installer.
