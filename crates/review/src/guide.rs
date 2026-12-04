//! The agent guide text (served at `/agent/v1/guide` and exposed as MCP resources; it is for AI assistants that use the app, not for developers: the developers' guide is `AGENTS.md` at the repository root).

pub const GUIDE: &str = include_str!("guide.md");

/// The short version for read-only work (served as `family-quilt://guide/reading` and `/agent/v1/guide/reading`).
pub const GUIDE_READING: &str = include_str!("guide_reading.md");
