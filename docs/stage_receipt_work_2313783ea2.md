# Stage-1 implement receipt — work_2313783ea2 (Phase 2.4 triage console)

Declared per docs/declared-work-discipline.md (work_fb464e49b9). This file records,
live and in the open, each edit this stage makes. No hidden edits.

Planned edits (confirmed as they land; findings may be corrected in place):
1. `src/ui/triage.rs` — unified triage lane: failed items, wake requests, verdict-bearing
   run healths in one ranked, no-shame ("evidence first, teaching second") listing, reusing
   mission-card structure from `src/ui/mission.rs`; deep-link per row to the run transcript
   by run id.
2. `src/valley.rs` — expose a wake-request feed from the wake/watchdog data layer (no log
   scraping) if one does not already exist.
3. `docs/andruide_enhancements.md` — no spec edit expected; read only as the authoritative
   section 2.4 source.

Nothing is claimed done until it is visible in the diff. Verify (`cargo check && cargo test`)
and commit are separate sub-verses.
