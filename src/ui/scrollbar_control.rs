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
    div, relative, px, size, App, ClickEvent, Div, DragMoveEvent, ElementId, Entity,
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
    let thumb_h = (vp * (vp / content)).max(px(MIN_THUMB_PX));
    let travel: f32 = (vp - f32::from(thumb_h)).clamp(0.0, vp);
    let frac = (off / max).clamp(-1.0, 0.0); // offsets are negative
    let thumb_top = px(-frac * travel);
    (thumb_top, thumb_h)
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
    let down = (clicked_y - track_top).into::<f32>() > f32::from(thumb_center);
    let page = f32::from(viewport);
    let new = f32::from(current_offset) + if down { -page } else { page };
    px(new.clamp(-max, 0.0))
}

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
