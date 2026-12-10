//! Library root (work_8afdefdc75-s1): exposes the ACP surface for the
//! Phase 1.1 server adapter and its hermetic integration tests.
//!
//! Declared-work discipline (work_fb464e49b9): declared edit — file, change,
//! reason. The [lib] target was added in Cargo.toml so `cargo test
//! --test acp_server` can link the adapter crate-independent of the binary;
//! the lib root re-exports the acp module that main.rs keeps private.

pub mod acp;

pub use acp::{client, proto, server, session, spawn};
