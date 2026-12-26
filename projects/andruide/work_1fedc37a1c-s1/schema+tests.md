# work_1fedc37a1c-s1 — AndruIDE chat scroll box height: schema + tests deliverable

## Status

- Item: `work_1fedc37a1c-s1` (tests-only child of `work_1fedc37a1c`; steering, Open Mother 26 Dec 13:40Z).
- Change kind: **tests only**. The layout fix (`.flex().items_start()` at `src/ui/andrew_chat.rs` ~687) is owned by the parent item and is NOT touched here.
- Delivered: `src/ui/andrew_chat_tests.rs` (new, #[cfg(test)] module), `src/ui/mod.rs` (attach module), `Cargo.toml` (gpui test-support dev-dependency: `gpui = { version = "0.2.2", features = ["test-support"] }`), `Cargo.lock` (dev-dep only).

## What was built

`#[gpui::test] async fn talk_scroll_max_offset_nonzero(cx: &mut gpui::TestAppContext)` in `src/ui/andrew_chat_tests.rs`:

1. Opens a test window at a fixed small viewport **700×300** via `WindowOptions`.
2. Builds the real chat page `Root::new(engine, window, cx)` with a demo `Engine` in a throwaway temp dir (no fleet, no sockets — same pattern as the engine's own tests in `fleet/connection.rs`).
3. Seeds a long synthetic transcript — 100 alternating user/assistant turns, each line long enough that content greatly exceeds the viewport — directly into `Root::andrew_talks` as `Load::Ready`, bypassing the valley fetch. The render chain under test is untouched. (The handle fields are `pub(super)`, so the test must live inside the crate, hence the `#[cfg(test)] mod andrew_chat_tests;` attachment in `src/ui/mod.rs` rather than a `tests/` integration file.)
4. Drives layout/paint with `cx.run_until_parked()`.
5. Asserts `root.andrew_talk_scroll.max_offset().height > px(0.)` — the render contract the project profile's SECOND WITNESS requires (Lesson 23, work_1f22261edd: a scrollbar must be able to travel, not just render).

## Expected colour (stated plainly, not faked)

The assertion is **red until the parent fix lands**: with `.flex().items_start()` on the row at `src/ui/andrew_chat.rs` ~687, the scroll box collapses to content height, no overflow is reported, and `max_offset()` answers `px(0.)`. The test is written to the contract, deliberately NOT weakened — the failure message names the known cause and points at parent `work_1fedc37a1c`. When the parent removes `items_start` (or gives the box a bounded height), this test turns green and stays as the regression guard.

## Run command

```
cargo test -q -p andruide talk_scroll_max_offset_nonzero
```
(default features; gpui is behind the optional `gui` feature — the harness must not pass `--no-default-features`.)
