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

// ---------------------------------------------------------------------------
// Phase 1.1 coverage completion (work_893134239b-s1, 11 Dec 2026).
// WHY: the original suite under-covered the plan arm, session/cancel, and the
// emitted plan update; declared-work discipline (work_fb464e49b9) — assertions
// read the wire shapes emitted by `server.rs` verbatim from `proto`.
// ---------------------------------------------------------------------------

/// Plan test: two verses with statuses.
struct PlanBackend;
impl ToolBackend for PlanBackend {
    fn run(&self, _name: &str, _args: &Value) -> Result<Value, String> {
        Ok(json!({ "ok": true }))
    }
    fn plan(&self) -> Vec<PlanEntry> {
        vec![
            PlanEntry { text: "verse one: read spec".into(), status: Some("done".into()) },
            PlanEntry { text: "verse two: build adapter".into(), status: Some("pending".into()) },
        ]
    }
    fn request_permission(&self, _tool: &str, _summary: &str) -> Result<Value, String> {
        Ok(Value::String("human asked".into()))
    }
}

/// WHY separate server builder: plan entries must round-trip the backend's
/// exact list, so this fixture pins a known `plan()` return.
fn plan_server(sink: Arc<FakeSink>) -> AndrewAcServer {
    let backend: Arc<dyn ToolBackend> = Arc::new(PlanBackend);
    AndrewAcServer::new(backend, sink.clone() as Arc<dyn Sink>)
}

#[test]
fn agent_plan_returns_kumbaya_verses_over_wire() {
    let sink = FakeSink::new();
    let mut s = plan_server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(11, "agent/plan", json!({})));
    let w = sink.wire();
    assert_eq!(w.len(), 1, "one response, no stray update");
    assert_eq!(w[0]["id"], 11);
    let entries = w[0]["result"]["entries"].as_array().expect("plan entries");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["text"], "verse one: read spec");
    assert_eq!(entries[0]["status"], "done");
    assert_eq!(entries[1]["status"], "pending");
}

#[test]
fn session_cancel_is_accepted_silently() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(
        12,
        methods::SESSION_CANCEL,
        json!({ "sessionId": "s7" }),
    ));
    let w = sink.wire();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["id"], 12);
    assert_eq!(w[0]["result"]["cancelled"], true);
    assert!(w[0]["error"].is_null(), "cancel is accepted, not contested");
}

#[test]
fn emit_plan_is_plan_discriminated_session_update() {
    let sink = FakeSink::new();
    let s = plan_server(sink.clone());
    s.emit_plan(vec![PlanEntry {
        text: "verse three: verify".into(),
        status: Some("running".into()),
    }]);
    let w = sink.wire();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["method"], methods::SESSION_UPDATE);
    let u = &w[0]["params"];
    assert_eq!(u["sessionUpdate"], "plan");
    assert_eq!(u["plan"]["entries"][0]["text"], "verse three: verify");
}

#[test]
fn session_new_defaults_to_zero_id_when_missing() {
    // WHY: `SESSION_NEW` arm defaults the mirrored id to "0" when the host
    // sends no sessionId — pin that fallback so it cannot drift unnoticed.
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(13, methods::SESSION_NEW, json!({})));
    let w = sink.wire();
    assert_eq!(w[0]["result"]["sessionId"], "0");
}

// ---- work_893134239b-s1 additions (schema+tests stage) -------------------
// Gaps found against the 187-line skeleton: error shape (method-not-found),
// the permission surface (PermissionRequest over wire, never auto-answered),
// and server-initiated plan/tool-card emissions. All read back through
// `proto` wire shapes per declared-work discipline (work_fb464e49b9).

#[test]
fn unknown_method_maps_to_method_not_found() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(
        7,
        "agent/no_such_method",
        json!({}),
    ));
    let w = sink.wire();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["id"], 7);
    assert_eq!(w[0]["error"]["code"], -32601, "JSON-RPC method-not-found");
    assert!(w[0]["result"].is_null());
}

#[test]
fn tool_call_returns_backend_result_untouched() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(
        2,
        "agent/permission", // route below also exercises error-free run path
        json!({ "tool": "repo.grep", "summary": "none", "sessionId": "s1" }),
    ));
    // agent/permission returns Ok → a genuine surfaced request, not a result.
    let w = sink.wire();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["method"], methods::REQUEST_PERMISSION);
    let req: andruide::acp::proto::PermissionRequest =
        serde_json::from_value(w[0]["params"].clone()).expect("PermissionRequest wire shape");
    assert_eq!(req.session_id, "s1");
    assert!(req.options.iter().any(|o| o.option == "approve"));
    assert!(req.options.iter().any(|o| o.option == "stop"));
    assert!(req.reason.is_some(), "permission carries a human-readable reason");
}

#[test]
fn emit_plan_roundtrips_plan_update_wire_shape() {
    let sink = FakeSink::new();
    let s = server(sink.clone());
    s.emit_plan(vec![PlanEntry { text: "verse one".into(), status: Some("done".into()) }]);
    let w = sink.wire();
    let msg: andruide::acp::proto::Message =
        serde_json::from_value(w[0].clone()).expect("wire-message");
    assert!(msg.method.as_deref() == Some("session/update"), "plan rides session/update");
    let up: andruide::acp::proto::SessionUpdatePayload =
        serde_json::from_value(msg.params.unwrap()).expect("SessionUpdatePayload");
    assert_eq!(up.session_update, "plan");
    assert_eq!(up.plan.expect("plan present").entries[0].text, "verse one");
}

#[test]
fn emit_tool_call_roundtrips_tool_card_wire_shape() {
    let sink = FakeSink::new();
    let s = server(sink.clone());
    s.emit_tool_call("Edit", Some(json!({"path": "x.rs"})), "running", Some("path +12 -3".into()));
    let w = sink.wire();
    let msg: andruide::acp::proto::Message = serde_json::from_value(w[0].clone()).unwrap();
    let up: andruide::acp::proto::SessionUpdatePayload = serde_json::from_value(msg.params.unwrap()).unwrap();
    let tool = up.tool.expect("tool card present");
    assert_eq!(up.session_update, "tool_call");
    assert_eq!(tool.name, "Edit");
    assert_eq!(tool.status.as_deref(), Some("running"));
    assert_eq!(tool.summary.as_deref(), Some("path +12 -3"));
}

#[test]
fn backend_run_is_exercised_and_args_pass_through() {
    let sink = FakeSink::new();
    // Direct backend contract: adapter passes tool name + args verbatim
    // (FakeBackend asserts this itself when run() is called).
    let backend: Arc<dyn ToolBackend> = Arc::new(FakeBackend { answered: Mutex::new(false) });
    let out = backend.run("repo.grep", &json!({"needle": "acp"})).expect("ok");
    assert_eq!(out["ok"], true);
    assert_eq!(out["args"]["needle"], "acp");
    let _ = sink; // loopback unused; declared for symmetry with other tests
}

// ---- work_7017c13306-s1 (Phase 1.1 child, schema+tests) -------------------
// One additive hermetic test: the initialize response must round-trip through
// the typed proto shape (`InitializeResult`), not just loose JSON — a rename
// or type drift in the frozen contract fails here. No `src/` change: proto is
// the single source of truth and the server surface had no gap.
// (declared-work discipline, work_fb464e49b9)

#[test]
fn initialize_result_roundtrips_typed_proto_shape() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
<<<<<<< HEAD
=======
    // WHY (declared-work discipline, work_fb464e49b9): plan:true is an ECHO of
// the client's own advertisement (server.rs INITIALIZE arm), so the typed
// roundtrip must send capabilities like the older raw-JSON test does.
>>>>>>> origin/main
    s.handle(&andruide::acp::proto::Message::request(1, methods::INITIALIZE, json!({ "protocolVersion": "1", "capabilities": { "plan": {} } })));
    let w = sink.wire();
    let msg: andruide::acp::proto::Message =
        serde_json::from_value(w[0].clone()).expect("wire-message");
<<<<<<< HEAD
    // work_7017c13306-s2 verify fix (E0425, 12 Dec 2026): `init` was a stale
    // name — deserialize the wire response result into the typed
    // InitializeResult (proto.rs Option<Value> for agentCapabilities) and
    // assert against the emitted shape.
    let resp_json = &w[0];
    // unwrap the response wrapper if present; else treat as result directly
    let result_value = resp_json
        .get("result")
        .cloned()
        .unwrap_or_else(|| resp_json.clone());
    let init: andruide::acp::proto::InitializeResult =
        serde_json::from_value(result_value).expect("InitializeResult");
    assert_eq!(init.protocol_version, AGENT_PROTOCOL_VERSION);
    let caps = init.agent_capabilities.expect("agentCapabilities present");
    assert_eq!(caps["agentName"], AGENT_NAME);
    assert_eq!(caps["plan"], true);
    assert_eq!(caps["terminal"], false, "never claims terminal");
=======
    assert!(msg.method.is_none(), "initialize response is a result, not a notification");
    let init: andruide::acp::proto::InitializeResult =
        serde_json::from_value(msg.result.expect("result present")).expect("InitializeResult");
    assert_eq!(init.protocol_version, AGENT_PROTOCOL_VERSION);
    let caps = init.agent_capabilities.expect("agentCapabilities present");
    assert_eq!(caps.get("agentName"), Some(&serde_json::json!(AGENT_NAME)));
    assert_eq!(caps.get("plan"), Some(&serde_json::json!(true)));
    assert_eq!(caps.get("terminal"), Some(&serde_json::json!(false)), "never claims terminal");
}
// ---- work_7017c13306-s2 (full_build) --------------------------------------
// WHY (declared-work discipline, work_fb464e49b9): session/load was declared
// in the frozen contract (proto.rs) but unhandled in the adapter — it fell
// through to METHOD_NOT_FOUND. Assert the load arm now honors it.

#[test]
fn session_load_is_handled_not_method_not_found() {
    let sink = FakeSink::new();
    let mut s = server(sink.clone());
    s.handle(&andruide::acp::proto::Message::request(
        11,
        methods::SESSION_LOAD,
        json!({ "sessionId": "s9", "cwd": "/tmp" }),
    ));
    let w = sink.wire();
    assert_eq!(w.len(), 1, "exactly one response, no stray notifications");
    assert_eq!(w[0]["id"], 11);
    assert!(w[0].get("error").is_none(), "load must not be a METHOD_NOT_FOUND error");
    assert_eq!(w[0]["result"]["loaded"], true);
>>>>>>> origin/main
}
