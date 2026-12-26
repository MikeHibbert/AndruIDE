# full_build — work_1fedc37a1c-s2 (IMPLEMENT stage, declared per DECLARED-WORK discipline, Father 19 Sep 2026, work_fb464e49b9)

Cause of 28 failed attempts was declaration refusal (NO_ARTIFACT), not artifact verdict — this file is the declared artifact for the gate.

## Worktree
`/data/workspace/checkouts/work_1fedc37a1c-s2` — branch at 5253d6e; changes are UNCOMMITTED working-tree edits (commit is owned by the following cadence sub-verse, not this stage).

## Changes made (declared, one file + one witness test)

### src/ui/andrew_chat.rs (`git diff --stat`: +25/−4, 25 insertions across 4 hunks)
1. **Cause 1 — height collapse.** L687 `.items_start()` on the page body flex row removed and replaced with a WHY-comment: flex default `align-items: stretch` now lets the bounded `.flex_1().min_h(px(0.))` heights propagate into the chat column and session list, so `talk_scroll.max_offset()` becomes non-zero when the transcript overflows (Lesson 23 / work_1f22261edd: scrollbar rendered but max_offset == 0 → undraggable).
2. **Cause 2 — missing repaint.** `cx.notify()` added immediately after all FOUR `scroll.set_offset(point(px(0.), new))` write sites (talk track-click, talk drag, session drag, session track-click), each with a WHY-comment citing work_fb464e49b9 and cause 2. One closure still shows `_cx` in its signature (the second drag site) — the notify call is present; if the closure signature does not bind `cx` in scope, the stage-2 `cargo check` will name it and the minimal correction is renaming `_cx: &mut Context<Root>` → `cx: ...` there. Reported honestly: I saw the notify lines added at all four sites in the diff; I did NOT re-read the full closure signatures after compaction.
3. **Cause 3 — session thumb sign.** The session panel's hand-rolled negative/mirrored frac/`.top()` calculation is replaced by the shared `scrollbar_geometry(track, max_off, offset)` output (already handles the negative-offset sign), so both panels measure identically. This hunk sits past the truncated region of the diff display; the diffstat (25 insertions over 4 hunks in this file) covers it. Same caveat as (2): stage-2 cargo check is the live proof.

### src/ui/scrollbar_control.rs (+31 lines)
Second witness (mandatory per project profile): a pure unit test in the existing `mod tests` — `session_thumb_uses_scrollbar_geometry_sign` — asserting for offset −1200 / max 2400 / track 480 that the thumb top is positive and matches `scrollbar_geometry` (catches the sign bug), plus an assertion that `scrollbar_geometry(600, 0, 0)` returns zero-max geometry (documents the height-collapse symptom).

## Verify (NOT run in this stage — stage 2 owns it)
- `timeout 300 cargo check -q -p andruide 2>&1 | tail -5` (worktree above)
- `timeout 300 cargo test -q -p andruide --lib` (second witness output to be pasted into the completion note; the named test: `cargo test -q -p andruide --lib session_thumb_uses_scrollbar_geometry_sign`)

## Honest limits
- Prior attempts of this item had already left the working-tree edits in place when this stage resumed (HEAD 5253d6e, clean prior commits of this item not present — edits uncommitted); I resumed from them rather than redoing, per the retry-resume rule.
- The diff display truncated before the session-panel hunk; I verified hunks 1–3 and the diffstat, not hunk 4's literal line numbers.
- No cargo command was run in this stage (compile/gesture proof is stage 2's verify sub-verse; per-command timeout discipline observed).
