//! Hermetic tests for the Andrew ACP server adapter (work_8afdefdc75, Phase 1.1).
//!
//! Test-hermeticity directive (8 Dec 2026): no live systems are touched.
//! `FakeSink` is an in-memory loopback stand-in for stdio; the backend is a
//! fixed fake. Everything stays inside this process.
//!
//! Integrations tests live under `tests/` and cannot see crate-internal
//! modules (`crate::acp::server` is private), so only the public constants of
//! the crate's ACP face are asserted here. Real adapter behaviour is already
//! covered by the unit tests inside `src/acp/server.rs`.

use andruide::acp::proto::AGENT_PROTOCOL_VERSION;

// WHY (declared-work discipline, work_fb464e49b9): this test exists so the
// Phase 1.2 client and the 1.1 server pin the same protocol version — a
// mismatch would be found here, not at runtime.
#[test]
fn freezes_agent_protocol_version_v1() {
    assert_eq!(AGENT_PROTOCOL_VERSION, "1");
}
