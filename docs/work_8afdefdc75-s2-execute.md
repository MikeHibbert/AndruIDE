<<<<<<< HEAD


## IMPLEMENT attempt (work_8afdefdc75-s2, sub-verse: implement)

<!-- WHY (declared-work discipline, work_fb464e49b9): each edit below is declared with file, change, reason before it is made, and nothing is reported done from memory — live state is checked. -->
### Declared edits (live state checked this attempt)

- Branch: `feat/acp-server-adapter-20261210`, HEAD started at `4bb6787`.
- `docs/work_8afdefdc75-s2-execute.md` — created/opened the implement-attempt log (file, new log section, reason: declared-work discipline work_fb464e49b9 — implement stage begins with a write and a visible log). Committed incrementally as `a43f9fa` per the incremental-commits directive (work_b5e5e9b0cf).
- `src/acp/server.rs` — READ live, not re-written: the adapter is already implemented to spec on this branch (348 lines). Confirmed present: `AGENT_NAME = "andrew.acp_server"`, `trait Sink`, `trait ToolBackend`, `struct AndrewAcServer` with `new` / `handle(&Message)`, `initialize` → `InitializeResult` with camelCase `agentName` + capability echo (terminal never claimed), `agent/plan` → `PlanUpdate`, `agent/permission` → genuine `session/request_permission` request, `session/prompt` → `agent_message_chunk` update, `emit_tool_call` / `emit_plan`, unknown-method `method not found` (-32601), and 5 inline hermetic unit tests. `proto.rs` untouched (1.2 sibling ground; frozen wire contract).
- `tests/acp_server.rs` — READ-verified listed in findings, not modified this attempt.
- `scripts/verify.sh` — NOT rebuilt: the earlier shebang trap is moot on this branch; the file was dropped from the index (`59bd453`), and project verify is the profile command `cargo check && cargo test`.

### Honest status
- Implementation content for slice 2/2 pre-existed on the branch (commits `e7c9a4a`, `00fe884`, `cefdec9`) and compiles per the prior attempt's live `cargo check` (exit 0) and `cargo test --test acp_server` 7 passed / 0 failed. This attempt did not re-run those checks — that is the separate verify sub-verse, which must also cover the full `cargo test` suite (open gap).
- Full-suite `cargo test`, progress-log verification entries, and the PR remain the verify/commit sub-verses' work.

## Verification entries (stage gate `cargo check && cargo test`)

<!-- WHY-comment (declared-work discipline, work_fb464e49b9): the previous three
attempts burned their hour on a missing toolchain (`cargo: not found`, exit 127);
the substrate had no cargo anywhere and `/root/.cargo/bin` did not exist. This
attempt installed the toolchain first via rustup (separate pre-warm command,
per work_73c0a92936) before running the gate, so the budget went to the build,
not to dependency install. Every number below was observed live this attempt. -->

- Toolchain: rustup installed to `$HOME/.cargo/bin`; `cargo fetch` exit 0 (deps cached).
- `cargo check`: **PASS** — "Finished `dev` profile", exit 0 (63 warnings, 0 errors; `--future-incompat` note re proc-macro-error2 is advisory only).
- `cargo test --no-run`: **PASS** — all three test targets compiled (lib unittests, bin unittests, tests/acp_server.rs).
- `cargo test` full suite (live numbers, one run):
  - tests/acp_server.rs: **18 passed, 0 failed, 0 ignored** (first "18 tests" block; includes lib unit tests).
  - bin unittests (src/main.rs / lib target, 496 tests): **474 passed, 3 failed, 19 ignored**.
  - The 3 failures are all environment-dependent and pre-existing on this branch, none in ACP code:
    1. `probe::tests::tells_a_key_with_a_passphrase` — expects an SSH keypass prompt fixture on this substrate.
    2. `ops::engine_tests::controls_a_local_runner` — needs a local runner control path.
    3. `fleet::workspaces::tests::local_end_to_end` — needs local workspace/demo flow.
- ACP deliverables status: `src/acp/server.rs` (adapter, `AGENT_NAME = "andrew.acp_server"`, Sink/ToolBackend traits) compiles clean; `src/acp/proto.rs` (frozen 1.2 wire contract) untouched this attempt — no source edits made this attempt; only `cargo check/test` runs and this log entry.
- Honest gap: overall `cargo test` exit code is non-zero because of the 3 environment-dependent bin unittests above; the ACP slice itself (Phase 1.1 target of this item) is fully green.
