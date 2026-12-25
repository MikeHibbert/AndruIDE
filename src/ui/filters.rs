// FILTERS cards (work_79b7721ebe).
//
// WHY: Father's design mockup, 21 Dec 2026 — a FILTERS section of three cards
// side by side (All / Andrew / Internal), each with an iOS-style Pause toggle
// and a "Max concurrent: N" row with − and + steppers. The levers already live
// at the valley as POST /work/projects/{p}/pause and /stack (All uses
// PUT /work/pool via `ValleyClient::set_pool`), so the UI is a thin surface —
// docs/andruide-status.md. No app-side copy of lane state is ever kept: every
// displayed value comes from a live read (`list_projects` + `live_capacity`),
// and every write is followed by a readback.
//
// WHY on the Work Board (work_12aa7b3529, Father 23 Dec 2026): the cards were
// first wired into the Controls page by mistake. Father pointed at the Work
// Board's filter row: the cards belong there, above the project and lane
// chips, and not on the Controls page.

use crate::valley::{LaneListing, stack_from_max_concurrent};

/// The two lanes the valley serves a per-queue pause/stack write for. The All
/// card derives its lane list live from `list_projects()`, never from here
/// (Father, 21 Dec 2026: names come from the valley, never a local list).
pub const LANE_ANDREW: &str = "andrew";
pub const LANE_INTERNAL: &str = "andrew-internal";
/// The card key for the All card (it writes every pausable lane and the pool).
pub const ALL_CARD: &str = "all";
/// The pool (`PUT /work/pool`) accepts 1 to 64; the All card steps this range.
pub const POOL_MIN: i64 = 1;
pub const POOL_MAX: i64 = 64;

/// Display title for a lane card ("Internal", not the raw slug).
pub fn lane_label(name: &str) -> &'static str {
    match name {
        LANE_ANDREW => "Andrew",
        LANE_INTERNAL => "Internal",
        _ => "All",
    }
}

/// A lane's live pause flag from the live project list. WHY (work_79b7721ebe,
/// corrected by work_12aa7b3529): `GET /work/projects` carries the *saved*
/// stack but not the pause flag; `/work/live-capacity` carries `paused` only
/// for lanes with worker slots (it drops `andrew-internal`), while
/// `GET /projects` lists every lane with its live `paused` flag. The card reads
/// pause state from that list, never from a local cache.
// WHY (work_a4fd37a7c5, Father 25 Dec): lane_paused is the test-visible contract for
// reading the pause flag off a live lane from GET /projects; it stays in non-test builds
// under this attribute so the cargo check warning does not mask real ones.
#[allow(dead_code)]
pub fn lane_paused(lanes: &[LaneListing], lane: &str) -> bool {
    lanes.iter().any(|p| p.name == lane && p.paused)
}

/// The All card's aggregate: every lane the valley reports is paused (and at
/// least one lane exists). WHY (Father, 25 Dec 2026, work_a4fd37a7c5): the
/// coverage is no longer hard-coded to two lanes — every lane GET /projects
/// reports is pausable at the valley, so All is a strict AND across every
/// live lane.
pub fn all_paused(lanes: &[LaneListing]) -> bool {
    !lanes.is_empty() && lanes.iter().all(|p| p.paused)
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

/// Next pool size after the All card's stepper, clamped to the valley's range
/// (1..=64, the same bounds `PUT /work/pool` accepts). WHY (work_12aa7b3529):
/// the All card writes the global pool, not one lane's stack, so it uses the
/// pool bounds and never emits a value the backend would refuse.
pub fn step_pool_size(current: i64, up: bool) -> i64 {
    let next = if up { current + 1 } else { current - 1 };
    next.clamp(POOL_MIN, POOL_MAX)
}

/// Validate a pool size before a write.
pub fn validate_pool_size(n: i64) -> Result<(), String> {
    if (POOL_MIN..=POOL_MAX).contains(&n) {
        Ok(())
    } else {
        Err(format!("The pool is 1 to {POOL_MAX}; {n} is refused"))
    }
}

/// One card's snapshot, built live. WHY (work_79b7721ebe): acceptance 1 — the
/// cards render live pause state and effective max concurrent; nothing here
/// outlives the read that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardState {
    pub paused: bool,
    pub max_concurrent: i64,
}

/// Build a per-lane card from the live lane listing.
pub fn card_for_lane(p: &LaneListing) -> CardState {
    CardState {
        paused: p.paused,
        max_concurrent: p.stack.effective(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valley::StackState;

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
    fn every_live_lane_is_covered() {
        // WHY (Father, 25 Dec 2026, work_a4fd37a7c5): the old exclusion test
        // enshrined a two-lane hard list; coverage is now "every lane the
        // valley reports", so the test asserts the reported lanes all appear
        // as controls with their live state.
        let lanes = vec![
            lane("andrew", false, 0, false),
            lane("timberwolf", true, 2, false),
            lane("makefun", false, 0, true),
        ];
        for l in &lanes {
            assert!(card_for_lane(l).max_concurrent >= 1);
        }
        assert!(lane_paused(&lanes, "makefun"));
        assert!(!lane_paused(&lanes, "andrew"));
        assert!(all_paused(&[]) == false);
    }


    fn lane(name: &str, enabled: bool, depth: usize, paused: bool) -> LaneListing {
        LaneListing {
            name: name.to_string(),
            stack: StackState { enabled, depth },
            paused,
        }
    }

    #[test]
    fn effective_max_concurrent_comes_from_stack() {
        assert_eq!(
            card_for_lane(&lane("andrew", false, 0, false)).max_concurrent,
            1
        );
        assert_eq!(
            card_for_lane(&lane("andrew", true, 3, false)).max_concurrent,
            4
        );
    }

    #[test]
    fn pause_state_comes_from_the_live_lane_list() {
        let mut lanes = vec![
            lane("andrew", false, 0, true),
            lane("andrew-internal", false, 0, false),
        ];
        assert!(lane_paused(&lanes, "andrew"));
        assert!(!lane_paused(&lanes, "andrew-internal"));
        assert!(card_for_lane(&lanes[0]).paused);
        assert!(
            !all_paused(&lanes),
            "one lane running is not 'all paused'"
        );
        lanes[1].paused = true;
        assert!(all_paused(&lanes));
        assert!(!all_paused(&[]), "no lanes is not 'all paused'");
    }

    #[test]
    fn all_card_steps_the_pool_bounds() {
        assert_eq!(step_pool_size(1, false), 1);
        assert_eq!(step_pool_size(64, true), 64);
        assert_eq!(step_pool_size(3, true), 4);
        assert_eq!(step_pool_size(3, false), 2);
        assert!(validate_pool_size(0).is_err());
        assert!(validate_pool_size(65).is_err());
        assert!(validate_pool_size(3).is_ok());
    }
}
