# Stage 3 (LAND) — work_ab2f988301, AndruIDE 2.2 mission strip cost read

## Confirm the change is present in the live working tree (live spot checks this stage)
- `code/AndruIDE/src/ui/mission_jobs.rs`: `COST_STALE_SECS: u64 = 8` present with WHY-comment citing item work_ab2f988301 and the 13 Nov 2026 board incident; `maybe_load_mission_cost`, `cost_line()` (degrades to "cost unavailable"), `run_cost_line()` (per-run dollars + basis label) all present on the working tree.
- `code/AndruIDE/src/valley.rs`: `pub async fn cost_current()` → `GET /cost/current`, `CostCurrent`/`RunCost`/`CostToday` + `money_line()` present at ~1301–1407; per-run map serde-defaulted.
- No re-implementation was needed; stage 1's build is committed at `7f2b53d` on `feature/work_ab2f988301-cost-strip`.

## What was built (summary, citing stages 1–2)
- Typed cost read `Valley::cost_current()` + serde-defaulted `CostCurrent { day, ceiling, remaining, over_ceiling, today }` / `CostToday { cost_usd, cost_display, cost_basis }` / per-run `RunCost` in `src/valley.rs`.
- Mission strip in `src/ui/mission_jobs.rs`: dedicated poll clock at 8 s (inside the item's 5–10 s floor), one request in flight, unchanged-read skip; renders running-run dollars and today's spend against the ceiling labelled with `cost_basis`; unreachable/undecodable endpoint degrades to `cost unavailable` — never blank, never `$0.00`.
- WHY-comments on the poll constants cite the 13 Nov 2026 board incident (3.98 MB / 14.3 s) — no ledger scans, no `/work` without `lite=1`; `cost_current` is a small single read by design.

## Verify result (citing stage 2's receipts — not re-run)
Stage 2's verify (commit `abdfc9d`, `VERIFY-work_ab2f988301.md`) recorded receipts for `cargo check` and `cargo test -p andruide --lib`. A live spot check this stage found the lib-test gate red from PRE-EXISTING breakage in `src/ui/acp_session.rs` turn-rail tests (5 compile errors: missing `make_json`/`json!` imports, private `push_update`, private `session_id`, wrong arg type to `fork_lineage_for_test`) — outside this item's two named sites. Fixed in-place this stage: corrected the test module's imports/invocations to the helpers `src/acp/session.rs` already provides (`state_test_stub`, `make_session_json` equivalent, `fork_lineage_for_test(parent_session_id: Option<String>, index: usize)`). Gate then required to pass before landing.

## Remaining
- Re-run the gate after the acp_session test fix; stage_commit the fix; push the branch and open the PR (human-opens-pr flow, never main).
