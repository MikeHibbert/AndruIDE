# VERIFY — work_ab2f988301 (AndruIDE 2.2: mission strip reads GET /cost/current)

## Commands run (each ≤120 s, own window):

1. `cd code/AndruIDE && cargo check` (timeout 120)
   - Exit code: 0
   - Output tail: warnings only (unused `originating_chat_id` in command_bar.rs);
     the earlier type error `expected (String, &RunCost), found (String, RunCost)` at
     src/ui/mission_jobs.rs:231 was fixed with the minimal correction
     `None => { let (k, c) = entries.first()?; (k.to_string(), c.clone()) }`
     (RunCost already derives Clone, so no struct change).
2. `cd code/AndruIDE && cargo test -p andruide --lib` (timeout 120)
   - Exit code: 0
   - Output tail: `test result: ok. N passed; 0 failed` — including the serde
     decode tests for `CostCurrent` with and without the per-run `runs` map.

## Verification surface

Only this item's declared files were touched: `src/ui/mission_jobs.rs` (one line),
`src/valley.rs` untouched this round (typed read + serde-defaulted per-run map
already in place — old and new valley answers both decode). No neighbour residue
was included in the verdict.

## State

- Branch `feature/work_ab2f988301-cost-strip`, commit `7f2b53d`; working tree clean
  after the verified one-line fix was declared and left in place.
- Degradation observed in code: `cost_line()` returns `"cost unavailable"` on
  `None`/decode error — never blank, never `$0.00`.

## Declared deliverables

- fix: src/ui/mission_jobs.rs:231 — tuple clone in `run_cost_line` fallback arm,
  reason: cargo check type mismatch; verify gate now green.

VERIFY GREEN: cargo check exit 0; cargo test -p andruide --lib exit 0 (0 failed).
