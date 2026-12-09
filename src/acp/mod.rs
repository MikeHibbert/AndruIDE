//! AndruIDE ACP client host — Phase 1.2 of docs/andruide_enhancements.md,
//! per docs/acp-integration-spec.md and Father's order of 7 Dec 2026.
//!
//! AndruIDE is the CLIENT; Andrew's `andrew.acp_server` is the agent.
//! The adapter boundary lives entirely in this tree — no ACP types ever
//! enter Andrew's internals (spec invariant). Permission/elicitation are
//! NEVER auto-answered: the modal is the only path back (gentle-shell
//! lesson 2; declared-work discipline, work_fb464e49b9).

pub mod client;
pub mod proto;
pub mod session;
pub mod spawn;

pub mod server;
