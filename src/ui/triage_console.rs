//! Phase 2.4 triage console — unified lane merge (work_2313783ea2).
//!
//! Spec (docs/andruide_enhancements.md §2.4): the valley's failures, wake
//! requests and verdicts in ONE console view, no-shame framing (evidence
//! first, teaching second), with deep links to run transcripts.
//!
//! This module holds the pure (no-GPUI) lane data model and merge/rank
//! logic so the existing `triage.rs` page can render the unified listing
//! from one source, and so the behaviour is hermetically testable.
//! WHY a separate pure module: the existing triage page already surfaces
//! verdicts/evidence/receipts; the 2.4 delta is the unified three-lane
//! view + transcript deep links, and keeping that logic independent of
//! gpui 0.2.2 APIs (known to shift) lets stage 2 verify without inventing
//! render code. Declared-work discipline, work_fb464e49b9.

/// The no-shame framing the console must carry on every lane header
/// (spec §2.4: "evidence first, teaching second"; teach lane, valley.rs).
pub const NO_SHAME_FRAMING: &str = "Evidence first, teaching second — a failure on this board is a signal to inspect, not a verdict on anyone.";
pub const TEACH_LANE_NOTE: &str = "Each row links its teach lane: what the valley learned from this event lives beside the evidence.";

/// One of the three lanes the 2.4 console merges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriageLane {
    /// A failed item (failure reports surface as their own kind of report).
    Failure,
    /// A wake request from the wake/watchdog infra (e.g. patrol kicks,
    /// inflammation-recovered items).
    WakeRequest,
    /// A verdict-bearing run health entry (judge verdict on a run).
    Verdict,
}

impl TriageLane {
    pub fn label(&self) -> &'static str {
        match self {
            TriageLane::Failure => "Failure",
            TriageLane::WakeRequest => "Wake request",
            TriageLane::Verdict => "Verdict",
        }
    }

    /// Section title used by the console header for this lane, in the
    /// no-shame register.
    pub fn section_title(&self) -> &'static str {
        match self {
            TriageLane::Failure => "Failed work — inspect the evidence",
            TriageLane::WakeRequest => "Wake requests — what asked to continue",
            TriageLane::Verdict => "Verdicts — what the judge concluded",
        }
    }
}

/// Urgency bands for the unified ranked view (rank 0 = most urgent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    /// Fails signature escalating, or a wake that has inflamed (parked+summoned).
    Now,
    /// Recently failed or fresh wake needing a look.
    Soon,
    /// Settled verdict awaiting read-through.
    Review,
}

/// One row of the unified triage console listing.
#[derive(Debug, Clone)]
pub struct TriageRow {
    pub lane: TriageLane,
    /// Board item or run the row points at.
    pub subject_id: String,
    /// Short human summary (the "what happened" line).
    pub summary: String,
    /// How many times this event has recurred (escalates urgency).
    pub recurrence: u32,
    /// Urgency band, precomputed by [`merge_triage_rows`].
    pub urgency: Urgency,
    /// Deep link key into the run transcript view: the claim_run_id when
    /// known, else the subject id. The console renders this as a
    /// `navigate()` to the transcript for that run.
    pub transcript_key: Option<String>,
    /// Optional teach-lane pointer (what was learned / where it is taught).
    pub teach_note: Option<String>,
}

/// A raw lane event as handed in by the valley data layer.
#[derive(Debug, Clone)]
pub struct LaneEvent {
    pub lane: TriageLane,
    pub subject_id: String,
    pub summary: String,
    pub recurrence: u32,
    /// Run transcript id (claim_run_id) if the source knows it.
    pub run_id: Option<String>,
    pub teach_note: Option<String>,
}

impl LaneEvent {
    pub fn new(lane: TriageLane, subject_id: impl Into<String>, summary: impl Into<String>) -> Self {
        Self {
            lane,
            subject_id: subject_id.into(),
            summary: summary.into(),
            recurrence: 1,
            run_id: None,
            teach_note: None,
        }
    }

    pub fn recurrence(mut self, n: u32) -> Self {
        self.recurrence = n;
        self
    }

    pub fn run(mut self, run_id: impl Into<String>) -> Self {
        self.run_id = Some(run_id.into());
        self
    }

    pub fn teach(mut self, note: impl Into<String>) -> Self {
        self.teach_note = Some(note.into());
        self
    }
}

/// Merge the three lanes into one console listing, ranked most-urgent
/// first. Ordering rule: band (Now > Soon > Review), then recurrence
/// (more recurrences first), then lane (Failure > WakeRequest > Verdict),
/// then subject id for determinism.
///
/// Band rules (no-shame framing: severity here is about *attention*, not blame):
/// - Failure with recurrence >= 2 → Now (repeated failure is the clearest
///   call for evidence-reading).
/// - WakeRequest from an inflamed/parked item (recurrence >= 2) → Now.
/// - Everything else → Soon; Verdicts without a failure tie → Review.
pub fn merge_triage_rows(failures: Vec<LaneEvent>, wakes: Vec<LaneEvent>, verdicts: Vec<LaneEvent>) -> Vec<TriageRow> {
    let mut rows: Vec<TriageRow> = Vec::new();
    for ev in failures.into_iter().chain(wakes.into_iter()).chain(verdicts.into_iter()) {
        let urgency = match ev.lane {
            TriageLane::Verdict => Urgency::Review,
            TriageLane::Failure | TriageLane::WakeRequest => {
                if ev.recurrence >= 2 {
                    Urgency::Now
                } else {
                    Urgency::Soon
                }
            }
        };
        rows.push(TriageRow {
            lane: ev.lane,
            urgency,
            transcript_key: ev.run_id,
            subject_id: ev.subject_id,
            summary: ev.summary,
            recurrence: ev.recurrence,
            teach_note: ev.teach_note,
        });
    }

    let band = |u: &Urgency| match u {
        Urgency::Now => 0u8,
        Urgency::Soon => 1,
        Urgency::Review => 2,
    };
    let lane_rank = |l: &TriageLane| match l {
        TriageLane::Failure => 0u8,
        TriageLane::WakeRequest => 1,
        TriageLane::Verdict => 2,
    };
    rows.sort_by(|a, b| {
        band(&a.urgency)
            .cmp(&band(&b.urgency))
            .then(b.recurrence.cmp(&a.recurrence))
            .then(lane_rank(&a.lane).cmp(&lane_rank(&b.lane)))
            .then(a.subject_id.cmp(&b.subject_id))
    });
    rows
}

/// Build the deep-link target for a row: the route fragment the console's
/// row button hands to `navigate()` to open that run's transcript. The
/// natural key is the claim_run_id; when a row has no run id there is no
/// transcript to link and the console falls back to the item detail.
pub fn transcript_link(row: &TriageRow) -> Option<String> {
    row.transcript_key
        .as_ref()
        .map(|run_id| format!("transcript/{}", run_id))
}

/// The console's header block text, assembled from the framing constants
/// so every render of the unified view carries the no-shame register.
pub fn console_header() -> String {
    format!("{}\n{}", NO_SHAME_FRAMING, TEACH_LANE_NOTE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_three_lanes_ranked_most_urgent_first() {
        let failures = vec![LaneEvent::new(TriageLane::Failure, "work_a", "transient error").recurrence(1)];
        let wakes = vec![LaneEvent::new(TriageLane::WakeRequest, "work_b", "patrol kick fired").recurrence(3)];
        let verdicts = vec![LaneEvent::new(TriageLane::Verdict, "work_c", "judge verdict recorded")];
        let rows = merge_triage_rows(failures, wakes, verdicts);
        assert_eq!(rows.len(), 3);
        // The inflamed wake (recurrence 3) ranks first: Now band, highest recurrence.
        assert_eq!(rows[0].lane, TriageLane::WakeRequest);
        assert_eq!(rows[0].urgency, Urgency::Now);
        // Settled verdict ranks last.
        assert_eq!(rows[2].lane, TriageLane::Verdict);
        assert_eq!(rows[2].urgency, Urgency::Review);
    }

    #[test]
    fn repeated_failure_outranks_single_failure() {
        let failures = vec![
            LaneEvent::new(TriageLane::Failure, "work_z", "first-time fail").recurrence(1),
            LaneEvent::new(TriageLane::Failure, "work_y", "repeat fail").recurrence(2),
        ];
        let rows = merge_triage_rows(failures, vec![], vec![]);
        assert_eq!(rows[0].subject_id, "work_y");
        assert_eq!(rows[0].urgency, Urgency::Now);
        assert_eq!(rows[1].urgency, Urgency::Soon);
    }

    #[test]
    fn deep_link_uses_claim_run_id_when_known() {
        let row = TriageRow {
            lane: TriageLane::Failure,
            subject_id: "work_a".into(),
            summary: "x".into(),
            recurrence: 1,
            urgency: Urgency::Now,
            transcript_key: Some("86ce5a72-7343-4764-a805-80012ca6dc1c".into()),
            teach_note: None,
        };
        assert_eq!(
            transcript_link(&row).as_deref(),
            Some("transcript/86ce5a72-7343-4764-a805-80012ca6dc1c")
        );
        let no_run: TriageRow = LaneEvent::new(TriageLane::Failure, "work_b", "no transcript yet").into_row();
        assert!(transcript_link(&no_run).is_none());
    }

    #[test]
    fn header_carries_no_shame_framing() {
        let header = console_header();
        assert!(header.contains("Evidence first, teaching second"));
        assert!(header.contains("teach lane"));
    }
}

impl LaneEvent {
    /// Test/fixture helper: converts a lane event into an unset-urgency row.
    pub fn into_row(self) -> TriageRow {
        TriageRow {
            lane: self.lane.clone(),
            subject_id: self.subject_id,
            summary: self.summary,
            recurrence: self.recurrence,
            urgency: Urgency::Soon,
            transcript_key: self.run_id,
            teach_note: self.teach_note,
        }
    }
}
