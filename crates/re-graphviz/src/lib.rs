//! `re-graphviz`: the parts of Graphviz's `dot` that this project needs, re-implemented in Rust and kept faithful to
//! the Graphviz revision recorded in `UPSTREAM`.
//!
//! * [`rank`]: the ranking phase (which layer every node is on).
//! * [`order`]: the ordering phase (crossing minimisation: the left-to-right position of every node in its layer).
//!
//! Both are pure functions of `(n, edges)`: nodes numbered in the order `dot` would create them, edges in file order,
//! numbers out. There is no dependency on anything else in this workspace, and none on Graphviz itself at run time.
//! What makes it a *port* and not an imitation is that ties are broken the way `dot` breaks them, so the result can be
//! compared with a real `dot` built from the same sources (`tools/compare/`). Read `README.md` before changing anything
//! here: this crate is not the place for improvements, only for staying faithful.

pub mod order;
pub mod rank;
