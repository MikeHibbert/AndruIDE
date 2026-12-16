//! WHY (declared-work discipline, work_fb464e49b9): the ACP server adapter
//! (work_8afdefdc75) is built and verified as a library target; exposing the
//! needed modules lets integration tests link them without the GPUI binary.
//! Declare the crate root EXACTLY as main.rs does (ops/probe/demo/mcp included,
//! 9 Dec 2026: first `cargo check` of the lib target failed with 162
//! E0432/E0433 errors because these modules were missing here); `renamed` and
//! `ui` stay gui-only (as in main.rs); crash is included via path.
#[path = "../agent/src/crash.rs"]
pub mod crash;

pub mod acp;
pub mod api;
pub mod capture;
pub mod cli;
pub mod cloud;
pub mod config;
pub mod demo;
pub mod instance;
pub mod fleet;
pub mod github;
pub mod mcp;
pub mod ops;
pub mod probe;
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub mod prune_log;
#[cfg(feature = "gui")]
pub mod renamed;
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub mod share;
pub mod shell_command;
pub mod skill;
pub mod update;
#[cfg(feature = "gui")]
pub mod ui;
pub mod util;
pub mod valley;
#[cfg(feature = "gui")]
pub mod voice;
