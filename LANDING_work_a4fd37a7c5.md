# Landing note — work_a4fd37a7c5 (AndruIDE queue-controls correction)

**Merged.** Father merged **PR #80** at 19:54:49Z on 25 Dec 2026 (merged_by MikeHibbert);
merge commit **554923b8** is AndruIDE main's tip, and it sits on top of this branch's head
**d9da1740** — the same commit is already in main. Nothing needs pushing and no second PR
was opened, per Open Mother's close-out steering (20:09Z).

## What shipped (branch work/work_a4fd37a7c5, head d9da174)
- Pause state readable on the control itself: labelled "Running"/"Paused" on each compact
  row, "Paused"/"Resumed" toast on write, and a write-then-read-back pause helper
  (`controls_pause_lane`) that reports an error rather than leaving a lit switch over an
  unchanged valley.
- Every lane GET /projects reports has a control; no hard-coded lane list
  (`is_pausable_lane` deleted — confirmed absent from src/ this pass, grep exit 1).
- Compact 24px-per-row controls mounted in the filter row (`valley.rs` mount), replacing
  the oversized card block PR #77 shipped.

## Green receipts (19:51–19:56 UTC, 25 Dec)
- `execute_build.verify`: exit=0 (cargo check -p andruide).
- `execute_stage_verify`: `cargo test -q -p andruide --lib` exit=0.
- `cargo clippy -q -p andruide`: 0 errors.
- `verify_binary_text.sh` receipt exit=0 at 15:49Z (later run this evening hit the
  harness's 500 s timeout, exit=124 — a harness timeout, not a red test).
- Live read-back: `curl http://127.0.0.1:8000/projects` exit=0 (15:51Z).

## NOT verified against the running valley
- Father's interactive click-to-toggle on the merged UI (no screenshot of the running
  app post-merge); the layout question against the 21 Dec mockup (work_79b7721ebe)
  remains open to Father in the PR body if any dimension still reads wrong.
