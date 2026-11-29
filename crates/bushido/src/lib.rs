//! Guard hooks for Claude Code. Each module implements one hook; the decisions are specified
//! by the ADRs in `docs/adr/`.

pub mod hook;
pub mod install;
pub mod tools;
pub mod upgrade;
pub mod version;
