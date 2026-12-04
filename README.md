# family-quilt

A local desktop app for a real family's genealogy: the **GeneaQuilts** matrix view (rows = people, columns = families), SQLite storage, non-biological parent links (adopted, foster, step, guardian, ...), an AI-agent-friendly review flow, and fast "how are A and B related?".

Status: **Phases 1 to 5 are done, and Phase 6 (polish and packaging) is in progress.** Done: the store, family derivation, GEDCOM, relationship finding, the layout engine, both HTTP doors with proposals and review, MCP, the quilt UI, and in Phase 6 the first-run wizard, passwords and lock, the native window (opened by hand on a real Windows machine on 2026-11-30: it opened and looked fine), and the portable Windows package. Still open: code signing, and the "after release" rows of `docs/release-scope.md` (Bring & Go, filters, timeline, PDF and DOT export, `.ped`/`.tip` import). Specification: `docs/spec-prompt.md`. Decisions: `docs/decisions.md`. Analysis of the original: `docs/geneaquilts-analysis.md`.

**Working on the code?** Read `AGENTS.md` (rules, commands, gotchas and where things live); each of `crates/store`, `crates/review`, `crates/server`, `crates/layout`, `crates/re-graphviz` and `web` has its own `AGENTS.md` too. That file is for coding agents; the guide for AI assistants that *use* the app is a different file, `crates/review/src/guide.md`.

## What exists today

| Crate | What it holds |
|---|---|
| `crates/store` (`family-store`) | schema + migrations, UUIDv7 ids, fuzzy dates, name search keys (any script), store layer with access context, revision history, in-memory graph snapshots, optional password protection (SQLCipher), recovery key, backups |
| `crates/families` | derives the quilt's family columns from people and links |
| `crates/gedcom` | GEDCOM 5.5.1 / 7.0 import and export, and a synthetic tree generator for tests and benchmarks |
| `crates/relate` | "how are A and B related?" on an in-memory graph, telling blood from non-blood paths |
| `crates/layout` | generation, row order and column order for the quilt: our own ranking and ordering, and the adapter that can use an installed Graphviz `dot` or the port below |
| `crates/re-graphviz` | a faithful Rust port of Graphviz `dot`'s ranking and ordering, with its upstream tracking and comparison tools (see its README) |
| `crates/review` | everything between "an agent sends JSON" and "the human approves it": validation, proposals, the review view, history, and the query side agents read through |
| `crates/server` | the localhost server and the `family-app` binary: `agent/` (everything for AI assistants: REST, the MCP endpoint and its protocol rules, the stdio bridge), `ui/` (everything for the human: its routes, the open tree, the quilt, the embedded web files, the window) and `ops.rs` (operations both doors call) |

```
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

Run it: `cargo run -p family-server --bin family-app` (opens the default browser; build with `--features window` for the native window). Options: `--data <folder>`, `--port <n>`, `--browser`, `--headless` (serve only, for tests), `--mcp-stdio` (the bridge for AI assistants).

First build compiles SQLCipher and OpenSSL from source (about 2-3 minutes; needs a C compiler and Perl). `--no-default-features --features plain-only` builds without SQLCipher; protected trees are then refused with `EncryptionUnavailable` (never silently written unencrypted).

## Architecture (Phase 1)

* **Only the store layer writes SQL.** Every public function takes an `AccessContext` (v1: `Everything`) so per-vault encryption can later filter in one place (`docs/future-vaults.md`).
* Every change to a person, name, link or place writes a `revision` row (before/after JSON).
* Soft deletes only. Nothing is ever `DELETE`d.
* Rules enforced in one transaction and again by CHECK/UNIQUE constraints: no cycles, no duplicate links, both people must exist, partnerships stored once.
* Family derivation, layout and relationship finding (later phases) work on `Store::load_graph`, an in-memory snapshot with integer indexes, so hidden data can simply be absent.
* Errors carry a stable `code()` and `params()`; the UI translates them (spec section 20).

### Password protection (spec section 16)
Random 256-bit data key encrypts the file (SQLCipher). `<tree>.keys` stores that key wrapped by the password (Argon2id) and by a one-time recovery key (XChaCha20-Poly1305). **Without the password or the recovery key the data cannot be recovered.** Protected status is read from the file header; backups of a protected tree are protected and carry a copy of the key file. See `docs/decisions.md` (Phase 1, items 1-3) for the trade-offs.

## AI assistants (MCP)

The app serves two doors on localhost: its own, for the UI, and one for AI assistants (`/agent/v1` as REST and `/agent/mcp` as MCP). An assistant can only **propose**: every change waits for you in the review screen, and no tool approves, rejects, edits or deletes. Eight tools: `search_people`, `list_people`, `get_person`, `find_relationship`, `get_graph`, `create_proposal`, `proposals`, `withdraw_proposal`.

Two ways in. `family-app --mcp-stdio` is a stdio server that forwards to the running app, for assistants that start a local program (the app must be open). Streamable HTTP at `http://127.0.0.1:<port>/agent/mcp` needs the bearer token from Settings > AI assistant (advanced), which also shows ready-made settings for common assistants.

The MCP endpoint is **dual-era**: it speaks the 2026-07-28 revision (stateless: each request names its revision and client, `server/discover` says what is supported) and the 2025-11-25 and 2025-06-18 handshake revisions. A request for any other revision gets the spec's `UnsupportedProtocolVersionError` (`-32022`) listing what is supported. The tool schemas are the contract (`create_proposal` publishes its complete shape), arguments are validated against them, and long lists page with cursors. The full guide an assistant reads is `crates/review/src/guide.md` (the app serves it as the MCP resource `family-quilt://guide`); the reasoning is in `docs/decisions.md`.

## Dependencies and why

| Crate | Why |
|---|---|
| `rusqlite` (+ `bundled-sqlcipher-vendored-openssl`) | SQLite with no system dependency; SQLCipher for optional encryption; OpenSSL vendored so Windows needs no system copy |
| `serde`, `serde_json` | revision snapshots, key file, later the HTTP API |
| `thiserror` | error type with stable codes |
| `tracing` | logging (never logs secrets) |
| `uuid` | UUID type, formatting and parsing (the v7 generator with a strict counter is our own, `ids.rs`) |
| `getrandom` | OS randomness for ids, keys, salts |
| `argon2` | password key derivation (pure Rust) |
| `chacha20poly1305` | wrapping the data key (pure Rust) |
| `zeroize` | secrets are wiped from memory after use |
| `unicode-normalization` | name search keys (accents, Persian/Arabic letter variants) |
| `tempfile` (dev) | tests |

Build tools: C compiler and Perl (OpenSSL), dev only.

## Licence
New code: MIT (`LICENSE`). No GeneaQuilts code is ported yet; when it is, the BSD notice goes into `NOTICE`, file headers and the About screen. Sample `.ged` files from the original are not shipped.

## Phase 4: dependencies added

- `axum` + `tokio`: the localhost HTTP server (spec section 4).
- `tracing-subscriber`: log output of the headless binary.
- `getrandom`: the agent token. (MCP sessions of the 2025 revisions carry the client name, so there is nothing to generate or store.)

The stdio bridge uses a hand-written localhost HTTP/1.1 client over `std::net::TcpStream` instead of an HTTP client crate (one fewer dependency; it only ever talks to 127.0.0.1).

## Phase 5: the user interface

The UI is plain HTML, CSS and JavaScript in `web/`, compiled into the executable (`crates/server/src/ui/web.rs`; set `FAMILY_WEB_DIR` to serve from disk while developing). It uses no framework, no CDN and no runtime download. No new Rust dependency was added in this phase.

Development-only (not shipped, not needed to build or run the app): **Playwright** drives a bundled Chromium for the browser tests.

```
cargo build -p family-server
FAMILY_APP=target/debug/family-app PLAYWRIGHT_PATH=$(npm root -g)/playwright node web/tests/e2e.mjs   # browser tests (build first: the UI is embedded)
node web/tests/keys.mjs                                              # every text key exists in locales/en.json
```

Screenshots from the browser tests (light, dark, pending, review panel) are in `docs/screenshots/`.

## Phase 6: dependencies added

`wry`, `tao` and `rfd`, all behind the optional `window` feature (`cargo build -p family-server --features window`): the native window (the operating system's web view), its event loop, and native file dialogs. Headless builds and tests do not need them or any GUI library.
