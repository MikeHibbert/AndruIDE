//! ACP v1 wire types (AndruIDE is the CLIENT; Andrew's `andrew.acp_server`
//! is the agent). Newline-delimited JSON-RPC 2.0 over stdio.
//!
//! WHY this file: Phase 1.2 of docs/andruide_enhancements.md, per
//! Father's order of 7 Dec 2026 ("yes get it underway") and
//! docs/acp-integration-spec.md. The adapter boundary stays here in
//! AndruIDE — no ACP types ever enter Andrew's internals (spec invariant).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// JSON-RPC 2.0 envelope. `params` for requests/notifications,
/// `result`/`error` for responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    #[serde(default = "default_jsonrpc")]
    pub jsonrpc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

fn default_jsonrpc() -> String {
    "2.0".into()
}

impl Message {
    pub fn request(id: u64, method: &str, params: Value) -> Message {
        Message { jsonrpc: "2.0".into(), id: Some(id), method: Some(method.into()), params: Some(params), result: None, error: None }
    }
    pub fn notification(method: &str, params: Value) -> Message {
        Message { jsonrpc: "2.0".into(), id: None, method: Some(method.into()), params: Some(params), result: None, error: None }
    }
    pub fn response(id: u64, result: Value) -> Message {
        Message { jsonrpc: "2.0".into(), id: Some(id), method: None, params: None, result: Some(result), error: None }
    }
    pub fn error_response(id: u64, error: RpcError) -> Message {
        Message { jsonrpc: "2.0".into(), id: Some(id), method: None, params: None, result: None, error: Some(error) }
    }
    pub fn is_request(&self) -> bool {
        self.id.is_some() && self.method.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

/// Request sent at connect time. Per the spec mapping, we advertise plan and
/// elicitation capability; terminal host-edge only, no client filesystem.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientCapabilities {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elicitation: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitializeResult {
    #[serde(rename = "protocolVersion")]
    pub protocol_version: String,
    #[serde(
        default,
        rename = "agentCapabilities",
        skip_serializing_if = "Option::is_none"
    )]
    pub agent_capabilities: Option<Value>,
}

/// `tool_call` update payload. Cards, not raw log lines (gentle-shell
/// lesson 3): the pane renders `Edit path +12 -3` style collapsed cards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallUpdate {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Full output text of the tool call, stored so the pane can drill
    /// from the collapsed card to the real output (work_bc9b713714,
    /// stackable drillable tool-call view).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

/// `plan` update payload — entries are kumbaya verses on Andrew's side.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanEntry {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanUpdate {
    pub entries: Vec<PlanEntry>,
}

/// One `session/update` payload, discriminated by the `update` key as ACP v1
/// does (`sessionUpdate`: agent_message_chunk | tool_call | plan).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionUpdatePayload {
    #[serde(rename = "sessionUpdate")]
    pub session_update: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolCallUpdate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanUpdate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionOption {
    pub label: String,
    /// e.g. approve | request_changes | stop (merge gate per the spec).
    pub option: String,
}

/// `session/request_permission` FROM the agent: Father's click is the only
/// valid answer — NEVER auto-answer (gentle-shell lesson 2, inverted: an RPC
/// input is not a live human decision).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    #[serde(rename = "sessionId")]
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub options: Vec<PermissionOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElicitationRequest {
    #[serde(rename = "sessionId")]
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub fields: Vec<ElicitField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElicitField {
    pub name: String,
    pub label: String,
    #[serde(default)]
    pub placeholder: Option<String>,
}

/// Typed view of methods we speak. Names match the spec's mapping table.
pub mod methods {
    pub const INITIALIZE: &str = "initialize";
    pub const SESSION_NEW: &str = "session/new";
    pub const SESSION_LOAD: &str = "session/load";
    pub const SESSION_PROMPT: &str = "session/prompt";
    pub const SESSION_CANCEL: &str = "session/cancel";
    pub const SESSION_UPDATE: &str = "session/update";
    pub const REQUEST_PERMISSION: &str = "session/request_permission";
    pub const ELICITATION: &str = "session/elicitation";
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_roundtrips() {
        let m = Message::request(1, methods::INITIALIZE, json!({"capabilities": {}}));
        let line = serde_json::to_string(&m).unwrap();
        let back: Message = serde_json::from_str(&line).unwrap();
        assert_eq!(back.method.as_deref(), Some("initialize"));
        assert_eq!(back.id, Some(1));
    }

    #[test]
    fn update_chunk() {
        let raw = r#"{"sessionUpdate":"agent_message_chunk","text":"hello"}"#;
        let u: SessionUpdatePayload = serde_json::from_str(raw).unwrap();
        assert_eq!(u.session_update, "agent_message_chunk");
        assert_eq!(u.text.as_deref(), Some("hello"));
    }

    #[test]
    fn update_tool_call() {
        let raw = r#"{"sessionUpdate":"tool_call","tool":{"name":"Edit","status":"completed","summary":"path +12 -3"}}"#;
        let u: SessionUpdatePayload = serde_json::from_str(raw).unwrap();
        let t = u.tool.unwrap();
        assert_eq!(t.name, "Edit");
        assert_eq!(t.summary.as_deref(), Some("path +12 -3"));
    }
}

/// Agent name the 1.1 server adapter answers as (work_8afdefdc75).
pub const AGENT_PROTOCOL_VERSION: &str = "1";
pub const AGENT_NAME: &str = "andrew.acp_server";
