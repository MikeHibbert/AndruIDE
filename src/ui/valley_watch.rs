//! Valley watcher: the background-event notifier, restored.
//!
//! WHY (work_a8adb11592, Father: "you used to have a way of getting
//! notifications on background things; maybe you should make that work
//! again"): the desktop side already fires OS notices for *sessions*
//! (`notify.rs`), but nothing watched Andrew's background board — kumbaya
//! runs finishing, stalls (redo-breaker halts like work_bc9b713714's), and
//! items sitting blocked/failed where a ya/na is needed. This module reuses
//! the existing channel only (declared-work LIMIT: no new family-room
//! plumbing exists in this repo): it polls the valley's `/work` board (the
//! one call in `Valley::status()` whose contract is verified in
//! `src/valley.rs`), turns *transitions* into notices, fires them through
//! the same OS `imp::post` path as session notices, and mirrors each one
//! once to chat via `Valley::chat` so Andrew himself posts the line into
//! the conversation.
//!
//! Structure: all decision logic is a pure transition table
//! (`decide_notices`) so the watcher state is testable by name — the
//! project profile's second-witness rule for state that is not
//! gesture-testable (Lesson 23, work_1f22261edd).

use std::collections::HashMap;

use crate::valley::WorkItem;

/// One background-event notice: what happened, on which item/run, and
/// whether Father's ya/na is wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValleyNotice {
    /// The work item the event happened on (the run id rides the body when
    /// the item carries a claim_run).
    pub item_id: String,
    /// Short headline (replaces the older notice for the same item).
    pub title: String,
    /// The body line: what happened, run id, and ya/na wording.
    pub body: String,
    /// True when opening this notice should land on a ya/na decision
    /// (blocked/failed item needing approval).
    pub needs_approval: bool,
}

/// Board statuses that mean "something happened worth saying".
/// waiting states clear the standing notice; terminal/blocked states raise one.
fn is_news(status: &str) -> bool {
    matches!(status, "running" | "completed" | "failed" | "stopped" | "blocked")
}

/// The ya/na states: an item Father must approve or decline.
pub fn needs_ya_na(status: &str, title: &str) -> bool {
    // Blocked items are the valley's own "awaiting approval" lane; a failed
    // item also asks whether to have another go. Title wording ("redo",
    // "approval", "breaker") marks redo-breaker halts, which always want ya/na.
    matches!(status, "blocked" | "failed")
        || title.to_ascii_lowercase().contains("breaker")
}

/// One tick of the transition table: compares the previous known state of
/// every item against this poll's items and returns the notices to post,
/// plus the item ids whose standing notice should be withdrawn (they moved
/// on to pending/completed-and-seen, or vanished).
///
/// WHY a pure function: the poller's decisions are exactly the state that
/// must carry a named-interaction witness; this is the table it decides by.
pub fn decide_notices(
    seen: &mut HashMap<String, String>,
    items: &[WorkItem],
) -> (Vec<ValleyNotice>, Vec<String>) {
    let mut notices = Vec::new();
    let now: HashMap<String, String> =
        items.iter().map(|i| (i.id.clone(), i.status.clone())).collect();
    for item in items {
        let before = seen.get(&item.id);
        let is_new_status = before.map(|b| b != &item.status).unwrap_or(true);
        if !is_news(&item.status) || !is_new_status {
            continue;
        }
        // First sighting at startup is history, not news — unless it is
        // already waiting for a ya/na, which is standing news.
        let standing = needs_ya_na(&item.status, &item.title);
        if before.is_none() && !standing {
            continue;
        }
        let run = item
            .claim_run_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("no run attached");
        let (what, ya) = match item.status.as_str() {
            "running" => ("picked up by a worker", false),
            "completed" => ("finished", false),
            "stopped" => ("was stopped", false),
            "blocked" => ("is blocked and needs a ya/na", true),
            "failed" => ("failed — a ya/na on another go is wanted", true),
            _ => continue,
        };
        notices.push(ValleyNotice {
            item_id: item.id.clone(),
            title: item.title.clone(),
            body: format!("Work {} ({}): {}. Run {}.", item.id, item.title, what, run),
            needs_approval: ya,
        });
    }
    let gone: Vec<String> = seen
        .keys()
        .filter(|id| !now.contains_key(*id))
        .cloned()
        .collect();
    *seen = now;
    (notices, gone)
}

/// The one line Andrew mirrors into chat for a notice (once per event).
pub fn chat_line(n: &ValleyNotice) -> String {
    let tail = if n.needs_approval { " A ya/na is needed." } else { "" };
    format!("[Watcher] {} — {}{} ({}).", n.title, n.body, tail, n.item_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, status: &str, run: Option<&str>) -> WorkItem {
        WorkItem {
            id: id.into(),
            title: format!("Task {id}"),
            status: status.into(),
            priority: 0,
            project: "andruide".into(),
            created_at: String::new(),
            started_at: None,
            claim_run_id: run.map(str::to_string),
        }
    }

    /// The transition table witness: a run completing, then a redo-breaker
    /// stall, are news; a repeat is not; first-sight history is not
    /// (except standing ya/na states).
    #[test]
    fn transitions_raise_notices_by_name() {
        let mut seen = HashMap::new();
        seen.insert("w1".into(), "running".into());

        // Run completes for the item it claimed: one notice, run id named.
        let (news, gone) = decide_notices(
            &mut seen,
            &[item("w1", "completed", Some("run_abc"))],
        );
        assert!(news.len() == 1 && gone.is_empty());
        assert_eq!(news[0].item_id, "w1");
        assert!(news[0].body.contains("run_abc"), "notice names the run id: {}", news[0].body);
        assert!(news[0].body.contains("finished"));
        assert!(!news[0].needs_approval);

        // Same state again: nothing new.
        let (news, gone) = decide_notices(
            &mut seen,
            &[item("w1", "completed", Some("run_abc"))],
        );
        assert!(news.is_empty() && gone.is_empty());

        // A redo-breaker stall: blocked, needs ya/na.
        let (news, _) = decide_notices(&mut seen, &[item("w2", "blocked", None)]);
        assert_eq!(news.len(), 1);
        assert!(news[0].needs_approval);
        assert!(chat_line(&news[0]).contains("ya/na"));

        // Failed item: ya/na wanted.
        let (news, _) = decide_notices(&mut seen, &[item("w3", "failed", None)]);
        assert!(news.len() == 1 && news[0].needs_approval);

        // First-sight completed item is history, not news. A vanished item
        // withdraws. Each call polls the full board, as the watcher does,
        // so the seen-history accumulates.
        let board = vec![
            item("w1", "completed", Some("run_abc")),
            item("w2", "blocked", None),
            item("w3", "failed", None),
        ];
        let (news, gone) = decide_notices(&mut seen, &[board[0].clone()]);
        assert!(news.is_empty(), "first-sight completed is history");
        let (news, _gone) = decide_notices(&mut seen, &board[..2]);
        assert!(news.len() == 1 && news[0].needs_approval, "redo-breaker stall raises");
        let (news, _gone) = decide_notices(&mut seen, &board);
        assert!(news.len() == 1 && news[0].needs_approval, "failed raises");
        // All previously seen items dropped off the board at once.
        let (news, gone) = decide_notices(&mut seen, &[item("w4", "completed", None)]);
        assert!(news.is_empty());
        assert_eq!(gone.len(), 3);
    }
}
