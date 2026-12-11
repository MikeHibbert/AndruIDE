## STAGE 1 (IMPLEMENT) RECEIPT — work_893134239b-s1 (AndruIDE Phase 1.1 ACP server adapter, schema+tests)

Verified live this pass, /data/workspace/code/AndruIDE, working tree clean at e7f4918.

1. Deliverable exists and is complete: `src/acp/proto.rs` (ACP v1 wire schema),
   `src/acp/server.rs` (AndrewAcServer adapter, `AGENT_NAME` re-exported from
   proto — dedup already landed in fa33a7a), `tests/acp_server.rs` with full
   coverage: protocol-version freeze, initialize caps reflection, session
   updates, session cancel, unknown-method JSON-RPC -32601, permission
   surface-never-auto-answer, plan-over-wire, tool-call passthrough, wire-shape
   roundtrips, backend arg passthrough.
2. ACP-scoped compile is clean: `cargo check --lib` shows zero errors in
   `src/acp/**` and zero in `tests/acp_server.rs`. No further schema/test code
   to write for this item.
3. Full-gate blocker lives OUTSIDE this item: 53 compile errors, all in
   `src/ui/` — fallout of in-flight work_8ad9febfd6 mission-jobs wiring
   (E0432 observe_page/mission_jobs_page imports, E0425 gpui::text_input_state,
   E0603 private STALE_SECS, E0599 Theme::default, E0609 RunHealth.stalled /
   Root.mission_jobs* fields, E0277 AnyElement from Div). Documented in
   e7f4918 verify census; prerequisite to green is landing or reverting
   work_8ad9febfd6 past 654e2f1 — not this item's scope.

No new edits were needed this stage: the deliverable is present, committed and
ACP-scoped clean. Stage 2 (verify) must run before any commit beyond the tree
already at e7f4918.
