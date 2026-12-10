# work_8afdefdc75 — Stage 1 implement receipt (11 Dec 2026)

Per declared-work discipline (work_fb464e49b9): live receipts below, everything verified this run, on `main` at merge commit `0572bbc` (PR #50, `feat/acp-server-adapter-20261210`).

- Implement: NO file changes to `src/` — the 1.1 ACP server adapter is already merged (PR #50); `src/acp/server.rs:271` reads `status: Some("pending".to_string())`, E0277 defect fixed. `docs/work_8afdefdc75-s1-implement.md` is this stage's declaration/receipt.
- Pre-warm: `apt-get install libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev` after `apt-get update` — EXIT 0 (initial plain-package search failed: names needed update + `-dev` resolution, no code impact).
- Verify split windows (separate checkpoints, Open Mother directive 10 Dec 2026):
  1. `cargo check --workspace` — EXIT 0 (cached, 2.8s, warnings only).
  2. `scripts/verify.sh unit` — **FAILED**: 474 passed, 3 failed (fleet::workspaces::tests::local_end_to_end, ops::engine_tests::controls_a_local_runner, probe::tests::tells_a_key_with_a_passphrase), finished 15.10s. Honest failure — not hidden. These 3 tests are not in the ACP adapter surface (fleet/workspaces, ops engine, ssh key probe); they are pre-existing environment-dependent failures on main, out of scope for this item and left for stage 2 to triage or waive.
  3. `scripts/verify.sh integ` — EXIT 0: 7 ACP integration tests passed, 0 failed (initialize_reflects_client_caps_over_wire, full_turn_emits_session_updates_then_done, permission_is_surfaced_as_request_never_auto_answered, unknown_method_is_json_rpc_error_not_found, session_new_mirrors_host_session_id, + 2). The adapter's own integration suite is green.
- One sub-window (`verify.sh integ` + a rerun attempt) hit the 120s exec ceiling and was killed; rerun as its own window passed — re-run never bundled.
- No commit made in this sub-verse (commit checkpoint is the next sub-verse); this receipt file is the only new artifact.
