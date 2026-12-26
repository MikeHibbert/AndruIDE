// ============================================================================
// Scroll-height render test (work_1fedc37a1c-s1, TESTS-ONLY child item of
// work_1fedc37a1c — steering, Open Mother 26 Dec 13:40Z: do NOT change the
// layout here; the parent item owns the fix).
//
// WHY: the chat state fields on Root (andrew_talks, andrew_talk_scroll) are
// `pub(super)`, so a tests/ integration file cannot see them — this module is
// attached via `#[cfg(test)] mod andrew_chat_tests;` in andrew_chat.rs.
//
// Proven cause pinned here (visible at src/ui/andrew_chat.rs ~687): the flex
// row laying out the transcript box is `.flex().items_start()`, so the box
// collapses to content height, overflow is never reported, and
// `andrew_talk_scroll.max_offset()` answers px(0.). Until the parent fix
// lands, the final assertion is deliberately RED — written to the contract,
// not to current behaviour. Do not weaken it (declared-work discipline,
// work_fb464e49b9).
// ============================================================================
#[cfg(test)]
mod talk_scroll_height_tests {
    use gpui::{px, AppContext as _};

    use crate::config::Paths;
    use crate::fleet::engine::Engine;
    use crate::valley::{SessionRead, SessionTurn};

    // Demo engine in a throwaway temp dir: no real fleet, no sockets (same
    // pattern as the engine's own #[cfg(test)] tests in fleet/connection.rs).
    fn demo_engine(tag: &str) -> std::sync::Arc<Engine> {
        let scratch = std::env::temp_dir().join(format!("andruide-scroll-{}-{}", tag, std::process::id()));
        std::sync::Arc::new(Engine::new(Paths::resolve(Some(scratch), None), true))
    }

    /// Long synthetic transcript: 100 turns, content far taller than the
    /// 300px viewport the test opens.
    fn long_transcript() -> SessionRead {
        SessionRead {
            session_id: "scroll-height-test".to_string(),
            messages: (0..100)
                .map(|n| SessionTurn {
                    role: if n % 2 == 0 { "user" } else { "assistant" }.to_string(),
                    content: format!(
                        "scroll-height test turn {n}: {}",
                        "a deliberately long line so the transcript runs well past a short box. ".repeat(8)
                    ),
                    timestamp: None,
                    meta: None,
                    turn_activity: None,
                })
                .collect(),
        }
    }

    /// The render contract (the SECOND WITNESS the project profile requires —
    /// Lesson 23, work_1f22261edd: a scrollbar must be able to travel, not
    /// just render): a long transcript in a fixed small window must report
    /// real overflow — `andrew_talk_scroll.max_offset().height > px(0.)`.
    #[gpui::test]
    async fn talk_scroll_max_offset_nonzero(cx: &mut gpui::TestAppContext) {
        use gpui::WindowOptions;
        use crate::ui::root::Root;

        let engine = demo_engine("max-offset");

        // Fixed small viewport: 700 x 300, so the box cannot stretch to fit.
        let options = WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds {
                origin: gpui::point(px(0.), px(0.)),
                size: gpui::size(px(700.), px(300.)),
            })),
            ..Default::default()
        };
        let root = cx.add_window(options, |window, cx| {
            Root::new(engine.clone(), window, cx)
        } as _);

        // Seed the long transcript straight into Root::andrew_talks as
        // Load::Ready — the valley fetch path is bypassed; the render chain
        // we are pinning is untouched.
        let read = long_transcript();
        root.update(cx, |root, cx| {
            root.andrew_talks
                .insert("scroll-height-test".to_string(), crate::ui::github::Load::Ready(read));
            cx.notify();
        });

        // Drive layout + paint so the flex row is laid out and the scroll
        // handle has real geometry before max_offset is read.
        cx.run_until_parked();

        let max_h = root.read_with(cx, |root, _cx| root.andrew_talk_scroll.max_offset().height);
        assert!(
            max_h > px(0.),
            "talk scroll max_offset().height = {max_h:?}: the conversation box reports \
             no overflow in a 300px window with a 100-turn transcript. Known cause: the \
             flex row at src/ui/andrew_chat.rs ~687 uses `.flex().items_start()`, collapsing \
             the scroll box to content height — the fix is owned by parent work_1fedc37a1c, \
             this test pins the contract.",
        );
    }
}
