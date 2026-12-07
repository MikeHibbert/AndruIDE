//! ACP client pump: one JSON-RPC connection per session tab, id-mapped
//! request/response, plus an inbound feed of agent requests (permission,
//! elicitation) and `session/update` notifications.
//!
//! WHY the client/spawn split (gentle-shell pattern 1): the window never
//! reimplements the agent; it only speaks protocol. AndruIDE is the client;
//! Andrew's `andrew.acp_server` is the agent (Father's order, 7 Dec 2026).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use anyhow::Result;
use serde_json::json;
use tokio::sync::{mpsc, oneshot, Mutex};

use crate::acp::proto::{
    methods, ClientCapabilities, ElicitationRequest, InitializeResult, Message,
    PermissionRequest, SessionUpdatePayload,
};

/// Inbound events the session/UI layer consumes, in arrival order.
#[derive(Debug)]
pub enum Inbound {
    Update(SessionUpdatePayload),
    /// Carries the agent's request id: the modal's answer routes back via
    /// `respond_to_agent` with this id.
    Permission(u64, PermissionRequest),
    Elicitation(u64, ElicitationRequest),
    Closed,
}

/// The live ACP connection for one session tab. Cloneable handle; the pump
/// tasks own the child stdio.
#[derive(Clone)]
pub struct AcpClient {
    next_id: Arc<AtomicU64>,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<serde_json::Value>>>>,
    inbound_tx: mpsc::UnboundedSender<Inbound>,
    writer_tx: mpsc::UnboundedSender<String>,
}

impl AcpClient {
    /// Take ownership of a spawned agent's stdio; start the reader task
    /// (demux) and return `(client, inbound_feed)`. The feed yields
    /// agent requests and session updates in arrival order.
    pub fn start(
        child: crate::acp::spawn::ChildIo,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<Inbound>) {
        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<serde_json::Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (inbound_tx, inbound_rx) = mpsc::unbounded_channel::<Inbound>();
        let (writer_tx, writer_rx) = mpsc::unbounded_channel::<String>();

        // Writer: serialize outbound lines; drop stdin at shutdown.
        {
            // WHY: reader task below owns stdout+stderr; the writer takes
            // only stdin via partial move (ChildIo has no Drop impl).
            let mut stdin = child.stdin;
            let mut rx = writer_rx;
            tokio::spawn(async move {
                while let Some(line) = rx.recv().await {
                    if stdin.write_all(line.as_bytes()).await.is_err()
                        || stdin.write_all(b"\n").await.is_err()
                    {
                        break;
                    }
                    let _ = stdin.flush().await;
                }
            });
        }

        // Reader: demux responses / agent requests / updates. Garbage and
        // stderr never wedge the pump (per-command timeout lesson).
        {
            let mut child = child;
            let pending = pending.clone();
            let inbound_tx = inbound_tx.clone();
            tokio::spawn(async move {
                loop {
                    match child.read_line().await {
                        Ok(Some(line)) => {
                            let msg: Message = match serde_json::from_str(&line) {
                                Ok(m) => m,
                                Err(_) => continue,
                            };
                            if msg.is_request() {
                                Self::demux_agent_request(msg, &inbound_tx);
                            } else if msg.id.is_some() && msg.method.is_none() {
                                if let Some(tx) =
                                    pending.lock().await.remove(&msg.id.unwrap())
                                {
                                    let payload = msg.result.unwrap_or(json!({}));
                                    let _ = tx.send(payload);
                                }
                            } else if msg.method.as_deref()
                                == Some(methods::SESSION_UPDATE)
                            {
                                if let Some(params) = msg.params {
                                    if let Ok(u) = serde_json::from_value::<
                                        SessionUpdatePayload,
                                    >(params)
                                    {
                                        let _ = inbound_tx.send(Inbound::Update(u));
                                    }
                                }
                            }
                        }
                        Ok(None) | Err(_) => {
                            let _ = inbound_tx.send(Inbound::Closed);
                            break;
                        }
                    }
                }
            });
        }

        let client = Arc::new(Self {
            next_id: Arc::new(AtomicU64::new(1)),
            pending,
            inbound_tx,
            writer_tx,
        });
        (client, inbound_rx)
    }

    fn demux_agent_request(msg: Message, tx: &mpsc::UnboundedSender<Inbound>) {
        let params = msg.params.unwrap_or(json!({}));
        match msg.method.as_deref() {
            Some(m) if m == methods::REQUEST_PERMISSION => {
                if let Ok(r) = serde_json::from_value::<PermissionRequest>(params.clone()) {
                    let _ = tx.send(Inbound::Permission(msg.id.unwrap_or(0), r));
                }
                // Never auto-answer here — the modal is the only path back.
                // If a reply must flow, session.rs holds the request id.
            }
            Some(m) if m == methods::ELICITATION => {
                if let Ok(r) = serde_json::from_value::<ElicitationRequest>(params.clone()) {
                    let _ = tx.send(Inbound::Elicitation(msg.id.unwrap_or(0), r));
                }
            }
            _ => {}
        }
    }

    /// Public method surface for the session layer (session.rs calls these
    /// across the acp module boundary).
    pub async fn send(&self, method: &str, params: serde_json::Value) -> Result<u64> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let msg = Message::request(id, method, params.clone());
        self.writer_tx.send(serde_json::to_string(&msg)?)?;
        Ok(id)
    }

    /// Send a request and await its result value. The pending oneshot is
    /// registered BEFORE the line goes out: a fast agent response must not
    /// race the insert.
    pub async fn send_wait(
        &self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);
        let msg = Message::request(id, method, params);
        self.writer_tx.send(serde_json::to_string(&msg)?)?;
        Ok(rx.await?)
    }

    pub fn notify(&self, method: &str, params: serde_json::Value) -> Result<()> {
        let msg = Message::notification(method, params);
        self.writer_tx.send(serde_json::to_string(&msg)?)?;
        Ok(())
    }

    /// Answer an AGENT-initiated request (session/request_permission or
    /// session/elicitation) with the id the agent sent. This is the only
    /// path Father's click takes back to the agent — never auto-answered
    /// in the pump (gentle-shell lesson 2).
    pub fn respond_to_agent(&self, agent_request_id: u64, result: serde_json::Value) -> Result<()> {
        let msg = Message::response(agent_request_id, result);
        self.writer_tx.send(serde_json::to_string(&msg)?)?;
        Ok(())
    }

    pub async fn initialize(&self) -> Result<InitializeResult> {
        let caps = ClientCapabilities {
            plan: Some(json!({})),
            elicitation: Some(json!({})),
            terminal: Some(json!({})),
        };
        let result = self
            .send_wait(methods::INITIALIZE, serde_json::to_value(caps)?)
            .await?;
        Ok(serde_json::from_value(result)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_increase() {
        let n = AtomicU64::new(0);
        assert_eq!(n.fetch_add(1, Ordering::SeqCst), 0);
        assert_eq!(n.fetch_add(1, Ordering::SeqCst), 1);
    }
}

impl AcpClient {
    /// State-only stub for session state-machine tests: no child, no pumps.
    pub(crate) fn state_stub() -> Arc<AcpClient> {
        let (tx, _rx) = mpsc::unbounded_channel();
        let (wtx, _wrx) = mpsc::unbounded_channel();
        Arc::new(Self {
            next_id: Arc::new(AtomicU64::new(1)),
            pending: Arc::new(Mutex::new(HashMap::new())),
            inbound_tx: tx,
            writer_tx: wtx,
        })
    }
}
