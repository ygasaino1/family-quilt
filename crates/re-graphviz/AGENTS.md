# crates/re-graphviz

A faithful Rust port of parts of Graphviz `dot`. **Read `README.md` in this directory before touching anything**; the
short version:

- **Do not improve it.** It exists to break ties exactly the way `dot` does. A change belongs here only if it follows
  upstream, and it is proven with `tools/compare` against a `dot` built from the revision in `UPSTREAM`.
- **Keep the bookkeeping true.** A new ported file needs a row in `UPSTREAM_PATHS` and a header that credits Graphviz,
  names the licence as recorded in `NOTICE`, and points at `UPSTREAM`. `tests/upstream.rs` fails if any of that rots.
- **The baseline moves only by hand** (`COMMIT` and `TAG` in `UPSTREAM`), after the Rust has been reviewed against
  upstream's changes. The daily workflow only reports; it never edits.
- The licence of this derived code (recorded as EPL 1.0 in `NOTICE`) is still to be checked before release. Do not
  decide that yourself; ask the owner.
- Tests: `cargo test -p re-graphviz` and `bash tools/test-upstream-check.sh`.
