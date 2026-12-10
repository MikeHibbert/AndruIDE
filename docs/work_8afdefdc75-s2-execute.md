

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
