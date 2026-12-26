# work_1fedc37a1c-s1 — schema + tests: chat scroll max_offset

WHY: child of work_1fedc37a1c, TESTS ONLY half (steering, Open Mother 26 Dec 13:40Z).
No layout change is made in this item; the parent owns the layout fix.

## Root cause (proven live, receipts from research stage)
The transcript flex row at `src/ui/andrew_chat.rs:687` is built with
`.flex().items_start()`. With `items_start` the scroll box chain
(`.flex_1().min_h(px(0.))` inside a `.flex_col()`) collapses to content height,
the viewport never reports overflow, and `talk_scroll.max_offset().height`
stays `px(0.)`. The scrollbar is therefore never draggable — the exact
failure class of Lesson 23 (work_1f22261edd).

## Test contract (what the sibling -s2 / parent fix must satisfy)
- `#[gpui::test]` render test `talk_scroll_max_offset_nonzero` exercising
  `Root` in a `TestAppContext` window backed by a `TestWindow`.
- Viewport: fixed small height with a long seeded transcript so content
  exceeds the viewport after one paint.
- Assertion: `talk_scroll.max_offset().height > px(0.)` after the paint.
- Handle access: `andrew_talk_scroll` is a `pub(super)` field on `Root`
  (`src/ui/root.rs`), so the test lives as a crate-internal (lib) test
  module (`src/ui/andrew_chat_tests.rs`, registered via `src/ui/mod.rs`),
  NOT as `tests/scroll_height.rs` — a gpui `TestAppContext` integration
  test cannot construct/inspect the private Root state, and
  `add_window` in gpui 0.2.2 takes only a build closure (bounds are fixed
  maximized TestWindow internally; small-viewport sizing is done inside
  the built view chain, not via window options).

## Expected status — RED until the parent fix lands
The assertion is expected to FAIL today (`max_offset == px(0.)`) because the
`items_start` row is unchanged by design here. This is stated plainly rather
than weakened; it turns green when the parent layout fix
(`work_1fedc37a1c` / sibling -s2) removes `items_start` from that row.

## Verify
- Compile-only evidence: `timeout 300 cargo check -q -p andruide`
- Named interaction check (UI witness): `cargo test -q -p andruide --lib talk_scroll_max_offset_nonzero`
