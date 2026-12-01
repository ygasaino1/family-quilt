# re-graphviz

The parts of Graphviz's `dot` layout that family-quilt needs, re-implemented in Rust, kept **faithful** to one recorded
Graphviz revision. Nothing here depends on the rest of the workspace, and nothing needs Graphviz installed at run time.

| | |
|---|---|
| `src/rank.rs` | the ranking phase: which layer each node is on (network simplex and its helpers) |
| `src/order.rs` | the ordering phase: crossing minimisation, the left-to-right position of each node in its layer |
| `UPSTREAM` | the Graphviz release and commit this code follows (the *baseline*) |
| `UPSTREAM_PATHS` | the upstream files the code was taken from, which Rust file holds each, and the evidence it matches |
| `tools/upstream-check.sh` | compares upstream with the baseline, looking only at the paths in `UPSTREAM_PATHS` (its tests: `tools/test-upstream-check.sh`) |
| `tools/compare/` | runs this port and a real `dot` built from the same sources on random graphs and compares layers and orders |
| `examples/dotrank_cmp.rs` | the small program `compare.py` drives |
| `tests/upstream.rs` | keeps the bookkeeping above true (see below) |

## The rule for this crate

**Do not improve it.** The point is that ties are broken exactly the way `dot` breaks them, so layouts match what the
original GeneaQuilts gets from `dot`. Order of nodes, of edges and of list removals is preserved on purpose. A change
belongs here only if it follows upstream, and it is proven by `tools/compare` against a `dot` built from the revision
in `UPSTREAM`. Our own ranking and ordering (a different algorithm, tuned for the quilt) lives in `crates/layout`
(`rank.rs`, `order.rs`, `score.rs`); `crates/layout/src/dot.rs` is the adapter that feeds quilt data to this crate or to
an installed `dot`.

## Staying current

A scheduled workflow (`.github/workflows/upstream-watch.yml`, daily) runs `tools/upstream-check.sh`. If upstream
changed a file listed in `UPSTREAM_PATHS` since the baseline, it opens or updates one issue labelled `upstream-review`.
Review the Rust against those changes; when it has caught up, set `COMMIT` (and `TAG`) in `UPSTREAM` by hand. The
baseline never moves by itself.

When you port something new, add a row to `UPSTREAM_PATHS` (upstream path, Rust file, what was taken, evidence:
`H` named in the module header, `C` named in the commit message, `O` confirmed by running against a real `dot`).
`tests/upstream.rs` fails if a row names a file that does not exist, if a ported source file is not listed, or if its
header stops crediting Graphviz.

## Licence

This code is derived from Graphviz. `NOTICE` at the repository root records it as Eclipse Public License 1.0 and each
module header says so. That is why the manifest here has no `license` of its own (it is not simply the workspace's MIT)
and `publish = false`. Checking the EPL terms before release is still an open item (`docs/decisions.md`).

## Tests

`cargo test -p re-graphviz` (unit tests in the modules and `tests/upstream.rs`) and
`bash crates/re-graphviz/tools/test-upstream-check.sh`. Comparing against a real `dot` needs `dot` built from the
`UPSTREAM` sources; `tools/compare/README.md` has the recipe and is not part of CI.
