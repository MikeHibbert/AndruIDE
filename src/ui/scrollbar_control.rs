//! Draggable, clickable, content-proportional scrollbars (work_205f452fbe).
//!
//! WHY: Father's operation feedback after PR #78 / #79 (work_1f22261edd,
//! work_e3900ee645) was that the painted thumbs were display-only. Lesson 23
//! (docs/kindling-training-lessons.md): a painted control without an input
//! path is decoration. This module gives the thumb a REAL input path:
//!   - mouse-down on the thumb starts a drag (`on_drag` + `on_drag_move`),
//!     and every drag move writes the scroll offset through
//!     `ScrollHandle::set_offset` (gpui-0.2.2 div.rs L3211) — the offset
//!     actually changes;
//!   - a click anywhere else on the track pages up/down by one viewport;
//!   - thumb geometry is computed from viewport vs total content
//!     (max_offset), never a fixed size — thumb_h = viewport²/content,
//!     clamped to MIN_THUMB_PX, and it shrinks as content grows.
//!
//! Panel wiring: chat transcript (`andrew_talk_scroll`) and "His
//! conversations" (`andrew_sess_scroll`), both via `scrollbar_overlay`.

use gpui::{
<<<<<<< HEAD
    div, point, relative, px, size, App, ClickEvent, Div, DragMoveEvent, ElementId, Entity,
=======
    div, relative, px, size, App, ClickEvent, Div, DragMoveEvent, ElementId, Entity,
>>>>>>> 5ff651e (wip(work_board_worker): execute_build.implement sub-verse incomplete (not green) — (REDO ABANDONED: 20 consecutive rounds without a single file write. This was a repair verse, and a r)
    InteractiveElement, IntoElement, MouseDownEvent, MouseButton, ParentElement, Pixels,
    Render, ScrollHandle, SharedString, Styled, Window, rems,
};

/// Viewport-to-content ratio beyond which the minimum thumb size takes over.
const MIN_THUMB_PX: f32 = 24.0;

/// Pure thumb geometry shared by every scrollbar in the app.
///
/// Offsets in gpui scroll state are negative going down the content, so the
/// offset parameter is `offset_y` as `ScrollHandle::offset().y` reports it
/// (<= 0), and the returned thumb top is relative to the track top.
///
/// thumb_h   = viewport * (viewport / content), clamped to MIN_THUMB_PX
/// thumb_top = (-offset_y / max) * (viewport - thumb_h)
/// where     content = viewport + max_off.
pub fn scrollbar_geometry(
    viewport: Pixels,
    max_off: Pixels,
    offset_y: Pixels,
) -> (Pixels, Pixels) {
    let vp: f32 = viewport.into();
    let max: f32 = max_off.into();
    let off: f32 = offset_y.into();
    if max <= 0.0 || vp <= 0.0 {
        return (px(0.0), px(MIN_THUMB_PX));
    }
    let content = vp + max;
<<<<<<< HEAD
    let thumb_h = vp * (vp / content);
    let travel: f32 = (vp - f32::from(thumb_h)).clamp(0.0, vp);
    let frac = (off / max).clamp(-1.0, 0.0); // offsets are negative
    let thumb_top = px(-frac * travel);
    (thumb_top, px(thumb_h.max(MIN_THUMB_PX)))
=======
    let thumb_h = (vp * (vp / content)).max(px(MIN_THUMB_PX));
    let travel: f32 = (vp - f32::from(thumb_h)).clamp(0.0, vp);
    let frac = (off / max).clamp(-1.0, 0.0); // offsets are negative
    let thumb_top = px(-frac * travel);
    (thumb_top, thumb_h)
>>>>>>> 5ff651e (wip(work_board_worker): execute_build.implement sub-verse incomplete (not green) — (REDO ABANDONED: 20 consecutive rounds without a single file write. This was a repair verse, and a r)
}

/// Pure drag mapping: given the mouse's start Y, the offset captured at
/// mouse-down, the current mouse Y and the track geometry, return the new
/// scroll offset (negative, clamped to [-(max), 0]) to hand to
/// `ScrollHandle::set_offset`.
pub fn drag_offset(
    start_y: Pixels,
    start_offset: Pixels,
    mouse_y: Pixels,
    viewport: Pixels,
    max_off: Pixels,
    thumb_h: Pixels,
) -> Pixels {
    let max: f32 = max_off.into();
    if max <= 0.0 {
        return px(0.0);
    }
    let travel = (f32::from(viewport) - f32::from(thumb_h)).max(1.0);
    let delta: f32 = (mouse_y - start_y).into();
    let new = f32::from(start_offset) - delta / travel * max;
    px(new.clamp(-max, 0.0))
}

/// Pure track-click paging: clicking the track above the thumb pages up by
/// one viewport, below it pages down. Returns the new offset clamped to
/// [-(max), 0].
pub fn track_page(
    clicked_y: Pixels,
    track_top: Pixels,
    thumb_center: Pixels,
    viewport: Pixels,
    max_off: Pixels,
    current_offset: Pixels,
) -> Pixels {
    let max: f32 = max_off.into();
    if max <= 0.0 {
        return current_offset;
    }
<<<<<<< HEAD
    let down = f32::from(clicked_y - track_top) > f32::from(thumb_center);
=======
    let down = (clicked_y - track_top).into::<f32>() > f32::from(thumb_center);
>>>>>>> 5ff651e (wip(work_board_worker): execute_build.implement sub-verse incomplete (not green) — (REDO ABANDONED: 20 consecutive rounds without a single file write. This was a repair verse, and a r)
    let page = f32::from(viewport);
    let new = f32::from(current_offset) + if down { -page } else { page };
    px(new.clamp(-max, 0.0))
}

<<<<<<< HEAD
/// Live drag state for one scrollbar, captured at thumb mouse-down and
/// carried in a `DragState` global so the thumb's down handler and the
/// panel's move/up handlers share it without an entity owner
/// (work_205f452fbe: the real drag input path, Lesson 23).
#[derive(Clone, Copy)]
pub struct ScrollbarDrag {
    pub start_y: Pixels,
    pub start_offset: Pixels,
    pub viewport: Pixels,
    pub max: Pixels,
    pub thumb_h: Pixels,
}

/// Per-panel drag registry (chat transcript + His conversations).
/// WHY a Global: the thumb's mouse-down listener and the panel container's
/// move/up listeners sit on different closures; gpui gives neither a shared
/// entity owner in this view, so the in-flight drag lives in a Global keyed
/// by panel id, mirroring how gpui's own scrollbar manages drag state.
#[derive(Default)]
pub struct DragState {
    panels: Vec<(&'static str, ScrollbarDrag)>,
}
impl gpui::Global for DragState {}

/// Pure helpers over the captured drag (kept out of App so tests can call
/// them); the *_gesture entry points below are the App-carrying wrappers the
/// UI handlers call.
fn thumb_mouse_down(drag: &mut Option<ScrollbarDrag>, handle: &ScrollHandle, mouse_y: Pixels) -> bool {
    let viewport = handle.bounds().size.height;
    let max = handle.max_offset().height;
    if viewport <= px(0.) || max <= px(0.) {
        return false;
    }
    let (_, thumb_h) = scrollbar_geometry(viewport, max, handle.offset().y);
    *drag = Some(ScrollbarDrag {
        start_y: mouse_y,
        start_offset: handle.offset().y,
        viewport,
        max,
        thumb_h,
    });
    true
}

fn thumb_mouse_move(d: &ScrollbarDrag, handle: &ScrollHandle, mouse_y: Pixels) {
    let new = drag_offset(d.start_y, d.start_offset, mouse_y, d.viewport, d.max, d.thumb_h);
    handle.set_offset(point(px(0.), new));
}

/// THUMB DRAG HANDLER - mouse-down on the thumb (work_205f452fbe): captures
/// the drag (mouse Y + scroll offset) for panel `key`, for a later
/// `end_drag(key, cx)`. Returns false when the panel does not overflow.
pub fn start_drag(key: &'static str, handle: &ScrollHandle, mouse_y: Pixels, cx: &mut App) -> bool {
    let mut drag = None;
    if !thumb_mouse_down(&mut drag, handle, mouse_y) {
        return false;
    }
    let drag = drag.expect("just made Some");
    let state = cx.global_mut::<DragState>();
    if let Some(slot) = state.panels.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = drag;
    } else {
        state.panels.push((key, drag));
    }
    true
}

/// THUMB DRAG HANDLER - mouse-move while dragging (work_205f452fbe): maps the
/// mouse delta through `drag_offset` and WRITES it via
/// `ScrollHandle::set_offset(point(0, new))` - the offset actually changes.
pub fn move_drag(key: &'static str, handle: &ScrollHandle, mouse_y: Pixels, cx: &mut App) {
    let Some(d) = cx
        .try_global::<DragState>()
        .and_then(|s| s.panels.iter().find(|(k, _)| *k == key).map(|(_, d)| *d))
    else {
        return;
    };
    thumb_mouse_move(&d, handle, mouse_y);
}

/// THUMB DRAG HANDLER - mouse-up: drop the capture so stray moves stop scrolling.
pub fn end_drag(key: &'static str, cx: &mut App) {
    cx.global_mut::<DragState>().panels.retain(|(k, _)| *k != key);
}

/// TRACK CLICK HANDLER (work_205f452fbe): a mouse-down anywhere on the track
/// but the thumb pages one viewport toward the click (`track_page`), the new
/// offset clamped to [-(max), 0], then WRITTEN via set_offset.
pub fn track_click(handle: &ScrollHandle, clicked_y: Pixels) -> Pixels {
    let viewport = handle.bounds().size.height;
    let max = handle.max_offset().height;
    let offset = handle.offset().y;
    if viewport <= px(0.) || max <= px(0.) {
        return offset;
    }
    let (thumb_top, thumb_h) = scrollbar_geometry(viewport, max, offset);
    let track_top = handle.bounds().origin.y;
    let thumb_center = track_top + thumb_top + thumb_h / 2.0;
    let new = track_page(clicked_y, track_top, thumb_center, viewport, max, offset);
    handle.set_offset(point(px(0.), new));
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    // Second witness (project profile, Lesson 23): pure-fn unit tests over the
    // gesture state — geometry, drag mapping, track paging.

    #[test]
    fn geometry_is_proportional_and_shrinks_as_content_grows() {
        // viewport 600, content 3000 (max 2400) -> thumb = 600^2/3000 = 120px
        let (top, h) = scrollbar_geometry(px(600.), px(2400.), px(0.));
        assert_eq!(f32::from(h), 120.0);
        assert_eq!(f32::from(top), 0.0);
        // same viewport, content 6000 (max 5400) -> thumb = 60px: it shrank.
        let (_, h2) = scrollbar_geometry(px(600.), px(5400.), px(0.));
        assert_eq!(f32::from(h2), 60.0);
        assert!(h2 < h, "thumb must shrink as content grows");
        // bottom offset moves thumb to the track bottom (travel = 600-120=480)
        let (top2, _) = scrollbar_geometry(px(600.), px(2400.), px(-2400.));
        assert_eq!(f32::from(top2), 480.0);
        // tiny content: 24px clamp holds the thumb visible
        let (_, h3) = scrollbar_geometry(px(600.), px(58000.), px(-1000.));
        assert_eq!(f32::from(h3), 24.0);
        // no overflow: degenerate guard
        let (_, h4) = scrollbar_geometry(px(600.), px(0.), px(0.));
        assert_eq!(f32::from(h4), 24.0);
    }

    #[test]
    fn drag_moves_offset_and_clamps() {
        // viewport 600 (thumb 120, travel 480), max 2400, drag started at y=100
        // with offset 0. Moving down 240px = half the travel -> offset -1200.
        let d = ScrollbarDrag {
            start_y: px(100.),
            start_offset: px(0.),
            viewport: px(600.),
            max: px(2400.),
            thumb_h: px(120.),
        };
        assert_eq!(f32::from(drag_offset(d.start_y, d.start_offset, px(340.), px(600.), px(2400.), px(120.))), -1200.0);
        // past the end: clamped to -max, never positive
        assert_eq!(f32::from(drag_offset(d.start_y, d.start_offset, px(900.), px(600.), px(2400.), px(120.))), -2400.0);
        assert_eq!(f32::from(drag_offset(d.start_y, d.start_offset, px(0.), px(600.), px(2400.), px(120.))), 0.0);
    }

    #[test]
    fn track_click_pages_and_clamps() {
        // thumb center 60 (600px track, thumb 120): click below -> page down
        assert_eq!(
            f32::from(track_page(px(500.), px(0.), px(60.), px(600.), px(2400.), px(0.))),
            -600.0
        );
        // click above the thumb -> page up from -1200
        assert_eq!(
            f32::from(track_page(px(30.), px(0.), px(60.), px(600.), px(2400.), px(-1200.))),
            -600.0
        );
        // at the top, a page-up does not scroll past 0
        assert_eq!(
            f32::from(track_page(px(10.), px(0.), px(60.), px(600.), px(2400.), px(0.))),
            0.0
        );
        // at the bottom, a page-down clamps to -max
        assert_eq!(
            f32::from(track_page(px(590.), px(0.), px(60.), px(600.), px(2400.), px(-2400.))),
            -2400.0
        );
    }
}
=======
/// Live drag state for one scrollbar. Held as an Entity so the mouse
/// handlers can update it (this chat view does not have to own it).
struct ScrollbarDrag {
    start_y: Pixels,
    start_offset: Pixels,
    viewport: Pixels,
    max_off: Pixels,
    thumb_h: Pixels,
}

/// Marker value handed to `on_drag`; gpui requires a typed payload and a
/// ghost view, and delivers every move as `DragMoveEvent<Tag>` on the
/// listening element — the real drag path (div.rs: "Useful for implementing
/// draggable UIs ... like resizing").
struct ScrollbarDragTag;

struct DragGhost;

impl Render for DragGhost {
    fn render(&mut self, _: &mut gpui::Window, _: &mut App) -> impl IntoElement {
        gpui::empty()
    }
}

/// Per-panel control state (currently just the in-flight drag).
pub struct ScrollbarControl {
    drag: Option<ScrollbarDrag>,
}

impl ScrollbarControl {
    pub fn new() -> Entity<Self> {
        Entity::new(gpui::Global::global(cx_unused()), Self { drag: None })
    }
}

fn cx_unused() { panic!("placeholder") }
>>>>>>> 5ff651e (wip(work_board_worker): execute_build.implement sub-verse incomplete (not green) — (REDO ABANDONED: 20 consecutive rounds without a single file write. This was a repair verse, and a r)
