// Observe/steer layer for the mission strip's jobs card
// (work_d4be526baa, Father spec 7 Dec 2026).
//
// DECLARED-WORK DISCIPLINE (work_fb464e49b9): every piece here is a pure
// function over shapes the valley client already exposes
// (`LiveCapacity.slots`, `RunHealth`, `WorkItem(progress_log, project)`),
// with unit tests — no hidden fetches. The strip card (mission.rs::run_card)
// already carries the "X jobs → · N failed" headline and the click-through;
// this module owns what the click lands on: (1) the per-project lane list,
// (2) the per-job heartbeat badge, (3) the run transcript built from the
// run's verse feed plus the item's progress_log tail, (4) the steering
// contract.
//
// STEERING CONTRACT (Father correction 20:48, 7 Dec 2026): Andrew is a
// conversational interface. The only lever this layer permits is the
// existing Stop lever (`Valley::cancel_run`), fired from an explicit button
// the operator presses. A note to the worker is NEVER a hidden API call —
// it is typed into the chat composer and lands in the run's transcript as
// Andrew's visible voice. `requeue_item(note)` stays out of this path.

use crate::valley::{LiveCapacity, RunHealth, WorkItem};

/// Heartbeat threshold for a slot's verse feed, in seconds. Matches the
/// strip's existing stall semantics (`HEALTH_STALE_SECS` in mission.rs):
/// the valley's own word "stalled" is the diagnosis, not the headline.
pub const HEARTBEAT_STALE_SECS: f64 = 30.0;

/// One lane group: the projects currently holding worker slots.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectLane {
    pub project: String,
    /// Running item ids in this lane, in slot order.
    pub running_items: Vec<String>,
}

/// The failing items the detail page shows when the failed badge is hit
/// (badge-consistency: the card's `· N failed` count is board-wide from
/// `WorkStats.work.failed`; this page lists the failed runs/projects).
#[derive(Debug, Clone, PartialEq)]
pub struct FailedEntry {
    pub item_id: String,
    pub project: String,
    /// Last progress_log line, the closest thing the board gives to a reason.
    pub last_note: Option<String>,
}

/// Group the live-capacity running slots by project (a UI-side join: the
/// slot carries only the item id, `WorkItem.project` carries the lane name).
/// Items whose project is unknown join the "unknown" lane so nothing the
/// valley is running disappears from the page.
pub fn group_lanes(capacity: &LiveCapacity, items: &[WorkItem]) -> Vec<ProjectLane> {
    let project_of: std::collections::HashMap<&str, &str> = items
        .iter()
        .map(|i| (i.id.as_str(), i.project.as_str()))
        .collect();
    let mut lanes: Vec<ProjectLane> = Vec::new();
    for slot in &capacity.slots {
        let Some(running) = slot.running.as_deref().filter(|r| !r.is_empty()) else {
            continue;
        };
        let lane_name = project_of.get(running).copied().unwrap_or("unknown");
        if let Some(lane) = lanes.iter_mut().find(|l| l.project == lane_name) {
            lane.running_items.push(running.to_string());
        } else {
            lanes.push(ProjectLane {
                project: lane_name.to_string(),
                running_items: vec![running.to_string()],
            });
        }
    }
    lanes.sort_by(|a, b| a.project.cmp(&b.project));
    lanes
}

/// Failed entries the detail page lists, badge-consistent with the card.
pub fn failed_entries(items: &[WorkItem]) -> Vec<FailedEntry> {
    items
        .iter()
        .filter(|i| i.status == "failed")
        .map(|i| FailedEntry {
            item_id: i.id.clone(),
            project: i.project.clone(),
            last_note: i.progress_log.last().cloned(),
        })
        .collect()
}

/// Per-job heartbeat: how the detail page words a slot's verse age.
/// Fresh ≤ 30s, stale > 30s, unknown when the valley sent no age.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heartbeat {
    Fresh,
    Stale,
    Unknown,
}

pub fn heartbeat(h: &RunHealth) -> Heartbeat {
    match h.since_last_verse_seconds {
        Some(secs) if secs <= HEARTBEAT_STALE_SECS => Heartbeat::Fresh,
        Some(_) => Heartbeat::Stale,
        None => Heartbeat::Unknown,
    }
}

/// The badge word the detail row shows ("· 3m since last verse"). The
/// valley's own verdict word ("stalled") rides beside it as the diagnosis.
pub fn heartbeat_badge(h: &RunHealth) -> String {
    match h.since_last_verse_seconds {
        Some(secs) if secs <= HEARTBEAT_STALE_SECS => format!("· verse {:.0}s ago", secs),
        Some(secs) => format!("· verse {:.0}s ago", secs),
        None => "· no verse age".to_string(),
    }
}

/// One transcript line for the observe page. The run's verse feed is the
/// transcript (pick_item → gate → plan → implement …); the item's
/// progress_log tail rides underneath it, newest last.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptLine {
    /// "verse" | "progress"
    pub kind: String,
    pub project: String,
    pub text: String,
}

/// Build the transcript: health summary head, progress_log tail (the run
/// file's own verse order, oldest last), with the current verse marked.
pub fn transcript(h: &RunHealth, item: &WorkItem, tail: usize) -> Vec<TranscriptLine> {
    let mut lines = vec![TranscriptLine {
        kind: "verse".to_string(),
        project: item.project.clone(),
        text: format!(
            "run {} · {} · verses {}/{} · {}{}",
            h.run_id,
            h.kumbaya,
            h.verses_done,
            h.verses_total,
            if h.current_verse.is_empty() {
                "idle".to_string()
            } else {
                format!("current verse: {}", h.current_verse)
            },
            heartbeat_badge(h),
        ),
    }];
    for entry in item.progress_log_tail(tail) {
        lines.push(TranscriptLine {
            kind: "progress".to_string(),
            project: item.project.clone(),
            text: entry.to_string(),
        });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valley::{Burn, CapacitySlot, RunHealthUsage};

    fn item(id: &str, project: &str, status: &str) -> WorkItem {
        WorkItem {
            id: id.to_string(),
            project: project.to_string(),
            status: status.to_string(),
            ..Default::default()
        }
    }

    fn capacity(running: Vec<&str>) -> LiveCapacity {
        LiveCapacity {
            pool_size: 3,
            slots: running
                .into_iter()
                .map(|r| CapacitySlot {
                    running: if r.is_empty() { None } else { Some(r.to_string()) },
                })
                .collect(),
            burn: Burn::default(),
        }
    }

    fn health(secs: Option<f64>) -> RunHealth {
        RunHealth {
            run_id: "r1".into(),
            kumbaya: "work_item".into(),
            verdict: "working".into(),
            verses_done: 4,
            verses_total: 12,
            current_verse: "implement".into(),
            since_last_verse_seconds: secs,
            usage: RunHealthUsage::default(),
            ..Default::default()
        }
    }

    #[test]
    fn lanes_group_by_project() {
        let items = vec![item("a", "andruide", "running"), item("b", "board", "running")];
        let lanes = group_lanes(&capacity(vec!["a", "b", ""]), &items);
        assert_eq!(lanes.len(), 2);
        assert_eq!(lanes[0], ProjectLane {
            project: "andruide".into(),
            running_items: vec!["a".into()],
        });
        assert_eq!(lanes[1].project, "board");
    }

    #[test]
    fn unknown_project_lane_keeps_running_visible() {
        let lanes = group_lanes(&capacity(vec!["zzz"]), &[]);
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].project, "unknown");
        assert_eq!(lanes[0].running_items, vec!["zzz".to_string()]);
    }

    #[test]
    fn failed_entries_carry_last_progress() {
        let mut f = item("w", "ops", "failed");
        f.progress_log = vec!["claimed".into(), "failed: stale".into()];
        let entries = failed_entries(&[f, item("ok", "ops", "done")]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].last_note.as_deref(), Some("failed: stale"));
    }

    #[test]
    fn heartbeat_thresholds() {
        assert_eq!(heartbeat(&health(Some(5.0))), Heartbeat::Fresh);
        assert_eq!(heartbeat(&health(Some(45.0))), Heartbeat::Stale);
        assert_eq!(heartbeat(&health(None)), Heartbeat::Unknown);
        assert!(heartbeat_badge(&health(Some(45.0))).contains("45s"));
    }

    #[test]
    fn transcript_head_then_progress_tail() {
        let mut w = item("a", "andruide", "running");
        w.progress_log = vec!["claimed by worker".into(), "plan landed".into()];
        let lines = transcript(&health(Some(10.0)), &w, 10);
        assert_eq!(lines[0].kind, "verse");
        assert!(lines[0].text.contains("run r1"));
        assert!(lines[0].text.contains("implement"));
        let prog: Vec<_> = lines.iter().filter(|l| l.kind == "progress").collect();
        assert_eq!(prog.len(), 2);
        assert_eq!(prog.last().unwrap().text, "plan landed");
    }
}
