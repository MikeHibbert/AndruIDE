//! ACP session pane view-model: what the cockpit shows for one ACP session
//! (Phase 1.2, work_cb1f4d6409, Father's order 7 Dec 2026). The pane renders
//! `acp::session::UpdateRow`s in the order the agent sent them, tool-call
//! cards collapsed (`Edit path +12 -3`), one plan pane per kumbaya, a
//! permission modal with the agent's options, and an elicitation form.
//!
//! WHY: borrowed-shapes rule (brief decision 5) — this is logic only, so it
//! compiles and tests under the 1.85.1 toolchain; the gpui 0.2.2 visual
//! frame in `src/ui` draws these structures. The agent process does the
//! work; the window never reimplements it (app-hosts-agent pattern).

use crate::acp::session::{PendingGate, StatusMark, UpdateRow};

/// What the pane shows right now. The UI (gpui frame) reads this each
/// redraw; nothing in here blocks a runtime — it is a snapshot.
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
    /// (field-name, label) pairs exactly as the agent sent them.
    pub fields: Vec<(String, String)>,
}

/// Snapshot the view-model from session state. Cheap: clones the rows the
/// frame will draw, keeps ordering verbatim.
pub fn view(
    rows: &[UpdateRow],
    status: StatusMark,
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
                fields: request
                    .fields
                    .iter()
                    .map(|f| (f.name.clone(), f.label.clone()))
                    .collect(),
            });
        }
        PendingGate::None => {}
    }
    PaneView {
        rows: rows.to_vec(),
        status,
        session_id: session_id.map(str::to_string),
        modal,
        form,
    }
}

/// Text a pane draws for one row. Cards stay collapsed — output text lives
/// behind the card, never as raw log lines (gentle-shell card pattern).
pub fn render_row_text(row: &UpdateRow) -> String {
    match row {
        UpdateRow::Message { text } => text.clone(),
        UpdateRow::ToolCall { card, status } => match status.as_deref() {
            Some(s) => format!("[{s}] {card}"),
            None => card.clone(),
        },
        UpdateRow::Plan { entries } => {
            let mut out = String::from("plan:");
            for (text, status) in entries {
                out.push_str(&format!("\n  {} {}", status_marker(status), text));
            }
            out
        }
    }
}

fn status_marker(status: &Option<String>) -> &'static str {
    match status.as_deref() {
        Some("done") | Some("completed") => "✓",
        Some("failed") => "!",
        Some("running") | Some("pending") => "•",
        _ => " ",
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
    use crate::acp::proto::{ElicitationRequest, PermissionOption, PermissionRequest};

    #[test]
    fn permission_modal_lists_agent_options_verbatim() {
        let gate = PendingGate::Permission {
            agent_request_id: 7,
            request: PermissionRequest {
                session_id: "s1".into(),
                reason: Some("merge gate".into()),
                options: vec![
                    PermissionOption { label: "Approve".into(), option: "approve".into() },
                    PermissionOption { label: "Stop".into(), option: "stop".into() },
                ],
            },
        };
        let v = view(&[], StatusMark::AwaitingPermission, Some("s1"), &gate);
        let m = v.modal.expect("modal");
        assert_eq!(m.reason.as_deref(), Some("merge gate"));
        assert_eq!(
            m.options,
            vec![("Approve".into(), "approve".into()), ("Stop".into(), "stop".into())]
        );
    }

    #[test]
    fn elicitation_modal_renders_fields() {
        let gate = PendingGate::Elicitation {
            agent_request_id: 8,
            request: ElicitationRequest {
                session_id: "s1".into(),
                title: None,
                fields: vec![crate::acp::proto::ElicitField {
                    name: "branch".into(),
                    label: "Branch".into(),
                    placeholder: None,
                }],
            },
        };
        let v = view(&[], StatusMark::AwaitingPermission, None, &gate);
        assert_eq!(v.form.expect("form").fields, vec![("branch".into(), "Branch".into())]);
    }

    #[test]
    fn no_gate_no_modal() {
        let v = view(&[], StatusMark::Idle, None, &PendingGate::None);
        assert!(v.modal.is_none());
        assert!(v.form.is_none());
    }

    #[test]
    fn rows_render_in_order() {
        let rows = vec![
            UpdateRow::Message { text: "starting".into() },
            UpdateRow::ToolCall {
                card: "Edit path +12 -3".into(),
                status: Some("completed".into()),
            },
            UpdateRow::Plan {
                entries: vec![("verse 1".into(), Some("done".into()))],
            },
        ];
        let text: Vec<String> = rows.iter().map(render_row_text).collect();
        assert_eq!(text[0], "starting");
        assert_eq!(text[1], "[completed] Edit path +12 -3");
        assert_eq!(text[2], "plan:\n  ✓ verse 1");
    }

    #[test]
    fn status_glyphs_match_cydonia_set() {
        assert_eq!(status_glyph(StatusMark::Running), "◉");
        assert_eq!(status_glyph(StatusMark::AwaitingPermission), "◎");
        assert_eq!(status_glyph(StatusMark::Failed), "!");
        assert_eq!(status_glyph(StatusMark::FinishedUnseen), "•");
    }
}
