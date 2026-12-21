// FILTERS cards (work_79b7721ebe).
//
// WHY: Father's design mockup, 21 Dec 2026 — a FILTERS section of three cards
// side by side (All / Andrew / Internal), each with an iOS-style Pause toggle
// and a "Max concurrent: N" row with − and + steppers. The levers already live
// at the valley as POST /work/projects/{p}/pause and /stack (All uses
// PUT /work/pool via `ValleyClient::set_pool`), so the UI is a thin surface —
// docs/andruide-status.md. No app-side copy of lane state is ever kept: every
// displayed value comes from a live read (`list_projects` + `live_capacity`),
// and every write is followed by a readback (`controls_reread` discipline).

use crate::valley::{LiveCapacity, ProjectListing, stack_from_max_concurrent};

/// The two lanes the valley serves a per-queue pause/stack write for. The All
/// card derives its lane list live from `list_projects()`, never from here
/// (Father, 21 Dec 2026: names come from the valley, never a local list).
pub const LANE_ANDREW: &str = "andrew";
pub const LANE_INTERNAL: &str = "andrew-internal";

/// Display title for a lane card ("Internal", not the raw slug).
pub fn lane_label(name: &str) -> &'static str {
    match name {
        LANE_ANDREW => "Andrew",
        LANE_INTERNAL => "Internal",
        _ => "All",
    }
}

/// Is this lane name one the per-queue cards may write? WHY
/// (work_79b7721ebe): the All card loops live lane names and pauses/resumes
/// every one, but only these two lanes get pause/stack writes; other lanes
/// from `list_projects` are skipped silently rather than sent to a 404.
pub fn is_pausable_lane(name: &str) -> bool {
    name == LANE_ANDREW || name == LANE_INTERNAL
}

/// A lane's live pause flag from the live-capacity strip. WHY
/// (work_79b7721ebe): `GET /work/projects` carries the *saved* stack but not
/// the pause flag; `GET /work/live-capacity`'s `CapacitySlot.paused` does, so
/// the card reads pause state from there, never from a local cache.
pub fn lane_paused(live: &LiveCapacity, lane: &str) -> bool {
    live.slots
        .iter()
        .any(|s| s.project.as_deref() == Some(lane) && s.paused == Some(true))
}

/// The All card's aggregate: every lane is paused (and at least one lane is pausable). WHY (work_79b7721ebe): the
/// All card shows the state its one toggle will restore on all lanes, so it
/// is strict AND across the pausable lanes found live.
pub fn all_paused(lanes: &[ProjectListing], live: &LiveCapacity) -> bool {
    let count = lanes.iter().filter(|p| is_pausable_lane(&p.name)).count();
    count > 0
        && lanes
            .iter()
            .map(|p| p.name.as_str())
            .filter(|n| is_pausable_lane(n))
            .all(|n| lane_paused(live, n))
}

/// Next max-concurrent after a stepper press, clamped to the valley's
/// accepted range (1..=8 — the same bounds `stack_from_max_concurrent`
/// enforces). WHY (work_79b7721ebe): the stepper must never emit a value the
/// backend would refuse; − at the floor and + at the ceiling do nothing.
pub fn step_max_concurrent(current: i64, up: bool) -> i64 {
    let next = if up { current + 1 } else { current - 1 };
    next.clamp(1, 8)
}

/// Validate a max-concurrent before a write (testable wrapper so the UI never
/// sends the valley an out-of-bounds value).
pub fn validate_max_concurrent(n: i64) -> Result<(), String> {
    stack_from_max_concurrent(n).map(|_| ())
}

/// One card's snapshot, built live. WHY (work_79b7721ebe): acceptance 1 — the
/// cards render live pause state and effective max concurrent; nothing here
/// outlives the read that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardState {
    pub paused: bool,
    pub max_concurrent: i64,
}

/// Build a per-lane card from the live listing + the live-capacity strip.
pub fn card_for_lane(p: &ProjectListing, live: &LiveCapacity) -> CardState {
    CardState {
        paused: lane_paused(live, &p.name),
        max_concurrent: p.stack.effective(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valley::{CapacitySlot, SlotCount, StackState};

    // WHY (work_79b7721ebe): acceptance 3 — Rust unit tests cover the new
    // max-concurrent bounds and lane-name handling.

    #[test]
    fn max_concurrent_bounds_track_valley() {
        for bad in [-3i64, 0, 9, 100] {
            assert!(
                validate_max_concurrent(bad).is_err(),
                "{bad} must be refused"
            );
        }
        for good in [1i64, 2, 4, 8] {
            assert!(
                validate_max_concurrent(good).is_ok(),
                "{good} must be accepted"
            );
        }
    }

    #[test]
    fn stepper_clamps_to_valley_bounds() {
        assert_eq!(
            step_max_concurrent(1, false),
            1,
            "− at the floor does nothing"
        );
        assert_eq!(
            step_max_concurrent(8, true),
            8,
            "+ at the ceiling does nothing"
        );
        assert_eq!(step_max_concurrent(4, true), 5);
        assert_eq!(step_max_concurrent(4, false), 3);
    }

    #[test]
    fn lane_names_are_the_valleys() {
        assert!(is_pausable_lane("andrew"));
        assert!(is_pausable_lane("andrew-internal"));
        assert!(!is_pausable_lane("timberwolf"));
        assert!(matches!(lane_label("andrew-internal"), "Internal"));
        assert!(matches!(lane_label("andrew"), "Andrew"));
    }

    fn lane(name: &str, enabled: bool, depth: usize) -> ProjectListing {
        ProjectListing {
            name: name.to_string(),
            stack: StackState { enabled, depth },
            slots: SlotCount { count: 1 },
        }
    }

    #[test]
    fn effective_max_concurrent_comes_from_stack() {
        let live = LiveCapacity::default();
        assert_eq!(
            card_for_lane(&lane("andrew", false, 0), &live).max_concurrent,
            1
        );
        assert_eq!(
            card_for_lane(&lane("andrew", true, 3), &live).max_concurrent,
            4
        );
    }

    #[test]
    fn pause_state_comes_from_live_capacity_not_saved_stack() {
        let lanes = vec![lane("andrew", false, 0), lane("andrew-internal", false, 0)];
        let mut live = LiveCapacity::default();
        live.slots = vec![CapacitySlot {
            project: Some("andrew".into()),
            paused: Some(true),
            running: None,
        }];
        assert!(lane_paused(&live, "andrew"));
        assert!(!lane_paused(&live, "andrew-internal"));
        assert!(
            !all_paused(&lanes, &live),
            "one lane running is not 'all paused'"
        );
        live.slots.push(CapacitySlot {
            project: Some("andrew-internal".into()),
            paused: Some(true),
            running: None,
        });
        assert!(all_paused(&lanes, &live));
        assert!(!all_paused(&[], &live), "no lanes is not 'all paused'");
    }
}
