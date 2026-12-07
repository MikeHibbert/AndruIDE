//! ACP session pane view-model: what the cockpit shows for one ACP session
//! (Phase 1.2, work_cb1f4d6409, Father's order 7 Dec 2026). The pane renders
//! `acp::session::UpdateRow`s in the order the agent sent them, tool-call
//! cards collapsed (`Edit path +12 -3`), one plan pane per kumbaya, a
//! permission modal with the agent's options, and an elicitation form.
//!
//! WHY: brief decision 5 — the view-model is logic-only and testable under
//! cargo; the gpui 0.2.2 visual frame in `src/ui::root::render_acp_chat`
//! draws these structures. The agent process does the work; the window never
//! reimplements it (app-hosts-agent pattern).

use crate::acp::session::{PendingGate, StatusMark, UpdateRow};

/// What the pane shows right now. The gpui frame reads this each redraw;
/// a cheap snapshot, rows cloned in the order they arrived.
#[derive(Debug, Clone)]
pub struct PaneView {
    pub rows: Vec<UpdateRow>,
    pub status: StatusMark,
    pub session_id: Option<String>,
    /// Permission modal, alive only while a gate is pending.
    pub modal: Option<ModalView>,
    /// Elicitation form, alive only while an elicitation is pending.
    pub form: Option<ElicitationView>,
}

#[derive(Debug, Clone)]
pub struct ModalView {
    pub reason: Option<String>,
    /// (label, option-id) pairs exactly as the agent sent them. Father's
    /// click picks one; the pane never invents an answer and never
    /// auto-answers on his behalf (never-auto-answer rule, gentle-shell
    /// lesson 2; declared-work discipline work_fb464e49b9).
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct ElicitationView {
    pub title: Option<String>,
    /// (field-name, prompt) pairs exactly as the agent sent them.
    pub fields: Vec<(String, String)>,
}

/// Snapshot the view-model from session state.
pub fn view(
    rows: &[UpdateRow],
    mut status: StatusMark,
    session_id: Option<&str>,
    gate: &PendingGate,
) -> PaneView {
    let mut modal = None;
    let mut form = None;
    match gate {
        PendingGate::Permission { request, .. } => {
            modal = Some(ModalView {
                reason: request.reason.clone(),
                options: request
                    .options
                    .iter()
                    .map(|o| (o.label.clone(), o.option.clone()))
                    .collect(),
            });
        }
        PendingGate::Elicitation { request, .. } => {
            form = Some(ElicitationView {
                title: request.title.clone(),
                fields: request
                    .fields
                    .iter()
                    .map(|f| (f.name.clone(), f.label.clone()))
                    .collect(),
            });
        }
        PendingGate::None => {}
    }
    if matches!(gate, PendingGate::Permission { .. }) {
        status = StatusMark::AwaitingPermission;
    }
    PaneView {
        rows: rows.to_vec(),
        status,
        session_id: session_id.map(|s| s.to_string()),
        modal,
        form,
    }
}

/// Text for one update row. Tool calls render as collapsed cards
/// (`Edit path +12 -3`), never raw log lines (borrow pattern 3).
pub fn render_row_text(row: &UpdateRow) -> String {
    match row {
        UpdateRow::Message { text } => text.clone(),
        UpdateRow::ToolCall { card, status } => match status {
            Some(s) => format!("[{}] {}", s, card),
            None => card.clone(),
        },
        UpdateRow::Plan { entries } => entries
            .iter()
            .map(|(label, step)| match step {
                Some(s) => format!("{} {}", s, label),
                None => format!("☐ {}", label),
            })
            .collect::<Vec<_>>()
            .join(" · "),
    }
}

/// The mark glyph next to the pane title (Cydonia status-mark set):
/// running orb, permission ring, failure `!`, finished-unseen dot.
pub fn status_glyph(status: StatusMark) -> &'static str {
    match status {
        StatusMark::Idle => "◦",
        StatusMark::Running => "◉",
        StatusMark::AwaitingPermission => "◎",
        StatusMark::Failed => "!",
        StatusMark::FinishedUnseen => "•",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::proto::{ElicitField, ElicitationRequest, PermissionOption, PermissionRequest};

    fn perm_gate() -> PendingGate {
        PendingGate::Permission {
            agent_request_id: 7,
            request: PermissionRequest {
                session_id: "s1".into(),
                reason: Some("merge to main".into()),
                options: vec![
                    PermissionOption { label: "Approve".into(), option: "approve".into() },
                    PermissionOption { label: "Request changes".into(), option: "request_changes".into() },
                ],
            },
        }
    }

    #[test]
    fn permission_gate_sets_mark_and_never_self_resolves() {
        let pane = view(&[], StatusMark::Running, Some("s1"), &perm_gate());
        assert_eq!(pane.status, StatusMark::AwaitingPermission);
        let modal = pane.modal.expect("modal must appear for a permission gate");
        assert_eq!(modal.options.len(), 2);
        assert_eq!(modal.options[0], ("Approve".to_string(), "approve".to_string()));
        // No test here ever answers the gate: the answer is Father's click,
        // routed through the UI, never the view-model (never-auto-answer).
    }

    #[test]
    fn rows_render_in_agent_order_and_tool_calls_collapse() {
        let rows = vec![
            UpdateRow::Message { text: "Building".into() },
            UpdateRow::ToolCall { card: "Edit src/main.rs +12 -3".into(), status: Some("running".into()) },
            UpdateRow::Plan { entries: vec![("write proto".to_string(), None)] },
        ];
        let pane = view(&rows, StatusMark::Running, None, &PendingGate::None);
        assert_eq!(render_row_text(&pane.rows[0]), "Building");
        assert_eq!(render_row_text(&pane.rows[1]), "[running] Edit src/main.rs +12 -3");
        assert!(render_row_text(&pane.rows[2]).contains("write proto"));
    }

    #[test]
    fn elicitation_gate_shows_fields_verbatim() {
        let gate = PendingGate::Elicitation {
            agent_request_id: 9,
            request: ElicitationRequest {
                session_id: "s1".into(),
                title: Some("Branch name".into()),
                fields: vec![ElicitField {
                    name: "branch".into(),
                    label: "branch name for the PR".into(),
                    placeholder: Some("acp/...".into()),
                }],
            },
        };
        let pane = view(&[], StatusMark::Idle, Some("s1"), &gate);
        let form = pane.form.expect("form must appear for an elicitation");
        assert_eq!(form.fields[0].1, "branch name for the PR");
        assert!(pane.modal.is_none());
    }

    #[test]
    fn idle_no_gate_renders_plain_rows() {
        let pane = view(
            &[UpdateRow::Message { text: "done".into() }],
            StatusMark::FinishedUnseen,
            None,
            &PendingGate::None,
        );
        assert!(pane.modal.is_none() && pane.form.is_none());
        assert_eq!(status_glyph(pane.status), "•");
    }
}
