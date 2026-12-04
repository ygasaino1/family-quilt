# crates/server

The localhost server and the `family-app` binary. Read the root `AGENTS.md` first.

- `agent/`: everything an AI assistant touches: `rest.rs` (`/agent/v1`), `mcp.rs` (tools and `/agent/mcp`),
  `protocol.rs` (the pure MCP rules), `bridge.rs` (`--mcp-stdio`), `token.rs`.
- `ui/`: everything for the human: `mod.rs` (`/api`), `tree.rs` (first run, locked, open), `quilt.rs`, `web.rs` (the
  embedded files from `web/`), `window.rs` (the native window, only with the `window` feature).
- `ops.rs`: operations **both** doors call (the UI's search uses the agents' search). Keep door-specific logic out of it.
- `lib.rs`: the guards and the router. `/api` is same-origin browser requests only (plus a per-launch cookie in the
  window); `/agent` needs the bearer token; every request needs a local `Host`. There is no write route for agents beyond
  proposing, and the tests check it.

**Changing the MCP tools.** Put the logic in `ops.rs`; add the definition in `tool_definitions()` and the arm in
`call_tool` in `mcp.rs` (and a REST route in `rest.rs` if wanted). Give every argument a description and annotations
(`metadata_tests` enforce this and the 120-word limit); every call is validated against its own schema, so a wrong schema
makes good calls fail. Update `crates/review/src/guide.md` and `guide_reading.md`, the tool count in
`agent_door.rs`, and add a decision to `docs/decisions.md`. For `create_proposal` the schema must match `submit.rs`.

**Changing the protocol.** Edit `protocol.rs` (pure functions) and test it in `tests/protocol.rs` over real sockets. The
server is dual-era on purpose: 2026-07-28 requests are stateless and carry their revision in `_meta` and headers that
must match the body; the 2025 handshake still works and its session id is just the client's name, so there is no
session table. Check the published specification before changing anything; do not rely on memory.

**The bridge never opens the database.** It forwards to the running app and must say truthfully why it could not (app
not running, no answer in time, connection broke, token changed), and pass the app's JSON-RPC errors through unchanged.

Tests: `tests/common/mod.rs` (a server on a free port, raw HTTP, a caller per door), `agent_door.rs`, `ui_door.rs`,
`protocol.rs`, `quilt.rs`, `tree.rs`, `web.rs`. Code under `cfg(feature = "window")` is proven only by the Windows build.
