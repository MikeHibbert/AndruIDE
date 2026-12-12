# Stage receipt — IMPLEMENT (work_2cc5fa099e)

Item: finish the ACP slice from PR #53 — keep the server delta and its tests,
split the mission-jobs UI out of it. Project: andruIDE.

## Declared changes (IMPLEMENT stage)

1. `src/acp/server.rs` (+16/−1) — replace the duplicated
   `pub const AGENT_NAME: &str = "andrew.acp_server"` with
   `pub use crate::acp::proto::AGENT_NAME;` (proto becomes the single source of
   truth), and add a `methods::SESSION_LOAD` arm in `AndrewAcServer::handle`
   responding `{"loaded": true}` with the WHY-comment: declared-but-unhandled
   methods break the frozen ACP contract (declared-work discipline,
   work_fb464e49b9 — every claim must match live state).
   *Applied as scaffolded staged changes taken verbatim from pr/53 (21a864d,
   byte-identical); nothing hand-edited in this stage.*
2. `tests/acp_server.rs` (+219, 185 → 406 lines) — hermetic FakeSink loopback
   tests; fixed fake backend; wire-shape asserts imported from
   `andruide::acp::proto`, including `agentCapabilities` asserted as raw JSON
   rather than a typed struct (bce56df lesson). Also verbatim from pr/53.
3. `docs/work_receipt_2cc5fa099e_implement.md` (this file) — item receipt.

## Explicitly NOT touched

- `src/ui/mission_jobs.rs`, `src/ui/mission.rs`, `src/ui/mod.rs`,
  `src/valley.rs` — mission-jobs UI fallout from #53 belongs to
  work_8ad9febfd6's line of work; porting it here to paper over the src/ui
  build break was ruled out by the Open Mother (11 Dec 2026).
- The four other items' `docs/work_*` receipts from #53 — excluded.
- `src/acp/proto.rs`, `scripts/verify.sh` — unchanged.
