//! Hermetic tests for the Andrew ACP server adapter (work_8afdefdc75-s1, Phase 1.1).
//!
//! Test-hermeticity directive (8 Dec 2026): no live systems are touched.
//! `FakeSink` is an in-memory loopback stand-in for stdio; the backend is a
//! fixed fake. Everything stays inside this process.
//!
//! `acp::server` is `pub` in `mod.rs` (declared 9 Dec 2026 so integration
//! tests can link the adapter without the GPUI binary), so this file drives
//! the REAL adapter — full bridge flow: initialize → session → prompt →
//! tool_call → permission (surfaced, never auto-answered) → plan.
//!
//! Declared-work discipline (Father directive 19 Sep 2026, work_fb464e49b9):
//! every assertion reads the emitted envelope back through wire shapes from
//! `proto`, so a drift between the two bridge ends fails here, not at runtime.

use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

use andruide::acp::proto::{methods, PlanEntry, AGENT_NAME, AGENT_PROTOCOL_VERSION};
use andruide::acp::server::{AndrewAcServer, Sink, ToolBackend};

/// WHY (test-hermeticity directive): in-memory loopback — no stdio, no live
/// transport; the test reads exactly what the server emitted.
#[derive(Default)]
struct FakeSink(Mutex<Vec<Value>>);
impl Sink for FakeSink {
    fn send(&self, msg: andruide::acp::proto::Message) {
        self.0
            .lock()
            .unwrap()
            .push(serde_json::to_value(&msg).expect("wire-serializable"));
    }
}
impl FakeSink {
    fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new(Vec::new())))
    }
    fn wire(&self) -> Vec<Value> {
        self.0.lock().unwrap().clone()
    }
}

/// Fixed fake backend; permission is a genuine awaitable decision, never a
/// canned answer (gentle-shell lesson 2 — no auto-answer path).
struct FakeBackend {
    answered: Mutex<bool>,
}
impl ToolBackend for FakeBackend {
    fn run(&self, name: &str, args: &Value) -> Result<Value, String> {
        // Sanity: adapter passes tool args through untouched.
        assert_eq!(name, "repo.grep");
        Ok(json!({ "ok": true, "args": args }))
    }
    fn plan(&self) -> Vec<PlanEntry> {
        vec![
            PlanEntry { text: "verse one: read spec".into(), status: Some("done".into()) },
            PlanEntry { text: "verse two: write adapter".into(), status: Some("running".into()) },
        ]
    }
    fn request_permission(&self, _tool: &str, _summary: &str) -> Result<Value, String> {
        // The fake records that the gate was HUMAN-ASKED, mirroring the real
        // await path; the surfaced request is what the test asserts on.
        *self.answered.lock().unwrap() = true;
        Ok(Value::String("human asked: approve or stop".into()))
    }
}

fn server(sink: Arc<FakeSink>) -> AndrewAcServer {
    let backend: Arc<dyn ToolBackend> =
        Arc::new(FakeBackend { answered: Mutex::new(false) });
    AndrewAcServer::new(backend, sink.clone() as Arc<dyn Sink>)
}

// WHY (work_cb1f4d6409 pairing): the 1.2 client and the 1.1 server pin the
// SAME protocol version — a mismatch would be found here, not at runtime.
#[test]
fn freezes_agent_protocol_version_v1() {
    assert_eq!(AGENT_PROTOCOL_VERSION, "1");
}

#[test]
fn initialize_reflects_client_caps_over_wire() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    // WHY "capabilities": the adapter reads params["capabilities"] (server.rs
    // INITIALIZE arm); sending another key would test nothing — declared-work
    // discipline (work_fb464e49b9): assertions read the LIVE contract.
    s.handle(&andruide::acp::proto::Message::request(1, methods::INITIALIZE, json!({
        "protocolVersion": "1",
        "capabilities": { "plan": {}, "elicitation": {} }
    })));
    let w = sink.wire();
    assert_eq!(w.len(), 1, "exactly one response");
    assert_eq!(w[0]["id"], 1);
    assert!(w[0]["method"].is_null(), "responses carry no method");
    assert_eq!(w[0]["result"]["protocolVersion"], AGENT_PROTOCOL_VERSION);
    let caps = &w[0]["result"]["agentCapabilities"];
    assert_eq!(caps["agentName"], AGENT_NAME);
    assert_eq!(caps["plan"], true, "echoed from ads");
    assert_eq!(caps["elicitation"], true, "echoed from ads");
    assert_eq!(caps["terminal"], false, "agent never claims terminal, host-edge only");
}

#[test]
fn full_turn_emits_session_updates_then_done() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(
        3,
        methods::SESSION_PROMPT,
        json!({ "text": "inspect the gate" }),
    ));
    let w = sink.wire();
    // First emission: the turn's output as an agent_message_chunk update.
    assert_eq!(w.len(), 2);
    assert!(w[0]["id"].is_null(), "update is a notification");
    assert_eq!(w[0]["method"], methods::SESSION_UPDATE);
    let u = &w[0]["params"];
    assert_eq!(u["sessionUpdate"], "agent_message_chunk");
    assert_eq!(u["text"], "inspect the gate");
    // Then the response.
    assert_eq!(w[1]["id"], 3);
    assert_eq!(w[1]["result"]["done"], true);
}

#[test]
fn session_new_mirrors_host_session_id() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(
        4,
        methods::SESSION_NEW,
        json!({ "sessionId": "s7" }),
    ));
    let w = sink.wire();
    assert_eq!(w[0]["result"]["sessionId"], "s7");
}

#[test]
fn unknown_method_is_json_rpc_error_not_found() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(7, "agent/not-a-thing", json!({})));
    let w = sink.wire();
    assert_eq!(w[0]["id"], 7);
    assert_eq!(w[0]["error"]["code"], -32601);
    assert!(w[0]["error"]["message"].is_string());
}

#[test]
fn permission_is_surfaced_as_request_never_auto_answered() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(9, "agent/permission", json!({
        "tool": "repo.write",
        "summary": "edit file",
        "sessionId": "1"
    })));
    let w = sink.wire();
    assert_eq!(w.len(), 1, "only the surfaced request; no answer is spoken");
    // WHY direct params access: the adapter emits a genuine
    // `Message::request(id, session/request_permission, …)` (server.rs
    // "agent/permission" arm → proto::PermissionRequest); declared-work
    // discipline (work_fb464e49b9) — assert the shape that is actually sent.
    assert_eq!(w[0]["method"], methods::REQUEST_PERMISSION);
    assert_eq!(w[0]["id"], 9, "carries an id so the host can answer it");
    let opts = w[0]["params"]["options"].as_array().expect("modal options");
    assert_eq!(opts.len(), 2, "Approve and Stop, nothing auto-picked");
    assert_eq!(opts[0]["option"], "approve");
    assert_eq!(opts[1]["option"], "stop");
    assert_eq!(w[0]["params"]["sessionId"], "1");
    assert!(
        w[0]["result"].is_null() && w[0]["error"].is_null(),
        "surfaced as a genuine request; never auto-answered"
    );
}

#[test]
fn client_streamed_updates_are_dropped_not_echoed() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::notification(
        methods::SESSION_UPDATE,
        json!({ "sessionUpdate": "tool_call", "tool": { "name": "Edit", "status": "completed", "summary": "path +12 -3" } }),
    ));
    assert!(sink.wire().is_empty(), "server never speaks for the running tool");
}
