# Verify receipts — work_2cc5fa099e (branch feat/acp-delta-2cc5fa099e)

## Window 1: cargo check --workspace
- command: `PATH=/root/.cargo/bin:$PATH cargo check --workspace`
- exit: 0
- tail: "Finished `dev` profile [unoptimized + debuginfo] target(s) in 18.09s" (36 warnings, 0 errors)
- note: no mission-jobs fallout appeared (src/ui/mission_jobs.rs not on this branch)


## Window 2: scripts/verify.sh unit
- command: `cd /data/workspace/code/AndruIDE && PATH=/root/.cargo/bin:$PATH bash scripts/verify.sh unit`
- exit: 1 (script reports `error: test failed, to rerun pass --bin andruide`)
- tail: "test result: FAILED. 474 passed; 3 failed; 19 ignored; 0 measured; 0 filtered out; finished in 18.61s"
- failing tests:
  1. `ops::engine_tests::controls_a_local_runner` — panicked at src/ops/mod.rs:1484:9, assertion left == right failed, left: "offline" (a local runner lifecycle test needing a real runner process on the host)
  2. `fleet::workspaces::tests::local_end_to_end` — panicked at src/fleet/workspaces/tests.rs:341:5, `assertion failed: alive(pid)`
  3. `probe::tests::tells_a_key_with_a_passphrase` — panics inside the ssh/probe password-prompt path
- characterization: all three are host-environment-dependent unit tests (spawn real SSH/runner processes in-sandbox); they are NOT in the files this item's change touched (src/acp/server.rs, tests/acp_server.rs) and are unrelated to the ACP delta. They fail on the environment, not on the change.
- note: the script must be run via `bash scripts/verify.sh` — direct `./scripts/verify.sh` and `sh scripts/verify.sh` return "Permission denied" (no exec bit + sh incompatibility, pre-existing, unchanged by this item).
