//! The select's runtime: the geometry of the panel and its rows, opening and
//! closing the list, committing a choice, and the `Component` impl that measures,
//! paints and routes input for the trigger and the open overlay.

use super::*;
use crate::component::Edge;
use crate::component::{Component, Event, GridKey, Handled, PaintCx, WidgetIntent};
use crate::layout::metrics;
use crate::style::Space;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle};

impl Select {
    /// The measured height of row `i` (fallback: font-derived, before the first layout).
    fn row_h(&self, i: usize) -> f64 {
        self.natural_h
            .get(i)
            .copied()
            .filter(|h| *h > 0.0)
            .unwrap_or(self.base.font as f64 * metrics().select.row_height_ratio)
    }

    /// The tallest row — what the fit/flip decision reserves per row, so a mixed-height list is
    /// capped conservatively and no row is ever clipped by the viewport edge.
    fn max_row_h(&self) -> f64 {
        (0..self.count())
            .map(|i| self.row_h(i))
            .fold(0.0_f64, f64::max)
            .max(self.base.font as f64 * metrics().select.row_height_ratio)
    }

    /// The trigger's inset from its right edge to the chevron, at its own size.
    fn pad_h(&self) -> f64 {
        f64::from(
            self.base
                .resolve(Space::Theme(crate::measure!(widgets.select.padding_x))),
        )
    }
    /// The open list's rect — where the engine laid it out, moved to its panel place.
    fn panel_rect(&self) -> Rectangle {
        self.list()
            .map_or(Rectangle::from_size(Size::new(0.0, 0.0)), |list| {
                list.bounds
            })
    }

    /// **The trigger's value slot** — where the chosen option's content is drawn: a part of the
    /// control, laid out one line tall and stopping short of the chevron.
    fn value_slot(&self) -> Rectangle {
        crate::component::area(self, VALUE_AREA).map_or(self.base.bounds, |slot| slot.base().bounds)
    }

    /// Open the list. Picks a direction (below the trigger, or flipped above when there's no room)
    /// and caps the visible rows to what fits in the viewport; longer lists scroll inside the
    /// panel.
    fn open_list(&mut self) {
        if self.count() == 0 {
            return;
        }
        self.open.set(true);
        // **Focus is not set here.** A list opens either from a click — which focused this widget
        // through the host's `FocusManager`, clearing whoever held it — or from a key, which this
        // widget only received because it was focused already. Setting the flag directly instead
        // made a *second* widget claim focus without releasing the first, and `wants_visible`
        // defaults to that flag: every enclosing `ScrollRegion` then kept scrolling to a select
        // that had been opened once and never blurred, so a click anywhere on the page jumped it to
        // the same spot.
        self.highlight.set(self.options.shown_index().unwrap_or(0));
        // Opening shows the chosen row: the list scrolls to it as a keyboard move would.
        self.by_keyboard.set(true);

        // The window as the last layout saw it — the room the list has above and below.
        let vp = match crate::layout::viewport().h {
            h if h.is_finite() => h,
            _ => f64::MAX,
        };
        let b = self.base.bounds;
        let space_below = (vp
            - (b.loc.y + b.size.h)
            - 2.0 * f64::from(metrics().select.panel_gap.resolve(self.base.font)))
        .max(0.0);
        let space_above = (b.loc.y
            - 2.0 * f64::from(metrics().select.panel_gap.resolve(self.base.font)))
        .max(0.0);
        let row_h = self.max_row_h();
        let rows_in = |space: f64| {
            ((space - 2.0 * f64::from(metrics().select.panel_padding.resolve(self.base.font)))
                / row_h)
                .floor()
                .max(0.0) as usize
        };
        let want = self.count().min(MAX_VISIBLE);
        let fit_below = rows_in(space_below);
        let fit_above = rows_in(space_above);

        // As many rows as fit on the side with room — the layer then hangs the list there: below
        // when it fits, flipped above when it does not and does there.
        let rows = if fit_below >= want {
            want
        } else if fit_above > fit_below {
            want.min(fit_above).max(1)
        } else {
            want.min(fit_below).max(1)
        };
        if self.vis_rows.get_untracked() != rows {
            self.vis_rows.set(rows);
        }
        self.base.mark_needs_layout();
    }

    /// Close the list: it is hidden, keeping its place in the flow (the control's width is its).
    fn close(&mut self) {
        self.open.set(false);
        self.base.mark_needs_paint();
    }

    fn commit(&mut self, i: usize) {
        self.options.pick_at(i);
    }

    /// Move the cursor to row `i`, saying who moved it.
    fn move_cursor(&mut self, i: usize, by_keyboard: bool) {
        if self.by_keyboard.get_untracked() != by_keyboard {
            self.by_keyboard.set(by_keyboard);
        }
        if self.highlight.get_untracked() != i {
            self.highlight.set(i);
            // A keyboard move brings the row into view, which the list does on its next layout.
            if by_keyboard {
                self.base.mark_needs_layout();
            }
            self.base.mark_needs_paint();
        }
    }

    /// **The option under the pointer**, asked of the framework: hover is marked along the
    /// target's ancestor chain before an event is delivered, so the row answering `hovered` is the
    /// row the user sees there — never row arithmetic, never a hit-test of this widget's own. A
    /// row scrolled out of the panel is under no point the panel shows.
    fn pointed_row(&self) -> Option<usize> {
        self.rows().iter().position(|row| row.base().hovered())
    }

    /// Whether the pointer is over the open list at all — a row, or the list's own scrollbar.
    fn over_list(&self) -> bool {
        self.list().is_some_and(|list| list.hovered())
    }
}

impl Component for Select {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn overlay_active(&self) -> bool {
        self.is_open() && !self.base.disabled.get_untracked()
    }

    /// An open dropdown occludes its **panel rect** (the option list drawn above
    /// the page) — a host must not synthesize a page-level action (e.g. open a
    /// context menu) on a point the panel covers. Points outside the panel are
    /// not occluded (an outside click is the light-dismiss).
    fn overlay_occludes(&self, pos: Point) -> bool {
        self.overlay_active() && self.panel_rect().contains(pos)
    }

    /// Layout just laid the list out in the control's flow: re-measure the rows from it.
    /// Finds the options in the list (each new one joins it once) and re-measures the rows.
    fn on_layout(&mut self) {
        let (group, options) = (self.group(), self.options.clone());
        if let Some(list) = self.list_mut() {
            options.gather(&mut list.base_mut().children, &group, &mut |_, _| {});
        }
        self.natural_h = self.rows().iter().map(|c| c.base().bounds.size.h).collect();
    }

    /// **The trigger's final place, handed to the list's layer** — after every ancestor has moved
    /// its children (a scrolled page), and before the layer places the list, since a parent is told
    /// before its children.
    fn on_placed(&mut self) {
        let trigger = self.base.bounds;
        if self.trigger.get_untracked() != trigger {
            self.trigger.set(trigger);
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let disabled = self.base.disabled.get_untracked();
        let open = self.is_open();
        let active = open || self.base.focused.get_untracked();
        let (surface, accent, muted, foreground, radius, ia) = {
            let t = cx.theme();
            (
                t.colors.surface,
                cx.accent(),
                t.colors.muted,
                t.colors.foreground,
                self.base.corner(t),
                t.colors.interaction,
            )
        };
        let b = self.base.bounds;

        // Trigger box: border firms muted → accent when focused/open. Radius +
        // border width come from the theme so global settings scale them. A faint
        // theme rest glow (`interaction.control_rest_glow`) gives the trigger the
        // shared neon identity at rest; `glow_size` scales it.
        let p = if active { 1.0 } else { 0.0 };
        let rest_border = ia.control_rest_border as f32;
        let border_a = rest_border + (255.0 - rest_border) * p;
        let border = cx.edge(
            &self.base,
            Edge::Theme,
            muted.lerp(accent, p).with_alpha(border_a.round() as u8),
        );
        let glow = if disabled {
            None
        } else {
            cx.rest_glow(
                metrics().select.glow_radius.resolve(self.base.font) * metrics().select.glow,
            )
        };
        cx.rect(b, surface, border, radius, glow);

        // **One control, one highlight.** The whole trigger lights under the pointer — the chosen
        // option's text and the chevron together — in the same interaction token a list `Row` and a
        // `Choice` use, so a control and a list row read as the same family. It used to be the
        // echoed option that hovered, and its pill stops at the chevron gutter, which is why the
        // caret stayed dark while the text lit up.
        if !disabled && !open && self.base.hovered() {
            cx.rect(
                b,
                foreground.with_alpha(ia.row_hover_fill),
                None,
                radius,
                None,
            );
        }

        // What the trigger shows: the **chosen option**, content and all — its icon, its badge,
        // whatever it composes — never just words about it. The option lives in the list (a
        // component is laid out in exactly one place), so the trigger draws a second **image** of
        // its content, translated from the list into the slot. Only the content is echoed, not the
        // row's chrome: the trigger's own box is its chrome, and a selection pill inside it would
        // be a box in a box.
        if let Some(chosen) = self
            .options
            .shown_index()
            .and_then(|at| self.rows().get(at))
        {
            let row = chosen.base().bounds;
            let slot = self.value_slot();
            // The row's content starts on the trigger's own inset; the row stands centred on the
            // slot's line and is cut at the slot.
            let (dx, dy) = (
                b.loc.x - row.loc.x,
                slot.loc.y + (slot.size.h - row.size.h) / 2.0 - row.loc.y,
            );
            let clip = Rectangle::new(
                Point::new(b.loc.x, slot.loc.y),
                Size::new(slot.loc.x + slot.size.w - b.loc.x, slot.size.h),
            );
            cx.with_clip(clip, |cx| {
                cx.with_translate(dx, dy, |cx| {
                    cx.with_content_color(foreground, |cx| {
                        for content in &chosen.base().children {
                            crate::component::paint_widget(content, cx);
                        }
                    });
                });
            });
        }

        // Down-chevron on the right, built from stacked rects (a small triangle).
        let chev_color = muted.lerp(accent, p);
        let m = &metrics().select;
        let font = self.base.font;
        let cw = f64::from(m.chevron_mark.resolve(font) * m.chevron_mark_share);
        let stroke = f64::from(m.chevron_stroke.resolve(font) * m.chevron_stroke_share);
        let step = f64::from(m.chevron_step.resolve(font));
        let cx0 = b.loc.x + b.size.w - self.pad_h() - cw;
        let cy0 = b.loc.y + b.size.h / 2.0 - step;
        // Three strokes, each shorter by a third of the half-width on both sides: a small triangle.
        const STROKES: usize = 3;
        for k in 0..STROKES {
            let inset = k as f64 * (cw / 2.0) / STROKES as f64;
            cx.rect(
                Rectangle::new(
                    Point::new(cx0 + inset, cy0 + k as f64 * step),
                    Size::new(cw - 2.0 * inset, stroke),
                ),
                chev_color,
                None,
                0.0,
                None,
            );
        }
    }

    /// The select's **input** surface: the trigger, plus the list it is showing.
    fn hit_bounds(&self) -> Option<Rectangle> {
        let trigger = self.base.bounds;
        if !self.is_open() {
            return Some(trigger);
        }
        let panel = self.panel_rect();
        let x0 = trigger.loc.x.min(panel.loc.x);
        let y0 = trigger.loc.y.min(panel.loc.y);
        let x1 = (trigger.loc.x + trigger.size.w).max(panel.loc.x + panel.size.w);
        let y1 = (trigger.loc.y + trigger.size.h).max(panel.loc.y + panel.size.h);
        Some(Rectangle::new(
            Point::new(x0, y0),
            Size::new(x1 - x0, y1 - y0),
        ))
    }

    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if self.base.disabled.get_untracked() {
            return Handled::No;
        }
        match ev {
            // The open panel is opaque by construction now: it is what the router hit-tested, so
            // a move that reaches this widget is over the trigger or the list, and the widgets the
            // panel covers are not on the path at all — they cannot light up behind it.
            Event::PointerMove(_) => {
                if self.is_open()
                    && let Some(i) = self.pointed_row()
                {
                    self.move_cursor(i, false);
                }
                Handled::No
            }
            Event::PointerDown(_) => {
                if self.is_open() {
                    // A press on the list but not on a row is the list's own (its scrollbar).
                    let pointed = self.pointed_row();
                    if self.over_list() && pointed.is_none() {
                        return Handled::No;
                    }
                    if let Some(i) = pointed {
                        self.commit(i);
                    }
                    // A press on the option or the trigger closes it; one outside arrives as
                    // `PointerDownOutside` below.
                    self.close();
                    Handled::Yes
                } else {
                    self.open_list();
                    Handled::Yes
                }
            }
            Event::PointerDownOutside(_) if self.is_open() => {
                self.close();
                Handled::No
            }
            // The wheel over the open list scrolls it: the list is a `ScrollRegion` and takes it
            // itself. Open-list navigation: the widget is an overlay while open, so the host sends
            // the configurable `[keys.widgets]` keys as a semantic `WidgetIntent` (shared with the
            // context menu / command palette). A vertical list: `MenuUp`/`MenuDown` (not the
            // horizontal `Item*`). No literal nav keys live here.
            Event::Widget(intent) if self.is_open() => match intent {
                WidgetIntent::MenuUp => {
                    self.move_cursor(self.highlight.get_untracked().saturating_sub(1), true);
                    Handled::Yes
                }
                WidgetIntent::MenuDown => {
                    let last = self.count().saturating_sub(1);
                    self.move_cursor((self.highlight.get_untracked() + 1).min(last), true);
                    Handled::Yes
                }
                WidgetIntent::Activate => {
                    self.commit(self.highlight.get_untracked());
                    self.close();
                    Handled::Yes
                }
                WidgetIntent::Dismiss => {
                    self.close();
                    Handled::Yes
                }
                _ => Handled::No,
            },
            // Closed + focused (not yet an overlay): raw activation keys open the list, like a
            // button's Enter/Space. The open list is driven by `WidgetIntent` above, not raw keys.
            Event::Key {
                key: GridKey::Enter | GridKey::Space | GridKey::ArrowDown,
                pressed: true,
            } if !self.is_open() => {
                self.open_list();
                Handled::Yes
            }
            _ => Handled::No,
        }
    }

    fn on_blur(&mut self) {
        self.close();
        self.base.blur();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closed, the panel is not consulted: the widget reports no overlay and the
    /// chosen option stands in the trigger.
    #[test]
    fn closed_select_is_not_an_overlay() {
        let mut s = Select::from(["low", "medium", "high"]);
        s.base.bounds = Rectangle::new(Point::new(40.0, 100.0), Size::new(120.0, 30.0));
        assert!(!s.overlay_active());
        assert!(!s.overlay_occludes(Point::new(45.0, 140.0)));
    }
}
