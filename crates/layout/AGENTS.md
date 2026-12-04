# crates/layout

Row order and column order for the quilt. Read the root `AGENTS.md` first.

- `rank.rs`, `simplex.rs`, `order.rs`: **our own engine** (layers by network simplex on the person-family graph, then
  ordering by barycentre sweeps). It is tuned for the quilt and is not a port.
- `dot.rs`: the adapter. It feeds quilt data either to an installed Graphviz `dot` (`layout_with_dot`) or to the port
  (`layout_with_port`), and turns the answer back into row and column order.
- `score.rs`: the **fixed** scoring function of the quality gate (Gate E). Do not tune it to make our engine look
  better; engines are judged against it. Results and the reasoning are in `docs/layout-report.md` and `decisions.md`.
- The ported Graphviz code is **not** here. It is `crates/re-graphviz`, with its own rules (do not "improve" it).
- Tools: `cargo run --release -p family-layout --example bench_layout -- [people]` (speed), `examples/stability.rs`
  (how much a one-person edit reshuffles everyone else), `examples/layout_compare.rs` (the Gate E comparison, needs a
  real `dot`). Run them before and after a change to ranking or ordering and report the numbers.
- Tests: `cargo test -p family-layout`.
