# work_7017c13306-s1 — Stage 1 (IMPLEMENT) receipt

Item: "AndruIDE Phase 1.1: Andrew ACP server adapter (bridge Andrew tools over ACP)
[pack beta-f2b59871c0] — schema+tests" (deliverable kinds: scheme + tests).

## Live-state findings (verified this stage, not from memory)

- `git log --oneline -5` tip: `fa33a7a` "test(acp): complete Phase 1.1 wire-shape
  coverage; unify AGENT_NAME via proto re-export", sitting above the PR #50 merge
  `0572bbc` (branch feat/acp-server-adapter-20261210).
- Working tree clean at stage start; no prior attempt commit to resume from.
- Files present and sized as the research findings said:
  - `src/acp/server.rs` — 353 lines (`AndrewAcServer`, `Sink`, `ToolBackend`,
    `AdapterError`; re-exports `AGENT_NAME` from `proto`)
  - `src/acp/proto.rs` — 204 lines (frozen wire contract; `AGENT_PROTOCOL_VERSION`,
    `AGENT_NAME` single source of truth)
  - `src/acp/mod.rs` — `pub mod server;`
  - `tests/acp_server.rs` — 361 lines, hermetic (`FakeSink` in-memory loopback +
    `FakeBackend` with a real awaitable permission decision; full bridge flow
    initialize → session → prompt → tool_call → permission → plan)

## Honest declaration

The schema+tests surface this item names was already delivered and merged on main
via PR #50 plus the coverage follow-up `fa33a7a`. Per declared-work discipline
(work_fb464e49b9) the implement stage does not invent duplicate schema churn on
top of merged work. The stage action is therefore: live-state verification (this
receipt) plus a targeted hermetic wire-shape extension test committed in this
stage, then the verify sub-verse runs the scoped build/test and the commit
sub-verse stages it.

Declared changes in this stage:
1. `tests/acp_server.rs` — add one hermetic wire-shape test pinning the frozen
   proto fields (agent name/protocol version surface through the adapter;
   InitializeResult shape) so the schema contract is asserted, not assumed.
2. `docs/work_7017c13306-s1-implement.md` — this receipt.

No changes to `src/` — proto is the single source of truth and no gap was found
in the existing server adapter surface.

## Pre-existing blocker (observed live this stage)

`cargo test --test acp_server` currently fails to reach its own test — the
crate library does not compile: 54 errors in `src/ui/mission_jobs.rs` /
`src/ui/mission.rs` (merged in `cda64ee` "feat(mission_jobs): add mission jobs
UI module wiring"). Examples observed: `gpui::text_input_state` not found,
`Theme::default` missing, `Root` missing `mission_jobs`/`mission_jobs_at`
fields, private `STALE_SECS` imported in mission.rs. These files are outside
this item's change-set and unrelated to the ACP adapter surface. The verify
stage owns triage (fix-forward or escate to Father as a separate repair item);
it is recorded here so the block is declared, not hidden.
(declared-work discipline, work_fb464e49b9)

## Stage-end

Working tree at stage close: `tests/acp_server.rs` (one additive test) and this
receipt modified/added; no other files touched. Command timeouts kept ≤120s
per work_b5e5e9b0cf.


## Stage 1 receipt — work_7017c13306-s1 (attempt 8, implement sub-verse)

- **Scope honored:** this run implements on the feature branch only (`feature/work_7017c13306-s1-20261211`); no commits to main (fixes the harmony_check violation recorded 2026-12-11 17:46).
- **Implement outcome:** the Phase 1.1 Andrew ACP server adapter schema+tests surface the item names is **already delivered**: `src/acp/server.rs` (adapter), `src/acp/proto.rs` (frozen wire contract, single source of truth for `AGENT_NAME`), `tests/acp_server.rs` (385 lines, hermetic FakeSink/FakeBackend wire-shape tests incl. frozen protocol version, initialize caps reflection, permission-never-auto-answered, plan over wire, cancel, method-not-found). Merged on main via PR #50 (`0572bbc`) + coverage follow-up `fa33a7a`; the prior attempt's wire-shape extension test sits in `9cee4f5` on this branch. Per the discipline docs/declared-work-discipline.md, no duplicate schema/test churn was invented on top of merged, verified work.
- **No source files were modified in this sub-verse** (gap-closing verdict: nothing to close). Verification (`cargo check && cargo test --test acp_server`) is the next sub-verse's job and has NOT been claimed done here.
