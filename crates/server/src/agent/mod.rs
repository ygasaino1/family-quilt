//! The agents' door: everything an AI assistant touches.
//!
//! * `rest`: the REST routes under `/agent/v1`.
//! * `mcp`: the MCP tools and the `/agent/mcp` endpoint (the tools are the whole surface: agents can only propose).
//! * `protocol`: the pure rules of speaking MCP in both eras (versions, errors, headers, discovery).
//! * `bridge`: the stdio server (`family-app --mcp-stdio`) that forwards tool calls to the running app.
//! * `token`: the bearer token and the endpoint file that tell a bridge where the app is.
//!
//! The operations behind the tools are in `crate::ops`, shared with the human UI's search.

pub mod bridge;
pub mod mcp;
pub mod protocol;
pub mod rest;
pub mod token;
