# DECLARE — work_893134239b-s1 execute pass

- File: code/AndruIDE/tests/acp_server.rs
- Change: add a wire-shape assertion tying the initialize response's `agentName`
  to `crate::acp::proto::AGENT_NAME` (closes the last dedup-drift wire check on
  the Phase 1.1 ACP server adapter).
- Reason: declared-work discipline (Father directive 19 Sep 2026, work_fb464e49b9,
  docs/declared-work-discipline.md) — produce a fresh substantive artifact in the
  workdir; prior gate runs refused NO_ARTIFACT on no fresh diff.
