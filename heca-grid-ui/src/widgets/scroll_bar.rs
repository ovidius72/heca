//! [`ScrollBar`] — a standalone vertical scrollbar widget.
//!
//! A generic viewport control: the host supplies a total content extent,
//! visible viewport extent, and current offset **from the top**; the widget
//! renders a thumb and reports new offsets as the user clicks or drags.
//! Visual language intentionally matches [`ScrollRegion`](crate::widgets::ScrollRegion)'s
//! accent thumb so hosts don't get a second scrollbar style.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, Event, Handled, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Direction, Length};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, signal};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// Standalone vertical scrollbar: content extent, viewport extent, and offset.
pub struct ScrollBar {
    base: Base,
    content_extent: Signal<f32>,
    viewport_extent: Signal<f32>,
    /// How far down the view is — the caller's, or its own.
    offset: crate::builders::Controlled<f32>,
    drag_grab: Option<f64>,
}

impl Default for ScrollBar {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollBar {
    /// A new scrollbar. Width is fixed; hosts set the height via layout/bounds.
    pub fn new() -> Self {
        let widget = Self {
            base: Base::new(),
            content_extent: signal(0.0),
            viewport_extent: signal(0.0),
            offset: crate::builders::Controlled::new(0.0),
            drag_grab: None,
        };
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        widget
            .direction(Direction::Column)
            .width(Length::theme(crate::measure!(widgets.scroll_bar.width)))
    }

    /// **How long the content is**, in any unit (rows, px, items) — fixed, or a value that changes,
    /// followed in place. The DOM's `scrollHeight` of the content this bar scrolls.
    ///
    /// ```ignore
    /// ScrollBar::new().scroll_height(240.0).client_height(48.0).value(move || offset.get())
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn scroll_height(mut self, extent: impl crate::builders::IntoLive<f32>) -> Self {
        extent
            .into_live()
            .paint_in(self.content_extent, &mut self.base);
        self
    }

    /// **How much of the content is in view**, in the same unit — fixed or changing. The DOM's
    /// `clientHeight`.
    #[heca_grid_ui_macros::prop]
    pub fn client_height(mut self, extent: impl crate::builders::IntoLive<f32>) -> Self {
        extent
            .into_live()
            .paint_in(self.viewport_extent, &mut self.base);
        self
    }

    /// **How far down the view is — the caller's value** (the DOM's `scrollTop`, React's controlled
    /// `value`), from the top of the content. A `Signal<f32>` is shared both ways: a drag writes
    /// it. A fixed or derived offset is shown as it is: a drag only tells
    /// [`on_change`](Self::on_change), and the thumb moves when the caller moves the offset.
    #[heca_grid_ui_macros::prop]
    pub fn value(mut self, offset: impl crate::builders::IntoLive<f32>) -> Self {
        self.offset.control(offset, &self.base);
        self.base.repaint_on(self.offset.signal());
        self
    }

    /// **Where the view starts, then its own** (React's `defaultValue`): a drag moves the thumb,
    /// and [`on_change`](Self::on_change) hears each move.
    #[heca_grid_ui_macros::prop]
    pub fn default_value(mut self, offset: f32) -> Self {
        self.offset.start_at(offset, &self.base);
        self.base.repaint_on(self.offset.signal());
        self
    }

    /// **What to do when the user drags the bar**, with the new offset from the top. Not told when
    /// the caller moves the offset.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(f32) + 'static) -> Self {
        self.offset.on_change(f);
        self
    }

    fn track_rect(&self) -> Rectangle {
        self.base.bounds
    }

    fn max_offset(&self) -> f64 {
        let content = self.content_extent.get_untracked() as f64;
        let viewport = self.viewport_extent.get_untracked() as f64;
        (content - viewport).max(0.0)
    }

    fn clamped_offset(&self) -> f64 {
        (self.offset.current() as f64).clamp(0.0, self.max_offset())
    }

    fn scrollable(&self) -> bool {
        self.max_offset() > 0.0 && self.base.bounds.size.h > 0.0
    }

    fn thumb_rect(&self) -> Option<Rectangle> {
        if !self.scrollable() {
            return None;
        }
        let track = self.track_rect();
        let content = self.content_extent.get_untracked() as f64;
        let viewport = self.viewport_extent.get_untracked() as f64;
        let thumb_h = ((viewport / content) * track.size.h)
            .max(f64::from(
                metrics().scroll_bar.min_thumb.resolve(self.base.font),
            ))
            .min(track.size.h.max(0.0));
        let max_off = self.max_offset();
        let frac = if max_off > 0.0 {
            (self.clamped_offset() / max_off).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_y = track.loc.y + (track.size.h - thumb_h) * frac;
        let thumb_x = track.loc.x + track.size.w
            - f64::from(metrics().scroll_bar.thumb_width.resolve(self.base.font))
            - f64::from(
                metrics()
                    .scroll_bar
                    .thumb_right_inset
                    .resolve(self.base.font),
            );
        Some(Rectangle::new(
            Point::new(thumb_x, thumb_y),
            Size::new(
                f64::from(metrics().scroll_bar.thumb_width.resolve(self.base.font)),
                thumb_h,
            ),
        ))
    }

    fn set_offset(&mut self, offset: f64) {
        let clamped = offset.clamp(0.0, self.max_offset()) as f32;
        if (self.offset.current() - clamped).abs() > f32::EPSILON {
            self.offset.user_changed(clamped);
        }
    }

    fn set_from_thumb_top(&mut self, thumb_top: f64) {
        let Some(thumb) = self.thumb_rect() else {
            return;
        };
        let track = self.track_rect();
        let thumb_range = (track.size.h - thumb.size.h).max(0.0);
        let frac = if thumb_range > 0.0 {
            ((thumb_top - track.loc.y) / thumb_range).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.set_offset(frac * self.max_offset());
    }
}

impl Component for ScrollBar {
    crate::builders::retain_value!(offset);

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let Some(thumb) = self.thumb_rect() else {
            return;
        };
        let active = self.base.hovered() || self.drag_grab.is_some();
        let accent = cx.accent();
        let glow = Some(Glow {
            color: accent,
            // Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
            radius: metrics().scroll_bar.glow_radius.resolve(self.base.font)
                * metrics().scroll_bar.glow,
            intensity: if active {
                metrics().scroll_bar.glow_active_intensity
            } else {
                metrics().scroll_bar.glow_rest_intensity
            },
        });
        cx.rect(
            thumb,
            accent.with_alpha(if active {
                cx.theme().colors.interaction.thumb_hover
            } else {
                cx.theme().colors.interaction.thumb_rest
            }),
            None,
            cx.theme().control_radius(),
            glow,
        );
    }

    /// Capture, not bubble: a thumb grab is a gesture, and a gesture beats whatever happens to sit
    /// under the cursor.
    ///
    /// **The grab does not have to arrange to hear the rest of itself.** Consuming the press
    /// captures the pointer, so every move and the release come here wherever the cursor goes —
    /// which is the whole of what this widget used to hand-roll by ignoring positions while
    /// `drag_grab` was set, and the exact rule a host got wrong by gating a release on position.
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if !self.base.visible.get_untracked() {
            return Handled::No;
        }
        match ev {
            Event::PointerMove(p) => {
                if let Some(grab) = self.drag_grab {
                    self.set_from_thumb_top(p.pos.y - grab);
                    return Handled::Yes;
                }
                Handled::No
            }
            Event::PointerDown(p) if self.scrollable() => {
                let thumb = self.thumb_rect().expect("scrollable -> thumb");
                if thumb.contains(p.pos) {
                    self.drag_grab = Some(p.pos.y - thumb.loc.y);
                } else {
                    self.drag_grab = Some(thumb.size.h / 2.0);
                    self.set_from_thumb_top(p.pos.y - thumb.size.h / 2.0);
                }
                Handled::Yes
            }
            Event::PointerUp(_) if self.drag_grab.is_some() => {
                self.drag_grab = None;
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::PointerButton;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn scrollbar(content: f32, viewport: f32, offset: f32) -> ScrollBar {
        let mut s = ScrollBar::new()
            .scroll_height(content)
            .client_height(viewport)
            .value(offset);
        s.base.bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(16.0, 100.0));
        s
    }

    #[test]
    fn thumb_scales_with_visible_fraction() {
        // Half the content in view: a thumb of half the track, above the theme's least thumb.
        let s = scrollbar(200.0, 100.0, 0.0);
        let t = s.thumb_rect().expect("scrollable -> thumb");
        assert!((t.size.h - 50.0).abs() < 1e-6);
        assert!((t.loc.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn thumb_reaches_bottom_at_max_offset() {
        let s = scrollbar(200.0, 100.0, 100.0);
        let t = s.thumb_rect().expect("scrollable -> thumb");
        assert!((t.loc.y - 50.0).abs() < 1e-6);
    }

    #[test]
    fn press_and_drag_emit_changed_offset() {
        let seen: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
        let out = seen.clone();
        let mut s = ScrollBar::new()
            .scroll_height(200.0)
            .client_height(50.0)
            .on_change(move |v| out.borrow_mut().push(v));
        s.base.bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(16.0, 100.0));
        assert_eq!(
            crate::component::dispatch(
                &mut s,
                &Event::pointer_pressed(Point::new(8.0, 60.0), PointerButton::Left)
            ),
            Handled::Yes
        );
        assert!(!seen.borrow().is_empty(), "track click emits a new offset");
        let _ = crate::component::dispatch(&mut s, &Event::pointer_moved(Point::new(8.0, 90.0)));
        assert!(seen.borrow().last().copied().unwrap_or_default() > 0.0);
    }
}
