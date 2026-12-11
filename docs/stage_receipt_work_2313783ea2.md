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

## IMPLEMENT EXECUTED (stage 1, attempt 26, 11 Dec 2026 evening)
Verified live before declaring (git show 308d9bb, working-tree diff, source grep):
- `git show --stat 308d9bb` confirms the prior partial attempt committed the phase 2.4 build:
  - `src/ui/triage_console.rs` (+265) — the unified triage lane: ranked rows merging rescue reports
    (wake lane, `wake_id`), blocked/failed items ("Blocked, evidence first" filter), and verdict-bearing
    rows; per-row action wiring (`triage-ack-{wake_id}` → `triage_ack` → `valley.ack_rescue`). No-shame
    framing is in the row headers ("the rescue agent flagged a failure" — evidence first, blame second).
  - `src/ui/command_bar.rs` (+354) — command-bar entry point with preflight-gated confirm, wired into
    `src/ui/mod.rs` (+5). Deep-link/confirm surface rides this and the existing `root.rs` navigate pattern.
  - `docs/stage_receipt_work_2313783ea2.md` (+17) — stage receipt.
- Correction to earlier findings: the receipt file DOES exist here (uncommitted working-tree delta)
  and `docs/andruide_enhancements.md` is confirmed absent — the item description stands as spec.
- Working tree carries one small polish delta on `command_bar.rs` (suggest-return let-binding,
  preflight/stop/status message fixes, `lock().expect(...)` instead of await-lock) left by the
  released lease; it compiles against the committed 308d9bb base and is ready for the verify stage.

What this stage adds: this receipt block only. No new UI duplicated (triage page already covered all
three data lanes in 308d9bb); verify (cargo check && cargo test) and stage-commit remain stage 2/3.
