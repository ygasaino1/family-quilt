# crates/review

Everything between "an agent sends JSON" and "the human approves it", plus the agents' read model and their guide.
Read the root `AGENTS.md` first.

| File | Role |
|---|---|
| `submit.rs` | validates and stores a proposal: strict, all-or-nothing, every problem reported as `{path, code, message}` |
| `fields.rs`, `calendar.rs` | which fields may be changed and how values are read; dates in other calendars are converted here |
| `apply.rs`, `edit.rs`, `review.rs` | what the *human* does: approve or reject, correct a value in place, the review view. Only the UI door reaches these; the one thing an agent can reach in `apply.rs` is `withdraw`, for its own pending proposals |
| `history.rs` | the story of one record, paged; `user_confirmed` is worked out from the whole history |
| `query.rs` | the agents' read model: cards, `list_people`, `search_page`, the graph, `Scope` (`status`) |
| `guide.md`, `guide_reading.md` | the guide **for AI assistants** (embedded by `guide.rs`, served at `/agent/v1/guide` and as MCP resources) |

- **Agents never see storage codes.** Sex is `male`/`female`/`other`/`unknown` in results, filters and edits (`sex_word`,
  `agent_value`); codes are still accepted as input. Do not leak a new storage code into an agent-facing answer.
- **Never give agents a way to approve, reject or edit.** Rule 1 of the root file: nothing under `crates/server/src/agent` may call `apply.rs` (except `withdraw`) or `edit.rs`.
- **Paging is keyset, never offset** (search, `list_people`, a person's history, and the proposals list): offsets repeat or
  skip rows when the tree changes between pages. A cursor names exactly where to continue, and a cursor from another
  search is refused with a message that says what to do.
- **Errors tell the agent what to fix**, and unknown keys and bad values are errors, never silent defaults.
- **`submit.rs` exports the accepted key lists** (`TOP_KEYS`, `PERSON_KEYS`, ...). The MCP schema in
  `crates/server/src/agent/mcp.rs` is tested against them, so change both together.
- **The guide is written for assistants, not developers.** Keep it true whenever the surface changes; a server test
  fails if it stops naming a tool or names one that is gone.
- **Tests:** `cargo test -p family-review`. Each concern has its own file in `tests/` (listing, status, edge_shape,
  search_paging, history_paging, vocabulary, ...); add one for new behaviour.
