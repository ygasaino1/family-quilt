# AGENTS.md: working on family-quilt

For coding agents that **develop** this project. The guide for AI assistants that *use* the app through MCP is a different
file, `crates/review/src/guide.md`, which the app serves itself; keep the two apart.

**family-quilt** is a local, offline desktop app for one family's tree: a Rust back end, a plain HTML/CSS/JS front end
(no framework, no build step), one SQLite file. The tree is drawn as a "quilt" (rows are people, columns are families,
after GeneaQuilts). AI assistants can read the tree and *propose* changes; a human approves every change in the app.

**Who it is for.** The users include elderly, non-technical family members: one executable they double-click, their own
window, plain-language labels and errors (no jargon, no HTTP codes), large click targets, a confirmation before anything
destructive. Agent features stay under Settings > "AI assistant (advanced)", out of the main flow. Windows first; keep
the core portable (no Windows-only code outside the window shell).

Start with `README.md` (status), `docs/decisions.md` (why things are the way they are; it is long, so search its
headings instead of reading it all), `docs/release-scope.md` (what ships in v1) and `docs/spec-prompt.md` (the original
specification: historical, parts are superseded, and `decisions.md` wins where they differ).

## Rules that do not bend

1. **Assistants propose, humans decide.** No tool or route lets an assistant approve, reject, edit or delete. Tests
   enforce it (`agent_cannot_edit_delete_approve_or_reject`, `mcp_has_exactly_eight_tools_and_no_way_to_approve_edit_or_delete`).
   Do not add one, not even "just for tests".
2. **Local and offline.** Bind 127.0.0.1 only; every request is host- and origin-checked (`host_guard`, `ui_guard`,
   `agent_guard` in `crates/server/src/lib.rs`, bearer token compared in constant time). No telemetry, no CDN, no network
   call at run time.
3. **Never lose data.** Soft delete only; every change writes revision history; removals are undoable; backups exist.
4. **No real family data in the repository**: not in tests, fixtures, screenshots or logs. Synthetic trees only
   (`gen_gedcom`).
5. **Secrets stay out of the repo, the logs and your replies**: the agent token, passwords, recovery keys, and any
   credential an owner pastes into a conversation. Hand a credential to the one command that needs it (for example a
   one-off `http.extraheader`), never write it into a config, a script or a commit, and remind the owner to revoke it.
6. **SQL lives only in `crates/store`, and every store function takes an `AccessContext` and filters its rows by it.**
   Future per-vault access depends on there being no exceptions.
7. **Migrations are numbered and append-only** (`crates/store/migrations`, listed in `schema.rs`). Add a new one rather
   than editing an old one; ask before re-baselining.

## Ask the owner first

Per-vault encryption or any multi-user feature · choosing a licence for new code (and the open check of the EPL terms
for the Graphviz port) · a runtime dependency on a non-Rust/JS binary · further symbols or colours in the quilt ·
reintroducing F/H column types · changing the family-derivation rule · anything that sends data off this machine ·
anything irreversible (deleting branches, force-pushing, rewriting history).

## How we work here

- **Development phase.** There are no real users until the owner announces release. Redesign freely and do not keep
  legacy shims for old callers (we removed `?pending=1` and `history_all` instead of aliasing them). When release is
  announced this changes: check with the owner.
- **Decisions are written down** in `docs/decisions.md`: a dated entry for every design decision, append-only (mark an
  older entry superseded instead of rewriting it). Update the README status, the MCP guide and the relevant
  `AGENTS.md` in the same commit as the change that makes them wrong.
- **New dependency?** It needs a line in the README's "Dependencies and why". Prefer a few lines of our own code (we
  wrote a small Base64 instead of adding a crate).
- **Bugs: test first.** Show the test failing, then fix it. After adding a guard test, break the guarded behaviour on
  purpose and watch the test fail, then restore it (a mutation check): a test that has never failed has not been shown
  to work.
- **Never say "passes" without running it.** Run the commands below, and say what you ran and what it printed. If
  something is flaky, rerun the identical code and find the cause; one run proves nothing either way.
- **Git.** Work on a feature branch and commit in logical steps with messages that say why and how it was verified (see
  `git log` for the style). Push branches freely, so work survives a session restart. Push to `main` only when the
  owner asks, as a fast-forward and never forced, then confirm remote and local are the same commit. Open pull requests
  only when asked. Local `main` can lag the remote: check before comparing.
- **Reporting.** Tell the owner what changed, what you verified, what you could not verify, and what needs deciding.
  Plain words, short, no narration of every step; correct your own earlier mistakes openly.

## Commands

```
cargo test --workspace --no-fail-fast
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p family-server --bin family-app        # opens the browser; add --features window for the native window
                                                   # options: --data <folder> --port <n> --browser --headless --mcp-stdio
node web/tests/keys.mjs                            # every UI string has a translation key (no browser needed)
FAMILY_APP=target/debug/family-app PLAYWRIGHT_PATH=<playwright> node web/tests/e2e.mjs   # browser tests; build first
bash crates/re-graphviz/tools/test-upstream-check.sh
```

The first build compiles SQLCipher and OpenSSL from source and takes minutes; later builds are fast.

## Gotchas (each one cost someone time)

- **CI is narrow.** `.github/workflows/windows.yml` runs only on pushes to `main` that touch `crates/**`, `web/**`,
  `Cargo.*`, `.cargo/**` or `tools/app-smoke.py`, and on manual dispatch. A branch gets no CI, so run everything locally.
  If you move directories, update that path filter or CI silently stops running.
- **The `window` feature is not built by default** (it needs GUI libraries). Code under `cfg(feature = "window")`
  (`crates/server/src/ui/window.rs`, parts of `main.rs`) is proven only by the Windows build.
- **Worktrees must not share a build directory.** Cargo trusts file times, so two worktrees on one `CARGO_TARGET_DIR`
  can link each other's compiled crates. Use a target directory per worktree, or `cargo clean -p <workspace crates>`.
- **Debug builds pile up.** Test binaries are large and old copies accumulate (7 GB once, which filled the disk and
  crashed the linker). `cargo clean -p family-server -p family-review ...` clears the workspace crates and keeps the slow
  dependencies; `CARGO_INCREMENTAL=0` keeps the incremental cache from growing.
- **The UI is compiled into the binary.** After editing `web/`, rebuild (or set `FAMILY_WEB_DIR` to serve from disk).
  `include_bytes!`/`include_str!` paths are relative to the source file, so moving a file breaks them.
- **Browser tests.** They need `family-app` and `gen_gedcom` built into the same directory (`target/debug`); results
  print at the end of the run; some checks are timing-sensitive on a slow machine (rerun before concluding).
  If Playwright's own browser download is blocked, point `PLAYWRIGHT_PATH` at a small shim that supplies an installed
  Chromium's `executablePath`.

## Where things live

```
crates/store        the only code that touches SQLite: schema, ids, fuzzy dates, names, history, passwords, backups
crates/families     people + links -> the quilt's family columns
crates/gedcom       GEDCOM import and export; synthetic trees for tests
crates/relate       "how are A and B related?"
crates/layout       row and column order for the quilt: our own engine, and dot.rs, the adapter to the port or a real dot
crates/re-graphviz  the faithful Rust port of Graphviz dot's ranking and ordering, with its upstream tracking
crates/review       proposals (validation, approval, review view, history), the agents' read model, the MCP guide
crates/server       agent/ (everything for AI assistants), ui/ (everything for the human), ops.rs (shared), main.rs
web/                the UI: plain JS modules, embedded at build time; web/tests has the browser tests
docs/               decisions (append-only), release scope, the spec (historical), reports
tools/, dist/       packaging helpers and the portable package files
.github/workflows   windows.yml (build, test, smoke, package) and upstream-watch.yml (daily Graphviz check)
```

Each of `crates/store`, `crates/review`, `crates/server`, `crates/layout`, `crates/re-graphviz` and `web/` has its own
`AGENTS.md` with the rules for that area; read it before changing files there.

## Contracts that tests guard (change them deliberately, and update tests and docs together)

- **The MCP surface.** Eight tools. `create_proposal`'s published schema must match what `submit.rs` accepts; every tool
  call is validated against its own schema; descriptions stay under 120 words; the guide names every tool and none that
  were removed.
- **One vocabulary for agents.** Sex in words (`male`, `female`, `other`, `unknown`); `status` is `verified`, `pending`
  or `all`; a link is always `{id, type, a, b, kind, subtype, status}`; long lists page with cursors, never offsets.
- **Both protocol eras** (2026-07-28 and the 2025 handshake revisions) in `crates/server/tests/protocol.rs`.
- **Graphviz bookkeeping** (`crates/re-graphviz/tests/upstream.rs`).
- **Translation keys.** Every visible string goes through `t(key)`.
