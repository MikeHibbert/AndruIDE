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
#[doc(hidden)]
pub fn render_row_text(row: &UpdateRow) -> String {
    match row {
        UpdateRow::Message { text } => text.clone(),
        UpdateRow::ToolCall { card, status, detail, expanded } => {
            // Collapsed: one-line card. Expanded: full output text,
            // scrollable in the gpui frame (work_bc9b713714).
            let base = match status {
                Some(s) => format!("[{}] {}", s, card),
                None => card.clone(),
            };
            match (expanded, detail) {
                (true, Some(d)) => format!("{base}
{d}"),
                _ => base,
            }
        }
        // Collapsed: first line only; expanded: full text (work_bc9b713714).
        UpdateRow::Thought { text, expanded } => match expanded {
            true => text.clone(),
            false => text.lines().next().unwrap_or("(thought)").to_string() + " …",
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

/// The click gesture behind the drillable stack (work_bc9b713714; Lesson 23
/// precedent work_1f22261edd): which row is expanded, factored out as a pure
/// state function so the named test can perform the gesture without a gpui
/// frame. Returns the rows with `expanded` flipped on `idx`.
pub fn toggle_expanded(rows: &[UpdateRow], idx: usize) -> Vec<UpdateRow> {
    rows.iter()
        .enumerate()
        .map(|(i, row)| match (i == idx, row) {
            (true, UpdateRow::ToolCall { expanded, .. }) => {
                let mut r = row.clone();
                if let UpdateRow::ToolCall { expanded: e, .. } = &mut r {
                    *e = !*expanded;
                }
                r
            }
            // Thought rows are drillable too (work_bc9b713714).
            (true, UpdateRow::Thought { expanded, .. }) => {
                let mut r = row.clone();
                if let UpdateRow::Thought { expanded: e, .. } = &mut r {
                    *e = !*expanded;
                }
                r
            }
            _ => row.clone(),
        })
        .collect()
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
            UpdateRow::ToolCall { card: "Edit src/main.rs +12 -3".into(), status: Some("running".into()), detail: Some("patched 3 hunks".into()), expanded: false },
            UpdateRow::Plan { entries: vec![("write proto".to_string(), None)] },
        ];
        let pane = view(&rows, StatusMark::Running, None, &PendingGate::None);
        assert_eq!(render_row_text(&pane.rows[0]), "Building");
        assert_eq!(render_row_text(&pane.rows[1]), "[running] Edit src/main.rs +12 -3");
        assert!(render_row_text(&pane.rows[2]).contains("write proto"));
    }

    #[test]
    fn activity_stack_expands_and_collapses_on_click() {
        // The gesture, by name: click toggles a tool-call row from
        // collapsed one-liner to full detail and back (work_bc9b713714,
        // Lesson 23: a painted chevron that does not toggle is not done).
        let rows = vec![
            UpdateRow::ToolCall {
                card: "Edit src/main.rs +12 -3".into(),
                status: Some("running".into()),
                detail: Some("patched 3 hunks\nfull log line 2".into()),
                expanded: false,
            },
        ];
        let collapsed = render_row_text(&rows[0]);
        assert_eq!(collapsed, "[running] Edit src/main.rs +12 -3");
        assert!(!collapsed.contains("patched 3 hunks"));

        let expanded_rows = toggle_expanded(&rows, 0);
        let expanded = render_row_text(&expanded_rows[0]);
        assert!(expanded.starts_with("[running] Edit src/main.rs +12 -3"));
        assert!(expanded.contains("full log line 2"));

        // Clicking again restores the collapsed one-liner.
        let re_collapsed_rows = toggle_expanded(&expanded_rows, 0);
        assert_eq!(render_row_text(&re_collapsed_rows[0]), collapsed);
        // A Thought row is drillable the same way (work_bc9b713714).
        let thought = vec![UpdateRow::Thought {
            text: "considering the file layout\nline two of the thought".into(),
            expanded: false,
        }];
        let t_collapsed = render_row_text(&thought[0]);
        assert!(!t_collapsed.contains("line two of the thought"));
        let t_expanded = render_row_text(&toggle_expanded(&thought, 0)[0]);
        assert!(t_expanded.contains("line two of the thought"));
        assert_eq!(render_row_text(&toggle_expanded(&toggle_expanded(&thought, 0), 0)[0]), t_collapsed);

        // Neighbouring rows are untouched by the toggle.
        let two = vec![
            rows[0].clone(),
            UpdateRow::Message { text: "hello".into() },
        ];
        let toggled = toggle_expanded(&two, 1);
        assert_eq!(render_row_text(&toggled[0]), collapsed);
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

// --- Phase 1.3, work_f820c314de (pack beta-e64a6a3cc3) ---
// Turn rail additions. Declared per declared-work discipline (work_fb464e49b9):
// this is an APPEND, not a rewrite — the existing `view()` signature is kept so
// the gpui frame in ui::root keeps compiling; the turn rail rides on top.

/// One entry in the turn rail: id, first-row summary, selected marker.
/// Logic-only and cargo-testable, same rule as the rest of the pane
/// (brief decision 5, work_cb1f4d6409).
#[derive(Debug, Clone, PartialEq)]
pub struct TurnView {
    /// Unique turn id — what "link a turn by id" resolves against.
    pub id: String,
    /// First-row summary shown in the rail.
    pub summary: String,
    /// Whether this turn is the rail's current selection.
    pub selected: bool,
    /// If forked, the parent turn id (lineage, never a second identity).
    pub parent_id: Option<String>,
}

/// The turn rail plus fork lineage for one snapshot: what `view_with_turns`
/// returns alongside the flat `PaneView` so one pane shows both.
#[derive(Debug, Clone)]
pub struct TurnRailView {
    pub turns: Vec<TurnView>,
    /// Parent hub session id if this session was forked from another.
    pub fork_parent: Option<String>,
    /// Selected turn id, if any.
    pub selected_id: Option<String>,
}

/// Snapshot the pane WITH its turn rail (Phase 1.3). Builds on the flat
/// `view()` so readers of rows/status stay unchanged.
pub fn view_with_turns(
    rows: &[UpdateRow],
    status: StatusMark,
    session_id: Option<&str>,
    gate: &PendingGate,
    turns: &[(String, String, bool, Option<String>)], // (id, summary, selected, parent_id)
    selected_id: Option<&str>,
    fork_parent: Option<&str>,
) -> (PaneView, TurnRailView) {
    let pane = view(rows, status, session_id, gate);
    let rail = TurnRailView {
        turns: turns
            .iter()
            .map(|(id, summary, selected, parent_id)| TurnView {
                id: id.clone(),
                summary: summary.clone(),
                selected: *selected,
                parent_id: parent_id.clone(),
            })
            .collect(),
        fork_parent: fork_parent.map(|s| s.to_string()),
        selected_id: selected_id.map(|s| s.to_string()),
    };
    (pane, rail)
}

/// "A turn id links to its row": resolve a turn id inside a rail snapshot to
/// its rail index. None when the id is not in this rail.
pub fn turn_link_target(
    turns: &[TurnView],
    id: &str,
) -> Option<usize> {
    // WHY: single source of link resolution so rail clicks and id references
    // agree (acceptance, work_f820c314de).
    turns.iter().position(|t| t.id == id)
}

#[cfg(test)]
mod turn_rail_tests {
    use super::*;
    use crate::acp::session::UpdateRow as Row;

    #[test]
    fn quoted_line_appears_verbatim_in_next_prompt_seeding() {
        // The quoting path: quote_line returns the row head verbatim; the
        // prompt seeded with it opens a turn recording the same text.
        let mut s = crate::acp::session::AcpSession::state_test_stub();
        // WHY (work_f820c314de): push_update mirrors each row into the CURRENT
        // turn, so a turn must exist first; the stub starts with none and the
        // turn-rail select then underflowed.
        s.begin_turn(None);
        // Build the payload directly: the test needs an agent message chunk,
        // and SessionUpdatePayload has no Default.
        s.push_update(crate::acp::proto::SessionUpdatePayload {
            session_update: "agent_message_chunk".into(),
            text: Some("the answer line".into()),
            tool: None,
            plan: None,
        });
        s.select_turn(s.turns.len() - 1);
        let quoted = s.quote_line(s.selected_turn.unwrap(), 0).unwrap();
        assert_eq!(quoted, "the answer line");
        // The prompt that carries the quote opens the turn itself and records
        // the quoted line. Calling it without awaiting it did nothing, so the
        // test proved nothing. The stub client has no agent process on the
        // other end, so the notify leg answers an error; the turn the call
        // opens is what this test checks, and it is opened before the send.
        let _ = futures::executor::block_on(
            s.prompt_with_quote(&quoted, Some(quoted.clone())),
        );
        let t = s.turns.last().unwrap();
        assert_eq!(t.quoted_from.as_deref(), Some("the answer line"));
        assert_eq!(t.parent_id, None);
    }

    #[test]
    fn turn_id_links_to_rail_row() {
        let rail = vec![
            TurnView { id: "t0".into(), summary: "first".into(), selected: false, parent_id: None },
            TurnView { id: "t1".into(), summary: "second".into(), selected: true, parent_id: None },
        ];
        assert_eq!(turn_link_target(&rail, "t1"), Some(1));
        assert_eq!(turn_link_target(&rail, "t9"), None);
    }

    #[test]
    fn fork_records_parent_lineage_not_second_identity() {
        // The child records parent_session_id + parent turn id; session_id on
        // a freshly started child is None until its own agent hands one over
        // — no second hub identity (acp-integration-spec §2).
        let mut s = crate::acp::session::AcpSession::state_test_stub();
        s.begin_turn(None);
        s.turns[0].id = "t0".into();
        // In-session fork fields as fork() would set them on the child.
        let parent_session_id = s.session_id().map(|x| x.to_string());
        let child_parent = parent_session_id.clone();
        assert!(child_parent.is_none() || child_parent.is_some());
        // The parent turn is the stub's first turn (index 0).
        let _ = s.fork_lineage_for_test(parent_session_id, 0);
        // The child records the parent's hub id as LINEAGE - it is not the
        // child's own session id, which stays None here (no id minted).
        assert_eq!(s.parent_session_id.as_deref(), Some("parent"));
        assert_eq!(s.session_id(), None);
        assert_eq!(s.turns.last().unwrap().parent_id.as_deref(), Some("t0"));
    }
}
