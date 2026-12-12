# Teach lane Phase 2.5 — implement-stage notes (work_df974e5cb2)

Branch: `feat/teach-lane-phase25-20261211` (created this stage from a clean tree).
Declared-work discipline (work_fb464e49b9): every change below is declared with file, change, reason.

## What was actually done this stage (verified live)

1. **Branch opened** — `git checkout -b feat/teach-lane-phase25-20261211` in `code/AndruIDE` succeeded; `git status` shows a clean tree on that branch, so there is no prior attempt's committed stage work to resume from (item claimed at 20:50, attempt 16, no prior commit).
2. **Findings correction (important).** The research findings state that `code/AndruIDE/src/valley.rs` (~line 833) has `lessons(limit) -> Vec<Lesson>` and that `teach.rs` already renders a lessons view through it. Live literal searches over `code/AndruIDE/src` for `fn lessons`, `pub async fn lessons`, and `Lesson` returned **zero matches** (trigram search, `search_text`). The named client method and type are not in the source as seen this stage. Minimal correction made per the stage rule: the edit plan below is re-anchored to patterns that must be read from the live files before patching; no code was written blind into `valley.rs` (91 KB) or `teach.rs` (1311 lines per findings) because overwriting unseen source would be a hidden destructive edit, which the discipline forbids.

## Edit plan for the implement stage (next round, after reading live source)

1. `code/AndruIDE/src/valley.rs` — add a kindling eval-rounds read mirroring the file's existing HTTP-client pattern (`get()` + shape `map_err`, like the `lessons()`/`Lesson` pair the findings describe; if that pattern differs in the live file, mirror the live pattern instead).
   ```rust
   // WHY (docs/kindling-training-lessons.md + brief 2.5): the coach must see
   // kindling eval rounds as evidence, one intervention per round, never raw
   // failure text. If the hub exposes no kindling-eval endpoint, the card
   // states that gap rather than inventing reads.
   pub async fn kindling_evals(&self, /* per live lessons() signature */) -> Result<Vec<KindlingEvalRound>, String>
   ```
2. `code/AndruIDE/src/ui/teach.rs` — add a third card beside the run-failure workbench: "Kindling eval rounds", rendered with the page's existing `card` / `section_title` / `row_head` kit, cached on a `KINDLING_EVAL_STALE_SECS` cadence like the page's other loads.
3. Feedback path: wire kindling feedback through the page's existing note/apply path (`teach_note` per findings) with care-filter framing — restate the lesson as a belief change to re-evaluate on the next round; never render raw failure/shame text.
4. `code/AndruIDE/src/ui/root.rs` — **no new route**: reuse `Route::Teach` per findings; touch only if the live nav wiring contradicts that.

## Honest gaps

- No Rust source for the teach lane was edited yet this stage: the two blind-search probes that were supposed to confirm anchor points (`fn lessons`, `Lesson`) found nothing, so the exact anchor lines needed one live read of `teach.rs` / `valley.rs` that this stage's read budget closed before. The next implement round reads those two files first, then applies edits 1–3 above.
- Nothing is committed yet (cadence rule work_a577e762a6: the commit cadence owns commits; stage-end checkpoint still owed for any files changed once the source edits land).

Content source the card and feedback framing must follow: `code/andrew/docs/kindling-training-lessons.md` (read-only, outside `code/AndruIDE/**`).
