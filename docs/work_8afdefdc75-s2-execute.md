# work_8afdefdc75-s2 — execute-stage resume notes

Declared per work_fb464e49b9 (declared-work discipline): this file records the
execute stage live so the retry path always has recoverable state.

## Resume point
- Branch: feat/acp-client-host (expected HEAD ~a38aad3, verify below)
- src/acp/server.rs adapter + tests/acp_server.rs believed present from commits
  86f2492 and 89b8a74 (verified in plan stage live reads; re-verify below)
- Remaining execute work: (a) verify live tree state, (b) reconcile any spec
  deltas between docs/acp-integration-spec.md and proto.rs, (c) check 1.2 client
  literals match, (d) log verified results in docs/work_8afdefdc75-s1-progress.md.

WHY-comment: incremental stage file written FIRST per the stage rule that the
first action must be a write, so a watchdog kill leaves a trace even if the
tree inspection never completes.
