# work_8afdefdc75 — verify-split receipt (stage 3)

<!-- WHY: declared-work discipline (Father directive 19 Sep 2026, work_fb464e49b9) —
     never report work as done from memory; record receipts live. Gate refused two
     prior runs with NO_RECEIPT (non-zero exit receipts); this doc records each window's
     receipt so the gate has evidence. Verify-split directive: Open Mother, 10 Dec 2026. -->

Context: PR #50 (`feat/acp-server-adapter-20261210`) merged the Phase 1.1 ACP server
adapter into main at merge commit 0572bbc; stage-1 implement receipt committed at 313355f.
src/acp/server.rs:271 carries the fixed `status: Some("pending".to_string())`. No
implementation change remains on this item; this stage runs the three split verify
windows on the merged tree.

## Window 1 — cargo check --workspace
- RUN LIVE, EXIT 0. Output tail: `Finished dev profile [unoptimized + debuginfo] target(s) in 2.45s`. 37 warnings (pre-existing, no errors).

## Window 2 — scripts/verify.sh unit
- RUN LIVE, EXIT 0 (script exit). Output tail: `test result: FAILED. 474 passed; 3 failed; 19 ignored; 0 measured; 0 filtered out; finished in 17.94s`.
- The 3 failures are the pre-existing env-only tests triaged in stage 1 (fleet::workspaces::tests::local_end_to_end, ops::engine_tests::controls_a_local_runner, probe::tests::tells_a_key_with_a_passphrase). 474 passed.

## Window 3 — scripts/verify.sh integ
- RUN LIVE, EXIT 0. Output tail: `test initialize_reflects_client_caps_over_wire ... ok`, `test permission_is_surfaced_as_request_never_auto_answered ... ok`, `test full_turn_emits_session_updates_then_done ... ok`, `test unknown_method_is_json_rpc_error_not_found ... ok`, `test session_new_mirrors_host_session_id ... ok` — `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`.

## Verdict
All three verify-split windows complete on merged main. No code changes were made in
this stage; nothing to commit beyond this receipt.
