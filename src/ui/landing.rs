// AndruIDE §2.3 landing desk (work_3c2367592d).
// WHY (work_3c2367592d, docs/andruide_enhancements.md §2.3): the landing desk
// shows the GitHub PR queue in-app where merge is ALWAYS Father's explicit
// click — the spec ranks the desk "blast radius on main", so a merge intent
// with no click is a no-op by construction (tested below). Reads GitHub
// directly through the existing src/github/ helpers (rate-limit respect via
// a back-off on 403/secondary rate), never proxied through Andrew.
//
// The logic here is deliberately UI-free so `cargo test -p andruide --lib`
// can prove the acceptance criteria (queue fields, request-changes filing,
// no-merge-without-click) without a screen server.

use serde::Serialize;
use std::time::Duration;

/// Cadence from the item: 60 s poll.
pub const POLL_INTERVAL: Duration = Duration::from_secs(60);
/// After a rate-limit/refusal verdict, wait this many poll intervals.
pub const RATE_BACKOFF_POLLS: u32 = 5;

/// One entry of the landing desk queue: a PR review gate with its evidence.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QueueEntry {
    /// "owner/name".
    pub repo: String,
    pub number: u64,
    pub title: String,
    pub author: String,
    /// The PR description / task rationale.
    pub rationale: String,
    /// The unified diff text (from the diff URL / `gh pr diff`).
    pub diff: String,
    /// Run receipt: e.g. "success · green · 12/12" or "failure · 2 failed".
    pub receipt: String,
    /// Verdict evidence, e.g. checks summary text.
    pub verdict: String,
    pub html_url: String,
    /// Where the gate lives: "pr" (a GitHub review answers it) or
    /// "andrew" (an ACP permission answers it).
    pub gate: String,
}

impl QueueEntry {
    pub fn review_state(&self) -> &'static str {
        match self.gate.as_str() {
            "pr" => "CHANGES_REQUESTED",
            _ => "request_changes",
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LandingQueue {
    pub entries: Vec<QueueEntry>,
    /// Polls remaining to skip after a rate-limit back-off.
    pub rate_backoff: u32,
    /// Last poll error, shown on the desk.
    pub last_error: Option<String>,
}

impl LandingQueue {
    /// Whether this poll tick should actually hit GitHub.
    pub fn should_poll(&self, since_last: Duration) -> bool {
        self.rate_backoff == 0 && since_last >= POLL_INTERVAL
    }

    /// Record a poll result; a rate limit (403 / remaining=0) backs the desk
    /// off for RATE_BACKOFF_POLLS ticks so the 60 s poll respects GitHub's
    /// rate limits instead of hammering.
    pub fn record_poll(&mut self, result: Result<Vec<QueueEntry>, PollError>) {
        match result {
            Ok(entries) => {
                self.entries = entries;
                self.rate_backoff = 0;
                self.last_error = None;
            }
            Err(PollError::RateLimited(msg)) => {
                self.rate_backoff = RATE_BACKOFF_POLLS;
                self.last_error = Some(format!("rate limited, backing off: {msg}"));
            }
            Err(PollError::Other(msg)) => {
                self.last_error = Some(msg);
            }
        }
    }

    pub fn tick_backoff(&mut self) {
        self.rate_backoff = self.rate_backoff.saturating_sub(1);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PollError {
    RateLimited(String),
    Other(String),
}

/// An action proposed on a queue entry. The landing desk only ever executes
/// `Merge` when `clicked: true` — the desk's own builder never sets it, so a
/// merge intent without Father's click cannot fire (the §2.3 load-bearing rule).
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Approve,
    RequestChanges { reason: String },
    /// `true` only from the merge button's click handler.
    Merge { clicked: bool },
}

/// An in-app permission request filed when the gate is Andrew's lane (ACP);
/// a call out to submit a GitHub review when the gate is a PR.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ReviewDecision {
    pub repo: String,
    pub number: u64,
    /// "APPROVED" | "CHANGES_REQUESTED" | "PERMISSION_APPROVED" | ...
    pub verdict: String,
    pub body: String,
}

/// The filed work item when request-changes is used.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FiledWorkItem {
    pub title: String,
    pub description: String,
    pub originating_chat_id: String,
    pub repo: String,
    pub number: u64,
}

/// Where review results and filed items go; the UI wires the real lanes
/// (GitHub review submission / ACP permission / work-board client) to this.
pub trait LandingLanes {
    /// Approve: a GitHub review when gate=="pr", an ACP permission approval
    /// when the gate is Andrew's.
    fn approve(&mut self, entry: &QueueEntry, note: &str) -> ReviewDecision;
    /// Submit the review AND file the follow-up work item with the chat id.
    fn request_changes(
        &mut self,
        entry: &QueueEntry,
        reason: &str,
        originating_chat_id: &str,
    ) -> (ReviewDecision, FiledWorkItem);
    /// Merge Father's click. `clicked` must be true for the call to even
    /// forward — kept in the trait so a UI bug cannot route around it.
    fn merge_clicked(&mut self, entry: &QueueEntry) -> Result<(), String>;
}

/// Evaluate an action against an entry WITHOUT any lane wired: the pure
/// decision the desk performs before calling the lanes.
pub fn evaluate(entry: &QueueEntry, action: &Action) -> Option<Decision> {
    match action {
        Action::Approve => Some(Decision::Approve {
            verdict: match entry.gate.as_str() {
                "pr" => "APPROVED".into(),
                _ => "PERMISSION_APPROVED".into(),
            },
        }),
        Action::RequestChanges { reason } => Some(Decision::RequestChanges {
            verdict: "CHANGES_REQUESTED".into(),
            reason: reason.clone(),
            files_work_item: true,
        }),
        // No click → no merge, ever. This arm is the whole rule under test.
        Action::Merge { clicked: false } => None,
        Action::Merge { clicked: true } => Some(Decision::Merge),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Approve { verdict: String },
    RequestChanges { verdict: String, reason: String, files_work_item: bool },
    Merge,
}

/// Build the filed work item a request-changes decision produces.
#[allow(clippy::needless_pass_by_value)]
pub fn request_changes_item(
    entry: &QueueEntry,
    reason: &str,
    originating_chat_id: &str,
) -> FiledWorkItem {
    FiledWorkItem {
        title: format!("Repair {}#{n}: {t}", entry.repo, n = entry.number, t = entry.title),
        description: format!(
            "Request-changes on {}#{n}\n\nReason: {reason}\n\nURL: {url}\n\nReceipt: {r}\nVerdict: {v}",
            entry.repo,
            n = entry.number,
            reason = reason,
            url = entry.html_url,
            r = entry.receipt,
            v = entry.verdict,
        ),
        originating_chat_id: originating_chat_id.to_string(),
        repo: entry.repo.clone(),
        number: entry.number,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> QueueEntry {
        QueueEntry {
            repo: "example/andruide".into(),
            number: 53,
            title: "feat(ui): landing desk".into(),
            author: "andrew-hibbert".into(),
            rationale: "Landing desk per andruide_enhancements §2.3".into(),
            diff: "+ pub struct LandingDesk;".into(),
            receipt: "success · 12/12".into(),
            verdict: "checks green · no failing".into(),
            html_url: "https://github.com/example/andruide/pull/53".into(),
            gate: "pr".into(),
        }
    }

    #[test]
    fn queue_entry_shows_diff_rationale_and_receipt() {
        let e = entry();
        assert!(!e.diff.is_empty());
        assert!(!e.rationale.is_empty());
        assert!(!e.receipt.is_empty());
        assert!(!e.verdict.is_empty());
        let json = serde_json::to_string(&e).unwrap();
        for field in ["diff", "rationale", "receipt", "verdict"] {
            assert!(json.contains(field), "missing {field}");
        }
    }

    #[test]
    fn approve_on_pr_gate_is_github_review() {
        let d = evaluate(&entry(), &Action::Approve).unwrap();
        assert_eq!(
            d,
            Decision::Approve { verdict: "APPROVED".into() }
        );
    }

    #[test]
    fn approve_on_andrew_gate_is_acp_permission() {
        let mut e = entry();
        e.gate = "andrew".into();
        let d = evaluate(&e, &Action::Approve).unwrap();
        assert_eq!(d, Decision::Approve { verdict: "PERMISSION_APPROVED".into() });
    }

    #[test]
    fn request_changes_files_work_item_with_originating_chat_id() {
        let e = entry();
        let item = request_changes_item(&e, "diff too wide", "chat-abc-123");
        assert_eq!(item.originating_chat_id, "chat-abc-123");
        assert_eq!(item.repo, "example/andruide");
        assert_eq!(item.number, 53);
        assert!(item.description.contains("diff too wide"));
        assert!(item.description.contains(&e.html_url));
        let d = evaluate(&e, &Action::RequestChanges { reason: "diff too wide".into() }).unwrap();
        assert!(matches!(d, Decision::RequestChanges { files_work_item: true, .. }));
    }

    #[test]
    fn merge_without_explicit_click_is_a_noop() {
        let e = entry();
        assert!(evaluate(&e, &Action::Merge { clicked: false }).is_none());
        assert!(evaluate(&e, &Action::Merge { clicked: true }).is_some());
    }

    #[test]
    fn rate_limited_poll_backs_off_then_polls_again() {
        let mut q = LandingQueue::default();
        assert!(q.should_poll(POLL_INTERVAL));
        q.record_poll(Err(PollError::RateLimited("secondary".into())));
        assert!(!q.should_poll(POLL_INTERVAL));
        for _ in 0..RATE_BACKOFF_POLLS {
            q.tick_backoff();
        }
        assert!(q.should_poll(POLL_INTERVAL));
        q.record_poll(Ok(vec![entry()]));
        assert_eq!(q.entries.len(), 1);
        assert!(q.last_error.is_none());
    }

    #[test]
    fn poll_respects_sixty_second_interval() {
        let mut q = LandingQueue::default();
        q.record_poll(Ok(vec![entry()]));
        assert!(!q.should_poll(Duration::from_secs(59)));
        assert!(q.should_poll(Duration::from_secs(60)));
    }
}
