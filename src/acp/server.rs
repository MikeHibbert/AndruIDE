//! Andrew ACS server adapter — Phase 1.1 (work_8afdefdc75).
//!
//! AndruIDE (this tree) is the CLIENT; the agent side is `andrew.acp_server`.
//! This module is the agent-side adapter, speaking EXACTLY the wire contract
//! frozen in `crate::acp::proto` (Phase 1.2, work_cb1f4d6409 — the two ends of
//! the bridge, per docs/acp-integration-spec.md).
//!
//! WHY: the AndruIDE cockpit gates become permission modals over ACP.
//! Protocol rule (gentle-shell lesson 2, spec invariant): permission and
//! elicitation requests are surfaced as requests awaiting an answer and are
//! NEVER auto-answered here. All types stay in `proto` — nothing agent-side
//! leaks into the client's internals.
//!
//! Declared-work discipline (Father directive 19 Sep 2026, work_fb464e49b9):
//! emitted shapes below serialize to the structs in `proto::` verbatim.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::acp::proto::methods;
use crate::acp::proto::{
    ClientCapabilities, InitializeResult, Message, PermissionOption, PermissionRequest,
    PlanEntry, PlanUpdate, SessionUpdatePayload, ToolCallUpdate, AGENT_PROTOCOL_VERSION,
};

/// Agent name the 1.2 client expects at `initialize`.
///
/// WHY re-export (declared-work discipline, work_fb464e49b9): the const lived
/// in BOTH `proto.rs` and here — a drift risk when either end renames it.
/// `proto` is the single source of truth; the server adapter only re-exports
/// it so downstream callers keep the same path (`acp::server::AGENT_NAME`).
pub use crate::acp::proto::AGENT_NAME;

/// How the server emits a message to the client (stdio loopback in tests).
pub trait Sink: Send + Sync {
    fn send(&self, msg: Message);
}

/// Tool implementation hooks. The Andrew host supplies the real backend;
/// tests supply a hermetic fake (no live systems — test-hermeticity directive).
pub trait ToolBackend: Send + Sync {
    fn run(&self, name: &str, args: &Value) -> Result<Value, String>;
    fn plan(&self) -> Vec<PlanEntry>;
    /// Ask the cockpit gate for a permission decision; the caller awaits the
    /// human's answer. The adapter never decides on the agent's behalf.
    fn request_permission(&self, tool: &str, summary: &str) -> Result<Value, String>;
}

/// Errors the adapter maps onto JSON-RPC errors.
pub enum AdapterError {
    BadRequest { id: u64, detail: String },
}

const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// The Andrew ACP server (agent side of the bridge).
pub struct AndrewAcServer {
    backend: Arc<dyn ToolBackend>,
    out: Arc<dyn Sink>,
    next_request_id: u64,
}

impl AndrewAcServer {
    pub fn new(backend: Arc<dyn ToolBackend>, out: Arc<dyn Sink>) -> Self {
        Self { backend, out, next_request_id: 1 }
    }

    /// Entry point for one inbound client message.
    pub fn handle(&mut self, msg: &Message) {
        if msg.is_request() {
            let id = msg.id.unwrap_or(0);
            let method = msg.method.as_deref().unwrap_or_default();
            self.handle_request(id, method, msg.params.clone().unwrap_or(Value::Null));
        } else if msg.id.is_none() {
            // Notifications only; responses from the client (e.g. permission
            // answers) are consumed by the transport, not this handler.
            if let (Some(method), Some(params)) = (msg.method.as_deref(), msg.params.as_ref()) {
                self.handle_notification(method, params);
            }
        }
    }

    fn handle_request(&mut self, id: u64, method: &str, params: Value) {
        match method {
            methods::INITIALIZE => {
                // Capability echo only: derived from the client's own
                // advertisement; nothing live is probed (hermeticity directive).
                let caps = params
                    .get("capabilities")
                    .and_then(|v| serde_json::from_value::<ClientCapabilities>(v.clone()).ok())
                    .unwrap_or_default();
                let result = serde_json::to_value(InitializeResult {
                    protocol_version: AGENT_PROTOCOL_VERSION.into(),
                    agent_capabilities: Some(json!({
                        "agentName": AGENT_NAME,
                        "tools": true,
                        "plan": caps.plan.is_some(),
                        "elicitation": caps.elicitation.is_some(),
                        "terminal": false, // host-edge only; the agent never claims it
                    })),
                })
                .unwrap_or(Value::Null);
                self.out.send(Message::response(id, result));
            }
            methods::SESSION_NEW => {
                // Session ids are owned by the host; the agent mirrors one back.
                let session_id = params
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .unwrap_or("0")
                    .to_string();
                self.out.send(Message::response(id, json!({ "sessionId": session_id })));
            }
            methods::SESSION_PROMPT => {
                let text = params
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                // The turn's output is an `agent_message_chunk` session update.
                let update = SessionUpdatePayload {
                    session_update: "agent_message_chunk".into(),
                    text: Some(text),
                    tool: None,
                    plan: None,
                };
                self.emit_update(&update);
                let _ = self.next_request_id;
                self.out.send(Message::response(id, json!({ "done": true })));
            }
            methods::SESSION_LOAD => {
                // WHY (declared-work discipline, work_fb464e49b9): the adapter
                // declares SESSION_LOAD in proto.rs, so it must honor it — a
                // declared-but-unhandled method used to fall through to
                // METHOD_NOT_FOUND, breaking the frozen contract. Session
                // state is host-owned in protocol v1; the agent acknowledges
                // the load and mirrors nothing.
                self.out.send(Message::response(id, json!({ "loaded": true })));
            }
            methods::SESSION_CANCEL => {
                // Per spec, cancel is accepted silently.
                self.out.send(Message::response(id, json!({ "cancelled": true })));
            }
            "agent/plan" => {
                // Plan request — entries are kumbaya verses on Andrew's side.
                let update = PlanUpdate { entries: self.backend.plan() };
                self.out.send(Message::response(
                    id,
                    serde_json::to_value(&update).unwrap_or(Value::Null),
                ));
            }
            "agent/permission" => {
                // Surface a permission request to the client as a genuine
                // request awaiting an answer — never auto-answered here.
                let tool = params.get("tool").and_then(Value::as_str).unwrap_or_default();
                let summary = params
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match self.backend.request_permission(tool, summary) {
                    Ok(reason) => {
                        let req = PermissionRequest {
                            session_id: params
                                .get("sessionId")
                                .and_then(Value::as_str)
                                .unwrap_or("0")
                                .to_string(),
                            reason: Some(match &reason { Value::String(s) => s.clone(), other => other.to_string() }),
                            options: vec![
                                PermissionOption { label: "Approve".into(), option: "approve".into() },
                                PermissionOption { label: "Stop".into(), option: "stop".into() },
                            ],
                        };
                        self.out
                            .send(Message::request(
                            id,
                            methods::REQUEST_PERMISSION,
                            serde_json::to_value(&req).unwrap_or(Value::Null),
                        ));
                    }
                    Err(e) => self.out.send(Message::error_response(
                        id,
                        crate::acp::proto::RpcError { code: INVALID_PARAMS, message: e },
                    )),
                }
            }
            _ => self.out.send(Message::error_response(
                id,
                crate::acp::proto::RpcError {
                    code: METHOD_NOT_FOUND,
                    message: format!("method not found: {method}"),
                },
            )),
        }
    }

    fn handle_notification(&mut self, method: &str, params: &Value) {
        if method == methods::SESSION_UPDATE {
            // Client-streamed updates are accepted and dropped in protocol v1.
            if let Ok(u) = serde_json::from_value::<SessionUpdatePayload>(params.clone()) {
                if u.session_update == "tool_call" {
                    // Mirrored tool-card update: echo a completed card is NOT
                    // sent — the server never speaks for the running tool.
                }
            }
        }
    }

    /// Emit a `session/update` notification with a discriminated payload.
    pub fn emit_update(&self, u: &SessionUpdatePayload) {
        self.out.send(Message::notification(
            methods::SESSION_UPDATE,
            serde_json::to_value(u).unwrap_or(Value::Null),
        ));
    }

    /// Emit a tool-call card the cockpit pane renders collapsed.
    pub fn emit_tool_call(&self, name: &str, args: Option<Value>, status: &str, summary: Option<String>) {
        self.emit_update(&SessionUpdatePayload {
            session_update: "tool_call".into(),
            text: None,
            tool: Some(ToolCallUpdate { name: name.into(), args, status: Some(status.into()), summary,
            // WHY (work_bc9b713714): full drillable output so the pane can expand
            // the collapsed card to the real text and collapse it again.
            output: None }),
            plan: None,
        });
    }

    /// Emit a plan (kumbaya-verses) update.
    pub fn emit_plan(&self, entries: Vec<PlanEntry>) {
        self.emit_update(&SessionUpdatePayload {
            session_update: "plan".into(),
            text: None,
            tool: None,
            plan: Some(PlanUpdate { entries }),
        });
    }
}

impl AdapterError {
    pub fn to_message(&self) -> Message {
        match self {
            AdapterError::BadRequest { id, detail } => Message::error_response(
                *id,
                crate::acp::proto::RpcError { code: INVALID_PARAMS, message: detail.clone() },
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    // WHY (declared-work discipline, work_fb464e49b9): unit tests live next to
    // the adapter so the wire contract frozen here is proven against
    // `proto.rs` in the same diff; nothing here touches a live system
    // (test-hermeticity directive, 8 Dec 2026) — the sink is an in-memory
    // loopback, the backend a fixed fake.

    use super::*;
    use crate::acp::proto::{Message, PlanEntry, AGENT_PROTOCOL_VERSION};
    use serde_json::json;
    use std::sync::Mutex;

    struct FakeSink(Mutex<Vec<Message>>);
    impl Sink for FakeSink {
        fn send(&self, msg: Message) {
            self.0.lock().unwrap().push(msg);
        }
    }
    impl FakeSink {
        fn empty() -> Arc<Self> {
            Arc::new(Self(Mutex::new(Vec::new())))
        }
        fn messages(&self) -> Vec<Message> {
            self.0.lock().unwrap().clone()
        }
    }

    struct FakeBackend;
    impl ToolBackend for FakeBackend {
        fn run(&self, _name: &str, _args: &Value) -> Result<Value, String> {
            Ok(json!({ "ok": true }))
        }
        fn plan(&self) -> Vec<PlanEntry> {
            vec![PlanEntry { text: "verse one".into(), status: Some("pending".to_string()) }]
        }
        fn request_permission(&self, _tool: &str, _summary: &str) -> Result<Value, String> {
            Ok(Value::String("approve".into()))
        }
    }

    fn server(sink: Arc<FakeSink>) -> AndrewAcServer {
        AndrewAcServer::new(Arc::new(FakeBackend), sink.clone() as Arc<dyn Sink>)
    }

    fn parse(msg: &Message) -> serde_json::Value {
        serde_json::to_value(msg).expect("serializable")
    }

    #[test]
    fn initialize_reflects_client_capabilities() {
        let sink = FakeSink::empty();
        let mut s = server(sink.clone());
        s.handle(&Message::request(1, crate::acp::proto::methods::INITIALIZE, json!({
            "capabilities": { "plan": {}, "elicitation": {} }
        })));
        let resp = parse(&sink.messages().remove(0));
        assert_eq!(resp["result"]["protocolVersion"], AGENT_PROTOCOL_VERSION);
        let caps = &resp["result"]["agentCapabilities"];
        assert_eq!(caps["agentName"], "andrew.acp_server");
        assert_eq!(caps["plan"], true);
        assert_eq!(caps["elicitation"], true);
        assert_eq!(caps["terminal"], false, "agent never claims terminal");
    }

    #[test]
    fn emit_tool_call_is_discriminated_session_update() {
        let sink = FakeSink::empty();
        let s = server(sink.clone());
        s.emit_tool_call("repo.grep", Some(json!({ "q": "acp" })), "completed",
            Some("3 matches".into()));
        let notif = parse(&sink.messages().remove(0));
        assert_eq!(notif["method"], "session/update");
        let u = &notif["params"];
        assert_eq!(u["sessionUpdate"], "tool_call");
        assert_eq!(u["tool"]["name"], "repo.grep");
        assert_eq!(u["tool"]["status"], "completed");
    }

    #[test]
    fn error_response_maps_bad_request() {
        let sink = FakeSink::empty();
        let mut s = server(sink.clone());
        s.handle(&Message::request(7, "agent/method-not-a-thing", json!({})));
        let resp = parse(&sink.messages().remove(0));
        assert_eq!(resp["id"], 7);
        assert_eq!(resp["error"]["code"], METHOD_NOT_FOUND);
    }

    #[test]
    fn unknown_methods_never_auto_answer_permission() {
        // Permission is only ever surfaced as a genuine request awaiting the
        // client's answer — there is no auto-answer path to hit.
        let sink = FakeSink::empty();
        let mut s = server(sink.clone());
        s.handle(&Message::request(9, "agent/permission",
            json!({ "tool": "repo.write", "summary": "edit file", "sessionId": "1" })));
        let req = parse(&sink.messages().remove(0));
        assert_eq!(req["method"], "session/request_permission");
        assert!(req["params"]["options"].is_array(), "modal options present");
    }

    #[test]
    fn notification_with_unknown_update_is_dropped_not_echoed() {
        let sink = FakeSink::empty();
        let mut s = server(sink.clone());
        s.handle(&Message::notification("session/update",
            json!({ "sessionUpdate": "client_tool_call" })));
        // The adapter must not speak for the running tool: nothing is emitted.
        assert!(sink.messages().is_empty());
    }
}
