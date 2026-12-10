# work_8afdefdc75 — verify-split receipt (stage 3)

<!-- WHY: declared-work discipline (Father directive 19 Sep 2026, work_fb464e49b9) —
     never report work as done from memory; record receipts live. Gate refused two
     prior runs with NO_RECEIPT (non-zero exit receipts); this doc records each window's
     receipt so the gate has evidence. Verify-split directive: Open Mother, 10 Dec 2026. -->

Context: PR #50 (`feat/acp-server-adapter-20261210`) merged the Phase 1.1 ACP server
adapter into main at commit 0572bbc. src/acp/server.rs:271 carries the fixed
`status: Some("pending".to_string())`. No further implementation change remains on
this item; this stage only runs the three split verify windows on main.

## Window 1 — cargo check --workspace
- [pending]

## Window 2 — scripts/verify.sh unit
- [pending]

## Window 3 — scripts/verify.sh integ
- [pending]
