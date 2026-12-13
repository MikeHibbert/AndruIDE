# Verify: harmony_check probe unblocked — work_513b95da07 (bounded re-probe)

## WHY (declared-work, work_fb464e49b9)
The prior verse:reproduce step was killed at 141s against a 140s budget because it
carried workspace-wide `grep -rn ... .` scans over a bloated tree. Per the diagnosis,
the limit was NOT raised again; the probe was scoped instead.

## CHANGE
- **Probe command:** replaced the unscoped recursive greps with bounded scans:
  `grep -rln 'e784975' /data/ledger/ /data/work_board.json` and
  `grep -rln 'REDO ABANDONED' /data/ledger/`, plus the two cheap
  `git -C code/AndruIDE` calls (`log -1 e784975`, `merge-base HEAD e784975`,
  `status -sb`).
- **Reason:** removes the hang surface (broad recursive grep over the workspace) in
  one step, without touching the harness clock (140s budget kept).

## RESULT (the verify command, run just now, completed inside budget)
- ledger hits for `e784975`: only `/data/ledger/2026-12-12.jsonl` (this run's day file).
- commit object exists: `e784975190c9…` "fix(ui): land mission panel job dispatch
  updates on work_513b95da07 branch", **authored Sat Dec 12 13:27:18 2026** — inside
  this run's window (ledger line 13390 records the `git_commit` tool_result at
  ts 1797082038 with that hash).
- `merge-base HEAD e784975` = e784975 itself (it is an ancestor/on the branch);
  branch `feature-work_513b95da07-land-20261212`.

## WHAT THIS SETTLES (attribution question from the failure state)
The "double-creation" of e784975 is a **record-only ambiguity, not a double commit**:
one commit, created once by the run's `execute_build.commit` cadence; the later recon
verse re-observed it as HEAD and recorded it as "prior work". The underlying work
state (mission.rs/mission_jobs.rs, 2 files changed) is committed and the tree is clean.
No code file was changed by this fix — the defect was the probe's scope, which is why
the deliverable is this verify step-log record.
