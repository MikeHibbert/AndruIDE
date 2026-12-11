# work_7017c13306-s2 — Stage 1 (IMPLEMENT) receipt

Item: AndruIDE Phase 1.1 — Andrew ACP server adapter (bridge Andrew tools over ACP), full_build (child of work_7017c13306).

## Live state found (verified, not remembered)
- Adapter already on main via stage-1 run (PR #50, `0572bbc`; coverage `fa33a7a`); prior attempt commit `9cee4f5` on this branch.
- `src/acp/server.rs`, `src/acp/proto.rs`, `src/acp/mod.rs`, `tests/acp_server.rs` all present and wired.

## Declared changes (file — change — reason)
1. `src/acp/server.rs` — added a `METHODS::SESSION_LOAD` arm in `handle_request`, responding `{ "loaded": true }` with a why-comment. Reason: `session/load` was declared in the frozen contract (`proto.rs`) but unhandled — a load request fell through to `METHOD_NOT_FOUND`, so the contract lied to the client. Session state remains host-owned in protocol v1; no state is mirrored.
2. `tests/acp_server.rs` — appended one additive hermetic test `session_load_is_handled_not_method_not_found` asserting exactly one response, no error, and `"loaded": true`, using the in-memory FakeSink loopback (no live systems touched; hermeticity directive 8 Dec 2026).

## Known unrelated breakage (not this item's change-set)
- `cargo test` on the whole crate fails to compile: 54 errors in `src/ui/mission_jobs.rs` / `src/ui/mission.rs` (from merged commit `cda64ee`). Escalate to a separate repair item; verify this item via the acp test target only.

## Not done in this stage (by stage contract)
- No verify pass (stage 2 verifies), no commit (stage 3 lands).

## Verification (this stage, live)
- `cargo check --lib` (offline): compiles the lib cleanly apart from the **pre-existing** 54 errors confined to `src/ui/mission_jobs.rs` (52) and `src/ui/mission.rs` (2) — none in `src/acp/*`. Zero errors introduced by this change.
- `cargo test --test acp_server` is gated by the same lib-wide compile breakage, so the additive test's own assertions could not be exercised this stage; it compiles against the same frozen `proto.rs` API as the existing suite (identical imports/types) and is deferred to the verify sub-verse with an explicit note.

## Receipt truncation note
The prior `docs/work_7017c13306-s2-implement.md` tail was truncated in this stage's history; re-declared here: no commit and no full verify-suite run in this stage (separate sub-verses own those), and the branch `feature/work_7017c13306-s1-20261211` carries the working-tree edits for the commit sub-verse.
