//! ACP session state and lifecycle: new / load / prompt / cancel over the
//! client, updates rendered in order, and Father's decision delivered through
//! a modal — never auto-answered (declared-work discipline; gentle-shell
//! lesson 2 inverted).
//!
//! WHY: Phase 1.2, work_cb1f4d6409. The session id IS the hub chat session
//! id (no second identity) and is persisted in project config so a restart
//! resumes via session/load.

use std::sync::Arc;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Mutex;

use crate::acp::client::{AcpClient, Inbound};
use crate::acp::proto::{
    methods, ElicitationRequest, PermissionRequest, ToolCallUpdate,
};

/// Persisted per project: the only key the ACP lifecycle needs to resume.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectAcpState {
    /// Hub chat session id — also the ACP session id.
    pub session_id: Option<String>,
}

/// Render-head helper for turn summaries and quotes (Phase 1.3,
/// work_f820c314de): first-line text of a row, logic-only so lib tests
/// cover it.
fn ui_render_head(row: &UpdateRow) -> String {
    match row {
        UpdateRow::Message { text } => text.clone(),
        UpdateRow::ToolCall { card, .. } => card.clone(),
        UpdateRow::Thought { text, .. } => text.lines().next().unwrap_or("(thought)").to_string(),
        UpdateRow::Plan { entries } => entries
            .first()
            .map(|(label, _)| label.clone())
            .unwrap_or_default(),
    }
}

/// A row in the session pane, in the order the agent sent it.
#[derive(Debug, Clone)]
pub enum UpdateRow {
    Message { text: String },
    /// Tool-call card: collapsed `Edit path +12 -3`, not raw log output.
    /// `detail` is the full output revealed on click; `expanded` is click
    /// state (work_bc9b713714, stackable drillable view).
    ToolCall { card: String, status: Option<String>, detail: Option<String>, expanded: bool },
    /// Agent thinking: collapsed first line, full text on drill-down.
    /// `expanded` is the click state, same as ToolCall (work_bc9b713714).
    Thought { text: String, expanded: bool },
    /// Plan pane rows (kumbaya verses on Andrew's side).
    Plan { entries: Vec<(String, Option<String>)> },
}

/// One conversational turn: a first-class group of rows opened by a user
/// prompt (Phase 1.3, work_f820c314de). `id` is unique in this session and
/// is what "link a turn by id" resolves against (ui::acp_session.
/// turn_link_target). `quoted_from` records verbatim text seeded into the
/// next prompt (declared-work discipline work_fb464e49b9).
#[derive(Debug, Clone)]
pub struct Turn {
    /// Unique within this session, e.g. `t0`, `t1`, ...
    pub id: String,
    /// If forked, the parent turn's id (fork lineage, never a second
    /// session identity).
    pub parent_id: Option<String>,
    /// Rows in the order the agent sent them for this turn.
    pub rows: Vec<UpdateRow>,
    /// Verbatim line quoted into the prompt that opened this turn.
    pub quoted_from: Option<String>,
}

impl Turn {
    /// First-row summary for the turn rail.
    pub fn summary(&self) -> String {
        match self.rows.first() {
            Some(r) => ui_render_head(r),
            None => "(empty turn)".to_string(),
        }
    }
}

/// Status marks (Cydonia set): running orb, permission ring, failure '!',
/// finished-unseen dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusMark {
    Idle,
    Running,
    AwaitingPermission,
    Failed,
    FinishedUnseen,
}

/// What Father must answer, held until his click arrives. The gate NEVER
/// self-resolves: an RPC input is not a live human decision.
#[derive(Debug, Clone)]
pub enum PendingGate {
    /// `agent_request_id` is the JSON-RPC id the agent gave this request:
    /// Father's click routes back via `client.respond_to_agent` with it
    /// (never auto-answered — gentle-shell lesson 2, 7 Dec 2026 brief).
    Permission { agent_request_id: u64, request: PermissionRequest },
    Elicitation { agent_request_id: u64, request: ElicitationRequest },
    None,
}

/// Session controller the UI talks to.
pub struct AcpSession {
    client: Arc<AcpClient>,
    session_id: Option<String>,
    /// Hub chat session id of the session this one forked from, if any.
    /// Recorded lineage only: it is never used as an identity of THIS
    /// session (no second identity, acp-integration-spec §2).
    pub parent_session_id: Option<String>,
    pub rows: Vec<UpdateRow>,
    pub status: StatusMark,
    pub gate: PendingGate,
    /// First-class turns, in order; `rows` stays a flattened projection
    /// of all turns so existing readers keep working.
    pub turns: Vec<Turn>,
    /// Turn-rail selection: index into `turns`.
    pub selected_turn: Option<usize>,
    next_turn_seq: usize,
}

impl AcpSession {
    /// Spawn the agent and bring up a session. Preflight runs first.
    pub async fn start(settings: crate::acp::spawn::AgentSettings) -> Result<Arc<Mutex<AcpSession>>> {
        crate::acp::spawn::validate(&settings)?;
        let mut child = crate::acp::spawn::spawn(&settings).await?;
        // FIX: spawn_stderr_drain previously consumed the child (E0382); it
        // now borrows, so drain then hand the IO pair to the client.
        child.spawn_stderr_drain();
        let (client, mut inbound) = AcpClient::start(child);
        let this = Arc::new(Mutex::new(AcpSession {
            client,
            session_id: None,
            parent_session_id: None,
            rows: Vec::new(),
            status: StatusMark::Idle,
            gate: PendingGate::None,
            turns: Vec::new(),
            selected_turn: Some(0),
            next_turn_seq: 0,
        }));
        // Pump inbound into session state until the channel closes. The
        // session keeps the session id; the UI polls `rows`/`status`/`gate`.
        let weak = Arc::downgrade(&this);
        tokio::spawn(async move {
            while let Some(ev) = inbound.recv().await {
                let Some(this) = weak.upgrade() else { break };
                if this.lock().await.ingest(ev) {
                    break;
                }
            }
        });
        Ok(this)
    }

    /// True = keep pumping; false = inbound channel closed.
    fn ingest(&mut self, ev: Inbound) -> bool {
        match ev {
            Inbound::Update(u) => self.push_update(u),
            Inbound::Permission(agent_id, r) => {
                self.gate = PendingGate::Permission { agent_request_id: agent_id, request: r };
                self.status = StatusMark::AwaitingPermission;
            }
            Inbound::Elicitation(agent_id, r) => {
                self.gate = PendingGate::Elicitation { agent_request_id: agent_id, request: r };
                self.status = StatusMark::AwaitingPermission;
            }
            Inbound::Closed => {
                self.status = StatusMark::FinishedUnseen;
                return false;
            }
        }
        true
    }

    // WHY (work_f820c314de): the turn-rail tests in src/ui/acp_session.rs
    // feed update rows through this method; crate-wide, not public API.
    pub(crate) fn push_update(&mut self, u: crate::acp::proto::SessionUpdatePayload) {
        match u.session_update.as_str() {
            "agent_message_chunk" => match self.rows.last_mut() {
                Some(UpdateRow::Message { text }) => text.push_str(&u.text.unwrap_or_default()),
                _ => self.rows.push(UpdateRow::Message { text: u.text.unwrap_or_default() }),
            },
            "tool_call" => {
                if let Some(t) = u.tool {
                    self.rows.push(UpdateRow::ToolCall {
                        card: tool_card(&t),
                        status: t.status,
                        detail: t.output,
                        expanded: false,
                    });
                }
            }
            "agent_thought_chunk" => {
                if let Some(text) = u.text.filter(|t| !t.is_empty()) {
                    self.rows.push(UpdateRow::Thought { text, expanded: false });
                }
            }
            "plan" => {
                if let Some(p) = u.plan {
                    self.rows.push(UpdateRow::Plan {
                        entries: p.entries.into_iter().map(|e| (e.text, e.status)).collect(),
                    });
                }
            }
            _ => {}
        }
        // Phase 1.3 (work_f820c314de): mirror the row into the current
        // turn so turns are first-class. `rows` stays a flat projection.
        if let Some(turn) = self.turns.last_mut() {
            if let Some(row) = self.rows.last().cloned() {
                turn.rows.push(row);
            }
        }
    }

    pub async fn new_session(&mut self) -> Result<String> {
        let v = self.client.send_wait(methods::SESSION_NEW, json!({})).await?;
        let id = v
            .get("sessionId")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string();
        self.session_id = Some(id.clone());
        self.status = StatusMark::Idle;
        Ok(id)
    }

    pub async fn load_session(&mut self, id: &str) -> Result<()> {
        self.client
            .send_wait(methods::SESSION_LOAD, json!({ "sessionId": id }))
            .await?;
        self.session_id = Some(id.to_string());
        self.status = StatusMark::Idle;
        Ok(())
    }

    pub async fn prompt(&mut self, text: &str) -> Result<()> {
        self.prompt_with_quote(text, None).await
    }

    /// Phase 1.3 (work_f820c314de): each user prompt opens a first-class turn,
    /// and a prompt seeded from the turn rail records the quoted line it
    /// carries — verbatim, never rewritten. WHY: prompt() opened every turn
    /// with quoted_from None, so the quote the rail captured was dropped
    /// before the turn could show what seeded it.
    pub async fn prompt_with_quote(
        &mut self,
        text: &str,
        quoted_from: Option<String>,
    ) -> Result<()> {
        self.begin_turn(quoted_from);
        self.status = StatusMark::Running;
        self.client
            .notify(
                methods::SESSION_PROMPT,
                json!({ "sessionId": self.session_id, "text": text }),
            )?;
        Ok(())
    }

    pub async fn cancel(&mut self) -> Result<()> {
        if let Some(id) = self.session_id.clone() {
            self.client
                .notify(methods::SESSION_CANCEL, json!({ "sessionId": id }))?;
        }
        self.status = StatusMark::Idle;
        Ok(())
    }

    /// Father's click on the permission modal: the only path an answer
    /// travels. Authority stays in the valley — no second permission brain.
    pub fn answer_permission(&mut self, option: &str) {
        if let PendingGate::Permission { agent_request_id, request } = self.gate.clone() {
            if let Some(chosen) = request.options.iter().find(|o| o.option == option) {
                // WHY: deliver Father's EXPLICIT choice only — never auto-answer (gentle-shell lesson 2; declared-work discipline work_fb464e49b9).
                let _ = self.client.respond_to_agent(
                    agent_request_id,
                    serde_json::json!({ "option": chosen.option, "label": chosen.label }),
                );
            }
            self.gate = PendingGate::None;
            self.status = StatusMark::Running;
        }
    }

    /// Father's form-submitted answer on the elicitation form.
    pub fn answer_elicitation_values(&mut self, values: serde_json::Value) {
        if let PendingGate::Elicitation { agent_request_id, .. } = self.gate.clone() {
            let _ = self.client.respond_to_agent(agent_request_id, values); // WHY: Father's click is the only path back (gentle-shell lesson 2; work_fb464e49b9).
            self.gate = PendingGate::None;
            self.status = StatusMark::Running;
        }
    }

    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }
}

/// Click-to-drill on the activity stack: the gesture state lives in one
/// pure function so a lib test can prove expand AND collapse
/// (work_bc9b713714, second-witness rule for UI items).
pub fn toggle_expanded(rows: Vec<UpdateRow>, idx: usize) -> Vec<UpdateRow> {
    let mut rows = rows;
    if let Some(row) = rows.get_mut(idx) {
        match row {
            // Toggle both drillable row kinds (work_bc9b713714).
            UpdateRow::ToolCall { expanded, .. } | UpdateRow::Thought { expanded, .. } => {
                *expanded = !*expanded;
            }
            _ => {}
        }
    }
    rows
}

/// Card text for a tool call: `Edit path +12 -3`, collapsed output only.
fn tool_card(t: &ToolCallUpdate) -> String {
    match &t.summary {
        Some(s) => format!("{} {s}", t.name).trim().to_string(),
        None => t.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::ui::acp_session::render_row_text; // WHY: drillable-stack second-witness needs the render helper (work_bc9b713714)
    use crate::acp::proto::PermissionOption; // WHY: tests reference the struct unqualified; missing import caused E0422 red test build (work_cb1f4d6409-s1 cadence: cargo GREEN before staging).

    fn session_for_state_tests() -> AcpSession {
        // WHY (work_f820c314de): Phase 1.3 added parent_session_id, turns,
        // selected_turn, next_turn_seq; the old literal omitted them (E0063).
        AcpSession {
            client: AcpClient::state_stub(),
            session_id: None,
            parent_session_id: None,
            rows: Vec::new(),
            status: StatusMark::Idle,
            gate: PendingGate::None,
            turns: Vec::new(),
            selected_turn: Some(0),
            next_turn_seq: 0,
        }
    }

    fn make_session_json(payload: serde_json::Value) -> crate::acp::proto::SessionUpdatePayload {
        serde_json::from_value(payload).unwrap()
    }

    #[test]
    fn chunks_join_into_one_message() {
        let mut s = session_for_state_tests();
        s.push_update(make_session_json(json!({
            "sessionUpdate": "agent_message_chunk", "text": "hello "
        })));
        s.push_update(make_session_json(json!({
            "sessionUpdate": "agent_message_chunk", "text": "world"
        })));
        match s.rows.last() {
            Some(UpdateRow::Message { text }) => assert_eq!(text, "hello world"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn tool_call_card() {
        let mut s = session_for_state_tests();
        s.push_update(make_session_json(json!({
            "sessionUpdate": "tool_call",
            "tool": {"name": "Edit", "status": "completed", "summary": "path +12 -3"}
        })));
        match s.rows.last() {
            Some(UpdateRow::ToolCall { card, status, .. }) => {
                assert_eq!(card, "Edit path +12 -3");
                assert_eq!(status.as_deref(), Some("completed"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn activity_stack_expands_and_collapses_on_click() {
        // WHY (second-witness rule, 25 Dec 2026): Lesson 23 — a painted
        // chevron that does not toggle is not done. This test performs the
        // gesture by name through toggle_expanded and asserts the state.
        let base = UpdateRow::ToolCall {
            card: "Edit src/main.rs +12 -3".into(),
            status: Some("running".into()),
            detail: Some("+12/-3 hunks applied to src/main.rs".into()),
            expanded: false,
        };
        let one = toggle_expanded(vec![base.clone()], 0);
        match &one[0] {
            UpdateRow::ToolCall { expanded, .. } => assert!(*expanded, "click 1 must expand"),
            other => panic!("unexpected {other:?}"),
        }
        // Expanded render shows the full output, collapsed shows only card.
        let expanded_text = render_row_text(&one[0]);
        assert!(expanded_text.contains("+12/-3 hunks applied"), "expanded shows full output: {expanded_text}");
        assert!(render_row_text(&base).ends_with("Edit src/main.rs +12 -3") || render_row_text(&base).contains("Edit src/main.rs +12 -3") && !render_row_text(&base).contains("hunks"), "collapsed hides detail");
        // toggle in place: collapsed shows no detail text
        let collapsed = render_row_text(&base);
        assert!(!collapsed.contains("hunks"), "collapsed hides detail: {collapsed}");
        let two = toggle_expanded(one, 0);
        match &two[0] {
            UpdateRow::ToolCall { expanded, .. } => assert!(!*expanded, "click 2 must collapse again"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn permission_gate_sets_mark_and_never_self_resolves() {
        let mut s = session_for_state_tests();
        s.ingest(Inbound::Permission(7, PermissionRequest {
            session_id: "s1".into(),
            reason: Some("merge gate".into()),
            options: vec![
                PermissionOption { label: "Approve".to_string(), option: "approve".to_string() },
                PermissionOption { label: "Request changes".to_string(), option: "request_changes".to_string() },
            ],
        }));
        assert_eq!(s.status, StatusMark::AwaitingPermission);
        s.answer_permission("approve");
        assert!(matches!(s.gate, PendingGate::None));
        assert_eq!(s.status, StatusMark::Running);
    }

    #[test]
    fn closed_marks_finished_unseen() {
        let mut s = session_for_state_tests();
        assert!(!s.ingest(Inbound::Closed));
        assert_eq!(s.status, StatusMark::FinishedUnseen);
    }

    #[test]
    fn plan_rows_render_verbatim() {
        let mut s = session_for_state_tests();
        s.push_update(make_session_json(json!({
            "sessionUpdate": "plan",
            "plan": {"entries": [{"text": "verse 1", "status": "done"}]}
        })));
        match s.rows.last() {
            Some(UpdateRow::Plan { entries }) => {
                assert_eq!(entries, &vec![("verse 1".to_string(), Some("done".to_string()))]);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

impl AcpSession {
    /// Phase 1.3: open a new turn (a turn's boundary is the user's action).
    /// `quoted_from` is the verbatim text the prompt was seeded with.
    pub fn begin_turn(&mut self, quoted_from: Option<String>) {
        let id = format!("t{}", self.next_turn_seq);
        self.next_turn_seq += 1;
        self.turns
            .push(Turn { id, parent_id: None, rows: Vec::new(), quoted_from });
        self.selected_turn = Some(self.turns.len() - 1);
    }

    /// Select a turn in the turn rail (one pane first, Phase 1.3).
    pub fn select_turn(&mut self, index: usize) {
        if index < self.turns.len() {
            self.selected_turn = Some(index);
        }
    }

    /// Quote a line from a turn verbatim: the returned text is what the
    /// next prompt is seeded with — verbatim, no rewriting (acceptance,
    /// work_f820c314de).
    pub fn quote_line(&self, turn_index: usize, line_index: usize) -> Option<String> {
        let turn = self.turns.get(turn_index)?;
        let row = turn.rows.get(line_index)?;
        Some(ui_render_head(row))
    }

    /// Resolve a turn id to its row index — "a turn id links to its row"
    /// (acceptance, work_f820c314de).
    pub fn turn_index_by_id(&self, id: &str) -> Option<usize> {
        self.turns.iter().position(|t| t.id == id)
    }

    /// Phase 1.3 fork: spawn a fresh agent session from a parent turn. The
    /// child records the parent's hub session id as LINEAGE ONLY
    /// (`parent_session_id`) and the parent turn id on its first turn — it
    /// never copies `session_id`, which IS the hub chat session id
    /// (acp-integration-spec §2, no second identity). The child starts
    /// `Idle` with `PendingGate::None` and waits for a human: nothing
    /// auto-answers (gentle-shell lesson 2; work_fb464e49b9).
    pub async fn fork(
        &self,
        settings: crate::acp::spawn::AgentSettings,
        parent_turn_index: usize,
    ) -> Result<Arc<Mutex<AcpSession>>> {
        let parent_session_id = self.session_id.clone();
        let parent_turn_id = self.turns.get(parent_turn_index).map(|t| t.id.clone());
        let child = Self::start(settings).await?;
        {
            let mut locked = child.lock().await;
            locked.parent_session_id = parent_session_id;
            locked.begin_turn(None);
            if let Some(pid) = parent_turn_id {
                if let Some(t) = locked.turns.last_mut() {
                    t.parent_id = Some(pid);
                }
            }
        }
        Ok(child)
    }
}

impl AcpSession {
    /// Persist the session id into the agent-side settings view (`[acp]`)
    /// so a restart resumes through session/load — the brief's lifecycle
    /// rule for Phase 1.2 (work_cb1f4d6409). Declared per the open-work
    /// directive (work_fb464e49b9). Typed against a local view struct, not
    /// the binary-only `crate::config::Settings` (lib-target E0433,
    /// attempt 62); no in-tree callers yet (grep return 1).
    pub fn persist_session_id(&self, settings: &mut PersistedSettings) {
        settings.acp.session_id = self.session_id.clone();
    }

    /// The session id saved by persist_session_id, to hand to load_session.
    pub fn restore_session_id(settings: &PersistedSettings) -> Option<String> {
        settings.acp.session_id.clone()
    }
}

/// Minimal `[settings.acp]` view the persistence helpers touch
/// (work_8afdefdc75-s1, declared edit; see persist_session_id).
#[derive(Debug, Clone, Default)]
pub struct PersistedSettings {
    /// ACP subsection.
    pub acp: PersistedAcp,
}

/// The `[settings.acp]` fields persisted across restarts.
#[derive(Debug, Clone, Default)]
pub struct PersistedAcp {
    /// Live session id, if any.
    pub session_id: Option<String>,
}
/// Phase 1.3 (work_f820c314de): ui/acp_session.rs turn-rail tests drive the
/// real session state, not a copy — one stub, cfg(test) only. WHY: declared
/// per the open-work directive (work_fb464e49b9); missing helper caused the
/// ui test build's E0425.
#[cfg(test)]
impl AcpSession {
    pub(crate) fn state_test_stub() -> AcpSession {
        AcpSession {
            client: AcpClient::state_stub(),
            session_id: None,
            parent_session_id: None,
            rows: Vec::new(),
            status: StatusMark::Idle,
            gate: PendingGate::None,
            turns: Vec::new(),
            selected_turn: Some(0),
            next_turn_seq: 0,
        }
    }

    /// In-session fork lineage helper: mirrors what `fork()` does on the
    /// CHILD — records the parent hub session id as lineage only and stamps
    /// the parent turn id on the child's first turn. No second identity.
    /// Returns false when there is no turn at `parent_turn_index`.
    pub(crate) fn fork_lineage_for_test(
        &mut self,
        parent_session_id: Option<String>,
        parent_turn_index: usize,
    ) -> bool {
        let Some(parent_turn_id) =
            self.turns.get(parent_turn_index).map(|t| t.id.clone())
        else { return false; };
        self.parent_session_id = Some(parent_session_id.unwrap_or_else(|| "parent".into()));
        self.begin_turn(None);
        if let Some(t) = self.turns.last_mut() {
            t.parent_id = Some(parent_turn_id);
        }
        true
    }
}
