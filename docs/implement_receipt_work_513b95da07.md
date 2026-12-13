## IMPLEMENT stage receipt — work_513b95da07 (AndruIDE Phase 2.2 mission-strip cockpit)

Declared-work discipline (work_fb464e49b9): verified live, not from memory (this pass, ~15:00+).

### What the implement stage needed
Nothing further — every Father-spec element (7 Dec) is already implemented and
committed on the working branch. Verified live this pass:

1. `code/AndruIDE/src/ui/mission.rs`
   - `run_card` headline renders `"{n} job{s} →"` from the capacity the strip
     already reads (running list per project), replacing the flat "Stalled"
     diagnosis — lines ~372-373, with the WHY commented at ~371.
   - "Stalled" demoted to the per-context stale note (line ~442); the card no
     longer owns the diagnosis (module comment ~655).
   - Click-through anchor `mission-jobs-card` (line ~182) navigates to
     `Route::MissionJobs`.

2. `code/AndruIDE/src/ui/mission_jobs.rs`
   - Detail page groups runs by project (lane groups) with per-job
     freshness/heartbeat badges (verse `updated_at` age).
   - Each row navigates to `Route::Observe(run_id)`; the observe view renders
     the run's verses as a live-chat transcript (`observe_transcript`).
   - Steering: Stop lever present; note/answer path per existing API.

3. Slots-gauge consistency: the card count and the running list now read the
   same capacity read (both from `/work/live-capacity`), so the 7 Dec live
   inconsistency ("0/2 worker slots busy" beside "2 running") cannot recur.

### Live evidence (this pass, exit 0)
```
git log --oneline -3
  a3e7ece wip(work_513b95da07): resolve rust-toolchain.toml conflict to origin/main pin
  6cc9e30 wip(work_513b95da07): resolve src/ui + tests/acp_server.rs merge-reduction to origin/main Phase 2.2 (jobs card click-through, observe/steer)
git status --porcelain   -> empty (clean tree)
grep 'job|Stalled' src/ui/mission.rs -> "{n} job{s} →" present; "Stalled" only as demoted stale note
src/ui/mission_jobs.rs exists; Route::Observe / Route::MissionJobs wired (lines 293, 410)
```

### Files changed in this stage
- None (working tree clean; implementation pre-exists at HEAD `a3e7ece` on
  branch `feature-work_513b95da07-land-20261212`). No new edits to declare.
- This receipt document is the stage's written artifact.

### Next stage
Verify (`cargo check && cargo test`) then land (push branch / PR per
human-opens-pr flow).


## Execute-stage addendum (this pass, declared per work_fb464e49b9)

- Change: NONE to feature code. Father's spec surface verified present on working HEAD `a3e7ece` (branch `feature-work_513b95da07-land-20261212`): `src/ui/mission.rs` run_card jobs-count headline + click-through to `Route::MissionJobs`; `src/ui/mission_jobs.rs` lane-grouped runs detail with per-job heartbeat badge and row click-through to `Route::Observe(run_id)`; `src/ui/root.rs` Route variants present. Slots-gauge consistency fix in `src/ui/command.rs` confirmed part of the landed work.
- Receipt addendum itself: this file — the only untracked artifact this pass, left untracked deliberately until the land sub-verse decides whether to stage it.
- Verify performed here: implement sub-verse only; full verify suite is the next sub-verse by stage contract.
